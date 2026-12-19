use std::collections::HashMap;

use anyhow::{Context, Result};
use xkbcommon::xkb::{self, Keycode, Keymap as XkbKeymap, Keysym};

/// Characters missing from common layouts. They get keys of their own.
const EXTRA: &str = "€₽£¥¢№§©®™°•·…–—«»„“”‘’‹›¿¡×÷±≈≠≤≥∞√π←→↑↓´¨~`^{}[]<>|\\@#$&";

/// X11 programs cannot see keycodes above this one.
const MAX_KEYCODE: u32 = 255;
/// Keycodes are offset from evdev codes by this much.
const EVDEV_OFFSET: u32 = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Position {
    /// Evdev code.
    pub code: u32,
    pub group: u32,
    pub shift: bool,
}

/// The keymap of the virtual keyboard and the way to reach every symbol in it.
pub struct Keymap {
    pub text: String,
    layouts: Vec<String>,
    /// Positions by layout.
    symbols: Vec<HashMap<Keysym, Position>>,
}

impl Keymap {
    pub fn new(layouts: &[String]) -> Result<Self> {
        let context = xkb::Context::new(xkb::CONTEXT_NO_FLAGS);
        let names = layouts.join(",");
        let base = XkbKeymap::new_from_names(
            &context,
            "",
            "",
            names.as_str(),
            "",
            None,
            xkb::KEYMAP_COMPILE_NO_FLAGS,
        )
        .with_context(|| format!("unknown keyboard layouts: {names}"))?;

        let text = with_extra_keys(&base)?;
        let keymap = XkbKeymap::new_from_string(
            &context,
            text.clone(),
            xkb::KEYMAP_FORMAT_TEXT_V1,
            xkb::KEYMAP_COMPILE_NO_FLAGS,
        )
        .context("the extended keymap does not compile")?;

        let symbols = (0..layouts.len() as u32)
            .map(|group| positions(&keymap, group))
            .collect();
        Ok(Self {
            text,
            layouts: layouts.to_vec(),
            symbols,
        })
    }

    /// Finds a character or a named keysym, trying the given layout first.
    pub fn find(&self, key: &str, layout: &str) -> Option<Position> {
        let mut chars = key.chars();
        let symbol = match (chars.next(), chars.next()) {
            (Some(char), None) => xkb::utf32_to_keysym(char.into()),
            _ => xkb::keysym_from_name(key, xkb::KEYSYM_NO_FLAGS),
        };
        let preferred = self.layouts.iter().position(|name| name == layout);
        preferred
            .into_iter()
            .chain(0..self.layouts.len())
            .find_map(|group| self.symbols[group].get(&symbol).copied())
    }
}

fn positions(keymap: &XkbKeymap, group: u32) -> HashMap<Keysym, Position> {
    let mut positions = HashMap::new();
    for level in 0..2 {
        for keycode in usable_keycodes(keymap) {
            if is_keypad(keycode) {
                continue;
            }
            // Keys without this group wrap around to one they have.
            let groups = keymap.num_layouts_for_key(keycode);
            if groups == 0 || level >= keymap.num_levels_for_key(keycode, group % groups) {
                continue;
            }
            if let [symbol] = keymap.key_get_syms_by_level(keycode, group % groups, level) {
                positions.entry(*symbol).or_insert(Position {
                    code: keycode.raw() - EVDEV_OFFSET,
                    group,
                    shift: level == 1,
                });
            }
        }
    }
    positions
}

fn with_extra_keys(keymap: &XkbKeymap) -> Result<String> {
    let free: Vec<&str> = usable_keycodes(keymap)
        .filter(|keycode| keymap.num_layouts_for_key(*keycode) == 0)
        .filter_map(|keycode| keymap.key_get_name(keycode))
        .collect();
    let known: Vec<_> = (0..keymap.num_layouts())
        .map(|group| positions(keymap, group))
        .collect();
    let missing = EXTRA.chars().filter(|char| {
        let symbol = xkb::utf32_to_keysym((*char).into());
        !known.iter().any(|symbols| symbols.contains_key(&symbol))
    });

    // Free keycodes are scarce, so a key carries two symbols in every group.
    let names: Vec<String> = missing
        .map(|char| xkb::keysym_get_name(xkb::utf32_to_keysym(char.into())))
        .collect();
    let per_key = 2 * keymap.num_layouts() as usize;
    if names.len() > free.len() * per_key {
        log::warn!("some symbols did not fit into the keymap");
    }
    let mut keys = String::new();
    for (name, symbols) in free.iter().zip(names.chunks(per_key)) {
        let groups: Vec<String> = symbols
            .chunks(2)
            .enumerate()
            .map(|(group, pair)| format!("symbols[{}]= [ {} ]", group + 1, pair.join(", ")))
            .collect();
        keys += &format!("\tkey <{name}> {{ {} }};\n", groups.join(", "));
    }

    let mut text = keymap.get_as_string(xkb::KEYMAP_FORMAT_TEXT_V1);
    let section = text.find("xkb_symbols").context("keymap has no symbols")?;
    let end = text[section..]
        .find("\n};")
        .context("keymap symbols do not end")?;
    text.insert_str(section + end + 1, &keys);
    Ok(text)
}

fn usable_keycodes(keymap: &XkbKeymap) -> impl Iterator<Item = Keycode> + use<> {
    let last = keymap.max_keycode().raw().min(MAX_KEYCODE);
    (keymap.min_keycode().raw().max(EVDEV_OFFSET + 1)..=last).map(Keycode::new)
}

/// Keypad keys repeat the digits, but apps treat them differently.
fn is_keypad(keycode: Keycode) -> bool {
    matches!(
        keycode.raw() - EVDEV_OFFSET,
        55 | 71..=83 | 96 | 98 | 117 | 118 | 121
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keymap() -> Keymap {
        Keymap::new(&["us".into(), "ru".into()]).unwrap()
    }

    #[test]
    fn letters_are_where_a_real_keyboard_has_them() {
        let keymap = keymap();
        let position = |code, group, shift| Some(Position { code, group, shift });
        assert_eq!(keymap.find("a", "us"), position(30, 0, false));
        assert_eq!(keymap.find("A", "us"), position(30, 0, true));
        assert_eq!(keymap.find("ф", "ru"), position(30, 1, false));
        assert_eq!(keymap.find("ё", "ru"), position(41, 1, false));
        assert_eq!(keymap.find("BackSpace", "ru"), position(14, 1, false));
        assert_eq!(keymap.find("Super_L", "us"), position(125, 0, false));
    }

    #[test]
    fn punctuation_follows_the_layout() {
        let keymap = keymap();
        assert_eq!(keymap.find(".", "us").unwrap().code, 52);
        assert_eq!(keymap.find(".", "ru").unwrap().code, 53);
        assert_eq!(keymap.find("@", "ru").unwrap().group, 0);
        assert_eq!(keymap.find("1", "us").unwrap().code, 2);
    }

    #[test]
    fn every_symbol_can_be_typed() {
        let keymap = keymap();
        for char in EXTRA.chars().chain(' '..='~').chain('а'..='я') {
            assert!(
                keymap.find(&char.to_string(), "us").is_some(),
                "no key for {char}"
            );
        }
        for name in [
            "Return", "Tab", "Escape", "Delete", "Left", "Right", "Up", "Down", "Home", "End",
            "Prior", "Next", "F1", "F12", "space", "Menu",
        ] {
            assert!(keymap.find(name, "us").is_some(), "no key for {name}");
        }
        assert!(keymap.find("nonsense", "us").is_none());
    }
}
