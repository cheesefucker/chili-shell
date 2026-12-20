#!/usr/bin/env python3
"""Makes the fonts of the shell. Needs fonttools. Run it after a change of icons.txt:

    build.py JetBrainsMono-Medium.ttf "MaterialSymbolsRounded[FILL,GRAD,opsz,wght].ttf" JetBrainsMonoNerdFont-Regular.ttf

The last one is only for the logo of Arch."""

import sys
from pathlib import Path

from fontTools.feaLib.builder import addOpenTypeFeaturesFromString
from fontTools.fontBuilder import FontBuilder
from fontTools.pens.transformPen import TransformPen
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.subset import Options, Subsetter
from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import instantiateVariableFont

HERE = Path(__file__).parent
OUT = HERE.parent / "shell/fonts"
EM = 960
ARCH = 0xF303


def rename(font, name):
    for record in list(font["name"].names):
        place = (record.nameID, record.platformID, record.platEncID, record.langID)
        if record.nameID in (1, 4, 16):
            font["name"].setName(name, *place)
        elif record.nameID in (3, 6, 25):
            font["name"].setName(name.replace(" ", ""), *place)
        elif record.nameID in (2, 17):
            font["name"].setName("Regular", *place)


def letters(source):
    font = TTFont(source)
    options = Options()
    options.layout_features = ["mark", "mkmk", "ccmp", "locl", "zero"]
    options.name_IDs = ["*"]
    subset = Subsetter(options)
    subset.populate(unicodes=[*range(0x20, 0x250), *range(0x2B0, 0x530), *range(0x1E00, 0x1F00), *range(0x2000, 0x2400)])
    subset.subset(font)
    rename(font, "Chili Mono")
    font["OS/2"].usWeightClass = 400
    font.save(OUT / "ChiliMono.ttf")


def ligatures(font):
    """Glyphs of the icons by their names."""
    signs = {glyph: chr(code) for code, glyph in font.getBestCmap().items()}
    found = {}
    for lookup in font["GSUB"].table.LookupList.Lookup:
        for table in lookup.SubTable:
            table = getattr(table, "ExtSubTable", table)
            for first, rules in getattr(table, "ligatures", {}).items():
                for rule in rules:
                    found["".join(signs.get(glyph, "?") for glyph in [first, *rule.Component])] = rule.LigGlyph
    return found


def copy(font, glyph, scale=1.0, x=0.0, y=0.0):
    pen = TTGlyphPen(None)
    font.getGlyphSet()[glyph].draw(TransformPen(pen, (scale, 0, 0, scale, x, y)))
    return pen.glyph()


def icons(source, nerd):
    lines = (HERE / "icons.txt").read_text().splitlines()
    entries = [line.partition(": ") for line in lines if line and not line.startswith("#")]
    material = TTFont(source)
    names = ligatures(material)
    options = Options()
    options.layout_features = []
    options.glyph_names = True
    subset = Subsetter(options)
    subset.populate(glyphs=[names[other or name] for name, _, other in entries])
    subset.subset(material)
    material = instantiateVariableFont(material, {"FILL": 1, "GRAD": 0, "opsz": 24, "wght": 400})

    empty = TTGlyphPen(None).glyph()
    glyphs = {".notdef": empty}
    cmap = {}
    for sign in "abcdefghijklmnopqrstuvwxyz_0123456789":
        glyphs[f"sign{ord(sign)}"] = empty
        cmap[ord(sign)] = f"sign{ord(sign)}"
    widths = dict.fromkeys(glyphs, 0)
    for name, _, other in entries:
        glyphs[f"icon_{name}"] = copy(material, names[other or name])

    logo = TTFont(nerd)
    key = logo.getBestCmap()[ARCH]
    box = logo["glyf"][key]
    scale = 800 / max(box.xMax - box.xMin, box.yMax - box.yMin)
    glyphs["icon_arch"] = copy(logo, key, scale, EM / 2 - (box.xMin + box.xMax) / 2 * scale, EM / 2 - (box.yMin + box.yMax) / 2 * scale)

    wanted = [name for name, _, _ in entries] + ["arch"]
    widths |= {f"icon_{name}": EM for name in wanted}
    # The longest names go first, or a short one would take their beginning.
    wanted.sort(key=lambda name: -len(name))
    rules = "\n".join(f"sub {' '.join(f'sign{ord(sign)}' for sign in name)} by icon_{name};" for name in wanted)
    builder = FontBuilder(EM, isTTF=True)
    builder.setupGlyphOrder(list(glyphs))
    builder.setupCharacterMap(cmap)
    builder.setupGlyf(glyphs)
    table = builder.font["glyf"]
    builder.setupHorizontalMetrics({key: (widths[key], getattr(table[key], "xMin", 0)) for key in glyphs})
    builder.setupHorizontalHeader(ascent=EM, descent=0)
    builder.setupNameTable({"familyName": "Chili Icons", "styleName": "Regular", "licenseDescription": "Apache-2.0"})
    builder.setupOS2(sTypoAscender=EM, sTypoDescender=0, sTypoLineGap=0, usWinAscent=EM, usWinDescent=0)
    builder.setupPost()
    addOpenTypeFeaturesFromString(builder.font, f"languagesystem DFLT dflt;\nlanguagesystem latn dflt;\nfeature liga {{\n{rules}\n}} liga;")
    builder.font["head"].created = builder.font["head"].modified = 0
    builder.save(OUT / "ChiliIcons.ttf")


if __name__ == "__main__":
    letters(sys.argv[1])
    icons(sys.argv[2], sys.argv[3])
