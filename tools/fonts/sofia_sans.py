"""Cuts the interface's typefaces (`crates/ta_ui/fonts/`) from Sofia Sans, Google Fonts' files.

    python tools/fonts/sofia_sans.py <folder> crates/ta_ui/fonts

`<folder>` holds `SofiaSansSemiCondensed[wght].ttf` and `SofiaSansExtraCondensed[wght].ttf` from
github.com/google/fonts (`ofl/sofiasanssemicondensed`, `ofl/sofiasansextracondensed`). Needs
fontTools (`pip install fonttools`). The SIL Open Font License allows all of this (Sofia Sans
reserves no font name); `crates/ta_ui/fonts/README.md` says what was changed.

Each cut is one weight of one width (CUTS), with

* the Cyrillic of Russian and Ukrainian readers. Sofia Sans draws the Bulgarian forms by default
  (в, д, и, т like Latin b, g, u, m) and keeps the others behind the `locl` feature of its Russian
  language system, which the interface's text shaping never asks for: each character that feature
  changes is mapped straight to the glyph it changes to.
* the letters set apart as they are on a machine's plates: capitals and figures beside one another
  ("BATTLE STATIONS"), small letters half as far, the spaces between words with them. It is a lookup of
  its own in the `kern` feature, which every shaper applies: all that letters a button or measures its
  words has it without a word about it.
* its letters larger than their em (the em is made smaller; its lines stay 1.2 em high): narrow letters
  take the room at a size that a wider typeface took, and grow taller for it.
* where values and counts are lettered in it, its figures all as wide as its widest one (the typeface keeps
  such behind its `tnum` feature, set wider apart than they need be): a clock stands still as it runs.
* no weights, small capitals, fractions or other features that the interface never asks for.
"""

import sys
from pathlib import Path

from fontTools import subset
from fontTools.otlLib.builder import buildLookup, buildPairPosClassesSubtable, buildValue
from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import instantiateVariableFont

SEMI, EXTRA = "SofiaSansSemiCondensed[wght].ttf", "SofiaSansExtraCondensed[wght].ttf"

# file: (source, weight, its name, how much larger it is drawn, how far apart capitals stand, how far
# small letters do; both in thousandths of an em; whether its figures are all equally wide)
CUTS = {
    "SofiaSans-Text.ttf": (SEMI, 500, "Semi Condensed Medium", 1.05, 0, 0, False),
    "SofiaSans-Value.ttf": (SEMI, 660, "Semi Condensed Semi Bold", 1.05, 12, 0, True),
    "SofiaSans-Label.ttf": (EXTRA, 800, "Extra Condensed Extra Bold", 1.17, 135, 84, True),
    "SofiaSans-Name.ttf": (EXTRA, 900, "Extra Condensed Black", 1.22, 90, 44, False),
    "SofiaSans-Title.ttf": (EXTRA, 1000, "Extra Condensed Extra Black", 1.0846, 46, 20, False),
}
FIGURES = range(0x30, 0x3A)
# What stands between capitals and counts as one of them.
MARKS = "&+-–—/.,:;!?'’‘\"“”()[]…·•×%#@°"


def russian_forms(font):
    """What the `locl` feature of Cyrillic's Russian language system changes: glyph to glyph."""
    gsub = font["GSUB"].table
    script = next(s.Script for s in gsub.ScriptList.ScriptRecord if s.ScriptTag == "cyrl")
    russian = next(l.LangSys for l in script.LangSysRecord if l.LangSysTag == "RUS ")
    forms = {}
    for i in russian.FeatureIndex:
        record = gsub.FeatureList.FeatureRecord[i]
        if record.FeatureTag != "locl":
            continue
        for k in record.Feature.LookupListIndex:
            for sub in gsub.LookupList.Lookup[k].SubTable:
                forms.update(getattr(sub, "ExtSubTable", sub).mapping)
    return forms


def even_forms(font):
    """What the `tnum` feature changes: each figure to the one that is as wide as the others."""
    gsub = font["GSUB"].table
    forms = {}
    for record in gsub.FeatureList.FeatureRecord:
        if record.FeatureTag == "tnum":
            for k in record.Feature.LookupListIndex:
                for sub in gsub.LookupList.Lookup[k].SubTable:
                    forms.update(getattr(sub, "ExtSubTable", sub).mapping)
    return forms


def stand_even(font, figures, wide):
    """Sets those figures `wide` across, each in the middle of it."""
    glyf, hmtx = font["glyf"], font["hmtx"]
    for name in figures:
        was, side = hmtx[name]
        by = round((wide - was) / 2)
        glyph = glyf[name]
        if glyph.isComposite():
            for part in glyph.components:
                part.x += by
        else:
            glyph.coordinates.translate((by, 0))
        glyph.recalcBounds(glyf)
        hmtx[name] = (wide, side + by)


