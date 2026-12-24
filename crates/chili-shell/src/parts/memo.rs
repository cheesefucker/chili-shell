//! Notes: a list of them, and a page to write the one that is open.

use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use chili_gfx::Pass;
use chili_ipc::{Request, Visibility};
use serde::{Deserialize, Serialize};

use super::{Part, rule};
use crate::{
    shell::{Message, Shell},
    system::time,
    ui::{
        button::Button,
        editor::{Act, Editor, shortcut},
        input::{Input, Key, Keysym, LEFT, Pointer, inside, scrolled},
        paint::Paint,
        text::Font,
        theme::{LETTERS, RADIUS, read_state, write_state},
    },
};

const FILE: &str = "memos.json";
const HEAD: f32 = 46.0;
const SIDE: f32 = 18.0;
const ROW: f32 = 62.0;
const TOOL: f32 = 34.0;
/// How long a note tells that it was copied.
const TELLS: Duration = Duration::from_millis(1200);
/// What was written goes to the disk this long after.
const SAVES: Duration = Duration::from_secs(1);

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Memo {
    pub text: String,
    /// In seconds since 1970.
    pub at: i64,
}

/// The notes on the disk, and the one that is open.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Memos {
    list: Vec<Memo>,
    /// An unfinished line of an older version; it becomes a note.
    #[serde(skip_serializing_if = "String::is_empty")]
    draft: String,
    /// The one that was thrown away last, and its place.
    #[serde(skip)]
    gone: Option<(usize, Memo)>,
    #[serde(skip)]
    open: Option<usize>,
    /// Grows when another note is opened.
    #[serde(skip)]
    turn: u64,
    #[serde(skip)]
    changed: Option<Instant>,
    /// The page waits for the clipboard, and what came from there.
    #[serde(skip)]
    waits: bool,
    #[serde(skip)]
    pasted: Option<String>,
}

impl Memos {
    pub fn load() -> Self {
        let mut memos: Self = read_state(FILE).unwrap_or_default();
        let draft = std::mem::take(&mut memos.draft);
        if !draft.trim().is_empty() {
            memos.list.insert(0, Memo { text: draft, at: now() });
        }
        memos
    }

    fn save(&mut self) {
        write_state(FILE, self);
        self.changed = None;
    }

    /// Nothing is left of the notes without a word.
    fn tidy(&mut self) {
        let before = self.list.len();
        let mut at = 0;
        let open = self.open;
        self.list.retain(|memo| {
            let kept = !memo.text.trim().is_empty();
            if !kept {
                self.open = match (self.open, open) {
                    (_, Some(o)) if o == at => None,
                    (Some(now), Some(o)) if o > at => Some(now - 1),
                    (now, _) => now,
                };
            }
            at += 1;
            kept
        });
        if self.list.len() != before {
            self.turn += 1;
            self.changed.get_or_insert_with(Instant::now);
        }
    }

    /// Opens a note, or an empty page.
    fn show(&mut self, index: Option<usize>) {
        if index.is_some() && index == self.open {
            return;
        }
        // The empty ones that go may stand before it.
        let lost = self.list.iter().take(index.unwrap_or(0)).filter(|m| m.text.trim().is_empty()).count();
        self.tidy();
        self.open = index.map(|i| i - lost).filter(|i| *i < self.list.len());
        self.turn += 1;
    }

    fn written(&self) -> &str {
        self.open.and_then(|i| self.list.get(i)).map_or("", |m| &m.text)
    }

    /// The words of the page. The first ones on an empty page begin a note.
    fn write(&mut self, text: &str, at: i64) {
        if self.open.is_none() && !text.is_empty() {
            self.list.insert(0, Memo { text: String::new(), at });
            self.open = Some(0);
            self.gone = None;
        }
        if let Some(memo) = self.open.and_then(|i| self.list.get_mut(i)) {
            text.clone_into(&mut memo.text);
            self.changed = Some(Instant::now());
        }
    }

    fn remove(&mut self, index: usize) {
        if index >= self.list.len() {
            return;
        }
        self.gone = Some((index, self.list.remove(index)));
        match self.open {
            Some(open) if open == index => {
                self.open = None;
                self.turn += 1;
            }
            Some(open) if open > index => self.open = Some(open - 1),
            _ => {}
        }
    }

