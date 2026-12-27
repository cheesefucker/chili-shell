//! Text of many lines to write in: with a selection, undo, and lines that wrap.

use std::{
    ops::Range,
    time::{Duration, Instant},
};

use zeroize::Zeroize;

use super::{
    input::{Key, Keysym},
    paint::Paint,
    text::Font,
    theme::{Theme, alpha},
};

const BLINK: Duration = Duration::from_millis(560);
/// Clicks that follow each other faster than this take a word, and then a paragraph.
const AGAIN: Duration = Duration::from_millis(400);
/// What is typed without such a pause is undone at once.
const PAUSE: Duration = Duration::from_millis(1200);
const DEEP: usize = 200;
/// What stands for a letter that is not to be seen.
const DOT: char = '•';

/// What a key did, or what it asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Act {
    Nothing,
    Moved,
    Changed,
    Copy,
    Cut,
    Paste,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Run {
    Types,
    Erases,
}

/// A line as it is seen.
#[derive(Debug, Clone)]
struct Row {
    top: f32,
    height: f32,
    /// Bytes of the whole text and their x, with the end.
    stops: Vec<(usize, f32)>,
    /// The paragraph goes on in the next one.
    wraps: bool,
}

#[derive(Default)]
pub struct Editor {
    text: String,
    caret: usize,
    /// The other end of the selection.
    mark: Option<usize>,
    /// The x that the caret keeps on its way up and down.
    goal: Option<f32>,
    past: Vec<(String, usize)>,
    ahead: Vec<(String, usize)>,
    run: Option<Run>,
    typed: Option<Instant>,
    /// The hand selects, and began with this.
    pull: Option<Range<usize>>,
    clicked: Option<(Instant, [f32; 2], u32)>,
    rows: Vec<Row>,
    scroll: f32,
    more: f32,
    /// The caret has to come into sight.
    follow: bool,
    /// Dots stand for everything under the first line.
    pub veiled: bool,
}

fn kind(c: char) -> u8 {
    match c {
        '\n' => 3,
        c if c.is_whitespace() => 1,
        c if c.is_alphanumeric() || c == '_' => 0,
        _ => 2,
    }
}

/// The word around a place, or the spaces.
pub fn word(text: &str, at: usize) -> Range<usize> {
    let next = text[at..].chars().next().map(kind).filter(|k| *k != 3);
    let Some(of) = next.or_else(|| text[..at].chars().next_back().map(kind)).filter(|k| *k != 3) else {
        return at..at;
    };
    let from = text[..at].trim_end_matches(|c| kind(c) == of).len();
    let to = text.len() - text[at..].trim_start_matches(|c| kind(c) == of).len();
    from..to
}

pub fn paragraph(text: &str, at: usize) -> Range<usize> {
    let from = text[..at].rfind('\n').map_or(0, |i| i + 1);
    let to = text[at..].find('\n').map_or(text.len(), |i| at + i);
    from..to
}

/// Only the breaks of lines that are known here, and nothing that cannot be seen.
fn plain(text: &str) -> String {
    text.replace("\r\n", "\n")
        .replace(['\r', '\u{2028}', '\u{2029}'], "\n")
        .replace('\t', "    ")
        .chars()
        .filter(|c| *c == '\n' || !c.is_control())
        .collect()
}

/// The Latin letter on a key, also with the Russian layout.
fn letter(sym: Keysym) -> Option<char> {
    let c = sym.key_char()?.to_lowercase().next()?;
    Some(match c {
        'ф' => 'a',
        'с' => 'c',
        'м' => 'v',
        'ч' => 'x',
        'н' => 'y',
        'я' => 'z',
        'т' => 'n',
        c => c,
    })
}

pub fn shortcut(key: &Key, wanted: char) -> bool {
    key.ctrl && !key.alt && letter(key.sym) == Some(wanted)
}

/// As many dots as there are letters.
fn veil(words: &str) -> String {
    words.chars().map(|_| DOT).collect()
}

/// A place among the dots, as it is in the words.
fn unveil(words: &str, at: usize) -> usize {
    words.char_indices().nth(at / DOT.len_utf8()).map_or(words.len(), |(i, _)| i)
}

