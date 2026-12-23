//! The word that is being typed, and the ones it may become: the common words of a language and
//! those that were typed here before.

use std::{
    borrow::Cow,
    collections::{BTreeMap, HashMap},
    os::unix::fs::PermissionsExt,
};

use crate::ui::theme::{read_state, state_dir, write_state};

const FILE: &str = "words.json";
/// A word that is not in the lists is offered after it was typed so often.
const KNOWN: u32 = 2;
/// How many words of a language are remembered.
const MOST: usize = 3000;
/// How many new ones may be lost.
const SAVE: u32 = 20;

/// The common words, the most frequent first.
fn common(language: &str) -> &'static str {
    match language {
        "us" => include_str!("../../words/en.txt"),
        "ru" => include_str!("../../words/ru.txt"),
        _ => "",
    }
}

/// The letters as they lie on the keys, to tell a slip from another word.
fn beside(a: char, b: char) -> bool {
    const ROWS: [[&str; 3]; 2] = [["qwertyuiop", "asdfghjkl", "zxcvbnm"], ["йцукенгшщзхъ", "фывапролджэ", "ячсмитьбю"]];
    let place = |c: char| {
        ROWS.iter()
            .enumerate()
            .find_map(|(l, rows)| rows.iter().enumerate().find_map(|(r, row)| row.chars().position(|k| k == c).map(|i| (l, r as i32, i as i32))))
    };
    match (place(a), place(b)) {
        (Some((la, ra, a)), Some((lb, rb, b))) => la == lb && (ra - rb).abs() <= 1 && (a - b).abs() <= 1,
        _ => false,
    }
}

fn plain(c: char) -> char {
    if c == 'ё' { 'е' } else { c }
}

/// How far the word is from what was typed, if that is its beginning with one slip at most.
fn slip(typed: &[char], word: &[char]) -> Option<f32> {
    let begins = |a: &[char], b: &[char]| a.len() <= b.len() && a.iter().zip(b).all(|(a, b)| plain(*a) == plain(*b));
    let same = typed.iter().zip(word).take_while(|(a, b)| plain(**a) == plain(**b)).count();
    if same == typed.len() {
        return Some(0.0);
    }
    // Too little was typed to tell.
    if typed.len() < 3 || word.len() < 3 {
        return None;
    }
    let (left, rest) = (&typed[same..], &word[same..]);
    // Nobody looks for these signs on a small keyboard.
    if rest.first().is_some_and(|c| matches!(c, '\'' | '-')) && begins(left, &rest[1..]) {
        return Some(0.5);
    }
    let near = rest.first().is_some_and(|c| beside(left[0], *c));
    if near && begins(&left[1..], &rest[1..]) {
        return Some(if same == 0 { 4.0 } else { 3.0 });
    }
    if same == 0 {
        return None;
    }
    if left.len() > 1 && rest.len() > 1 && left[0] == rest[1] && left[1] == rest[0] && begins(&left[2..], &rest[2..]) {
        return Some(2.5);
    }
    // One letter too many, one too few, or a wrong one, with something after it to be sure.
    let extra = begins(&left[1..], rest) && (left.len() > 1 || rest.is_empty());
    let missing = left.len() > 1 && !rest.is_empty() && begins(left, &rest[1..]);
    let wrong = left.len() > 1 && !rest.is_empty() && begins(&left[1..], &rest[1..]);
    (extra || missing || wrong).then_some(if wrong && !extra && !missing { 5.0 } else { 3.5 })
}

/// Gives the word the capitals of what was typed.
pub fn dressed(word: &str, typed: &str) -> String {
    let upper = |c: char| c.is_uppercase();
    let first = typed.chars().next().is_some_and(upper);
    if typed.chars().count() > 1 && typed.chars().filter(|c| c.is_alphabetic()).all(upper) {
        return word.to_uppercase();
    }
    if first || word.starts_with("i'") {
        let mut chars = word.chars();
        return chars.next().map(|c| c.to_uppercase().chain(chars).collect()).unwrap_or_default();
    }
    word.to_owned()
}