    fn bring_back(&mut self) {
        if let Some((index, memo)) = self.gone.take() {
            self.tidy();
            let index = index.min(self.list.len());
            self.list.insert(index, memo);
            self.open = Some(index);
            self.turn += 1;
        }
    }

    /// What was in the clipboard. It may come when nobody waits for it any more.
    pub fn arrived(&mut self, text: String) {
        if std::mem::take(&mut self.waits) {
            self.pasted = Some(text);
        }
    }
}

fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

/// Today the time, and the day before that.
fn date(at: i64) -> String {
    let (at, today) = (time::at(at), time::now());
    if (at.year, at.month, at.day) == (today.year, today.month, today.day) {
        format!("{}:{}", at.hours(), at.minutes())
    } else {
        format!("{} {}", at.day, &at.month_name()[..3])
    }
}

/// The first line with words, and what comes after it. A line as long as a book is not needed.
fn heads(text: &str) -> [String; 2] {
    let mut lines = text.lines().map(str::trim).filter(|l| !l.is_empty());
    std::array::from_fn(|_| lines.next().unwrap_or_default().chars().take(80).collect())
}

/// Asks for the text of the clipboard; the program that has it may be slow.
fn paste(shell: &Shell) {
    shell.memos.borrow_mut().waits = true;
    fetch(shell);
}

/// The text comes as a message, if there is any.
pub fn fetch(shell: &Shell) {
    let post = shell.post();
    std::thread::spawn(move || {
        let output = std::process::Command::new("wl-paste").args(["--no-newline", "--type", "text"]).output();
        match output {
            Ok(output) if output.status.success() => {
                post(Message::Pasted(String::from_utf8_lossy(&output.stdout).into_owned()));
            }
            Ok(_) => log::info!("there is no text in the clipboard"),
            Err(error) => log::warn!("wl-paste: {error}"),
        }
    });
}

/// What can be clicked, and what the hand went down on.
struct Hits<T> {
    pointer: Pointer,
    rects: Vec<(T, [f32; 4])>,
    pressed: Option<T>,
}

impl<T> Default for Hits<T> {
    fn default() -> Self {
        Self { pointer: Pointer::default(), rects: Vec::new(), pressed: None }
    }
}

impl<T: Copy + PartialEq> Hits<T> {
    fn under(&self) -> Option<T> {
        let at = self.pointer.at?;
        self.rects.iter().find(|(_, rect)| inside(*rect, at)).map(|(hit, _)| *hit)
    }

    /// Returns what was clicked.
    fn feed(&mut self, input: Input) -> Option<T> {
        self.pointer.feed(input);
        match input {
            Input::Leave => self.pressed = None,
            Input::Press(LEFT) => self.pressed = self.under(),
            Input::Release(LEFT) => {
                let pressed = self.pressed.take();
                return self.under().filter(|hit| Some(*hit) == pressed);
            }
            _ => {}
        }
        None
    }

