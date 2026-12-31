"""The marks a guild can paint on its wall, and the letters for its name.

    python3 tools/guild_marks.py assets/signs

marks.png is four across and four down, white on nothing. stencil.png is the letters from space
to DEL, sixteen across and eight down (the last two empty, to make it square), cut like a stencil: every one with a bridge through it.
"""
import math
import sys
from PIL import Image, ImageDraw, ImageFont, ImageChops

S = 1024  # drawn at four times the size
OUT = sys.argv[1]


def sheet():
    im = Image.new("L", (S, S), 0)
    return im, ImageDraw.Draw(im)


def P(*pts):
    """Points as shares of the square, from its middle, up being up."""
    return [(S * (0.5 + x), S * (0.5 - y)) for x, y in pts]


def ring(d, x, y, r, w, fill=255):
    c, k = S * (0.5 + x), S * (0.5 - y)
    d.ellipse([c - r * S, k - r * S, c + r * S, k + r * S], outline=fill, width=int(w * S))


def disc(d, x, y, r, fill=255, ry=None):
    c, k = S * (0.5 + x), S * (0.5 - y)
    ry = ry or r
    d.ellipse([c - r * S, k - ry * S, c + r * S, k + ry * S], fill=fill)


def line(d, a, b, w, fill=255):
    (x0, y0), (x1, y1) = a, b
    n = math.hypot(x1 - x0, y1 - y0) or 1
    ox, oy = -(y1 - y0) / n * w / 2, (x1 - x0) / n * w / 2
    d.polygon(P((x0 + ox, y0 + oy), (x1 + ox, y1 + oy), (x1 - ox, y1 - oy), (x0 - ox, y0 - oy)), fill=fill)


def path(d, pts, w, fill=255):
    for a, b in zip(pts, pts[1:]):
        line(d, a, b, w, fill)
        disc(d, *b, w / 2, fill)
    disc(d, *pts[0], w / 2, fill)


def star():
    im, d = sheet()
    pts = [(math.sin(i * math.pi / 5) * (0.4 if i % 2 == 0 else 0.165), math.cos(i * math.pi / 5) * (0.4 if i % 2 == 0 else 0.165)) for i in range(10)]
    d.polygon(P(*pts), fill=255)
    return im


def anchor():
    im, d = sheet()
    ring(d, 0, 0.3, 0.085, 0.045)
    line(d, (0, 0.24), (0, -0.36), 0.07)
    line(d, (-0.17, 0.13), (0.17, 0.13), 0.06)
    arc = [(math.sin(a) * 0.31, -0.05 - math.cos(a) * 0.31) for a in [i * math.pi / 40 - math.pi / 2 * 0.86 for i in range(0, 69)] if a <= math.pi / 2 * 0.86]
    path(d, arc, 0.065)
    for s in (-1, 1):
        d.polygon(P((s * 0.41, -0.15), (s * 0.325, 0.06), (s * 0.19, -0.11)), fill=255)
    return im


def tools():
    im, d = sheet()
    # A hammer and a rifle's bayonet, crossed.
    line(d, (-0.3, -0.34), (0.2, 0.24), 0.07)
    d.polygon(P((0.06, 0.33), (0.18, 0.42), (0.4, 0.17), (0.3, 0.07)), fill=255)
    line(d, (0.3, -0.34), (-0.08, 0.1), 0.085)
    line(d, (0.02, 0.09), (-0.16, -0.05), 0.045)
    d.polygon(P((-0.03, 0.12), (-0.12, 0.04), (-0.38, 0.42)), fill=255)
    return im


def tower():
    im, d = sheet()
    d.polygon(P((-0.19, -0.38), (0.19, -0.38), (0.15, 0.1), (-0.15, 0.1)), fill=255)
    d.polygon(P((-0.24, 0.12), (0.24, 0.12), (0.24, 0.26), (-0.24, 0.26)), fill=255)
    for x in (-0.24, -0.06, 0.12):
        d.polygon(P((x, 0.25), (x + 0.12, 0.25), (x + 0.12, 0.38), (x, 0.38)), fill=255)
    d.polygon(P((-0.07, -0.39), (0.07, -0.39), (0.07, -0.2), (-0.07, -0.2)), fill=0)
    disc(d, 0, -0.2, 0.07, 0)
    line(d, (0, -0.07), (0, 0.05), 0.045, 0)
    return im


def bolt():
    im, d = sheet()
    d.polygon(P((0.1, 0.42), (-0.22, -0.03), (-0.03, -0.03), (-0.12, -0.42), (0.23, 0.09), (0.03, 0.09)), fill=255)
    return im


