"""Outlines the "cuecut" wordmark from a font into a single-path SVG.

    python3 -I scripts/wordmark.py <Poppins-ExtraBold.ttf> <out.svg> [--tracking -0.03]

The wordmark ships as outlines, so the app needs no font at runtime. It is set in
Poppins ExtraBold (SIL Open Font License,
https://github.com/google/fonts/tree/main/ofl/poppins), the closest open match to the
brand sheet's lettering. `--weight` only applies to variable fonts. Needs `fonttools`
(`pip install fonttools`).

The SVG has a tight viewBox (ink bounds) and no fill colour, so GPUI's `svg()`
can tint it with the current text colour.
"""

import argparse

from fontTools.pens.boundsPen import BoundsPen
from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.pens.transformPen import TransformPen
from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import instantiateVariableFont

TEXT = "cuecut"


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("font")
    ap.add_argument("out")
    ap.add_argument("--weight", type=float, default=900)
    ap.add_argument("--tracking", type=float, default=-0.03, help="em units")
    args = ap.parse_args()

    font = TTFont(args.font)
    if "fvar" in font:
        font = instantiateVariableFont(font, {"wght": args.weight})
    glyphs = font.getGlyphSet()
    cmap = font.getBestCmap()
    upm = font["head"].unitsPerEm
    ascent = font["hhea"].ascent

    # Lay the glyphs out left to right, flipping y so SVG's y axis points down.
    svg_pen = SVGPathPen(glyphs)
    bounds = BoundsPen(glyphs)
    x = 0.0
    for ch in TEXT:
        name = cmap[ord(ch)]
        transform = (1, 0, 0, -1, x, ascent)
        glyphs[name].draw(TransformPen(svg_pen, transform))
        glyphs[name].draw(TransformPen(bounds, transform))
        x += glyphs[name].width + args.tracking * upm

    x0, y0, x1, y1 = bounds.bounds
    w, h = x1 - x0, y1 - y0
    path = svg_pen.getCommands()
    with open(args.out, "w") as f:
        f.write(
            f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="{x0:.0f} {y0:.0f} {w:.0f} {h:.0f}">'
            f'<path d="{path}"/></svg>\n'
        )
    print(f"{args.out}: {w:.0f}x{h:.0f} (aspect {w / h:.4f})")


if __name__ == "__main__":
    main()
