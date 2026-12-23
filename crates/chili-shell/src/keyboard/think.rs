//! Lets a language model write the word itself, piece by piece, with no list of words. What it has
//! thought of after one text is kept, so the next letters of the word cost little.

use std::collections::HashSet;

use anyhow::Result;

use super::words::{dressed, plain, slip};
use crate::system::lm::Lm;

/// How many beginnings it goes on with at once.
const WIDE: usize = 6;
/// A word longer than this is none.
const PIECES: usize = 6;
/// What a slip of the finger costs beside the chance of the word.
const SLIP: f32 = 1.5;

/// A piece of a word, as the model knows it.
struct Piece {
    id: i32,
    text: String,
    /// The same as the letters are compared.
    low: String,
}

/// A beginning after which the model was asked.
struct Node {
    path: Vec<i32>,
    text: String,
    low: String,
    chance: f32,
    /// How likely the word ends there.
    end: f32,
    next: Vec<f32>,
}

struct Found {
    path: Vec<i32>,
    text: String,
    low: String,
    chance: f32,
    /// How good it is as a whole word; none if it is only a beginning of what is typed.
    score: Option<f32>,
}

pub struct Thinker {
    lm: Lm,
    /// Pieces that begin a word after a space, and those that do so in an empty line or go on.
    spaced: Vec<Piece>,
    bare: Vec<Piece>,
    /// The tokens that go on with a word, in any language.
    goes: Vec<i32>,
    before: Option<String>,
    root: Vec<f32>,
    nodes: Vec<Node>,
}

pub fn low(text: &str) -> String {
    text.to_lowercase().chars().map(plain).collect()
}

fn letter(language: &str, c: char) -> bool {
    match language {
        "ru" => matches!(c, 'а'..='я' | 'А'..='Я' | 'ё' | 'Ё'),
        _ => c.is_ascii_alphabetic(),
    }
}

/// Before it is asked: short pieces are often only beginnings.
fn ends(low: &str) -> f32 {
    match low.chars().count() {
        0..=1 => -2.5,
        2..=3 => -1.2,
        _ => -0.5,
    }
}

impl Thinker {
    pub fn new(lm: Lm, language: &str) -> Self {
        let (mut spaced, mut bare, mut goes) = (Vec::new(), Vec::new(), Vec::new());
        for (id, text) in lm.pieces() {
            let word = text.strip_prefix(' ');
            let inside = word.unwrap_or(&text);
            let joins = |c: char| c == '-' || c == '\'';
            if word.is_none() && text.chars().next().is_some_and(|c| c.is_alphabetic() || joins(c)) {
                goes.push(id);
            }
            let fits = !inside.is_empty() && inside.chars().all(|c| letter(language, c) || word.is_none() && joins(c));
            if fits {
                let piece = Piece { id, low: low(inside), text: inside.to_owned() };
                if word.is_some() { spaced.push(piece) } else { bare.push(piece) }
            }
        }
        Self { lm, spaced, bare, goes, before: None, root: Vec::new(), nodes: Vec::new() }
    }

    /// Reads what is before the word, once for all its letters.
    pub fn read(&mut self, before: &str) -> Result<()> {
        let before = before.trim_end_matches(' ');
        if self.before.as_deref() != Some(before) {
            self.root = self.lm.read(before)?.to_vec();
            self.nodes.clear();
            self.before = Some(before.to_owned());
        }
        Ok(())
    }

