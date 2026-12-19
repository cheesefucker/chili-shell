.pragma library

// A key is a string (a character that types itself) or an object:
//   key    character or keysym name to send
//   label  text on the key, icon  Material symbol instead of it
//   width  relative to a letter key
//   hold   characters offered on a long press
//   repeat repeats while held
//   action something other than typing: shift, layer, language, hide
//   mod    modifier that sticks to the next key

const letters = {
    us: ["qwertyuiop", "asdfghjkl", "zxcvbnm"],
    ru: ["йцукенгшщзхъ", "фывапролджэ", "ячсмитьбю"]
};

const names = {
    us: "English",
    ru: "Русский"
};

const holds = {
    "е": "ё", "ь": "ъ",
    "a": "àáâäãå", "c": "ç", "e": "èéêë", "i": "ìíîï", "n": "ñ", "o": "òóôöõ", "u": "ùúûü", "y": "ÿ",
    ",": ";:'\"", ".": "…?!", "-": "–—_", "₽": "$€£¥", "\"": "«»„“”", "(": "[{<", ")": "]}>", "/": "\\|", "*": "×•", "+": "±", "=": "≈≠", "%": "°", "№": "#"
};

const symbols = [
    ["1234567890", "-/:;()₽&@\"", "_№%+=!?*'"],
    ["[]{}#^<>~`", "\\|€£$¥•°§©", "–—…«»×÷±¡"]
];

const digits = "1234567890";

const shift = width => ({ action: "shift", icon: "shift", width: width, kind: "special" });
const backspace = width => ({ key: "BackSpace", icon: "backspace", width: width, kind: "special", repeat: true });
const enter = width => ({ key: "Return", icon: "keyboard_return", width: width, kind: "primary" });

function typed(chars, extra) {
    return Array.from(chars).map((char, i) => ({
        key: char,
        label: char,
        width: 1,
        hint: extra ? extra[i] : undefined,
        hold: (extra && extra[i] ? extra[i] : "") + (holds[char] || "")
    }));
}

function bottom(layout, layer, many) {
    const arrow = (key, icon) => ({ key: key, icon: icon, width: 0.8, kind: "special", repeat: true });
    const row = [
        { action: "layer", label: layer === "letters" ? "?123" : (layout === "ru" ? "АБВ" : "ABC"), width: 1.3, kind: "special" },
        { mod: "ctrl", label: "Ctrl", width: 1, kind: "special" },
        { mod: "super", label: "Super", width: 1, kind: "special" },
        { mod: "alt", label: "Alt", width: 1, kind: "special" }
    ];
    if (many)
        row.push({ action: "language", icon: "language", width: 1, kind: "special" });
    row.push({ key: "space", label: names[layout] || layout, width: 4.5, kind: "space" });
    row.push(arrow("Left", "arrow_back"), arrow("Down", "arrow_downward"), arrow("Up", "arrow_upward"), arrow("Right", "arrow_forward"));
    row.push({ action: "hide", icon: "keyboard_hide", width: 1, kind: "special" });
    return row;
}

// Rows of the keyboard. Layer: letters, symbols, more or number.
function rows(layout, layer, many) {
    if (layer === "number") {
        return [
            typed("123").concat(backspace(1)),
            typed("456").concat({ key: "-", label: "-", width: 1 }),
            typed("789").concat({ key: ".", label: ".", width: 1 }),
            [{ action: "layer", label: "ABC", width: 1, kind: "special" }, { key: "0", label: "0", width: 1 }, { key: "space", icon: "space_bar", width: 1, kind: "special" }, enter(1)]
        ];
    }
    if (layer !== "letters") {
        const set = symbols[layer === "more" ? 1 : 0];
        return [
            typed(set[0]).concat(backspace(1.4)),
            [{ key: "Tab", label: "Tab", width: 1.2, kind: "special" }].concat(typed(set[1]), enter(1.4)),
            [{ action: "more", label: layer === "more" ? "?123" : "=\\<", width: 1.6, kind: "special" }].concat(typed(set[2]), { key: ",", label: ",", width: 1 }, { key: ".", label: ".", width: 1 }),
            bottom(layout, layer, many)
        ];
    }
    const set = letters[layout] || letters.us;
    const wide = set[0].length > 10;
    const comma = { key: ",", label: ",", width: 1, hint: "!", hold: "!;:'\"" };
    const dot = { key: ".", label: ".", width: 1, hint: "?", hold: "?…-" };
    return [
        typed(set[0], digits + (wide ? "-=" : "")).concat(backspace(1.4)),
        [{ key: "Tab", label: "Tab", width: wide ? 0.8 : 1, kind: "special" }].concat(typed(set[1]), enter(wide ? 1.6 : 1.4)),
        [shift(1.5)].concat(typed(set[2]), comma, dot, shift(wide ? 1.4 : 0.9)),
        bottom(layout, layer, many)
    ];
}

// The row above the letters.
const tools = [
    { key: "Escape", label: "Esc", width: 1.2 },
    { key: "Home", label: "Home", width: 1.2 },
    { key: "End", label: "End", width: 1.2 },
    { key: "Prior", label: "PgUp", width: 1.2, repeat: true },
    { key: "Next", label: "PgDn", width: 1.2, repeat: true },
    { key: "Delete", label: "Del", width: 1.2, repeat: true }
];
