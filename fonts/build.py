#!/usr/bin/env python3
"""Makes ChiliPixel.ttf and ChiliIcons.ttf. Needs fonttools. Run it after a change of the
letters or the icons."""

import sys
from pathlib import Path

from fontTools.feaLib.builder import addOpenTypeFeaturesFromString
from fontTools.fontBuilder import FontBuilder
from fontTools.pens.ttGlyphPen import TTGlyphPen

from letters import LETTERS, SAME

HERE = Path(__file__).parent
OUT = Path(sys.argv[1]) if len(sys.argv) > 1 else HERE.parent / "shell/fonts"
DOT = 128


def draw(rows, left, top):
    """Outlines of the dots. The dots of a row that touch are one rectangle."""
    pen = TTGlyphPen(None)
    for y, row in enumerate(rows):
        x = 0
        while x < len(row):
            if row[x] != "#":
                x += 1
                continue
            end = x
            while end < len(row) and row[end] == "#":
                end += 1
            a, b = (left + x) * DOT, (left + end) * DOT
            high, low = (top - y) * DOT, (top - y - 1) * DOT
            pen.moveTo((a, low))
            pen.lineTo((a, high))
            pen.lineTo((b, high))
            pen.lineTo((b, low))
            pen.closePath()
            x = end
    return pen.glyph()


def font(name, em, ascent, descent, glyphs, widths, cmap, features=None, mono=False):
    builder = FontBuilder(em * DOT, isTTF=True)
    builder.setupGlyphOrder(list(glyphs))
    builder.setupCharacterMap(cmap)
    builder.setupGlyf(glyphs)
    table = builder.font["glyf"]
    builder.setupHorizontalMetrics({key: (widths[key] * DOT, getattr(table[key], "xMin", 0)) for key in glyphs})
    builder.setupHorizontalHeader(ascent=ascent * DOT, descent=-descent * DOT)
    builder.setupNameTable({"familyName": name, "styleName": "Regular", "licenseDescription": "MIT"})
    builder.setupOS2(
        sTypoAscender=ascent * DOT, sTypoDescender=-descent * DOT, sTypoLineGap=0,
        usWinAscent=ascent * DOT, usWinDescent=descent * DOT, sCapHeight=7 * DOT, sxHeight=5 * DOT,
    )
    builder.setupPost(isFixedPitch=int(mono))
    if features:
        addOpenTypeFeaturesFromString(builder.font, features)
    builder.font["head"].created = builder.font["head"].modified = 0
    builder.save(OUT / f"{name.replace(' ', '')}.ttf")


def letters():
    empty = TTGlyphPen(None).glyph()
    glyphs = {".notdef": draw(["#####", *["#...#"] * 5, "#####"], 0, 7), "space": empty}
    cmap = {0x20: "space", 0xA0: "space", 0x202F: "space"}
    for letter, code in LETTERS.items():
        key = f"uni{ord(letter):04X}"
        rows = [f"{int(digit, 32):05b}".replace("1", "#").replace("0", ".") for digit in code]
        glyphs[key] = draw(rows, 0, 7)
        cmap[ord(letter)] = key
    for letter, other in SAME.items():
        cmap[ord(letter)] = cmap[ord(other)]
    font("Chili Pixel", 8, 8, 2, glyphs, dict.fromkeys(glyphs, 6), cmap, mono=True)


def icons():
    empty = TTGlyphPen(None).glyph()
    signs = "abcdefghijklmnopqrstuvwxyz_0123456789"
    glyphs = {".notdef": empty}
    cmap = {}
    for sign in signs:
        glyphs[f"sign{ord(sign)}"] = empty
        cmap[ord(sign)] = f"sign{ord(sign)}"
    widths = dict.fromkeys(glyphs, 0)
    rules = []
    lines = [line for line in (HERE / "icons.txt").read_text().splitlines() if line and not line.startswith("# ")]
    for start in range(0, len(lines), 12):
        name, rows = lines[start], lines[start + 1:start + 12]
        key = f"icon_{name}"
        glyphs[key] = draw(rows, 0, 10)
        widths[key] = 11
        rules.append((name, f"sub {' '.join(f'sign{ord(sign)}' for sign in name)} by {key};"))
    # The longest names go first, or a short one would take their beginning.
    rules.sort(key=lambda rule: -len(rule[0]))
    body = "\n".join(rule for _, rule in rules)
    font("Chili Icons", 11, 10, 1, glyphs, widths, cmap, f"languagesystem DFLT dflt;\nlanguagesystem latn dflt;\nfeature liga {{\n{body}\n}} liga;")


letters()
icons()
