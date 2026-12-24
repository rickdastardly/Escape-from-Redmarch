"""make_stag.py: the red stag that somebody painted on the doors of marked rooms, by hand, with a
wide brush and too much paint.

    python3 tools/make_stag.py            writes assets/textures/weather/stag.png
"""
import math
import os
import random

from PIL import Image, ImageChops, ImageDraw, ImageFilter

S = 1024
rng = random.Random(4)
HERE = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")


def stroke(d, pts, wide, thin=None):
    """A brush pulled through some points, wobbling, and thinning towards the end."""
    thin = wide if thin is None else thin
    n = 160
    for i in range(n):
        t = i / (n - 1) * (len(pts) - 1)
        k = min(int(t), len(pts) - 2)
        f = t - k
        p = [pts[max(0, k - 1)], pts[k], pts[k + 1], pts[min(len(pts) - 1, k + 2)]]
        at = [0.5 * (2 * p[1][a] + (p[2][a] - p[0][a]) * f + (2 * p[0][a] - 5 * p[1][a] + 4 * p[2][a] - p[3][a]) * f * f + (3 * p[1][a] - p[0][a] - 3 * p[2][a] + p[3][a]) * f**3) for a in (0, 1)]
        r = (wide + (thin - wide) * i / n) * (0.92 + 0.12 * math.sin(i * 0.31) + rng.uniform(-0.05, 0.05))
        d.ellipse([at[0] - r, at[1] - r, at[0] + r, at[1] + r], fill=255)


def main():
    ink = Image.new("L", (S, S), 0)
    d = ImageDraw.Draw(ink)
    c = S / 2
    for s in (-1, 1):
        m = lambda pts: [(c + s * x, y) for x, y in pts]
        # Half of the face, an ear, and an antler with its points.
        stroke(d, m([(4, 905), (62, 850), (92, 740), (126, 610), (112, 545)]), 21, 17)
        stroke(d, m([(118, 575), (190, 545), (262, 560), (212, 612), (132, 622)]), 15, 12)
        stroke(d, m([(66, 545), (112, 440), (228, 360), (330, 270), (348, 120)]), 24, 9)
        stroke(d, m([(150, 408), (168, 330), (142, 252)]), 17, 7)
        stroke(d, m([(246, 346), (262, 262), (230, 172)]), 16, 7)
        stroke(d, m([(300, 304), (382, 262), (432, 196)]), 14, 6)
        stroke(d, m([(66, 690), (92, 676)]), 17, 13)
    stroke(d, [(c - 70, 548), (c, 520), (c + 70, 548)], 20)
    d.polygon([(c - 44, 842), (c + 44, 842), (c + 18, 886), (c - 18, 886)], fill=255)
    # Where it ran.
    for x, y, long in [(c - 88, 760, 130), (c + 116, 640, 210), (c + 6, 905, 95), (c - 212, 372, 170), (c + 330, 290, 90)]:
        stroke(d, [(x, y), (x + rng.uniform(-3, 3), y + long * 0.6), (x, min(y + long, S - 12))], 7, 4)
    # Dry where the brush lifted: long streaks out of it, along the grain of the door.
    grain = Image.new("L", (S, S // 40))
    grain.putdata([rng.randint(0, 255) for _ in range(S * (S // 40))])
    grain = grain.resize((S, S), Image.BICUBIC).filter(ImageFilter.GaussianBlur(1.2)).point(lambda v: 255 if v > 74 else 120 + v)
    a = ImageChops.multiply(ink.filter(ImageFilter.GaussianBlur(1.6)), grain)
    out = Image.new("RGBA", (S, S), (116, 13, 10, 0))
    # Thicker, and darker, at the edges of a stroke.
    body = ink.filter(ImageFilter.GaussianBlur(9)).point(lambda v: min(255, int(v * 1.05)))
    out = Image.merge("RGBA", (body.point(lambda v: 84 + v * 62 // 255), body.point(lambda v: 6 + v * 12 // 255), body.point(lambda v: 6 + v * 8 // 255), a))
    out.resize((512, 512), Image.LANCZOS).save(os.path.join(HERE, "assets/textures/weather/stag.png"))


main()