impl Editor {
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Another text, with nothing to undo.
    pub fn load(&mut self, text: &str) {
        let text = plain(text);
        self.wipe();
        *self = Self { caret: text.len(), text, ..Self::default() };
    }

    /// The same note after somebody else has changed it. The caret stays about where it was.
    pub fn renew(&mut self, text: &str) {
        let (caret, scroll) = (self.caret, self.scroll);
        let same = self.text.bytes().zip(text.bytes()).take_while(|(a, b)| a == b).count();
        // Behind the change it is as far from the end as before.
        let behind = caret > same && text.ends_with(&self.text[caret..]);
        let rest = self.text.len() - caret;
        self.load(text);
        let mut caret = if behind { self.text.len() - rest } else { caret.min(self.text.len()) };
        while !self.text.is_char_boundary(caret) {
            caret -= 1;
        }
        self.caret = caret;
        self.scroll = scroll;
    }

    /// Leaves nothing of the text in memory, nor of what it was before.
    pub fn wipe(&mut self) {
        self.text.zeroize();
        for (text, _) in self.past.iter_mut().chain(&mut self.ahead) {
            text.zeroize();
        }
        *self = Self::default();
    }

    /// The line of the caret.
    pub fn line(&self) -> &str {
        &self.text[self.paragraph(self.caret)]
    }

    fn range(&self) -> Option<Range<usize>> {
        let mark = self.mark.filter(|m| *m != self.caret)?;
        Some(mark.min(self.caret)..mark.max(self.caret))
    }

    pub fn picked(&self) -> Option<&str> {
        self.range().map(|r| &self.text[r])
    }

    pub fn selecting(&self) -> bool {
        self.pull.is_some()
    }

    pub fn can_undo(&self) -> bool {
        !self.past.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.ahead.is_empty()
    }

    fn before(&self, at: usize) -> usize {
        self.text[..at].char_indices().next_back().map_or(0, |(i, _)| i)
    }

    fn after(&self, at: usize) -> usize {
        self.text[at..].chars().next().map_or(at, |c| at + c.len_utf8())
    }

    fn word_before(&self, at: usize) -> usize {
        let head = self.text[..at].trim_end();
        let Some(last) = head.chars().next_back().map(kind) else {
            return 0;
        };
        head.trim_end_matches(|c| kind(c) == last).len()
    }

    fn word_after(&self, at: usize) -> usize {
        let tail = &self.text[at..];
        let Some(first) = tail.chars().next().map(kind) else {
            return at;
        };
        let rest = if matches!(first, 0 | 2) { tail.trim_start_matches(|c| kind(c) == first) } else { tail };
        self.text.len() - rest.trim_start().len()
    }

    fn word(&self, at: usize) -> Range<usize> {
        word(&self.text, at)
    }

    fn paragraph(&self, at: usize) -> Range<usize> {
        paragraph(&self.text, at)
    }

    fn remember(&mut self, run: Option<Run>) {
        let goes_on = run.is_some() && self.run == run && self.typed.is_some_and(|t| t.elapsed() < PAUSE);
        if !goes_on {
            self.past.push((self.text.clone(), self.caret));
            if self.past.len() > DEEP {
                self.past.remove(0);
            }
        }
        self.ahead.clear();
        self.run = run;
        self.typed = Some(Instant::now());
    }

    fn replace(&mut self, range: Range<usize>, with: &str) {
        self.caret = range.start + with.len();
        self.text.replace_range(range, with);
        self.mark = None;
        self.goal = None;
        self.follow = true;
    }

    /// Puts words in the place of the selection, or at the caret.
    pub fn put(&mut self, words: &str) {
        self.remember(None);
        let range = self.range().unwrap_or(self.caret..self.caret);
        self.replace(range, &plain(words));
    }

    pub fn select_all(&mut self) {
        self.mark = Some(0);
        self.caret = self.text.len();
        self.run = None;
    }

    pub fn undo(&mut self, back: bool) -> bool {
        let (from, to) = if back { (&mut self.past, &mut self.ahead) } else { (&mut self.ahead, &mut self.past) };
        let Some((text, caret)) = from.pop() else {
            return false;
        };
        to.push((std::mem::replace(&mut self.text, text), self.caret));
        self.caret = caret;
        self.mark = None;
        self.goal = None;
        self.run = None;
        self.follow = true;
        true
    }