def skull():
    im, d = sheet()
    disc(d, 0, 0.1, 0.29, 255, 0.27)
    d.rounded_rectangle([S * 0.34, S * 0.55, S * 0.66, S * 0.84], 40, fill=255)
    for s in (-1, 1):
        disc(d, s * 0.115, 0.06, 0.082, 0)
    d.polygon(P((0, -0.02), (-0.045, -0.12), (0.045, -0.12)), fill=0)
    for x in (-0.08, 0, 0.08):
        line(d, (x, -0.2), (x, -0.345), 0.022, 0)
    return im


def key():
    im, d = sheet()
    ring(d, 0, 0.23, 0.17, 0.07)
    line(d, (0, 0.07), (0, -0.4), 0.07)
    line(d, (0, -0.365), (0.17, -0.365), 0.07)
    line(d, (0, -0.23), (0.13, -0.23), 0.07)
    return im


def flame():
    im, d = sheet()
    def smooth(pts, n=12):
        r = []
        k = len(pts)
        for i in range(k):
            a, b, c, e = (pts[(i + o) % k] for o in (-1, 0, 1, 2))
            for t in (q / n for q in range(n)):
                r.append(tuple(0.5 * (2 * b[m] + (c[m] - a[m]) * t + (2 * a[m] - 5 * b[m] + 4 * c[m] - e[m]) * t * t + (3 * b[m] - a[m] - 3 * c[m] + e[m]) * t ** 3) for m in (0, 1)))
        return r
    out = [(0.02, 0.43), (0.05, 0.3), (0.13, 0.19), (0.2, 0.1), (0.215, 0.2), (0.29, 0.02), (0.27, -0.18), (0.16, -0.34), (0, -0.4), (-0.16, -0.34), (-0.27, -0.18), (-0.26, 0.02), (-0.17, 0.16), (-0.13, 0.07), (-0.07, 0.24)]
    d.polygon(P(*smooth(out)), fill=255)
    d.polygon(P(*smooth([(0.01, 0.06), (0.06, -0.05), (0.13, -0.17), (0.09, -0.29), (0, -0.33), (-0.09, -0.29), (-0.12, -0.17), (-0.05, -0.06)])), fill=0)
    return im


def eye():
    im, d = sheet()
    top = [(x / 40 * 0.42, 0.24 * (1 - (x / 40) ** 2)) for x in range(-40, 41)]
    d.polygon(P(*top, *[(-x, -y) for x, y in top]), fill=255)
    disc(d, 0, 0, 0.165, 0)
    disc(d, 0, 0, 0.115)
    disc(d, 0.035, 0.04, 0.035, 0)
    return im


def antlers():
    im, d = sheet()
    for s in (-1, 1):
        path(d, [(s * x, y) for x, y in [(0.05, -0.12), (0.13, 0.02), (0.27, 0.1), (0.34, 0.24), (0.31, 0.4)]], 0.05)
        path(d, [(s * x, y) for x, y in [(0.13, 0.02), (0.11, 0.16), (0.15, 0.27)]], 0.042)
        path(d, [(s * x, y) for x, y in [(0.27, 0.1), (0.22, 0.23), (0.23, 0.34)]], 0.04)
        path(d, [(s * x, y) for x, y in [(0.3, 0.14), (0.41, 0.2), (0.43, 0.3)]], 0.036)
        d.polygon(P((s * 0.07, -0.11), (s * 0.23, -0.05), (s * 0.12, -0.17)), fill=255)
    d.polygon(P((-0.1, -0.08), (0.1, -0.08), (0.08, -0.26), (0.045, -0.4), (-0.045, -0.4), (-0.08, -0.26)), fill=255)
    return im


def tree():
    im, d = sheet()
    for y, w in ((-0.22, 0.29), (-0.04, 0.235), (0.13, 0.175)):
        d.polygon(P((-w, y), (w, y), (0, y + 0.29)), fill=255)
    line(d, (0, -0.2), (0, -0.4), 0.075)
    return im


def wheel():
    im, d = sheet()
    for i in range(8):
        a = i * math.pi / 4
        line(d, (0, 0), (math.sin(a) * 0.42, math.cos(a) * 0.42), 0.1)
    disc(d, 0, 0, 0.33)
    disc(d, 0, 0, 0.235, 0)
    for i in range(4):
        a = i * math.pi / 4
        line(d, (-math.sin(a) * 0.26, -math.cos(a) * 0.26), (math.sin(a) * 0.26, math.cos(a) * 0.26), 0.045)
    disc(d, 0, 0, 0.085)
    disc(d, 0, 0, 0.038, 0)
    return im


