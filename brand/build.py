#!/usr/bin/env python3
"""Draws the GrandPhysics brand files. Needs fontTools and IBM Plex Sans.

The mark is the turnstile of logic, whose bar has become a wave that carries a
particle: what is proved (the turnstile) is what you see move (the wave).

Usage: build.py <folder with IBMPlexSans-*.ttf>
"""
import sys
from pathlib import Path

from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.pens.transformPen import TransformPen
from fontTools.ttLib import TTFont

OUT = Path(__file__).parent
INK, PAPER, FIELD, PARTICLE = "#0d1426", "#fbfcfe", "#2456e6", "#ffb02e"


def wave(x0, x1, y, a, periods):
    """A sine as cubic quarter arcs, exact in slope at every joint."""
    q = (x1 - x0) / (4 * periods)
    d = [f"M{x0:.3f} {y:.3f}"]
    for i in range(4 * periods):
        s, rising = (1 if i % 4 < 2 else -1), i % 2 == 0
        x, k = x0 + i * q, 2 * q / 3.141592653589793
        c = [(0.5122866, 0.5122866), (1.0023137, 1.0), (1.5707963, 1.0)]
        if not rising:
            c = [(1.5707963 - u, v) for u, v in [(1.0023137, 1.0), (0.5122866, 0.5122866), (0.0, 0.0)]]
        d.append("C" + " ".join(f"{x + u * k:.3f} {y - s * a * v:.3f}" for u, v in c))
    return "".join(d)


def mark(stroke, dot, w=6.5):
    return (
        f'<path d="M14 11V53" stroke="{stroke}" stroke-width="{w}" stroke-linecap="round" fill="none"/>'
        f'<path d="{wave(14, 47, 32, 11, 1)}" stroke="{stroke}" stroke-width="{w}" stroke-linecap="round" stroke-linejoin="round" fill="none"/>'
        f'<circle cx="50" cy="32" r="6.5" fill="{dot}"/>'
    )


def svg(w, h, body, label="GrandPhysics"):
    return f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}" width="{w}" height="{h}" role="img" aria-label="{label}"><title>{label}</title>{body}</svg>\n'


def outline(font, text, size, x, y, track=0.0):
    """Text as one path, so the files look the same without the font."""
    glyphs, cmap, s = font.getGlyphSet(), font.getBestCmap(), size / font["head"].unitsPerEm
    pen = SVGPathPen(glyphs, lambda v: f"{v:.2f}".rstrip("0").rstrip("."))
    for ch in text:
        g = glyphs[cmap[ord(ch)]]
        g.draw(TransformPen(pen, (s, 0, 0, -s, x, y)))
        x += g.width * s + track * size
    return pen.getCommands(), x


def main(fonts):
    semi, light = TTFont(fonts / "IBMPlexSans-SemiBold.ttf"), TTFont(fonts / "IBMPlexSans-Regular.ttf")
    tile = f'<rect width="64" height="64" rx="14" fill="{INK}"/>'
    (OUT / "mark.svg").write_text(svg(64, 64, tile + mark("#ffffff", PARTICLE)))
    (OUT / "mark-mono.svg").write_text(svg(64, 64, mark("#000000", "#000000")))
    grand, x = outline(light, "Grand", 40, 78, 46, -0.01)
    physics, x = outline(semi, "Physics", 40, x, 46, -0.01)
    for name, ink in [("light", INK), ("dark", "#ffffff")]:
        body = tile + mark("#ffffff", PARTICLE) + f'<path d="{grand}{physics}" fill="{ink}"/>'
        if name == "dark":
            body = body.replace(tile, f'<rect width="64" height="64" rx="14" fill="{FIELD}"/>')
        (OUT / f"logo-{name}.svg").write_text(svg(round(x + 2), 64, body))
    # macOS icon grid: an 824 px tile inside a 1024 px canvas.
    icon = f'<g transform="translate(100 100)"><rect width="824" height="824" rx="186" fill="{INK}"/><g transform="translate(92 92) scale(10)">{mark("#ffffff", PARTICLE)}</g></g>'
    (OUT / "app-icon.svg").write_text(svg(1024, 1024, icon))


if __name__ == "__main__":
    main(Path(sys.argv[1]))