    /// What the word may be, by all that was thought so far.
    fn found(&self, typed: &str) -> Vec<Found> {
        let mut found = Vec::new();
        let letters: Vec<char> = typed.chars().collect();
        let score = |low: &str, chance: f32| (low.starts_with(typed) && low != typed && !low.ends_with(['-', '\''])).then_some(chance);
        let asked: HashSet<&[i32]> = self.nodes.iter().map(|n| n.path.as_slice()).collect();
        let empty = self.before.as_ref().is_none_or(|b| b.is_empty() || b.ends_with('\n'));
        let firsts = self.spaced.iter().chain(if empty { self.bare.as_slice() } else { &[] });
        for piece in firsts.filter(|p| p.text.starts_with(char::is_alphabetic)) {
            let chance = self.root.get(piece.id as usize).copied().unwrap_or(f32::MIN);
            if piece.low.starts_with(typed) || typed.starts_with(&piece.low) {
                if !asked.contains([piece.id].as_slice()) {
                    let score = score(&piece.low, chance + ends(&piece.low));
                    found.push(Found { path: vec![piece.id], text: piece.text.clone(), low: piece.low.clone(), chance, score });
                }
            } else if letters.len() >= 3 && chance > -12.0 {
                let word: Vec<char> = piece.low.chars().collect();
                if word.len() + 1 >= letters.len()
                    && let Some(away) = slip(&letters, &word)
                {
                    // Nothing goes on from it.
                    found.push(Found { path: Vec::new(), text: piece.text.clone(), low: piece.low.clone(), chance: f32::MIN, score: Some(chance + ends(&piece.low) - away * SLIP) });
                }
            }
        }
        for node in &self.nodes {
            if !node.low.starts_with(typed) && !typed.starts_with(&node.low) {
                continue;
            }
            if let Some(score) = score(&node.low, node.chance + node.end) {
                found.push(Found { path: Vec::new(), text: node.text.clone(), low: node.low.clone(), chance: f32::MIN, score: Some(score) });
            }
            if node.path.len() >= PIECES {
                continue;
            }
            // What is left of the letters after this beginning.
            let rest = typed.strip_prefix(node.low.as_str()).unwrap_or("");
            for piece in self.bare.iter().filter(|p| p.low.starts_with(rest) || rest.starts_with(&p.low)) {
                let chance = node.chance + node.next.get(piece.id as usize).copied().unwrap_or(f32::MIN);
                if chance < node.chance - 9.0 && rest.is_empty() {
                    continue;
                }
                let mut path = node.path.clone();
                path.push(piece.id);
                if asked.contains(path.as_slice()) {
                    continue;
                }
                let low = format!("{}{}", node.low, piece.low);
                let score = score(&low, chance + ends(&low));
                found.push(Found { path, text: format!("{}{}", node.text, piece.text), low, chance, score });
            }
        }
        found
    }

    /// The best word so far, in the case of what is typed.
    pub fn guess(&self, typed: &str) -> Option<String> {
        let found = self.found(&low(typed));
        let best = found.iter().filter(|f| f.score.is_some()).max_by(|a, b| a.score.unwrap_or(f32::MIN).total_cmp(&b.score.unwrap_or(f32::MIN)))?;
        let before = self.before.as_deref().unwrap_or("");
        let line = before.is_empty() || before.ends_with('\n');
        // A sentence may begin with a small letter here, if somebody writes so.
        let small = line || !typed.is_empty() && before.ends_with(['.', '!', '?', '…']);
        let text = if small { best.text.to_lowercase() } else { best.text.clone() };
        Some(dressed(&text, typed))
    }

    /// Asks the model what comes after the likeliest beginnings; returns whether that could still
    /// change the guess.
    pub fn think(&mut self, typed: &str) -> Result<bool> {
        // Once for a word is enough, unless it turns out to be quite another one.
        if !self.nodes.is_empty() && self.guess(typed).is_some() {
            return Ok(false);
        }
        let mut found = self.found(&low(typed));
        let sure = found.iter().filter(|f| f.path.is_empty()).filter_map(|f| f.score).fold(f32::MIN, f32::max);
        // The word can only get less likely than its beginning.
        found.retain(|f| !f.path.is_empty() && f.chance > sure);
        found.sort_by(|a, b| b.chance.total_cmp(&a.chance));
        found.truncate(WIDE);
        if found.is_empty() {
            return Ok(false);
        }
        let next = self.lm.follow(&found.iter().map(|f| f.path.as_slice()).collect::<Vec<_>>())?;
        for (one, next) in found.into_iter().zip(next) {
            let on: f32 = self.goes.iter().filter_map(|id| next.get(*id as usize)).map(|c| c.exp()).sum();
            self.nodes.push(Node { path: one.path, text: one.text, low: one.low, chance: one.chance, end: (1.0 - on).max(1e-4).ln(), next });
        }
        Ok(true)
    }
}
