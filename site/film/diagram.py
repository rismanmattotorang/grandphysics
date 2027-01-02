"""Draws how the assistant answers, for the README: python3 site/film/diagram.py (needs fonttools and brotli)

Words become outlines, so that the picture looks the same everywhere.
"""
from pathlib import Path

from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.pens.transformPen import TransformPen
from fontTools.ttLib import TTFont

root = Path(__file__).parents[2]
FILES = root / "web/node_modules/@fontsource/ibm-plex-sans/files"
FONTS = {w: TTFont(FILES / f"ibm-plex-sans-latin-{w}-normal.woff2") for w in (400, 600)}


def words(x, y, text, size, color, weight=400):
    font = FONTS[weight]
    glyphs, cmap, k = font.getGlyphSet(), font.getBestCmap(), size / font["head"].unitsPerEm
    pen = SVGPathPen(glyphs, ntos=lambda v: f"{v:.2f}".rstrip("0").rstrip("."))
    for c in text:
        g = glyphs[cmap[ord(c)]]
        g.draw(TransformPen(pen, (k, 0, 0, -k, x, y)))
        x += g.width * k
    return f'<path d="{pen.getCommands()}" fill="{color}"/>'


STEPS = [
    ("Look", ["The program finds theorems", "and notes in the graph"], "program"),
    ("Work out", ["It computes the number, or", "runs the simulation"], "program"),
    ("Explain", ["The model puts the result", "into words"], "model"),
    ("Check", ["Numbers and names are", "compared with the result"], "program"),
    ("Show", ["The answer, and what it", "rests on"], "you"),
]
TITLE = "How the assistant answers: the program looks things up and works out the number, the model explains, the program checks, and you see the answer with its grounds"


def draw(name, bg, line, text, soft, inks):
    w, x0, gap = 208, 36, 22
    out = [
        f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1200 290" width="1200" height="290" role="img" aria-label="{TITLE}"><title>{TITLE}</title>',
        f'<rect x=".75" y=".75" width="1198.5" height="288.5" rx="16" fill="{bg}" stroke="{line}" stroke-width="1.5"/>',
        f'<defs><marker id="a" viewBox="0 0 8 8" refX="7" refY="4" markerWidth="8" markerHeight="8" orient="auto"><path d="M0 0L8 4L0 8z" fill="{soft}"/></marker></defs>',
        words(x0, 48, "A question goes through five steps. Only one of them is a language model.", 19, text, 600),
    ]
    for i, (head, lines, who) in enumerate(STEPS):
        x = x0 + i * (w + gap)
        out.append(f'<rect x="{x}" y="80" width="{w}" height="118" rx="10" fill="none" stroke="{inks[who]}" stroke-width="2"/>')
        out.append(words(x + 14, 112, head, 19, inks[who], 600))
        out += [words(x + 14, 142 + 22 * k, t, 14.5, text) for k, t in enumerate(lines)]
        if i:
            out.append(f'<path d="M{x - gap + 2} 139H{x - 3}" stroke="{soft}" stroke-width="1.5" marker-end="url(#a)"/>')
    model, check = x0 + 2.5 * w + 2 * gap, x0 + 3.5 * w + 3 * gap
    out.append(f'<path d="M{check} 200V230H{model}V204" fill="none" stroke="{soft}" stroke-width="1.5" marker-end="url(#a)"/>')
    out.append(words(model + 30, 252, "refused, with the reason", 14.5, soft))
    out.append(words(x0, 252, "The model runs on your computer. A cloud model is a choice.", 14.5, soft))
    (root / f"docs/images/{name}.svg").write_text("".join(out) + "</svg>\n")


draw("assistant-light", "#fbfcfe", "#c9d1e0", "#0d1426", "#566075", {"program": "#2456e6", "model": "#b45f06", "you": "#0b7f5f"})
draw("assistant-dark", "#0d1426", "#34415f", "#eef2fb", "#a3adc4", {"program": "#5b8cff", "model": "#ffb02e", "you": "#2fc79a"})
