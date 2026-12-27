//! Notes that are the same on all the computers. Each has a count of the changes that every computer
//! has made, so it is known which of two is newer, and when neither knows of the other. Then both are
//! kept: no words are lost.

use std::{cmp::Ordering, collections::BTreeMap};

use chili_ipc::link::Note;

pub type Clock = BTreeMap<String, u64>;

/// Which of them knows of the other. Nothing when neither does.
pub fn compare(a: &Clock, b: &Clock) -> Option<Ordering> {
    let more = |a: &Clock, b: &Clock| a.iter().any(|(who, count)| *count > b.get(who).copied().unwrap_or(0));
    match (more(a, b), more(b, a)) {
        (false, false) => Some(Ordering::Equal),
        (true, false) => Some(Ordering::Greater),
        (false, true) => Some(Ordering::Less),
        (true, true) => None,
    }
}

fn both(a: &Clock, b: &Clock) -> Clock {
    let mut all = a.clone();
    for (who, count) in b {
        let own = all.entry(who.clone()).or_default();
        *own = (*own).max(*count);
    }
    all
}

/// The same on every computer for the same words.
pub fn number(parts: &[&str]) -> String {
    let mut sum: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in parts.iter().flat_map(|p| p.bytes().chain([0xff])) {
        sum = (sum ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
    }
    format!("{sum:016x}")
}

/// What stays of two notes with the same id, and another note if both were written to. It comes out
/// the same on both computers, so they do not have to agree on it.
pub fn meet(mine: Option<&Note>, theirs: &Note) -> (Note, Option<Note>) {
    let Some(mine) = mine else { return (theirs.clone(), None) };
    let same = mine.gone == theirs.gone && mine.text == theirs.text;
    match compare(&mine.clock, &theirs.clock) {
        Some(Ordering::Less) => return (theirs.clone(), None),
        Some(Ordering::Greater) => return (mine.clone(), None),
        Some(Ordering::Equal) if same => return (mine.clone(), None),
        _ => {}
    }
    let key = |n: &Note| (!n.gone, n.edited, n.text.clone(), n.at, n.twin);
    let (first, second) = if key(mine) >= key(theirs) { (mine, theirs) } else { (theirs, mine) };
    let kept = Note { clock: both(&mine.clock, &theirs.clock), ..first.clone() };
    // Words that were written win over a hand that threw them away.
    let spare = !same && !second.gone && !second.text.trim().is_empty();
    let spare = spare.then(|| Note { id: number(&[&second.id, &second.text]), twin: true, ..second.clone() });
    (kept, spare)
}

/// It came from another computer, and is to be looked at first.
pub fn fits(note: &Note) -> bool {
    let word = |w: &String| (1..=64).contains(&w.len()) && w.bytes().all(|b| b.is_ascii_alphanumeric());
    word(&note.id) && !note.clock.is_empty() && note.clock.len() <= 64 && note.clock.keys().all(word) && (note.gone || !note.text.trim().is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn note(text: &str, edited: i64, clock: &[(&str, u64)]) -> Note {
        Note { id: "n".into(), text: text.into(), at: 1, edited, clock: clock.iter().map(|(w, c)| ((*w).to_owned(), *c)).collect(), ..Note::default() }
    }

    #[test]
    fn the_newer_one_wins_whatever_the_clock_on_the_wall_says() {
        let old = note("old", 900, &[("a", 1)]);
        let new = note("new", 5, &[("a", 1), ("b", 1)]);
        assert_eq!(meet(Some(&old), &new), (new.clone(), None));
        assert_eq!(meet(Some(&new), &old), (new.clone(), None));
        assert_eq!(meet(None, &new), (new, None));
    }

    #[test]
    fn two_that_do_not_know_of_each_other_both_stay_and_alike_on_both_sides() {
        let one = note("one", 10, &[("a", 2)]);
        let two = note("two", 11, &[("a", 1), ("b", 1)]);
        let here = meet(Some(&one), &two);
        assert_eq!(here, meet(Some(&two), &one));
        let (kept, spare) = here;
        let spare = spare.unwrap();
        assert_eq!((kept.text.as_str(), spare.text.as_str(), spare.twin), ("two", "one", true));
        assert_ne!(kept.id, spare.id);
        // Afterwards both know of both.
        assert_eq!(meet(Some(&kept), &one), (kept.clone(), None));
        assert_eq!(meet(Some(&kept), &two), (kept, None));
    }

    #[test]
    fn written_words_win_over_throwing_away() {
        let words = note("words", 1, &[("a", 2)]);
        let gone = Note { gone: true, ..note("", 99, &[("a", 1), ("b", 1)]) };
        let (kept, spare) = meet(Some(&gone), &words);
        assert_eq!((kept.text.as_str(), kept.gone, spare), ("words", false, None));
        // One who has seen the words may throw them away.
        let gone = Note { gone: true, ..note("", 1, &[("a", 2), ("b", 1)]) };
        assert!(meet(Some(&words), &gone).0.gone);
    }

    #[test]
    fn the_same_words_are_one_note() {
        let (kept, spare) = meet(Some(&note("w", 1, &[("a", 2)])), &note("w", 2, &[("b", 1)]));
        assert_eq!((kept.clock.len(), spare), (2, None));
    }
}
