"""Window glass that nobody has washed: assets/textures/weather/glass.png (1024 x 1024), four panes of
512. Two are only dirty, one is cracked and one has been put through. Alpha is how much of what's
behind is hidden. Everything's drawn with wide, soft strokes, never grain.

    python3 tools/make_glass.py
"""
import math
import os
import random

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

OUT = os.path.join(os.path.dirname(__file__), "..", "assets", "textures", "weather", "glass.png")
N = 512
rng = random.Random(4)


def soft(draw, blur):
    im = Image.new("L", (N, N), 0)
    draw(ImageDraw.Draw(im))
    return np.asarray(im.filter(ImageFilter.GaussianBlur(blur)), np.float32) / 255


def pane(kind):
    y, x = np.mgrid[0:N, 0:N].astype(np.float32) / N
    edge = np.minimum(np.minimum(x, 1 - x), np.minimum(y, 1 - y))
    # Muck in the corners and along the putty, thickest at the foot.
    dirt = 0.55 * np.exp(-edge / 0.035) + 0.35 * np.exp(-(1 - y) / 0.10)
    corner = np.hypot(np.minimum(x, 1 - x), np.minimum(y, 1 - y))
    dirt += 0.35 * np.exp(-((corner / 0.17) ** 2))

    def runs(d):
        for _ in range(26):
            at, top = rng.uniform(0, N), rng.uniform(-60, N * 0.5)
            d.line([(at, top), (at + rng.uniform(-6, 6), top + rng.uniform(80, 420))], fill=rng.randint(40, 120), width=rng.randint(4, 16))

    def wiped(d):
        for _ in range(3):
            cx, cy, r = rng.uniform(100, 400), rng.uniform(140, 380), rng.uniform(60, 140)
            d.arc([cx - r, cy - r, cx + r, cy + r], rng.uniform(0, 180), rng.uniform(200, 340), fill=150, width=34)

    dirt += 0.30 * soft(runs, 5) + 0.12 * soft(wiped, 12)
    rgb = np.empty((N, N, 3), np.float32)
    rgb[:] = (0.44, 0.42, 0.36)
    # Clean glass has a cold green to it.
    clear = np.clip(1 - dirt * 2.4, 0, 1)[..., None]
    rgb = rgb * (1 - clear) + np.array([0.38, 0.47, 0.46]) * clear
    alpha = np.clip(0.13 + dirt, 0, 0.8)
    if kind >= 2:
        cx, cy = (0.38, 0.42) if kind == 2 else (0.58, 0.46)
        spokes = []
        lines = Image.new("L", (N * 2, N * 2), 0)
        d = ImageDraw.Draw(lines)
        many = 9 if kind == 2 else 15
        for k in range(many):
            a = math.tau * (k + rng.uniform(-0.3, 0.3)) / many
            p, r, pts = (cx * N * 2, cy * N * 2), 0, []
            long = rng.uniform(280, 1100)
            while r < long:
                pts.append(p)
                step = rng.uniform(50, 120)
                a += rng.uniform(-0.12, 0.12)
                p = (p[0] + math.cos(a) * step, p[1] + math.sin(a) * step)
                r += step
            spokes.append(pts)
            d.line(pts, fill=230, width=4)
        # Rings from one crack to the next.
        for ring in (1, 2) if kind == 2 else (1, 2, 3):
            for a, b in zip(spokes, spokes[1:] + spokes[:1]):
                if len(a) > ring and len(b) > ring and rng.random() < 0.7:
                    d.line([a[ring], b[ring]], fill=190, width=3)
        crack = np.asarray(lines.resize((N, N), Image.LANCZOS), np.float32) / 255
        rgb = rgb * (1 - crack[..., None]) + np.array([0.78, 0.84, 0.82]) * crack[..., None]
        alpha = np.maximum(alpha, crack * 0.75)
        if kind == 3:
            hole = Image.new("L", (N * 2, N * 2), 0)
            pts = []
            for k in range(26):
                a, r = math.tau * k / 26, (rng.uniform(150, 215) if k % 2 else rng.uniform(210, 330))
                pts.append((cx * N * 2 + math.cos(a) * r, cy * N * 2 + math.sin(a) * r * 1.15))
            ImageDraw.Draw(hole).polygon(pts, fill=255)
            rim = np.asarray(hole.filter(ImageFilter.MaxFilter(9)).resize((N, N), Image.LANCZOS), np.float32) / 255
            gone = np.asarray(hole.resize((N, N), Image.LANCZOS), np.float32) / 255
            bright = np.clip(rim - gone, 0, 1)
            rgb = rgb * (1 - bright[..., None]) + np.array([0.7, 0.8, 0.78]) * bright[..., None]
            alpha = np.maximum(alpha, bright * 0.7) * (1 - gone)
    return np.dstack([rgb, alpha])


sheet = np.vstack([np.hstack([pane(0), pane(1)]), np.hstack([pane(2), pane(3)])])
Image.fromarray((np.clip(sheet, 0, 1) * 255 + 0.5).astype(np.uint8), "RGBA").save(OUT)
print(os.path.getsize(OUT))
