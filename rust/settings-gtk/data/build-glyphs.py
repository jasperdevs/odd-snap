"""Makes glyphs.tsv: the icons of Icons.ttf (Fluent System Icons, MIT licence, see LICENSE-FluentSystemIcons.txt beside
the font) as outlines on a square of 20. GTK cannot be given a font from memory.

    python build-glyphs.py
"""
import os
from fontTools.misc.transform import Transform
from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.pens.transformPen import TransformPen
from fontTools.ttLib import TTFont

here = os.path.dirname(os.path.abspath(__file__))
font = TTFont(os.path.join(here, "../../../src/OddSnap.Toolkit/Fonts/Icons.ttf"))
glyphs, scale, top = font.getGlyphSet(), 20 / font["head"].unitsPerEm, font["hhea"].ascent
with open(os.path.join(here, "glyphs.tsv"), "w", newline="\n") as file:
    for code, name in sorted(font.getBestCmap().items()):
        # Where a line of text would have it: in the middle of its own width.
        side = (20 - glyphs[name].width * scale) / 2
        pen = SVGPathPen(glyphs, ntos=lambda n: f"{n:.2f}".rstrip("0").rstrip("."))
        glyphs[name].draw(TransformPen(pen, Transform(scale, 0, 0, -scale, side, top * scale)))
        file.write(f"{code:x}\tF1{pen.getCommands()}\n")