    fn button(&mut self, shell: &Shell, paint: &mut Paint, mut button: Button, hit: T, rect: [f32; 4], enabled: bool) {
        if enabled {
            self.rects.push((hit, rect));
        }
        button.enabled = enabled;
        button.hovered = self.under() == Some(hit);
        button.pressed = button.hovered && self.pressed == Some(hit);
        button.draw(paint, &shell.theme, rect);
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Slip {
    New,
    Undo,
    Open(usize),
    Copy(usize),
    Remove(usize),
}

/// The list of the notes.
#[derive(Default)]
pub struct Slips {
    hits: Hits<Slip>,
    scroll: f32,
    more: f32,
    copied: Option<(usize, Instant)>,
}

impl Part for Slips {
    fn update(&mut self, _shell: &Shell, _dt: f32) -> bool {
        if self.copied.is_some_and(|(_, at)| at.elapsed() >= TELLS) {
            self.copied = None;
        }
        false
    }

    fn deadline(&self) -> Option<Instant> {
        self.copied.map(|(_, at)| at + TELLS)
    }

    fn scrolls(&self) -> bool {
        self.more > 1.0
    }

    fn input(&mut self, shell: &Shell, input: Input) -> bool {
        if let Input::Scroll { dy, fingers } = input {
            self.scroll = (self.scroll + scrolled(dy, fingers, 40.0)).clamp(0.0, self.more.max(0.0));
        }
        let Some(hit) = self.hits.feed(input) else {
            return true;
        };
        let mut memos = shell.memos.borrow_mut();
        match hit {
            Slip::New => {
                memos.show(None);
                self.scroll = 0.0;
            }
            Slip::Open(index) => memos.show(Some(index)),
            Slip::Copy(index) => {
                if let Some(memo) = memos.list.get(index) {
                    crate::settings::copy(&memo.text);
                    self.copied = Some((index, Instant::now()));
                }
                return true;
            }
            Slip::Remove(index) => {
                memos.remove(index);
                memos.save();
            }
            Slip::Undo => {
                memos.bring_back();
                memos.save();
            }
        }
        self.copied = None;
        true
    }

    fn draw(&mut self, shell: &Shell, paint: &mut Paint, _passes: &mut Vec<Pass>, size: [f32; 2]) {
        let theme = &shell.theme;
        let [w, h] = size;
        let memos = shell.memos.borrow();
        self.hits.rects.clear();
        let undo = memos.gone.is_some();
        let wide = w - 20.0 - if undo { TOOL + 6.0 } else { 0.0 };
        self.hits.button(shell, paint, Button::words("New note"), Slip::New, [10.0, 6.0, wide, TOOL], true);
        if undo {
            self.hits.button(shell, paint, Button::icon("undo"), Slip::Undo, [w - 10.0 - TOOL, 6.0, TOOL, TOOL], true);
        }
        rule(paint, theme, 0.0, HEAD, w, false);

        let font = Font::mono(LETTERS);
        let small = Font::mono(13.0);
        let area = [6.0, HEAD + 6.0, w - 12.0, h - HEAD - 12.0];
        if memos.list.is_empty() {
            paint.centered("No notes", font, area, theme.text_dim);
        }
        self.more = memos.list.len() as f32 * ROW - area[3];
        self.scroll = self.scroll.clamp(0.0, self.more.max(0.0));
        let at = self.hits.pointer.at.filter(|p| inside(area, *p));
        let bottom = area[1] + area[3];
        paint.with_clip(area, |paint| {
            for (index, memo) in memos.list.iter().enumerate() {
                let y = area[1] + index as f32 * ROW - self.scroll.round();
                let row = [area[0], y, area[2], ROW - 2.0];
                let seen = y.max(area[1]);
                let tall = (y + row[3]).min(bottom) - seen;
                if tall <= 0.0 {
                    continue;
                }
                let open = memos.open == Some(index);
                if open || at.is_some_and(|p| inside(row, p)) {
                    paint.rect(row, theme.hover(), RADIUS);
                }
                if open {
                    paint.rect([row[0], y + 8.0, 3.0, row[3] - 16.0], theme.accent, 1.0);
                }
                let icons = row[0] + row[2] - 2.0 * TOOL - 2.0;
                let [title, more] = heads(&memo.text);
                let copied = self.copied.is_some_and(|(i, _)| i == index);
                let told = if copied { "Copied".to_owned() } else { date(memo.at) };
                let below = if more.is_empty() || copied { told } else { format!("{told}  {more}") };
                paint.with_clip([SIDE, seen, icons - SIDE - 6.0, tall], |paint| {
                    let title = if title.is_empty() { "Empty" } else { &title };
                    paint.label(title, font, SIDE, y + 9.0, theme.text);
                    paint.label(&below, small, SIDE, y + 34.0, if copied { theme.accent } else { theme.dull() });
                });
                for (i, (icon, hit)) in [("content_copy", Slip::Copy(index)), ("close", Slip::Remove(index))].into_iter().enumerate() {
                    let rect = [icons + i as f32 * TOOL, y, TOOL, row[3]];
                    let lit = at.is_some_and(|p| inside(rect, p));
                    let tone = if i == 0 { theme.accent } else { theme.error };
                    paint.centered(icon, Font::icons(18.0), rect, if lit { tone } else { theme.text_dim });
                    // What the edge hides is not to be hit.
                    self.hits.rects.push((hit, [rect[0], seen, TOOL, tall]));
                }
                self.hits.rects.push((Slip::Open(index), [row[0], seen, row[2], tall]));
            }
        });
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Tool {
    Undo,
    Redo,
    All,
    Copy,
    Paste,
}

const TOOLS: [(&str, Tool); 5] =
    [("undo", Tool::Undo), ("redo", Tool::Redo), ("select_all", Tool::All), ("content_copy", Tool::Copy), ("content_paste", Tool::Paste)];

/// The page: the words of the note that is open.
#[derive(Default)]
pub struct Paper {
    editor: Editor,
    turn: Option<u64>,
    /// A tablet has to be asked for its keyboard first.
    focused: bool,
    hits: Hits<Tool>,
    area: [f32; 4],
    copied: Option<Instant>,
    saves: Option<Instant>,
}

impl Paper {
    fn keep(&self, shell: &Shell) {
        shell.memos.borrow_mut().write(self.editor.text(), now());
    }

    fn act(&mut self, shell: &Shell, act: Act) {
        match act {
            Act::Changed => self.keep(shell),
            Act::Copy | Act::Cut => {
                if let Some(picked) = self.editor.picked() {
                    crate::settings::copy(picked);
                    self.copied = Some(Instant::now());
                    if act == Act::Cut {
                        self.editor.put("");
                        self.keep(shell);
                    }
                }
            }
            Act::Paste => paste(shell),
            Act::Nothing | Act::Moved => {}
        }
    }

    fn run(&mut self, shell: &Shell, tool: Tool) {
        match tool {
            Tool::Undo | Tool::Redo => {
                if self.editor.undo(tool == Tool::Undo) {
                    self.keep(shell);
                }
            }
            Tool::All => self.editor.select_all(),
            // Without a selection it is the whole note.
            Tool::Copy => {
                crate::settings::copy(self.editor.picked().unwrap_or(self.editor.text()));
                self.copied = Some(Instant::now());
            }
            Tool::Paste => paste(shell),
        }
    }

    fn local(&self, p: [f32; 2]) -> [f32; 2] {
        [p[0] - self.area[0], p[1] - self.area[1]]
    }
}

impl Part for Paper {
    fn update(&mut self, shell: &Shell, _dt: f32) -> bool {
        let mut memos = shell.memos.borrow_mut();
        if self.turn != Some(memos.turn) {
            self.turn = Some(memos.turn);
            self.editor.load(memos.written());
        }
        if let Some(words) = memos.pasted.take() {
            self.editor.put(&words);
            memos.write(self.editor.text(), now());
        }
        if memos.changed.is_some_and(|at| at.elapsed() >= SAVES) {
            memos.save();
        }
        self.saves = memos.changed.map(|at| at + SAVES);
        if self.copied.is_some_and(|at| at.elapsed() >= TELLS) {
            self.copied = None;
        }
        false
    }

    fn deadline(&self) -> Option<Instant> {
        let told = self.copied.map(|at| at + TELLS);
        self.editor.deadline(self.focused).into_iter().chain(told).chain(self.saves).min()
    }

    fn busy(&self) -> bool {
        self.editor.selecting() && self.focused
    }

    fn scrolls(&self) -> bool {
        self.editor.scrolls()
    }

    fn typing(&self) -> bool {
        self.focused
    }

    fn sight(&self) -> Option<[f32; 2]> {
        Some(self.editor.sight().map(|y| y + self.area[1]))
    }

    fn input(&mut self, shell: &Shell, input: Input) -> bool {
        if let Some(tool) = self.hits.feed(input) {
            self.run(shell, tool);
        }
        match input {
            Input::Press(LEFT) => {
                if let Some(p) = self.hits.pointer.at.filter(|p| p[1] > HEAD) {
                    self.editor.press(self.local(p));
                }
            }
            Input::Move(p) => self.editor.drag(self.local(p)),
            Input::Release(LEFT) => {
                if self.editor.selecting() && shell.tablet() {
                    self.focused = true;
                    shell.ask(Request::Keyboard { keyboard: Visibility::Show });
                }
                self.editor.release();
            }
            Input::Leave => self.editor.release(),
            Input::Scroll { dy, fingers } => self.editor.scroll(scrolled(dy, fingers, 40.0)),
            _ => {}
        }
        true
    }

    fn key(&mut self, shell: &Shell, key: &Key) -> bool {
        if shell.tablet() && !self.focused {
            return false;
        }
        if shortcut(key, 'n') {
            shell.memos.borrow_mut().show(None);
            return true;
        }
        // On an empty page the arrows turn the themes, and Tab does it always.
        let turns = matches!(key.sym, Keysym::Left | Keysym::Right) && self.editor.text().is_empty();
        if turns || matches!(key.sym, Keysym::Tab | Keysym::ISO_Left_Tab) {
            return false;
        }
        let act = self.editor.key(key);
        self.act(shell, act);
        act != Act::Nothing
    }

    fn close(&mut self, shell: &Shell) {
        self.focused = false;
        let mut memos = shell.memos.borrow_mut();
        memos.waits = false;
        memos.pasted = None;
        memos.tidy();
        if memos.changed.is_some() {
            memos.save();
        }
    }

    fn draw(&mut self, shell: &Shell, paint: &mut Paint, _passes: &mut Vec<Pass>, size: [f32; 2]) {
        let theme = &shell.theme;
        let [w, h] = size;
        let font = Font::mono(LETTERS);
        self.focused |= !shell.tablet();
        self.hits.rects.clear();
        let told = if self.copied.is_some() {
            "Copied".to_owned()
        } else {
            let memos = shell.memos.borrow();
            memos.open.and_then(|i| memos.list.get(i)).map_or_else(|| "New note".to_owned(), |m| date(m.at))
        };
        let tall = paint.measure(&told, font)[1];
        paint.label(&told, font, SIDE, (HEAD - tall) / 2.0, if self.copied.is_some() { theme.accent } else { theme.dull() });
        let first = w - 10.0 - TOOLS.len() as f32 * (TOOL + 6.0) + 6.0;
        let written = !self.editor.text().is_empty();
        for (i, (icon, tool)) in TOOLS.into_iter().enumerate() {
            let enabled = match tool {
                Tool::Undo => self.editor.can_undo(),
                Tool::Redo => self.editor.can_redo(),
                Tool::All | Tool::Copy => written,
                Tool::Paste => true,
            };
            let rect = [first + i as f32 * (TOOL + 6.0), 6.0, TOOL, TOOL];
            self.hits.button(shell, paint, Button::icon(icon), tool, rect, enabled);
        }
        rule(paint, theme, 0.0, HEAD, w, false);
        self.area = [SIDE, HEAD + 12.0, w - 2.0 * SIDE, h - HEAD - 24.0];
        if !written {
            paint.label("Write a note", font, SIDE + 6.0, self.area[1], theme.dull());
        }
        self.editor.draw(paint, theme, self.area, font, self.focused);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn notes(texts: &[&str]) -> Memos {
        Memos { list: texts.iter().map(|t| Memo { text: (*t).to_owned(), at: 1 }).collect(), ..Memos::default() }
    }

    fn texts(memos: &Memos) -> Vec<&str> {
        memos.list.iter().map(|m| m.text.as_str()).collect()
    }

    #[test]
    fn a_note_that_was_thrown_away_comes_back_to_its_place() {
        let mut memos = notes(&["three", "two", "one"]);
        memos.show(Some(2));
        memos.remove(1);
        assert_eq!((texts(&memos), memos.written()), (vec!["three", "one"], "one"));
        memos.bring_back();
        memos.bring_back();
        assert_eq!((texts(&memos), memos.written()), (vec!["three", "two", "one"], "two"));
        memos.remove(1);
        assert_eq!(memos.written(), "");
    }

    #[test]
    fn the_first_words_begin_a_note_and_an_empty_one_goes() {
        let mut memos = notes(&["old"]);
        memos.write("", 2);
        assert_eq!(texts(&memos), ["old"]);
        memos.write("n", 2);
        memos.write("new", 2);
        assert_eq!(texts(&memos), ["new", "old"]);
        memos.write(" ", 2);
        memos.show(Some(1));
        assert_eq!((texts(&memos), memos.written()), (vec!["old"], "old"));
        memos.write("older", 2);
        memos.show(None);
        assert_eq!((texts(&memos), memos.written()), (vec!["older"], ""));
    }

    #[test]
    fn the_clipboard_is_late() {
        let mut memos = Memos { waits: true, ..Memos::default() };
        memos.arrived("a".into());
        assert_eq!(memos.pasted.take().as_deref(), Some("a"));
        memos.arrived("b".into());
        assert_eq!(memos.pasted, None);
    }
}
