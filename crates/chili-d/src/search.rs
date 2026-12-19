//! Emoji and programs for the launcher.

use std::{
    collections::{BTreeSet, HashSet},
    env, fs,
    os::unix::fs::PermissionsExt,
    path::Path,
};

use chili_ipc::Item;
use emoji::{Emoji, Status};

const MAX_EMOJI: usize = 60;
const MAX_COMMANDS: usize = 8;

/// Searches names and keywords in English and Russian.
pub fn emoji(text: &str) -> Vec<Item> {
    let words: Vec<String> = text.to_lowercase().split_whitespace().map(stem).collect();
    let mut found: Vec<(u8, &Emoji)> = emoji::lookup_by_glyph::iter_emoji()
        .filter(|emoji| !emoji.is_variant && matches!(emoji.status, Status::FullyQualified))
        .filter_map(|emoji| Some((rank(emoji, &words)?, emoji)))
        .collect();
    found.sort_by_key(|(rank, emoji)| {
        let face = emoji.subgroup.starts_with("face");
        (*rank, group_order(emoji.group), !face, emoji.codepoint)
    });
    // The same picture may be listed with and without a variation selector.
    let mut names = HashSet::new();
    found.retain(|(_, emoji)| names.insert(emoji.name));
    found
        .into_iter()
        .take(MAX_EMOJI)
        .map(|(_, emoji)| Item {
            id: emoji.glyph.into(),
            title: emoji.glyph.into(),
            detail: emoji.name.into(),
            ..Item::default()
        })
        .collect()
}

/// Drops the ending, which changes in Russian words.
fn stem(word: &str) -> String {
    let length = word.chars().count();
    let keep = if length > 4 { length - 1 } else { length };
    word.chars().take(keep).collect()
}

/// 0 for a name that starts with the query, 3 for a match inside a keyword.
fn rank(emoji: &Emoji, words: &[String]) -> Option<u8> {
    let names: Vec<String> = std::iter::once(emoji.name)
        .chain(emoji.annotations.iter().filter_map(|note| note.tts))
        .map(str::to_lowercase)
        .collect();
    let keywords: Vec<String> = emoji
        .annotations
        .iter()
        .flat_map(|note| note.keywords)
        .map(|keyword| keyword.to_lowercase())
        .collect();
    let mut worst = 0;
    for word in words {
        let any = |texts: &[String], test: fn(&str, &str) -> bool| {
            texts.iter().any(|text| test(text, word))
        };
        let rank = if any(&names, |text, word| text.starts_with(word)) {
            0
        } else if any(&keywords, |text, word| text.starts_with(word)) {
            1
        } else if any(&names, |text, word| text.contains(word)) {
            2
        } else if any(&keywords, |text, word| text.contains(word)) {
            3
        } else {
            return None;
        };
        worst = worst.max(rank);
    }
    Some(worst)
}

fn group_order(group: &str) -> usize {
    [
        "Smileys & Emotion",
        "People & Body",
        "Animals & Nature",
        "Food & Drink",
        "Activities",
        "Objects",
        "Travel & Places",
        "Symbols",
    ]
    .iter()
    .position(|name| *name == group)
    .unwrap_or(usize::MAX)
}

/// Programs in `$PATH` that start with the first word, or the whole line if it can run.
pub fn commands(text: &str) -> Vec<Item> {
    let text = text.trim();
    let Some(program) = text.split_whitespace().next() else {
        return Vec::new();
    };
    let path = env::var_os("PATH").unwrap_or_default();
    let programs: BTreeSet<String> = env::split_paths(&path)
        .filter_map(|dir| fs::read_dir(dir).ok())
        .flatten()
        .filter_map(|entry| entry.ok())
        .filter_map(|entry| Some((entry.file_name().into_string().ok()?, entry.path())))
        .filter(|(name, path)| name.starts_with(program) && is_executable(path))
        .map(|(name, _)| name)
        .collect();

    let mut lines: Vec<String> = Vec::new();
    if programs.contains(program) {
        lines.push(text.into());
    }
    if text == program {
        lines.extend(programs.into_iter().filter(|name| name != program));
    }
    lines
        .into_iter()
        .take(MAX_COMMANDS)
        .map(|line| Item {
            id: line.clone(),
            title: line.clone(),
            icon: "terminal".into(),
            run: vec![line],
            ..Item::default()
        })
        .collect()
}

fn is_executable(path: &Path) -> bool {
    fs::metadata(path).is_ok_and(|file| file.is_file() && file.permissions().mode() & 0o111 != 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn glyphs(text: &str) -> Vec<String> {
        emoji(text).into_iter().map(|item| item.id).collect()
    }

    #[test]
    fn emoji_are_found_in_both_languages() {
        assert!(glyphs("hot pepper").contains(&"🌶️".to_owned()));
        assert!(glyphs("перец").contains(&"🌶️".to_owned()));
        assert!(glyphs("сердце").iter().any(|glyph| glyph == "❤️"));
        assert_eq!(glyphs("").len(), MAX_EMOJI);
        assert!(glyphs("qwertyzxc").is_empty());
    }

    #[test]
    fn commands_keep_their_arguments() {
        let items = commands("sh -c true");
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].run, ["sh -c true"]);
        assert!(commands("").is_empty());
        assert!(commands("no-such-program-here").is_empty());
    }
}
