"""make_emblem.py: the game's badge, for the setup program, the icons and the website. A red dusk over
the ridge, the pines, and the road out.

    python3 tools/make_emblem.py            writes installer/art/{emblem.png,icon.png,icon.ico}
"""
import math
import os

from PIL import Image, ImageDraw

S = 2048
HERE = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")
GOLD, PALE, INK = (203, 160, 76), (240, 226, 196), (17, 17, 16)


def pine(d, x, foot, tall, colour):
    """Five skirts, each narrower than the one below."""
    d.rectangle([x - tall * 0.025, foot - tall * 0.1, x + tall * 0.025, foot + tall * 0.04], fill=colour)
    for i in range(5):
        low, high = foot - tall * (0.05 + i * 0.165), foot - tall * (0.05 + i * 0.165 + 0.31)
        half = tall * (0.235 - i * 0.04)
        d.polygon([(x - half, low), (x - half * 0.45, low - tall * 0.03), (x + half * 0.45, low - tall * 0.03), (x + half, low), (x, high)], fill=colour)


def scene():
    im = Image.new("RGB", (S, S), INK)
    d = ImageDraw.Draw(im)
    top, low = (58, 18, 16), (206, 84, 46)
    line = int(S * 0.62)
    for y in range(line + 1):
        t = (y / line) ** 1.5
        d.line([(0, y), (S, y)], fill=tuple(round(a + (b - a) * t) for a, b in zip(top, low)))
    d.ellipse([S * 0.355, S * 0.225, S * 0.645, S * 0.515], fill=(244, 206, 140))
    ridge = lambda pts, c: d.polygon([(x * S, y * S) for x, y in pts] + [(S, S), (0, S)], fill=c)
    ridge([(0, 0.52), (0.13, 0.42), (0.20, 0.47), (0.31, 0.36), (0.40, 0.45), (0.50, 0.49), (0.60, 0.43), (0.70, 0.35), (0.80, 0.45), (0.88, 0.41), (1, 0.51)], (112, 38, 30))
    ridge([(0, 0.62), (0.16, 0.555), (0.34, 0.60), (0.50, 0.585), (0.68, 0.605), (0.85, 0.55), (1, 0.61)], (60, 24, 21))
    ridge([(0, 0.70), (0.3, 0.655), (0.5, 0.645), (0.7, 0.655), (1, 0.70)], (27, 22, 19))
    # The road out: wide at your feet, bending once, gone at the ridge.
    left, right = [], []
    for i in range(61):
        t = i / 60
        y = 0.648 + (1.02 - 0.648) * t
        mid = 0.515 + 0.055 * math.sin(t * math.pi) - 0.015 * t
        half = 0.007 + 0.175 * t ** 1.55
        left.append(((mid - half) * S, y * S))
        right.append(((mid + half) * S, y * S))
    d.polygon(left + right[::-1], fill=PALE)
    for a, b in [(0.10, 0.17), (0.25, 0.36), (0.47, 0.64), (0.78, 1.0)]:
        pts = []
        for t, s in [(a, -1), (b, -1), (b, 1), (a, 1)]:
            mid = 0.515 + 0.055 * math.sin(t * math.pi) - 0.015 * t
            pts.append(((mid + s * (0.0012 + 0.013 * t ** 1.55)) * S, (0.648 + 0.372 * t) * S))
        d.polygon(pts, fill=(74, 40, 32))
    for x, foot, tall in [(0.245, 0.80, 0.46), (0.755, 0.80, 0.50), (0.13, 0.86, 0.36), (0.875, 0.86, 0.38)]:
        pine(d, x * S, foot * S, tall * S, INK)
    return im


def badge():
    """Round, with a gold rim and a dark one inside it."""
    art = scene()
    out = Image.new("RGBA", (S, S))
    ring = lambda r, c: ImageDraw.Draw(out).ellipse([S * (0.5 - r), S * (0.5 - r), S * (0.5 + r), S * (0.5 + r)], fill=c)
    ring(0.497, GOLD + (255,))
    ring(0.462, INK + (255,))
    m = Image.new("L", (S, S))
    ImageDraw.Draw(m).ellipse([S * 0.058, S * 0.058, S * 0.942, S * 0.942], fill=255)
    out.paste(art, (0, 0), m)
    return out


b = badge()
art = os.path.join(HERE, "installer", "art")
b.resize((512, 512), Image.LANCZOS).save(os.path.join(art, "emblem.png"))
b.resize((256, 256), Image.LANCZOS).save(os.path.join(art, "icon.png"))
sizes = [256, 128, 64, 48, 32, 24, 16]
b.resize((256, 256), Image.LANCZOS).save(os.path.join(art, "icon.ico"), sizes=[(s, s) for s in sizes])
