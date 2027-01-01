#!/usr/bin/env python3
"""Draws the README pictures as SVG with outlined text.

Usage: diagrams.py <folder with IBMPlexSans-*.ttf> <IBMPlexMono-Regular.ttf>
"""
import math
import sys
from pathlib import Path

from fontTools.ttLib import TTFont

from build import INK, PARTICLE, outline, wave

OUT = Path(__file__).parent.parent / "docs" / "images"
LIGHT = dict(bg="#fbfcfe", line="#c9d1e0", text="#0d1426", dim="#4b5670", blue="#2456e6", amber="#cf7b00", green="#00806b", bluef="#eef3ff", amberf="#fff6e3", greenf="#e6f7f3", card="#ffffff")
DARK = dict(bg="#0d1426", line="#34415f", text="#f3f6fc", dim="#aab6cf", blue="#7aa2ff", amber="#ffb02e", green="#3ccfb4", bluef="#16244a", amberf="#33290f", greenf="#0f3237", card="#141d35")


class Page:
    def __init__(self, fonts, mono, w, h, label):
        self.f = {"s": TTFont(fonts / "IBMPlexSans-SemiBold.ttf"), "r": TTFont(fonts / "IBMPlexSans-Regular.ttf"), "m": TTFont(mono)}
        self.w, self.h, self.label, self.body, self.style = w, h, label, [], ""

    def add(self, s):
        self.body.append(s)

    def text(self, s, x, y, size, color, font="r", anchor="start"):
        _, end = outline(self.f[font], s, size, 0, 0)
        x -= {"start": 0, "middle": end / 2, "end": end}[anchor]
        d, _ = outline(self.f[font], s, size, x, y)
        self.add(f'<path d="{d}" fill="{color}"/>')

    def card(self, x, y, w, h, title, lines, c, stroke=None, fill=None, size=17):
        self.add(f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="12" fill="{fill or c["card"]}" stroke="{stroke or c["line"]}" stroke-width="1.5"/>')
        top = y + (h - (size + 20 * len(lines))) / 2 + size * 0.85
        self.text(title, x + w / 2, top, size, c["text"], "s", "middle")
        for i, s in enumerate(lines):
            self.text(s, x + w / 2, top + 22 + 20 * i, 13.5, c["dim"], "r", "middle")

    def flow(self, pts, color):
        (x0, y0), (x1, y1) = pts[-2:]
        a = math.atan2(y1 - y0, x1 - x0)
        tip = [(x1, y1)] + [(x1 - 9 * math.cos(a + s), y1 - 9 * math.sin(a + s)) for s in (0.45, -0.45)]
        back = (x1 - 7 * math.cos(a), y1 - 7 * math.sin(a))
        line = " ".join(f"{x:.1f},{y:.1f}" for x, y in [*pts[:-1], back])
        self.add(f'<polyline points="{line}" fill="none" stroke="{color}" stroke-width="1.75" stroke-linejoin="round"/>')
        self.add(f'<polygon points="{" ".join(f"{x:.1f},{y:.1f}" for x, y in tip)}" fill="{color}"/>')

    def save(self, name):
        style = f"<style>{self.style}</style>" if self.style else ""
        (OUT / name).write_text(
            f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {self.w} {self.h}" width="{self.w}" height="{self.h}" role="img" aria-label="{self.label}"><title>{self.label}</title>{style}{"".join(self.body)}</svg>\n'
        )


def hero(fonts, mono):
    p = Page(fonts, mono, 1200, 400, "An oscillator moves beside the Lean theorem that says its energy is constant")
    period, n, amp = 5, 48, 74
    keys = lambda f: "".join(f"{100 * i / n:.3f}%{{transform:{f(2 * math.pi * i / n)}}}" for i in range(n + 1))
    p.style = (
        f"@keyframes bob{{{keys(lambda a: f'translate({amp * math.cos(a):.2f}px,0)')}}}"
        f"@keyframes orb{{{keys(lambda a: f'translate({amp * math.cos(a):.2f}px,{amp * math.sin(a):.2f}px)')}}}"
        f"@keyframes coil{{{keys(lambda a: f'scaleX({(150 + amp * math.cos(a)) / 150:.4f})')}}}"
        f".b,.o,.c{{animation:{period}s linear infinite}}.b{{animation-name:bob}}.o{{animation-name:orb}}.c{{animation-name:coil;transform-origin:640px 200px}}"
        ".b,.o{transform:translate(52px,0)}.o{transform:translate(52px,52px)}"
        "@media (prefers-reduced-motion:reduce){.b,.o,.c{animation:none}}"
    )
    white, dim = "#ffffff", "#aab6cf"
    p.add(f'<rect width="1200" height="400" rx="20" fill="{INK}"/>')
    p.text("Physics you can prove,", 64, 138, 44, white, "s")
    p.text("in motion.", 64, 192, 44, PARTICLE, "s")
    p.text("theorem trajectory_energy", 64, 262, 17, "#7aa2ff", "m")
    p.text("energy (trajectory t) = energy start", 64, 290, 17, dim, "m")
    p.text("checked while you watch", 90, 334, 16, dim)
    p.add('<path d="M65 329l5.5 5.5L82 322" fill="none" stroke="#3ccfb4" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round"/>')
    # spring, drawn to scale between the wall and the bob at rest
    zig = "".join(f"L{640 + 18 + 9.5 * i + 4.75:.1f} {200 + (14 if i % 2 else -14)}" for i in range(11))
    p.add('<path d="M640 130V270" stroke="#aab6cf" stroke-width="4" stroke-linecap="round"/>')
    p.add(f'<g class="c"><path d="M640 200H658{zig}L768 200H790" fill="none" stroke="#aab6cf" stroke-width="2.4" stroke-linejoin="round" vector-effect="non-scaling-stroke"/></g>')
    p.add('<g class="b"><circle cx="790" cy="200" r="21" fill="#5b8cff"/></g>')
    p.add(f'<circle cx="1010" cy="200" r="{amp}" fill="none" stroke="#5b8cff" stroke-width="2.5"/>')
    p.add('<path d="M910 200H1110M1010 100V300" stroke="#34415f" stroke-width="1.5"/>')
    p.add(f'<g class="o"><circle cx="1010" cy="200" r="11" fill="{PARTICLE}"/></g>')
    p.text("position", 1118, 204, 13, dim)
    p.text("velocity", 1020, 108, 13, dim)
    p.save("hero.svg")


def pipeline(fonts, mono, c, name):
    p = Page(fonts, mono, 1200, 330, "Lean definitions and translated Rust both feed one Rust simulator, which draws in the IDE and in the browser")
    p.add(f'<rect x=".75" y=".75" width="1198.5" height="328.5" rx="16" fill="{c["bg"]}" stroke="{c["line"]}" stroke-width="1.5"/>')
    p.text("Start from Lean", 36, 44, 15, c["blue"], "s")
    p.text("Start from Rust", 36, 196, 15, c["amber"], "s")
    top, low, h = 62, 214, 76
    p.card(36, top, 150, h, "Lean library", ["PhysLib, or yours"], c, c["blue"], c["bluef"])
    p.card(226, top, 150, h, "Index", ["names as JSON"], c)
    p.card(416, top, 150, h, "Scene", ["cites its theorems"], c)
    p.card(36, low, 110, h, "Rust", ["safe functions"], c, c["amber"], c["amberf"])
    p.card(176, low, 110, h, "Charon", ["extracts"], c)
    p.card(316, low, 110, h, "Aeneas", ["writes Lean"], c)
    p.card(456, low, 110, h, "Proof", ["by the kernel"], c, c["blue"], c["bluef"])
    p.card(646, 128, 190, 86, "Rust simulator", ["solves and checks laws"], c, c["green"], c["greenf"])
    p.card(960, top, 204, h, "Stage in the IDE", ["native, on the GPU"], c, c["blue"], c["bluef"])
    p.card(960, low, 204, h, "Web player", ["React and Nivo"], c, c["amber"], c["amberf"])
    k, mt, ml = c["dim"], top + h / 2, low + h / 2
    for a, b in [(186, 226), (376, 416)]:
        p.flow([(a, mt), (b, mt)], k)
    for a, b in [(146, 176), (286, 316), (426, 456)]:
        p.flow([(a, ml), (b, ml)], k)
    p.flow([(566, mt), (606, mt), (606, 158), (646, 158)], k)
    p.flow([(566, ml), (606, ml), (606, 184), (646, 184)], k)
    p.flow([(836, 158), (898, 158), (898, mt), (960, mt)], k)
    p.flow([(836, 184), (898, 184), (898, ml), (960, ml)], k)
    p.save(name)


def evidence(fonts, mono, c, name):
    p = Page(fonts, mono, 1200, 210, "Three levels of evidence: proved, checked, drawn")
    rows = [
        ("Proved", "blue", ["Lean's kernel accepted the theorem.", "It holds for every real number", "that meets its hypotheses."]),
        ("Checked", "green", ["The simulator measured the error", "of the law on this run, against", "a stated tolerance."]),
        ("Drawn", "amber", ["Pixels, colors and line widths.", "Good for intuition. They prove", "nothing by themselves."]),
    ]
    for i, (title, hue, lines) in enumerate(rows):
        x = 1 + i * 404
        p.add(f'<rect x="{x}" y="1" width="390" height="208" rx="16" fill="{c[hue + "f"]}" stroke="{c[hue]}" stroke-width="1.5"/>')
        cx, cy = x + 44, 46
        if hue == "blue":
            p.add(f'<path d="M{cx - 9} {cy - 13}V{cy + 13}M{cx - 9} {cy}H{cx + 11}" stroke="{c[hue]}" stroke-width="4" stroke-linecap="round" fill="none"/>')
        elif hue == "green":
            p.add(f'<path d="M{cx - 11} {cy + 1}l7 8L{cx + 11} {cy - 9}" stroke="{c[hue]}" stroke-width="4" stroke-linecap="round" stroke-linejoin="round" fill="none"/>')
        else:
            p.add(f'<path d="{wave(cx - 13, cx + 13, cy, 9, 1)}" stroke="{c[hue]}" stroke-width="4" stroke-linecap="round" fill="none"/>')
        p.text(title, x + 72, 55, 25, c["text"], "s")
        for j, s in enumerate(lines):
            p.text(s, x + 32, 102 + 29 * j, 18, c["text"])
    p.save(name)


if __name__ == "__main__":
    fonts, mono = Path(sys.argv[1]), Path(sys.argv[2])
    hero(fonts, mono)
    for c, theme in [(LIGHT, "light"), (DARK, "dark")]:
        pipeline(fonts, mono, c, f"pipeline-{theme}.svg")
        evidence(fonts, mono, c, f"evidence-{theme}.svg")
