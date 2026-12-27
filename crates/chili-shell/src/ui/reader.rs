//! Text that is only read: the hand selects in it, also through several pieces of it, to copy.

use std::{
    ops::Range,
    rc::Rc,
    time::{Duration, Instant},
};

use super::{
    editor::{paragraph, word},
    text::Layout,
};

/// Clicks that follow each other faster than this take a word, and then a paragraph.
const AGAIN: Duration = Duration::from_millis(400);

/// A piece of the text and a byte in it.
type Place = (usize, usize);

struct Piece {
    at: [f32; 2],
    text: String,
    layout: Rc<Layout>,
    /// Where its paragraphs begin.
    starts: Vec<usize>,
}

#[derive(Default)]
pub struct Reader {
    /// As they were drawn last.
    pieces: Vec<Piece>,
    /// Where the selection began and where it ends.
    chosen: Option<[Place; 2]>,
    /// The words of the selection. When others stand there, it is over.
    words: String,
    /// The hand selects, and began with this.
    pull: Option<[Place; 2]>,
    clicked: Option<(Instant, [f32; 2], u32)>,
}

fn snap(text: &str, at: usize) -> usize {
    (0..=at.min(text.len())).rev().find(|i| text.is_char_boundary(*i)).unwrap_or(0)
}

/// How far a point is from a stretch.
fn away(p: f32, from: f32, to: f32) -> f32 {
    (from - p).max(p - to).max(0.0)
}

impl Piece {
    /// Bytes of the piece and their x for a line of it, and whether its paragraph goes on.
    fn stops(&self, line: usize) -> (Vec<(usize, f32)>, bool) {
        let lines = &self.layout.lines;
        let number = lines[line].paragraph;
        let from = self.starts.get(number).copied().unwrap_or(self.text.len());
        let wraps = lines.get(line + 1).is_some_and(|l| l.paragraph == number);
        let mut stops: Vec<(usize, f32)> = lines[line].stops.iter().map(|(at, x)| (snap(&self.text, from + at), *x)).collect();
        let end = paragraph(&self.text, snap(&self.text, from)).end;
        // Spaces at the end may have no place of their own.
        if !wraps && let Some((_, x)) = stops.last().copied().filter(|s| s.0 < end) {
            stops.push((end, x));
        }
        (stops, wraps)
    }
}

impl Reader {
    /// The text is drawn anew.
    pub fn begin(&mut self) {
        self.pieces.clear();
    }

    /// Takes the next piece, and returns what of it is selected, to be drawn under it.
    pub fn put(&mut self, text: &str, layout: &Rc<Layout>, at: [f32; 2]) -> Vec<[f32; 4]> {
        let starts = std::iter::once(0).chain(text.match_indices('\n').map(|(i, _)| i + 1)).collect();
        let piece = Piece { at, text: text.to_owned(), layout: layout.clone(), starts };
        let mut rects = Vec::new();
        if let Some(range) = self.range().and_then(|r| Self::part(r, self.pieces.len(), piece.text.len())) {
            for (i, line) in layout.lines.iter().enumerate() {
                let (stops, wraps) = piece.stops(i);
                let (first, last) = (stops[0].0, stops[stops.len() - 1].0);
                if range.start > last || range.end < first || (range.end == first && range.start < first) {
                    continue;
                }
                let x_at = |at: usize| stops.iter().rev().find(|s| s.0 <= at).map_or(0.0, |s| s.1);
                let left = x_at(range.start.max(first));
                // The break of a line that is taken is seen too.
                let right = x_at(range.end.min(last)) + if range.end > last && !wraps { 8.0 } else { 0.0 };
                if right > left {
                    rects.push([at[0] + left, at[1] + line.top, right - left, line.height]);
                }
            }
        }
        self.pieces.push(piece);
        rects
    }

    /// All of it is drawn. Returns whether the selection has gone, because its words have.
    pub fn end(&mut self) -> bool {
        let gone = self.chosen.is_some() && self.taken() != self.words;
        if gone {
            self.clear();
        }
        gone
    }