/// A word that may be meant.
pub struct Near {
    pub word: Cow<'static, str>,
    /// Its place in the list; none for one that only somebody here has typed.
    pub rank: Option<usize>,
    /// How far it is from what was typed.
    pub away: f32,
    /// How often it was typed here.
    pub times: u32,
}

impl Near {
    fn rare(&self) -> f32 {
        (self.rank.unwrap_or(3000) as f32 + 5.0).ln()
    }

    fn own(&self) -> f32 {
        (self.times as f32 + 1.0).ln()
    }

    /// How little it is expected when nothing else is known.
    pub fn alone(&self) -> f32 {
        self.away + self.rare() - self.own() * 1.5
    }

    /// The same beside the chance of a language model, which knows how rare it is.
    pub fn odd(&self) -> f32 {
        self.away + self.rare() * 0.1 - self.own() * 0.5
    }
}

#[derive(Default)]
pub struct Words {
    lists: HashMap<String, Vec<&'static str>>,
    /// How often every word was typed here, by language.
    own: Option<BTreeMap<String, BTreeMap<String, u32>>>,
    fresh: u32,
}

impl Words {
    /// Without what was typed here.
    #[cfg(test)]
    pub fn empty() -> Self {
        Self { own: Some(BTreeMap::new()), ..Self::default() }
    }

    fn own(&mut self) -> &mut BTreeMap<String, BTreeMap<String, u32>> {
        self.own.get_or_insert_with(|| read_state(FILE).unwrap_or_default())
    }

    /// The common words of a language, by their place.
    pub fn list(&mut self, language: &str) -> &[&'static str] {
        self.lists.entry(language.to_owned()).or_insert_with(|| common(language).lines().collect())
    }

    /// All the words that begin so, or nearly so, with the word itself.
    pub fn near(&mut self, language: &str, typed: &str) -> Vec<Near> {
        let typed: Vec<char> = typed.chars().collect();
        self.own();
        self.list(language);
        let own = self.own.as_ref().and_then(|own| own.get(language));
        let times = |word: &str| own.and_then(|own| own.get(word)).copied().unwrap_or(0);
        let mut found = Vec::new();
        let mut letters = Vec::new();
        for (rank, word) in self.lists[language].iter().enumerate() {
            letters.clear();
            letters.extend(word.chars());
            if let Some(away) = slip(&typed, &letters) {
                let away = away + letters.len().saturating_sub(typed.len()) as f32 * 0.02;
                found.push(Near { word: Cow::Borrowed(word), rank: Some(rank), away, times: times(word) });
            }
        }
        for (word, times) in own.into_iter().flatten().filter(|(_, times)| **times >= KNOWN) {
            letters.clear();
            letters.extend(word.chars());
            if let Some(away) = slip(&typed, &letters)
                && !found.iter().any(|near| near.word == *word)
            {
                found.push(Near { word: Cow::Owned(word.clone()), rank: None, away, times: *times });
            }
        }
        found
    }

    /// Somebody has typed the word to its end.
    pub fn learn(&mut self, language: &str, word: &str) {
        let word = word.to_lowercase();
        if !(2..=24).contains(&word.chars().count()) || !word.chars().next_back().is_some_and(char::is_alphabetic) {
            return;
        }
        let words = self.own().entry(language.to_owned()).or_default();
        let times = words.entry(word).or_default();
        *times = times.saturating_add(1);
        if words.len() > MOST {
            // What was typed once goes first.
            let mut all: Vec<u32> = words.values().copied().collect();
            all.sort_unstable();
            let least = all[MOST / 10];
            words.retain(|_, times| *times > least);
        }
        self.fresh += 1;
        if self.fresh >= SAVE {
            self.save();
        }
    }

    pub fn save(&mut self) {
        if self.fresh == 0 {
            return;
        }
        self.fresh = 0;
        if let Some(own) = &self.own {
            write_state(FILE, own);
            // Nobody else has to read what was typed.
            let _ = std::fs::set_permissions(state_dir().join(FILE), std::fs::Permissions::from_mode(0o600));
        }
    }
}