    fn go(&mut self, to: usize, selects: bool) -> Act {
        self.mark = if selects { self.mark.or(Some(self.caret)) } else { None };
        self.caret = to;
        self.run = None;
        self.follow = true;
        self.typed = Some(Instant::now());
        Act::Moved
    }

    fn erase(&mut self, range: Range<usize>) -> Act {
        let picked = self.range();
        let run = picked.is_none().then_some(Run::Erases);
        let range = picked.unwrap_or(range);
        if range.is_empty() {
            return Act::Moved;
        }
        self.remember(run);
        self.replace(range, "");
        Act::Changed
    }

    /// A place of the last picture, as it may be in the text of now.
    fn snap(&self, at: usize) -> usize {
        (0..=at.min(self.text.len())).rev().find(|i| self.text.is_char_boundary(*i)).unwrap_or(0)
    }

    fn row(&self, at: usize) -> usize {
        self.rows.iter().rposition(|r| r.stops[0].0 <= at).unwrap_or(0)
    }

    fn x_of(&self, at: usize) -> f32 {
        let Some(row) = self.rows.get(self.row(at)) else {
            return 0.0;
        };
        row.stops.iter().rev().find(|s| s.0 <= at).map_or(0.0, |s| s.1)
    }

    /// The end of a line. That of a wrapped one is before its last letter, or it would be the
    /// beginning of the next.
    fn end(&self, row: usize) -> usize {
        let end = self.rows[row].stops.last().map_or(0, |s| s.0);
        let next = self.rows.get(row + 1).map(|r| r.stops[0].0);
        if self.rows[row].wraps && next == Some(end) { self.before(self.snap(end)) } else { self.snap(end) }
    }

    fn at_x(&self, row: usize, x: f32) -> usize {
        let near = self.rows[row].stops.iter().min_by(|a, b| (a.1 - x).abs().total_cmp(&(b.1 - x).abs()));
        near.map_or(0, |s| self.snap(s.0).min(self.end(row)))
    }

    /// The place in the text nearest to a point of what is seen.
    fn at(&self, p: [f32; 2]) -> usize {
        if self.rows.is_empty() {
            return 0;
        }
        let y = p[1] + self.scroll;
        let row = self.rows.iter().position(|r| y < r.top + r.height).unwrap_or(self.rows.len() - 1);
        self.at_x(row, p[0])
    }

    fn lines(&mut self, by: isize, selects: bool) -> Act {
        if self.rows.is_empty() {
            return Act::Moved;
        }
        let x = self.goal.unwrap_or_else(|| self.x_of(self.caret));
        let to = match self.row(self.caret) as isize + by {
            row if row < 0 => 0,
            row if row >= self.rows.len() as isize => self.text.len(),
            row => self.at_x(row as usize, x),
        };
        self.go(to, selects);
        self.goal = Some(x);
        Act::Moved
    }