    pub fn clear(&mut self) {
        self.chosen = None;
        self.pull = None;
        self.words.clear();
    }

    fn range(&self) -> Option<[Place; 2]> {
        self.chosen.map(|[a, b]| [a.min(b), a.max(b)]).filter(|[a, b]| a != b)
    }

    /// What of a piece is between two places.
    fn part([from, to]: [Place; 2], piece: usize, len: usize) -> Option<Range<usize>> {
        if piece < from.0 || piece > to.0 {
            return None;
        }
        let start = if piece == from.0 { from.1.min(len) } else { 0 };
        let end = if piece == to.0 { to.1.min(len) } else { len };
        (start <= end).then_some(start..end)
    }

    fn taken(&self) -> String {
        let Some(range) = self.range() else { return String::new() };
        let parts = self.pieces.iter().enumerate().filter_map(|(i, piece)| {
            let part = Self::part(range, i, piece.text.len())?;
            Some(&piece.text[snap(&piece.text, part.start)..snap(&piece.text, part.end)])
        });
        parts.collect::<Vec<_>>().join("\n")
    }

    /// The words that are selected.
    pub fn picked(&self) -> Option<&str> {
        Some(self.words.as_str()).filter(|w| !w.is_empty())
    }

    /// The last click was into the text.
    pub fn touched(&self) -> bool {
        self.chosen.is_some()
    }

    pub fn selecting(&self) -> bool {
        self.pull.is_some()
    }

    fn choose(&mut self, from: Place, to: Place) {
        self.chosen = Some([from, to]);
        self.words = self.taken();
    }

    pub fn select_all(&mut self) {
        if let Some(last) = self.pieces.last() {
            self.choose((0, 0), (self.pieces.len() - 1, last.text.len()));
        }
    }

    /// The place nearest to a point: in the nearest line, and there by its x.
    fn at(&self, p: [f32; 2]) -> Option<Place> {
        let lines = self.pieces.iter().enumerate().flat_map(|(i, piece)| {
            piece.layout.lines.iter().enumerate().map(move |(n, line)| {
                let top = piece.at[1] + line.top;
                let wide = line.stops.last().map_or(0.0, |s| s.1);
                (i, n, away(p[1], top, top + line.height), away(p[0], piece.at[0], piece.at[0] + wide))
            })
        });
        let (i, line, ..) = lines.min_by(|a, b| a.2.total_cmp(&b.2).then(a.3.total_cmp(&b.3)))?;
        let x = p[0] - self.pieces[i].at[0];
        let (stops, _) = self.pieces[i].stops(line);
        let near = stops.iter().min_by(|a, b| (a.1 - x).abs().total_cmp(&(b.1 - x).abs()))?;
        Some((i, near.0))
    }

    /// The word or the paragraph there, by the number of clicks.
    fn around(&self, (piece, at): Place) -> [Place; 2] {
        let text = &self.pieces[piece].text;
        let range = match self.clicked.map_or(1, |(_, _, n)| n) {
            1 => at..at,
            2 => word(text, at),
            _ => paragraph(text, at),
        };
        [(piece, range.start), (piece, range.end)]
    }

    pub fn press(&mut self, p: [f32; 2]) {
        let again = self.clicked.filter(|(at, from, _)| at.elapsed() < AGAIN && (p[0] - from[0]).hypot(p[1] - from[1]) < 8.0);
        self.clicked = Some((Instant::now(), p, again.map_or(1, |(_, _, n)| n % 3 + 1)));
        let Some(at) = self.at(p) else { return };
        let taken = self.around(at);
        self.pull = Some(taken);
        self.choose(taken[0], taken[1]);
    }

    pub fn drag(&mut self, p: [f32; 2]) {
        let (Some(first), Some(at)) = (self.pull, self.at(p)) else { return };
        let here = self.around(at);
        if here[0] < first[0] {
            self.choose(first[1], here[0]);
        } else {
            self.choose(first[0], here[1].max(first[1]));
        }
    }

