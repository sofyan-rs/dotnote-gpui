"""Cuts the static Geist and Geist Mono files in crates/dotnote/assets/fonts from the
variable fonts of Dotnote for Android (GPUI doesn't apply a variable font's weight axis).

    python3 -m venv /tmp/fv && /tmp/fv/bin/pip install fonttools
    /tmp/fv/bin/python packaging/make_fonts.py <dotnote-android>/app/src/main/res/font

Needs geist.ttf, geist_mono.ttf and doto.ttf in that folder. The italics are the upright letters
slanted ANGLE degrees (Geist has no italic design).
"""
import math, sys, os
from fontTools.ttLib import TTFont
from fontTools.varLib import instancer
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.pens.transformPen import TransformPen

SRC = (sys.argv[1] if len(sys.argv) > 1 else ".") + "/"
OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "../crates/dotnote/assets/fonts") + "/"
STYLE = {400: "Regular", 500: "Medium", 600: "SemiBold", 700: "Bold"}
ANGLE = 9

def set_names(font, family, style, italic):
    full = f"{family} {style}" if style != "Regular" or not italic else f"{family} Italic"
    sub = style if not italic else (f"{style} Italic" if style != "Regular" else "Italic")
    full = f"{family} {sub}"
    ps = f"{family.replace(' ', '')}-{sub.replace(' ', '')}"
    name = font["name"]
    name.names = [n for n in name.names if n.nameID not in (1, 2, 3, 4, 6, 16, 17, 21, 22, 25)]
    for pid, eid, lid in ((3, 1, 0x409), (1, 0, 0)):
        for nid, val in ((1, family), (2, sub), (3, f"{ps};dotnote"), (4, full), (6, ps), (16, family), (17, sub)):
            name.setName(val, nid, pid, eid, lid)

def make(src, family, weight, italic, out):
    font = TTFont(SRC + src)
    font = instancer.instantiateVariableFont(font, {"wght": weight}, inplace=False)
    for tag in ("STAT", "fvar", "avar", "gvar", "HVAR", "MVAR"):
        if tag in font: del font[tag]
    if italic:
        gs = font.getGlyphSet()
        glyf = font["glyf"]
        k = math.tan(math.radians(ANGLE))
        new = {}
        for g in font.getGlyphOrder():
            pen = TTGlyphPen(gs)
            gs[g].draw(TransformPen(pen, (1, 0, k, 1, 0, 0)))
            new[g] = pen.glyph()
        for g, glyph in new.items():
            glyf[g] = glyph
        for g in font.getGlyphOrder():
            glyph = glyf[g]
            glyph.recalcBounds(glyf)
            adv, _ = font["hmtx"][g]
            font["hmtx"][g] = (adv, getattr(glyph, "xMin", 0))
        font["post"].italicAngle = -ANGLE
        font["OS/2"].fsSelection = (font["OS/2"].fsSelection | 1) & ~64
        font["head"].macStyle |= 2
    os2 = font["OS/2"]
    os2.usWeightClass = weight
    if weight >= 700:
        os2.fsSelection |= 32; font["head"].macStyle |= 1
    if not italic and weight < 700:
        os2.fsSelection = (os2.fsSelection | 64) & ~1 & ~32
    if italic or weight >= 700:
        os2.fsSelection &= ~64
    set_names(font, family, STYLE[weight], italic)
    font.save(OUT + out)
    print(out, os.path.getsize(OUT + out))

for w in (400, 500, 600, 700):
    make("geist.ttf", "Geist", w, False, f"Geist-{STYLE[w]}.ttf")
for w in (400, 700):
    make("geist.ttf", "Geist", w, True, f"Geist-{STYLE[w]}Italic.ttf".replace("RegularItalic", "Italic"))
for w in (400, 700):
    make("geist_mono.ttf", "Geist Mono", w, False, f"GeistMono-{STYLE[w]}.ttf")
make("geist_mono.ttf", "Geist Mono", 400, True, "GeistMono-Italic.ttf")
# Doto (dot matrix display face): one weight, for big titles only (24 px and up).
make("doto.ttf", "Doto", 700, False, "Doto-Bold.ttf")