/// What was typed since the last space, as far as the keyboard knows.
#[derive(Default)]
pub struct Typing {
    pub word: String,
    /// What was typed before it, here and in other places of the window.
    pub before: String,
    /// Where the part of it begins that is right before the caret.
    here: usize,
    /// The word a suggestion has put, and what was there.
    pub undo: Option<(String, String)>,
    /// It began at its first letter, and nothing before it was missed.
    whole: bool,
    /// The last thing was a space that a suggestion has put.
    pub spaced: bool,
}

impl Typing {
    /// The caret may be anywhere now. What was typed still tells what it is about.
    pub fn forget(&mut self) {
        let mut before = std::mem::take(&mut self.before) + &self.word;
        if !before.is_empty() && !before.ends_with('\n') {
            before.push('\n');
        }
        *self = Self { here: before.len(), before, ..Self::default() };
    }

    /// A new field, or a touch at another place in it.
    pub fn restart(&mut self) {
        self.forget();
        self.whole = true;
    }

    /// Another window, with what was typed there before.
    pub fn go(&mut self, before: String) -> String {
        self.forget();
        let old = std::mem::replace(&mut self.before, before);
        self.here = self.before.len();
        self.whole = true;
        old
    }

    /// A key was typed; returns the word it has ended.
    pub fn typed(&mut self, key: &str) -> Option<String> {
        self.spaced = false;
        self.undo = None;
        let mut chars = key.chars();
        if let (Some(c), None) = (chars.next(), chars.next()) {
            if c.is_alphabetic() || matches!(c, '\'' | '-') && !self.word.is_empty() {
                self.word.push(c);
                return None;
            }
            let ended = self.end();
            self.before.push(c);
            self.whole = !c.is_alphanumeric();
            return ended;
        }
        match key {
            "BackSpace" => {
                if self.word.pop().is_none() && self.before.len() > self.here {
                    // The word before is typed again.
                    self.before.pop();
                    let from = self.here + self.before[self.here..].rfind(|c: char| !c.is_alphabetic() && c != '\'' && c != '-').map_or(0, |i| i + self.before[self.here + i..].chars().next().map_or(1, char::len_utf8));
                    self.word = self.before.split_off(from);
                }
                None
            }
            "space" | "Return" | "Tab" => {
                let ended = self.end();
                self.before.push(if key == "space" { ' ' } else { '\n' });
                self.whole = true;
                ended
            }
            _ => {
                self.forget();
                None
            }
        }
    }

    fn end(&mut self) -> Option<String> {
        let word = std::mem::take(&mut self.word);
        self.before.push_str(&word);
        // More than the model reads, and by large pieces.
        if self.before.len() > 1200 {
            let from = (600..).find(|i| self.before.is_char_boundary(*i)).unwrap_or(0);
            self.before.drain(..from);
            self.here = self.here.saturating_sub(from);
        }
        (self.whole && !word.is_empty()).then_some(word)
    }

    /// Takes the suggestion back: how many letters go, and what comes instead of them.
    pub fn undo(&mut self) -> Option<(usize, String)> {
        let (put, typed) = self.undo.take()?;
        self.before.truncate(self.before.len() - put.len() - 1);
        self.word.clone_from(&typed);
        self.spaced = false;
        let same = typed.chars().zip(put.chars()).take_while(|(a, b)| a == b).count();
        Some((put.chars().count() + 1 - same, typed.chars().skip(same).collect()))
    }

