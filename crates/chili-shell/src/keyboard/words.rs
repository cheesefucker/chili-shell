//! The word that is being typed, and the ones it may become: the common words of a language and
//! those that were typed here before.

use std::{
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
fn dressed(word: &str, typed: &str) -> String {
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

#[derive(Default)]
pub struct Words {
    lists: HashMap<String, Vec<&'static str>>,
    /// How often every word was typed here, by language.
    own: Option<BTreeMap<String, BTreeMap<String, u32>>>,
    fresh: u32,
}

impl Words {
    fn own(&mut self) -> &mut BTreeMap<String, BTreeMap<String, u32>> {
        self.own.get_or_insert_with(|| read_state(FILE).unwrap_or_default())
    }

    /// The words that begin so, or nearly so, the best first.
    pub fn suggest(&mut self, language: &str, typed: &str, count: usize) -> Vec<String> {
        let small: Vec<char> = typed.to_lowercase().chars().collect();
        if small.is_empty() {
            return Vec::new();
        }
        self.own();
        let list = self.lists.entry(language.to_owned()).or_insert_with(|| common(language).lines().collect());
        let own = self.own.as_ref().and_then(|own| own.get(language));
        let mut found: Vec<(f32, &str)> = Vec::new();
        let mut letters = Vec::new();
        let mut look = |word: &'static str, rank: usize| {
            letters.clear();
            letters.extend(word.chars());
            if letters != small
                && let Some(away) = slip(&small, &letters)
            {
                let more = letters.len().saturating_sub(small.len()) as f32;
                let known = own.and_then(|own| own.get(word)).copied().unwrap_or(0);
                found.push((away + (rank as f32 + 5.0).ln() + more * 0.1 - (known as f32 + 1.0).ln() * 1.5, word));
            }
        };
        for (rank, word) in list.iter().enumerate() {
            look(word, rank);
        }
        let mut found: Vec<(f32, String)> = found.into_iter().map(|(score, word)| (score, word.to_owned())).collect();
        for (word, times) in own.into_iter().flatten().filter(|(_, times)| **times >= KNOWN) {
            let letters: Vec<char> = word.chars().collect();
            if letters != small
                && let Some(away) = slip(&small, &letters)
            {
                found.push((away + 8.0 - (*times as f32 + 1.0).ln() * 1.5, word.clone()));
            }
        }
        found.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut best: Vec<String> = Vec::new();
        for (_, word) in found {
            let word = dressed(&word, typed);
            if !best.contains(&word) {
                best.push(word);
            }
            if best.len() == count {
                break;
            }
        }
        best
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
    /// It began at its first letter, and nothing before it was missed.
    whole: bool,
    /// The last thing was a space that a suggestion has put.
    pub spaced: bool,
}

impl Typing {
    /// The caret may be anywhere now.
    pub fn forget(&mut self) {
        *self = Self::default();
    }

    /// A new field, or a touch at another place in it.
    pub fn restart(&mut self) {
        *self = Self { whole: true, ..Self::default() };
    }

    /// A key was typed; returns the word it has ended.
    pub fn typed(&mut self, key: &str) -> Option<String> {
        self.spaced = false;
        let mut chars = key.chars();
        if let (Some(c), None) = (chars.next(), chars.next()) {
            if c.is_alphabetic() || matches!(c, '\'' | '-') && !self.word.is_empty() {
                self.word.push(c);
                return None;
            }
            let ended = self.end();
            self.whole = !c.is_alphanumeric();
            return ended;
        }
        match key {
            "BackSpace" => {
                self.whole &= self.word.pop().is_some();
                None
            }
            "space" | "Return" | "Tab" => {
                let ended = self.end();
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
        (self.whole && !word.is_empty()).then_some(word)
    }

    /// How many letters go, and what comes instead of them, to make the word of a suggestion.
    pub fn become_word(&mut self, word: &str) -> (usize, String) {
        let same = self.word.chars().zip(word.chars()).take_while(|(a, b)| a == b).count();
        let gone = self.word.chars().count() - same;
        *self = Self { word: String::new(), whole: true, spaced: true };
        (gone, word.chars().skip(same).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words() -> Words {
        Words { own: Some(BTreeMap::new()), ..Words::default() }
    }

    #[test]
    fn a_beginning_becomes_a_word() {
        let mut words = words();
        assert!(words.suggest("us", "hel", 3).contains(&"help".to_owned()));
        assert!(words.suggest("ru", "прив", 3).contains(&"привет".to_owned()));
        assert!(words.suggest("ru", "Прив", 3).contains(&"Привет".to_owned()));
        assert!(words.suggest("us", "", 3).is_empty());
        assert!(words.suggest("de", "hal", 3).is_empty());
    }

    #[test]
    fn a_slip_is_put_right() {
        let mut words = words();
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
            let found = words.suggest(language, typed, 3);
            assert!(found.contains(&meant.to_owned()), "{typed}: {found:?}");
        }
    }

    #[test]
    fn own_words_are_offered_when_they_were_typed_twice() {
        let mut words = words();
        words.fresh = 0;
        words.learn("ru", "гиперленд");
        assert!(!words.suggest("ru", "гиперл", 3).contains(&"гиперленд".to_owned()));
        words.learn("ru", "Гиперленд");
        assert_eq!(words.suggest("ru", "гиперл", 3)[0], "гиперленд");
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
        typing.typed("BackSpace");
        typing.typed("c");
        assert_eq!(typing.typed("."), None, "it goes on with the word before");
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