    pub fn key(&mut self, key: &Key) -> Act {
        let picked = self.range();
        let caret = self.caret;
        if !matches!(key.sym, Keysym::Up | Keysym::Down | Keysym::Page_Up | Keysym::Page_Down) {
            self.goal = None;
        }
        match key.sym {
            Keysym::Return | Keysym::KP_Enter => {
                self.put("\n");
                Act::Changed
            }
            Keysym::BackSpace => {
                let from = if key.ctrl { self.word_before(caret) } else { self.before(caret) };
                self.erase(from..caret)
            }
            Keysym::Delete => {
                let to = if key.ctrl { self.word_after(caret) } else { self.after(caret) };
                self.erase(caret..to)
            }
            // Without Shift the selection ends on that side.
            Keysym::Left if picked.is_some() && !key.shift && !key.ctrl => self.go(picked.map_or(0, |r| r.start), false),
            Keysym::Right if picked.is_some() && !key.shift && !key.ctrl => self.go(picked.map_or(0, |r| r.end), false),
            Keysym::Left => self.go(if key.ctrl { self.word_before(caret) } else { self.before(caret) }, key.shift),
            Keysym::Right => self.go(if key.ctrl { self.word_after(caret) } else { self.after(caret) }, key.shift),
            Keysym::Up => self.lines(-1, key.shift),
            Keysym::Down => self.lines(1, key.shift),
            Keysym::Page_Up => self.lines(-12, key.shift),
            Keysym::Page_Down => self.lines(12, key.shift),
            Keysym::Home if key.ctrl => self.go(0, key.shift),
            Keysym::End if key.ctrl => self.go(self.text.len(), key.shift),
            Keysym::Home => {
                let to = self.rows.get(self.row(caret)).map_or(0, |r| r.stops[0].0);
                self.go(self.snap(to), key.shift)
            }
            Keysym::End => {
                let to = if self.rows.is_empty() { self.text.len() } else { self.end(self.row(caret)) };
                self.go(to, key.shift)
            }
            _ if shortcut(key, 'a') => {
                self.select_all();
                Act::Moved
            }
            _ if shortcut(key, 'c') => Act::Copy,
            _ if shortcut(key, 'x') => Act::Cut,
            _ if shortcut(key, 'v') => Act::Paste,
            _ if shortcut(key, 'z') || shortcut(key, 'y') => {
                if self.undo(!key.shift && !shortcut(key, 'y')) { Act::Changed } else { Act::Moved }
            }
            _ if key.ctrl || key.alt => Act::Nothing,
            _ => match key.text.as_deref().map(plain) {
                Some(words) if !words.is_empty() => {
                    self.remember(picked.is_none().then_some(Run::Types));
                    self.replace(picked.unwrap_or(caret..caret), &words);
                    self.run = Some(Run::Types);
                    Act::Changed
                }
                _ => Act::Nothing,
            },
        }
    }

    /// The hand goes down at a point of what is seen.
    pub fn press(&mut self, p: [f32; 2]) {
        let again = self.clicked.filter(|(at, from, _)| at.elapsed() < AGAIN && (p[0] - from[0]).hypot(p[1] - from[1]) < 8.0);
        let count = again.map_or(1, |(_, _, n)| n % 3 + 1);
        self.clicked = Some((Instant::now(), p, count));
        let at = self.at(p);
        let taken = match count {
            1 => at..at,
            2 => self.word(at),
            _ => self.paragraph(at),
        };
        self.pull = Some(taken.clone());
        self.stretch(taken.start, taken.end);
    }

    fn stretch(&mut self, mark: usize, caret: usize) {
        self.mark = Some(mark);
        self.caret = caret;
        self.goal = None;
        self.run = None;
        self.typed = Some(Instant::now());
    }

    pub fn drag(&mut self, p: [f32; 2]) {
        let Some(first) = self.pull.clone() else { return };
        let at = self.at(p);
        let count = self.clicked.map_or(1, |(_, _, n)| n);
        let here = match count {
            1 => at..at,
            2 => self.word(at),
            _ => self.paragraph(at),
        };
        if here.start < first.start {
            self.stretch(first.end, here.start);
        } else {
            self.stretch(first.start, here.end.max(first.end));
        }
        self.follow = true;
    }

    pub fn release(&mut self) {
        self.pull = None;
    }

    pub fn scroll(&mut self, by: f32) {
        self.scroll = (self.scroll + by).clamp(0.0, self.more.max(0.0));
    }

    pub fn scrolls(&self) -> bool {
        self.more > 1.0
    }

    /// The top and the bottom of the line of the caret in what is seen.
    pub fn sight(&self) -> [f32; 2] {
        self.rows.get(self.row(self.caret)).map_or([0.0; 2], |r| [r.top - self.scroll, r.top + r.height - self.scroll])
    }

    pub fn deadline(&self, focused: bool) -> Option<Instant> {
        if !focused {
            return None;
        }
        let since = self.typed.map_or(Duration::ZERO, |t| t.elapsed()).as_millis() as u64;
        let blink = BLINK.as_millis() as u64;
        Some(Instant::now() + Duration::from_millis(blink - since % blink))
    }

    fn lit(&self) -> bool {
        self.typed.is_none_or(|t| (t.elapsed().as_millis() / BLINK.as_millis()) % 2 == 0)
    }

