//! Short notes: a line to write one, and what was written, the newest first. A click takes a note
//! into the clipboard.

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
        field::{Edit, Field},
        input::{Input, Key, Keysym, LEFT, Pointer, inside, scrolled},
        paint::Paint,
        text::Font,
        theme::{LETTERS, RADIUS, read_state, write_state},
    },
};

const FILE: &str = "memos.json";
const HEAD: f32 = 46.0;
const SIDE: f32 = 18.0;
/// Over and under the words of a note.
const PAD: f32 = 9.0;
const DATE: f32 = 62.0;
const CROSS: f32 = 36.0;
/// How long a note tells that it was copied.
const TELLS: Duration = Duration::from_millis(1200);

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Memo {
    pub text: String,
    /// In seconds since 1970.
    pub at: i64,
}

/// The notes on the disk, and the one that is not finished.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Memos {
    list: Vec<Memo>,
    draft: String,
    /// The one that was thrown away last, and its place.
    #[serde(skip)]
    gone: Option<(usize, Memo)>,
}

impl Memos {
    pub fn load() -> Self {
        read_state(FILE).unwrap_or_default()
    }

    fn save(&self) {
        write_state(FILE, self);
    }

    fn put(&mut self, text: &str, at: i64) -> bool {
        let text = text.trim();
        if text.is_empty() {
            return false;
        }
        self.list.insert(0, Memo { text: text.to_owned(), at });
        self.gone = None;
        true
    }

    fn remove(&mut self, index: usize) {
        if index < self.list.len() {
            self.gone = Some((index, self.list.remove(index)));
        }
    }

    fn bring_back(&mut self) {
        if let Some((index, memo)) = self.gone.take() {
            self.list.insert(index.min(self.list.len()), memo);
        }
    }

