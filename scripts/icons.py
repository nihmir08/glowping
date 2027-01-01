#!/usr/bin/env python3
"""Makes src/assets/icons.woff2: the few icons of Glowping for systems without the icon fonts of Windows.

They keep the codes they have in Segoe Fluent Icons, so the interface does not have to know which font it gets.
The shapes come from Fluent UI System Icons by Microsoft (MIT): https://github.com/microsoft/fluentui-system-icons

Needs fontTools and brotli (Debian, Ubuntu: python3-fonttools python3-brotli) and the folder `fonts` of that project:
  python3 scripts/icons.py <folder with FluentSystemIcons-*.ttf and .json>
"""
import json
import sys
from pathlib import Path

from fontTools.fontBuilder import FontBuilder
from fontTools.pens.boundsPen import BoundsPen
from fontTools.pens.transformPen import TransformPen
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.ttLib import TTFont

ICONS = {
    0xE706: "weather_sunny", 0xE70D: "chevron_down", 0xE710: "add", 0xE712: "more_horizontal", 0xE713: "settings",
    0xE71A: "stop", 0xE721: "search", 0xE722: "camera", 0xE72B: "arrow_left", 0xE72D: "share", 0xE738: "subtract",
    0xE73E: "checkmark", 0xE740: "arrow_maximize", 0xE74D: "delete", 0xE74E: "save", 0xE756: "window_console",
    0xE768: "play", 0xE771: "paint_brush", 0xE774: "globe", 0xE7BA: "warning", 0xE7C1: "flag", 0xE7F8: "laptop",
    0xE81C: "history", 0xE895: "arrow_sync", 0xE896: "arrow_download", 0xE8A7: "window_new", 0xE8A9: "grid",
    0xE8BD: "chat", 0xE8C8: "copy", 0xE909: "map", 0xE916: "timer", 0xE946: "info", 0xE968: "plug_connected",
    0xE9A6: "zoom_fit", 0xE9F5: "pulse", 0xEA8F: "alert", 0xEC4A: "top_speed", 0xF2B7: "local_language",
}
SOLID = {0xEB90: "error_circle", 0xEC61: "checkmark_circle"}
# The buttons of the title bar are drawn small, and their icons fill all of it there.
FULL = {0xE8BB: "dismiss", 0xE921: "subtract", 0xE922: "maximize", 0xE923: "square_multiple"}
EM = 1000


def main(folder: Path) -> None:
    glyphs, widths, codes = {".notdef": TTGlyphPen(None).glyph()}, {".notdef": (EM, 0)}, {}
    for style, wanted in (("Regular", ICONS | FULL), ("Filled", SOLID)):
        font = TTFont(folder / f"FluentSystemIcons-{style}.ttf")
        names = json.loads((folder / f"FluentSystemIcons-{style}.json").read_text())
        shapes, order = font.getGlyphSet(), font.getBestCmap()
        middle = (font["hhea"].ascent + font["hhea"].descent) / 2
        for code, name in wanted.items():
            shape = shapes[order[names[f"ic_fluent_{name}_20_{style.lower()}"]]]
            scale, x, y = EM / font["head"].unitsPerEm, shape.width / 2, middle
            if code in FULL:
                bounds = BoundsPen(shapes)
                shape.draw(bounds)
                left, bottom, right, top = bounds.bounds
                scale, x, y = EM / max(right - left, top - bottom), (left + right) / 2, (bottom + top) / 2
            pen, glyph = TTGlyphPen(None), f"u{code:04X}"
            shape.draw(TransformPen(pen, (scale, 0, 0, scale, EM / 2 - x * scale, EM / 2 - y * scale)))
            glyphs[glyph], widths[glyph], codes[code] = pen.glyph(), (EM, 0), glyph

    builder = FontBuilder(EM, isTTF=True)
    builder.setupGlyphOrder(list(glyphs))
    builder.setupCharacterMap(codes)
    builder.setupGlyf(glyphs)
    builder.setupHorizontalMetrics({name: (width, builder.font["glyf"][name].xMin if builder.font["glyf"][name].numberOfContours else 0) for name, (width, _) in widths.items()})
    builder.setupHorizontalHeader(ascent=EM, descent=0)
    builder.setupNameTable({"familyName": "Glowping Icons", "styleName": "Regular", "licenseDescription": "MIT, shapes by Microsoft (Fluent UI System Icons)"})
    builder.setupOS2(sTypoAscender=EM, sTypoDescender=0, usWinAscent=EM, usWinDescent=0)
    builder.setupPost(keepGlyphNames=False)
    builder.font.flavor = "woff2"
    target = Path(__file__).parent.parent / "src" / "assets" / "icons.woff2"
    builder.save(target)
    print(f"{target.name}: {len(codes)} icons, {target.stat().st_size} bytes")


main(Path(sys.argv[1]))