    /// How many letters go, and what comes instead of them, to make the word of a suggestion.
    pub fn become_word(&mut self, word: &str) -> (usize, String) {
        let same = self.word.chars().zip(word.chars()).take_while(|(a, b)| a == b).count();
        let gone = self.word.chars().count() - same;
        let typed = std::mem::take(&mut self.word);
        self.before.push_str(word);
        self.before.push(' ');
        self.undo = Some((word.to_owned(), typed));
        self.whole = true;
        self.spaced = true;
        (gone, word.chars().skip(same).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(words: &mut Words, language: &str, typed: &str) -> Vec<String> {
        let mut near = words.near(language, typed);
        near.sort_by(|a, b| a.alone().total_cmp(&b.alone()));
        near.into_iter().take(4).map(|n| n.word.into_owned()).collect()
    }

    #[test]
    fn a_beginning_becomes_a_word() {
        let mut words = Words::empty();
        assert!(found(&mut words, "us", "hel").contains(&"help".to_owned()));
        assert!(found(&mut words, "ru", "приве").contains(&"привет".to_owned()));
        assert!(found(&mut words, "de", "hal").is_empty());
        assert_eq!((dressed("привет", "Пр"), dressed("привет", "ПР"), dressed("i'm", "i")), ("Привет".into(), "ПРИВЕТ".into(), "I'm".into()));
    }

    #[test]
    fn a_slip_is_put_right() {
        let mut words = Words::empty();
        for (language, typed, meant) in [
            ("us", "teh", "the"),
            ("us", "dont", "don't"),
            ("us", "becuase", "because"),
            ("us", "helllo", "hello"),
            ("us", "tomorow", "tomorrow"),
            ("ru", "превет", "привет"),
            ("ru", "спасмбо", "спасибо"),
            ("ru", "сегдня", "сегодня"),
        ] {
            let found = found(&mut words, language, typed);
            assert!(found.contains(&meant.to_owned()), "{typed}: {found:?}");
        }
    }

    #[test]
    fn own_words_are_offered_when_they_were_typed_twice() {
        let mut words = Words::empty();
        words.learn("ru", "гиперленд");
        assert!(!found(&mut words, "ru", "гиперл").contains(&"гиперленд".to_owned()));
        words.learn("ru", "Гиперленд");
        assert_eq!(found(&mut words, "ru", "гиперл")[0], "гиперленд");
    }

    #[test]
    fn a_suggestion_is_taken_back() {
        let mut typing = Typing::default();
        typing.restart();
        for key in ["a", "space", "h", "e", "k"] {
            typing.typed(key);
        }
        assert_eq!((typing.before.as_str(), typing.word.as_str()), ("a ", "hek"));
        typing.become_word("hello");
        assert_eq!(typing.before, "a hello ");
        assert_eq!(typing.undo(), Some((4, "k".into())));
        assert_eq!((typing.before.as_str(), typing.word.as_str()), ("a ", "hek"));
        assert_eq!(typing.undo(), None);
    }

    #[test]
    fn the_word_before_is_typed_again() {
        let mut typing = Typing::default();
        for key in ["я", "space", "д", "а", "space", "BackSpace"] {
            typing.typed(key);
        }
        assert_eq!((typing.before.as_str(), typing.word.as_str()), ("я ", "да"));
        typing.restart();
        typing.typed("BackSpace");
        assert_eq!((typing.before.as_str(), typing.word.as_str()), ("я да\n", ""), "it is not at the caret any more");
        assert_eq!(typing.go("там\n".into()), "я да\n");
        assert_eq!(typing.before, "там\n");
    }

    #[test]
    fn only_whole_words_are_learned() {
        let mut typing = Typing::default();
        typing.restart();
        for key in ["h", "i"] {
            assert_eq!(typing.typed(key), None);
        }
        assert_eq!(typing.typed("space"), Some("hi".into()));
        typing.typed("a");
        typing.typed("Left");
        typing.typed("b");
        assert_eq!(typing.typed("space"), None, "the caret was moved");
    }

    #[test]
    fn a_suggestion_takes_away_only_what_differs() {
        let mut typing = Typing::default();
        for key in ["h", "e", "k"] {
            typing.typed(key);
        }
        assert_eq!(typing.become_word("hello"), (1, "llo".into()));
        assert!(typing.spaced && typing.word.is_empty());
    }
}