    /// What was in the clipboard: a note of its own, or more words of the unfinished one.
    pub fn pasted(&mut self, text: &str, whole: bool) {
        if whole {
            if self.put(text, now()) {
                self.save();
            }
        } else {
            self.draft += &text.split_whitespace().collect::<Vec<_>>().join(" ");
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

/// Asks for the text of the clipboard; the program that has it may be slow.
fn paste(shell: &Shell, whole: bool) {
    let post = shell.post();
    std::thread::spawn(move || {
        let output = std::process::Command::new("wl-paste").args(["--no-newline", "--type", "text"]).output();
        match output {
            Ok(output) if output.status.success() => {
                post(Message::Pasted(String::from_utf8_lossy(&output.stdout).into_owned(), whole));
            }
            Ok(_) => log::info!("there is no text in the clipboard"),
            Err(error) => log::warn!("wl-paste: {error}"),
        }
    });
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Hit {
    Line,
    Add,
    Undo,
    Paste,
    Copy(usize),
    Remove(usize),
}

#[derive(Default)]
pub struct MemoPart {
    field: Field,
    /// A tablet has to be asked for its keyboard first.
    focused: bool,
    pointer: Pointer,
    hits: Vec<(Hit, [f32; 4])>,
    pressed: Option<Hit>,
    scroll: f32,
    more: f32,
    copied: Option<(usize, Instant)>,
}

impl MemoPart {
    fn add(&mut self, shell: &Shell) {
        let mut memos = shell.memos.borrow_mut();
        if memos.put(&self.field.text, now()) {
            memos.draft.clear();
            memos.save();
            self.field.clear();
            self.scroll = 0.0;
            self.copied = None;
        }
    }

    fn under(&self) -> Option<Hit> {
        let at = self.pointer.at?;
        self.hits.iter().find(|(_, rect)| inside(*rect, at)).map(|(hit, _)| *hit)
    }

    fn run(&mut self, shell: &Shell, hit: Hit) {
        match hit {
            Hit::Line => {
                if shell.tablet() {
                    self.focused = true;
                    shell.ask(Request::Keyboard { keyboard: Visibility::Show });
                }
            }
            Hit::Add => self.add(shell),
            Hit::Paste => paste(shell, true),
            Hit::Copy(index) => {
                if let Some(memo) = shell.memos.borrow().list.get(index) {
                    crate::settings::copy(&memo.text);
                    self.copied = Some((index, Instant::now()));
                }
            }
            Hit::Undo | Hit::Remove(_) => {
                let mut memos = shell.memos.borrow_mut();
                if let Hit::Remove(index) = hit {
                    memos.remove(index);
                } else {
                    memos.bring_back();
                }
                memos.save();
                self.copied = None;
            }
        }
    }
}

impl Part for MemoPart {
    fn update(&mut self, shell: &Shell, _dt: f32) -> bool {
        let memos = shell.memos.borrow();
        if memos.draft != self.field.text {
            self.field.set(&memos.draft);
        }
        if self.copied.is_some_and(|(_, at)| at.elapsed() >= TELLS) {
            self.copied = None;
        }
        false
    }

    fn deadline(&self) -> Option<Instant> {
        let told = self.copied.map(|(_, at)| at + TELLS);
        self.field.deadline(self.focused).into_iter().chain(told).min()
    }

    fn scrolls(&self) -> bool {
        self.more > 1.0
    }

    fn typing(&self) -> bool {
        self.focused
    }

    fn input(&mut self, shell: &Shell, input: Input) -> bool {
        self.pointer.feed(input);
        match input {
            Input::Leave => self.pressed = None,
            Input::Press(LEFT) => self.pressed = self.under(),
            Input::Release(LEFT) => {
                let pressed = self.pressed.take();
                if let Some(hit) = self.under().filter(|hit| Some(*hit) == pressed) {
                    self.run(shell, hit);
                }
            }
            Input::Scroll { dy, fingers } => {
                self.scroll = (self.scroll + scrolled(dy, fingers, 40.0)).clamp(0.0, self.more.max(0.0));
            }
            _ => {}
        }
        true
    }

    fn key(&mut self, shell: &Shell, key: &Key) -> bool {
        if shell.tablet() && !self.focused {
            return false;
        }
        if key.ctrl && key.sym == Keysym::v {
            paste(shell, false);
            return true;
        }
        match self.field.key(key) {
            Edit::Accepted => {
                self.add(shell);
                true
            }
            // The arrows turn the themes only while nothing is written.
            Edit::Nothing => matches!(key.sym, Keysym::Left | Keysym::Right) && !self.field.text.is_empty(),
            Edit::Moved => true,
            Edit::Changed => {
                shell.memos.borrow_mut().draft.clone_from(&self.field.text);
                true
            }
        }
    }

    fn close(&mut self, shell: &Shell) {
        self.focused = false;
        shell.memos.borrow().save();
    }

    fn draw(&mut self, shell: &Shell, paint: &mut Paint, _passes: &mut Vec<Pass>, size: [f32; 2]) {
        let theme = &shell.theme;
        let [w, h] = size;
        let font = Font::mono(LETTERS);
        let memos = shell.memos.borrow();
        self.focused |= !shell.tablet();
        self.hits.clear();
        // The line, and one button after it for what makes sense now.
        let (icon, hit) = if !self.field.text.trim().is_empty() {
            ("add", Hit::Add)
        } else if memos.gone.is_some() {
            ("undo", Hit::Undo)
        } else {
            ("content_paste", Hit::Paste)
        };
        let square = [w - 10.0 - 34.0, 6.0, 34.0, 34.0];
        self.hits.push((hit, square));
        let line = [SIDE, 0.0, square[0] - 10.0 - SIDE, HEAD];
        self.hits.push((Hit::Line, line));
        let over = self.under();
        let mut button = Button::icon(icon);
        button.hovered = over == Some(hit);
        button.pressed = button.hovered && self.pressed == Some(hit);
        button.draw(paint, theme, square);
        self.field.draw(paint, theme, line, 1.0, "Write a note", self.focused);
        rule(paint, theme, 0.0, HEAD, w, false);

        let area = [6.0, HEAD + 6.0, w - 12.0, h - HEAD - 12.0];
        if memos.list.is_empty() {
            paint.centered("No notes", font, area, theme.text_dim);
        }
        let wide = area[2] - (SIDE - area[0]) - DATE - CROSS - 10.0;
        let layouts: Vec<_> = memos.list.iter().map(|memo| paint.layout(&memo.text, font, Some(wide))).collect();
        self.more = layouts.iter().map(|l| l.height + 2.0 * PAD).sum::<f32>() - area[3];
        self.scroll = self.scroll.clamp(0.0, self.more.max(0.0));
        let at = self.pointer.at.filter(|p| inside(area, *p));
        let mut y = area[1] - self.scroll.round();
        paint.with_clip(area, |paint| {
            for (index, (memo, layout)) in memos.list.iter().zip(&layouts).enumerate() {
                let row = [area[0], y, area[2], layout.height + 2.0 * PAD];
                y += row[3];
                let seen = row[1].max(area[1]);
                let tall = y.min(area[1] + area[3]) - seen;
                if tall <= 0.0 {
                    continue;
                }
                if at.is_some_and(|p| inside(row, p)) {
                    paint.rect(row, theme.hover(), RADIUS);
                }
                paint.draw_layout(layout, SIDE, row[1] + PAD, theme.text);
                let copied = self.copied.is_some_and(|(i, _)| i == index);
                let told = if copied { "Copied".to_owned() } else { date(memo.at) };
                let small = Font::mono(13.0);
                let [tw, th] = paint.measure(&told, small);
                let cross = [row[0] + row[2] - CROSS, row[1], CROSS, LETTERS * 1.25 + 2.0 * PAD];
                paint.label(&told, small, cross[0] - tw, cross[1] + (cross[3] - th) / 2.0, if copied { theme.accent } else { theme.dull() });
                let lit = at.is_some_and(|p| inside(cross, p));
                paint.centered("close", Font::icons(18.0), cross, if lit { theme.error } else { theme.text_dim });
                // What the edge hides is not to be hit.
                let end = (cross[1] + cross[3]).min(area[1] + area[3]);
                self.hits.push((Hit::Remove(index), [cross[0], seen, CROSS, (end - seen).max(0.0)]));
                self.hits.push((Hit::Copy(index), [row[0], seen, row[2], tall]));
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_note_that_was_thrown_away_comes_back_to_its_place() {
        let mut memos = Memos::default();
        assert!(!memos.put("  ", 1));
        for text in ["one", " two ", "three"] {
            assert!(memos.put(text, 1));
        }
        let texts = |memos: &Memos| memos.list.iter().map(|m| m.text.clone()).collect::<Vec<_>>();
        assert_eq!(texts(&memos), ["three", "two", "one"]);
        memos.remove(1);
        assert_eq!(texts(&memos), ["three", "one"]);
        memos.bring_back();
        memos.bring_back();
        assert_eq!(texts(&memos), ["three", "two", "one"]);
    }

    #[test]
    fn pasted_words_go_on_in_one_line() {
        let mut memos = Memos { draft: "see ".into(), ..Memos::default() };
        memos.pasted("a\n  b\n", false);
        assert_eq!(memos.draft, "see a b");
        assert!(memos.list.is_empty());
    }
}