    pub fn release(&mut self) {
        self.pull = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::text::Line;

    /// Letters 10 wide in lines 20 high, that wrap after so many of them.
    fn layout(text: &str, most: usize) -> Rc<Layout> {
        let mut lines = Vec::new();
        for (paragraph, words) in text.split('\n').enumerate() {
            let all: Vec<usize> = words.char_indices().map(|(i, _)| i).chain([words.len()]).collect();
            let mut from = 0;
            loop {
                let to = (from + most).min(all.len() - 1);
                let stops = (from..=to).map(|i| (all[i], (i - from) as f32 * 10.0)).collect();
                lines.push(Line { top: lines.len() as f32 * 20.0, height: 20.0, stops, paragraph });
                from = to;
                if from == all.len() - 1 {
                    break;
                }
            }
        }
        Rc::new(Layout::of(lines))
    }

    fn drawn(reader: &mut Reader, texts: &[&str]) -> Vec<[f32; 4]> {
        reader.begin();
        let mut top = 0.0;
        let mut rects = Vec::new();
        for text in texts {
            let layout = layout(text, 8);
            rects.extend(reader.put(text, &layout, [100.0, top]));
            top += layout.lines.len() as f32 * 20.0;
        }
        rects
    }

    #[test]
    fn the_hand_selects_through_pieces() {
        let mut reader = Reader::default();
        drawn(&mut reader, &["вопрос", "ответ\nдва"]);
        reader.press([121.0, 5.0]);
        assert_eq!((reader.picked(), reader.touched()), (None, true));
        reader.drag([119.0, 45.0]);
        assert_eq!(reader.picked(), Some("прос\nответ\nдв"));
        assert_eq!(drawn(&mut reader, &["вопрос", "ответ\nдва"]), [[120.0, 0.0, 40.0, 20.0], [100.0, 20.0, 58.0, 20.0], [100.0, 40.0, 20.0, 20.0]]);
        // And back over the place where it began.
        reader.drag([100.0, 5.0]);
        assert_eq!(reader.picked(), Some("во"));
        reader.release();
        reader.drag([100.0, 45.0]);
        assert_eq!(reader.picked(), Some("во"));
    }

    #[test]
    fn a_line_that_wraps_has_no_break() {
        let mut reader = Reader::default();
        drawn(&mut reader, &["one two three"]);
        reader.press([100.0, 5.0]);
        reader.drag([900.0, 25.0]);
        assert_eq!(reader.picked(), Some("one two three"));
    }

    #[test]
    fn more_clicks_take_more() {
        let mut reader = Reader::default();
        drawn(&mut reader, &["cd /tmp\nls"]);
        for wanted in ["", "tmp", "cd /tmp"] {
            reader.press([151.0, 5.0]);
            assert_eq!(reader.picked().unwrap_or(""), wanted);
            reader.release();
        }
        reader.select_all();
        assert_eq!(reader.picked(), Some("cd /tmp\nls"));
    }

    #[test]
    fn it_stays_while_the_text_grows_and_goes_with_its_words() {
        let mut reader = Reader::default();
        drawn(&mut reader, &["one", "two"]);
        reader.press([100.0, 25.0]);
        reader.drag([130.0, 25.0]);
        drawn(&mut reader, &["one", "two and"]);
        assert!(!reader.end());
        assert_eq!(reader.picked(), Some("two"));
        drawn(&mut reader, &["new"]);
        assert!(reader.end());
        assert_eq!((reader.picked(), reader.touched()), (None, false));
    }

    #[test]
    fn nothing_to_read_is_no_trouble() {
        let mut reader = Reader::default();
        reader.press([1.0, 1.0]);
        reader.drag([5.0, 5.0]);
        reader.select_all();
        assert_eq!(reader.picked(), None);
    }
}
