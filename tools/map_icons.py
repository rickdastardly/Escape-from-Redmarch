#!/usr/bin/env python3
"""The map's marks (assets/icons/map.png): a sheet of 64 px squares, eight across, each a white shape
with a dark edge that the game tints. Order as `Icon` in src/minimap.rs."""
import math
import os
from PIL import Image, ImageDraw, ImageFilter

CELL, BIG = 64, 8
S = CELL * BIG
HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))


def pts(l):
    """Points from -1 to 1 across a cell, a little in from its edges."""
    return [((x * 0.76 + 1) * S / 2, (y * 0.76 + 1) * S / 2) for x, y in l]


def disc(d, x, y, r, fill=255):
    (a, b), (c, e) = pts([(x - r, y - r), (x + r, y + r)])
    d.ellipse((a, b, c, e), fill=fill)


def poly(d, l, fill=255):
    d.polygon(pts(l), fill=fill)


def box(d, a, b, c, e, fill=255):
    poly(d, [(a, b), (c, b), (c, e), (a, e)], fill)


def you(d):
    poly(d, [(0, -1), (0.74, 0.92), (0, 0.5), (-0.74, 0.92)])


def scav(d):
    # A head from above, and which way it looks.
    disc(d, 0, 0.22, 0.62)
    poly(d, [(0, -1), (0.52, -0.1), (-0.52, -0.1)])


def boss(d):
    star = []
    for k in range(10):
        r = 1.0 if k % 2 == 0 else 0.44
        a = k * math.pi / 5
        star.append((math.sin(a) * r, -math.cos(a) * r + 0.06))
    poly(d, star)


def home(d):
    poly(d, [(0, -0.95), (1, 0.0), (0.72, 0.0), (0.72, 0.86), (-0.72, 0.86), (-0.72, 0.0), (-1, 0.0)])
    box(d, -0.2, 0.28, 0.2, 0.86, 0)


def person(d):
    disc(d, 0, -0.42, 0.44)
    disc(d, 0, 0.84, 0.82)
    box(d, -1, 0.86, 1, 1.6, 0)


def task(d):
    poly(d, [(0, -1), (1, 0), (0, 1), (-1, 0)])
    box(d, -0.13, -0.52, 0.13, 0.12, 0)
    disc(d, 0, 0.42, 0.15, 0)


def drop(d):
    disc(d, 0, -0.12, 0.88)
    box(d, -1, -0.12, 1, 1, 0)
    for k in (-0.59, 0, 0.59):
        disc(d, k, -0.05, 0.27, 0)
    for x in (-0.82, 0.82):
        poly(d, [(x - 0.06, -0.14), (x + 0.06, -0.14), (0.08 * (1 if x > 0 else -1) + 0.05, 0.5), (0.08 * (1 if x > 0 else -1) - 0.05, 0.5)])
    box(d, -0.32, 0.42, 0.32, 0.98)


def flag(d):
    box(d, -0.62, -1, -0.4, 1)
    poly(d, [(-0.4, -0.95), (0.85, -0.45), (-0.4, 0.08)])


def camp(d):
    poly(d, [(0, -0.72), (1, 0.8), (-1, 0.8)])
    poly(d, [(0, 0.05), (0.38, 0.8), (-0.38, 0.8)], 0)


def shot(d):
    burst = []
    for k in range(16):
        r = 1.0 if k % 2 == 0 else 0.46
        a = k * math.pi / 8
        burst.append((math.sin(a) * r, -math.cos(a) * r))
    poly(d, burst)
    disc(d, 0, 0, 0.2, 0)


def up(d):
    poly(d, [(0, -0.55), (0.8, 0.35), (0.42, 0.62), (0, 0.14), (-0.42, 0.62), (-0.8, 0.35)])


def down(d):
    poly(d, [(0, 0.55), (0.8, -0.35), (0.42, -0.62), (0, -0.14), (-0.42, -0.62), (-0.8, -0.35)])


def shelter(d):
    disc(d, 0, -0.1, 0.8)
    box(d, -0.8, -0.1, 0.8, 0.86)
    disc(d, 0, 0.12, 0.42, 0)
    box(d, -0.42, 0.12, 0.42, 0.86, 0)


def ring(d):
    disc(d, 0, 0, 0.95)
    disc(d, 0, 0, 0.72, 0)


def dot(d):
    disc(d, 0, 0, 0.6)


def truck(d):
    # A pickup from the side: bed, cab, bonnet and two wheels.
    poly(d, [(-1.0, -0.12), (-0.22, -0.12), (-0.16, -0.62), (0.36, -0.62), (0.60, -0.12), (0.92, -0.04), (1.0, 0.12), (1.0, 0.46), (-1.0, 0.46)])
    poly(d, [(0.02, -0.46), (0.27, -0.46), (0.42, -0.12), (0.02, -0.12)], 0)
    for x in (-0.56, 0.58):
        disc(d, x, 0.44, 0.34, 0)
        disc(d, x, 0.44, 0.25)


def stall(d):
    """A market: a striped awning over a counter."""
    poly(d, [(-1.0, -0.22), (-0.74, -0.86), (0.74, -0.86), (1.0, -0.22)])
    for k in range(5):
        disc(d, -0.8 + k * 0.4, -0.2, 0.2)
    for x in (-0.56, 0.0, 0.56):
        box(d, x - 0.03, -0.86, x + 0.03, -0.24, 0)
    box(d, -0.86, 0.3, 0.86, 0.5)
    box(d, -0.74, -0.1, -0.6, 0.9)
    box(d, 0.6, -0.1, 0.74, 0.9)


def grave(d):
    """Where you were killed: a skull."""
    disc(d, 0, -0.24, 0.76)
    box(d, -0.44, 0.2, 0.44, 0.92)
    for x in (-0.33, 0.33):
        disc(d, x, -0.12, 0.24, 0)
    poly(d, [(0, 0.12), (0.13, 0.38), (-0.13, 0.38)], 0)
    for x in (-0.17, 0.17):
        box(d, x - 0.045, 0.56, x + 0.045, 0.95, 0)


ICONS = [you, scav, boss, home, person, task, drop, flag, camp, shot, up, down, shelter, ring, dot, truck, stall, grave]


def cell(f):
    m = Image.new("L", (S, S), 0)
    f(ImageDraw.Draw(m))
    # The dark edge: the shape grown by about four pixels of the finished square.
    small = m.resize((CELL * 2, CELL * 2), Image.BOX)
    edge = small.filter(ImageFilter.MaxFilter(9)).filter(ImageFilter.GaussianBlur(1.6))
    fill = small.resize((CELL, CELL), Image.BOX)
    edge = edge.resize((CELL, CELL), Image.BOX)
    out = Image.new("RGBA", (CELL, CELL))
    px = []
    for w, e in zip(fill.getdata(), edge.getdata()):
        a = max(w, int(e * 0.88))
        v = 0 if a == 0 else int(10 + (255 - 10) * w / max(a, 1))
        px.append((v, v, v, a))
    out.putdata(px)
    return out


def main():
    sheet = Image.new("RGBA", (CELL * 8, CELL * 8), (10, 10, 10, 0))
    for k, f in enumerate(ICONS):
        sheet.paste(cell(f), (k % 8 * CELL, k // 8 * CELL))
    sheet.save(os.path.join(HERE, "assets/icons/map.png"))


if __name__ == "__main__":
    main()