def set_apart(font, capitals, small):
    """Adds the lookup that sets letters apart to the font's `kern`."""
    cmap = font.getBestCmap()

    def glyphs(chars):
        return tuple(sorted({cmap[c] for c in chars if c in cmap}))

    upper = glyphs(c for c in cmap if chr(c).isupper() or chr(c).istitle())
    lower = glyphs(c for c in cmap if chr(c).islower() and cmap[c] not in upper)
    figures = glyphs(map(ord, "0123456789"))
    marks = tuple(g for g in glyphs(map(ord, MARKS)))
    space = glyphs([0x20, 0xA0])
    pairs = {
        (upper, upper): 1.0, (upper, figures): 1.0, (figures, upper): 1.0,
        (upper, marks): .8, (marks, upper): .8,
        # (The space after a capital as wide as the letters are apart, twice: before the next one it is as it was.)
        (upper, space): 1.3, (space, upper): .5, (marks, space): .5, (space, marks): .5,
        (figures, figures): .3, (figures, marks): .3, (marks, figures): .3, (figures, space): .6, (space, figures): .4,
    }
    values = {k: (buildValue({"XAdvance": round(v * capitals)}), None) for k, v in pairs.items() if round(v * capitals)}
    # (Small letters beside each other, beside what is no capital, and the spaces round them.)
    for k, v in {(lower, lower): 1.0, (upper, lower): .7, (lower, upper): 1.0, (lower, figures): 1.0, (figures, lower): .8,
                 (lower, marks): .5, (marks, lower): .7, (lower, space): 1.0, (space, lower): .5}.items():
        if round(v * small):
            values[k] = (buildValue({"XAdvance": round(v * small)}), None)
    if not values:
        return
    table = buildPairPosClassesSubtable(values, font.getReverseGlyphMap())
    gpos = font["GPOS"].table
    gpos.LookupList.Lookup.append(buildLookup([table]))
    gpos.LookupList.LookupCount = len(gpos.LookupList.Lookup)
    kerns = [r.Feature for r in gpos.FeatureList.FeatureRecord if r.FeatureTag == "kern"]
    assert kerns, "no kerning to add to"
    for feature in kerns:
        feature.LookupListIndex.append(gpos.LookupList.LookupCount - 1)
        feature.LookupCount = len(feature.LookupListIndex)


def cut(source, weight, name, larger, capitals, small, even):
    font = TTFont(source, recalcTimestamp=False)
    forms, figures = russian_forms(font), even_forms(font) if even else {}
    for table in font["cmap"].tables:
        if table.isUnicode():
            table.cmap = {c: forms.get(g, g) for c, g in table.cmap.items()}
    font = instantiateVariableFont(font, {"wght": weight})
    if figures:
        plain = [font.getBestCmap()[c] for c in FIGURES]
        stand_even(font, [figures[g] for g in plain], max(font["hmtx"][g][0] for g in plain))
        for table in font["cmap"].tables:
            if table.isUnicode():
                table.cmap = {c: figures[g] if c in FIGURES else g for c, g in table.cmap.items()}
    options = subset.Options()
    options.layout_features = ["kern", "mark", "mkmk", "ccmp"]
    options.name_IDs, options.name_languages = ["*"], ["*"]
    options.notdef_outline = options.recalc_bounds = True
    options.drop_tables += ["STAT", "DSIG"]
    keep = subset.Subsetter(options)
    keep.populate(unicodes=font.getBestCmap())
    keep.subset(font)
    set_apart(font, capitals, small)
    # A smaller em, its lines as tall as they were.
    em = round(font["head"].unitsPerEm / larger)
    font["head"].unitsPerEm = em
    up, down = round(.9 * em), round(.3 * em)
    font["hhea"].ascent, font["hhea"].descent, font["hhea"].lineGap = up, -down, 0
    os2 = font["OS/2"]
    os2.sTypoAscender, os2.sTypoDescender, os2.sTypoLineGap, os2.usWinAscent, os2.usWinDescent, os2.usWeightClass = up, -down, 0, up, down, weight
    for record in font["name"].names:
        words = {1: f"Sofia Sans {name}", 2: "Regular", 3: f"4.101;TA Reborn;SofiaSans-{weight}", 4: f"Sofia Sans {name}", 6: "SofiaSans-" + name.replace(" ", "")}.get(record.nameID)
        if words:
            record.string = words
    return font


def main():
    folder, out = map(Path, sys.argv[1:3])
    for file, (source, *what) in CUTS.items():
        font = cut(folder / source, *what)
        font.save(out / file, reorderTables=True)
        print(f"{file}: {what[1]} at {what[0]}, {len(font.getGlyphOrder())} glyphs, {(out / file).stat().st_size // 1024} KB")


main()