def crow():
    im, d = sheet()
    d.polygon(P((-0.44, 0.17), (-0.3, 0.25), (-0.2, 0.27), (-0.1, 0.22), (-0.03, 0.12), (0.12, 0.02), (0.42, -0.2), (0.2, -0.16), (0.3, -0.26), (0.06, -0.2), (-0.06, -0.21), (-0.2, -0.1), (-0.27, 0.05), (-0.28, 0.14)), fill=255)
    disc(d, -0.215, 0.195, 0.022, 0)
    line(d, (0.0, -0.18), (-0.03, -0.37), 0.03)
    line(d, (0.07, -0.18), (0.06, -0.37), 0.03)
    line(d, (-0.13, -0.37), (0.16, -0.37), 0.03)
    return im


def shield():
    im, d = sheet()
    outline = [(-0.31, 0.36), (0.31, 0.36), (0.31, 0.02), (0.24, -0.17), (0.12, -0.31), (0, -0.41), (-0.12, -0.31), (-0.24, -0.17), (-0.31, 0.02)]
    d.polygon(P(*outline), fill=255)
    d.polygon(P(*[(x * 0.8, y * 0.8) for x, y in outline]), fill=0)
    bar = Image.new("L", (S, S), 0)
    ImageDraw.Draw(bar).polygon(P((-0.31, 0.02), (-0.31, -0.13), (0, 0.13), (0.31, -0.13), (0.31, 0.02), (0, 0.28)), fill=255)
    inside = Image.new("L", (S, S), 0)
    ImageDraw.Draw(inside).polygon(P(*outline), fill=255)
    return ImageChops.lighter(im, ImageChops.multiply(bar, inside))


def target():
    im, d = sheet()
    ring(d, 0, 0, 0.3, 0.055)
    for a in range(4):
        x, y = [(0, 1), (1, 0), (0, -1), (-1, 0)][a]
        line(d, (x * 0.13, y * 0.13), (x * 0.43, y * 0.43), 0.045)
    disc(d, 0, 0, 0.04)
    return im


def spade():
    im, d = sheet()
    disc(d, -0.155, -0.06, 0.165)
    disc(d, 0.155, -0.06, 0.165)
    d.polygon(P((-0.305, 0.005), (0, 0.41), (0.305, 0.005), (0.1, -0.12), (-0.1, -0.12)), fill=255)
    d.polygon(P((-0.03, -0.05), (0.03, -0.05), (0.13, -0.38), (-0.13, -0.38)), fill=255)
    return im


ALL = [star, antlers, crow, skull, anchor, tools, tower, key, bolt, flame, eye, tree, wheel, shield, target, spade]
marks = Image.new("RGBA", (1024, 1024), (255, 255, 255, 0))
for i, f in enumerate(ALL):
    a = f().resize((256, 256), Image.LANCZOS)
    cell = Image.new("RGBA", (256, 256), (255, 255, 255, 0))
    cell.putalpha(a)
    marks.paste(cell, (i % 4 * 256, i // 4 * 256))
marks.save(f"{OUT}/marks.png", optimize=True)

W, H = 64, 128
face = ImageFont.truetype(sys.argv[2], 420)
letters = Image.new("RGBA", (W * 16, H * 8), (255, 255, 255, 0))
for k in range(95):
    c = chr(32 + k)
    big = Image.new("L", (W * 4, H * 4), 0)
    d = ImageDraw.Draw(big)
    d.text((W * 2, H * 3.35), c, font=face, fill=255, anchor="ms")
    box = big.getbbox()
    if box and box[2] - box[0] > W * 4 * 0.94:
        # (Squeezed, so it stays in its own square.)
        g = big.crop(box).resize((int(W * 4 * 0.94), box[3] - box[1]), Image.LANCZOS)
        big = Image.new("L", big.size, 0)
        big.paste(g, (int(W * 4 * 0.03), box[1]))
    if c.upper() in "ABDOPQR0469GCSU8&":
        ImageDraw.Draw(big).rectangle([W * 2 - 9, 0, W * 2 + 9, H * 4], fill=0)
    cell = Image.new("RGBA", (W, H), (255, 255, 255, 0))
    cell.putalpha(big.resize((W, H), Image.LANCZOS))
    letters.paste(cell, (k % 16 * W, k // 16 * H))
letters.save(f"{OUT}/stencil.png", optimize=True)