    pub fn draw(&mut self, paint: &mut Paint, theme: &Theme, rect: [f32; 4], font: Font, focused: bool) {
        let [x, y, w, h] = rect;
        self.rows.clear();
        let mut shown = Vec::new();
        let mut from = 0;
        let mut top = 0.0;
        for (at, words) in self.text.split('\n').enumerate() {
            let dots = (self.veiled && at > 0).then(|| veil(words));
            let layout = paint.layout(dots.as_deref().unwrap_or(words), font, Some(w - 2.0));
            let count = layout.lines.len();
            for (i, line) in layout.lines.iter().enumerate() {
                let wraps = i + 1 < count;
                let mut stops: Vec<(usize, f32)> = line.stops.iter().map(|(at, x)| (from + if dots.is_some() { unveil(words, *at) } else { *at }, *x)).collect();
                // Spaces at the end may have no place of their own.
                if !wraps && stops.last().is_some_and(|s| s.0 < from + words.len()) {
                    let x = stops.last().map_or(0.0, |s| s.1);
                    stops.push((from + words.len(), x));
                }
                self.rows.push(Row { top: top + line.top, height: line.height, stops, wraps });
            }
            let height = layout.height;
            shown.push((top, layout));
            top += height;
            from += words.len() + 1;
        }
        self.more = top - h;
        if std::mem::take(&mut self.follow) {
            let row = &self.rows[self.row(self.caret)];
            self.scroll = self.scroll.min(row.top).max(row.top + row.height - h);
        }
        self.scroll = self.scroll.clamp(0.0, self.more.max(0.0));
        let base = y - self.scroll.round();
        paint.with_clip([x - 2.0, y, w + 4.0, h], |paint| {
            if let Some(range) = self.range() {
                let tone = alpha(theme.accent, 0.4);
                for row in self.rows.iter().filter(|r| base + r.top < y + h && base + r.top + r.height > y) {
                    let (first, last) = (row.stops[0].0, row.stops[row.stops.len() - 1].0);
                    if range.start > last || range.end < first || (range.end == first && range.start < first) {
                        continue;
                    }
                    let x_at = |at: usize| row.stops.iter().rev().find(|s| s.0 <= at).map_or(0.0, |s| s.1);
                    let left = x_at(range.start.max(first));
                    // The break of a line that is taken is seen too.
                    let right = x_at(range.end.min(last)) + if range.end > last && !row.wraps { 8.0 } else { 0.0 };
                    if right > left {
                        paint.rect([x + left, base + row.top, right - left, row.height], tone, 0.0);
                    }
                }
            }
            for (top, layout) in &shown {
                if base + top < y + h && base + top + layout.height > y {
                    paint.draw_layout(layout, x, base + top, theme.text);
                }
            }
            if focused && self.lit() {
                let row = &self.rows[self.row(self.caret)];
                let at = x + self.x_of(self.caret).round();
                paint.rect([at, base + row.top + 1.0, 2.0, row.height - 2.0], theme.accent, 0.0);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(sym: Keysym, ctrl: bool, shift: bool) -> Key {
        Key { sym, text: None, ctrl, shift, alt: false }
    }

    fn typed(editor: &mut Editor, words: &str) {
        for c in words.chars() {
            editor.key(&Key { text: Some(c.to_string()), ..key(Keysym::a, false, false) });
        }
    }

    /// Every letter is ten wide, and lines wrap after so many of them.
    fn seen(editor: &mut Editor, wide: usize) {
        editor.rows.clear();
        let mut from = 0;
        for words in editor.text.split('\n') {
            let all: Vec<usize> = words.char_indices().map(|(i, _)| from + i).chain([from + words.len()]).collect();
            let mut first = 0;
            loop {
                let last = (first + wide).min(all.len() - 1);
                let stops = all[first..=last].iter().enumerate().map(|(i, at)| (*at, i as f32 * 10.0)).collect();
                let wraps = last < all.len() - 1;
                editor.rows.push(Row { top: editor.rows.len() as f32 * 20.0, height: 20.0, stops, wraps });
                first = last;
                if !wraps {
                    break;
                }
            }
            from += words.len() + 1;
        }
    }

    #[test]
    fn the_caret_stays_when_another_one_writes() {
        let mut editor = Editor::default();
        editor.load("ab cd");
        editor.caret = 4;
        editor.renew("ab new cd");
        assert_eq!(editor.caret, 8);
        editor.renew("ab new cd more");
        assert_eq!(editor.caret, 8);
        editor.renew("я");
        assert_eq!(editor.caret, 2);
    }

    #[test]
    fn a_selection_is_replaced_and_comes_back() {
        let mut editor = Editor::default();
        typed(&mut editor, "привет мир");
        editor.key(&key(Keysym::Left, true, true));
        assert_eq!(editor.picked(), Some("мир"));
        typed(&mut editor, "дом");
        assert_eq!(editor.text(), "привет дом");
        editor.key(&key(Keysym::z, true, false));
        assert_eq!(editor.text(), "привет мир");
        while editor.undo(false) {}
        assert_eq!(editor.text(), "привет дом");
    }

    #[test]
    fn shortcuts_work_with_the_russian_layout() {
        let mut editor = Editor::default();
        typed(&mut editor, "one two");
        assert_eq!(editor.key(&key(Keysym::Cyrillic_ef, true, false)), Act::Moved);
        assert_eq!(editor.picked(), Some("one two"));
        assert_eq!(editor.key(&key(Keysym::Cyrillic_es, true, false)), Act::Copy);
        assert_eq!(editor.key(&key(Keysym::Cyrillic_em, true, false)), Act::Paste);
        editor.key(&key(Keysym::BackSpace, false, false));
        assert_eq!(editor.text(), "");
        editor.key(&key(Keysym::Cyrillic_ya, true, false));
        assert_eq!(editor.text(), "one two");
        editor.key(&key(Keysym::Cyrillic_YA, true, true));
        assert_eq!(editor.text(), "");
    }

    #[test]
    fn the_caret_keeps_its_column() {
        let mut editor = Editor::default();
        editor.put("a longer line\r\nхо\nthe last one");
        seen(&mut editor, 40);
        editor.key(&key(Keysym::Up, false, false));
        assert_eq!(editor.caret, "a longer line\nхо".len());
        editor.key(&key(Keysym::Up, false, false));
        assert_eq!(editor.caret, 12);
        editor.key(&key(Keysym::Up, false, true));
        assert_eq!(editor.picked(), Some("a longer lin"));
        editor.key(&key(Keysym::Right, false, false));
        assert_eq!((editor.caret, editor.picked()), (12, None));
    }

    #[test]
    fn home_and_end_stay_on_a_wrapped_line() {
        let mut editor = Editor::default();
        editor.put("abcdefghij");
        seen(&mut editor, 4);
        editor.press([12.0, 5.0]);
        editor.release();
        assert_eq!(editor.caret, 1);
        editor.key(&key(Keysym::End, false, false));
        assert_eq!(editor.caret, 3);
        editor.key(&key(Keysym::Down, false, false));
        editor.key(&key(Keysym::Home, false, false));
        assert_eq!(editor.caret, 4);
    }

    #[test]
    fn a_place_among_the_dots_is_a_place_in_the_words() {
        let words = "aпa€";
        let dots = veil(words);
        assert_eq!(dots, "••••");
        let places: Vec<usize> = dots.char_indices().map(|(i, _)| i).chain([dots.len()]).map(|i| unveil(words, i)).collect();
        assert_eq!(places, [0, 1, 3, 4, 7]);
    }

    #[test]
    fn nothing_is_left_after_a_wipe() {
        let mut editor = Editor::default();
        editor.put("name\nsecret");
        assert_eq!(editor.line(), "secret");
        editor.wipe();
        assert_eq!((editor.text(), editor.can_undo(), editor.line()), ("", false, ""));
    }

    #[test]
    fn clicks_take_a_word_and_a_paragraph() {
        let mut editor = Editor::default();
        editor.put("first\nto be, or");
        seen(&mut editor, 40);
        for picked in [None, Some("be"), Some("to be, or")] {
            editor.press([42.0, 25.0]);
            editor.release();
            assert_eq!(editor.picked(), picked);
        }
        editor.clicked = None;
        editor.press([32.0, 25.0]);
        editor.drag([11.0, 5.0]);
        assert_eq!(editor.picked(), Some("irst\nto "));
    }
}
