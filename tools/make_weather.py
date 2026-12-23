"""Weathering decals for the high street walls: soft rain streaks and rising ground dirt.

Writes assets/textures/weather/{streaks,base}.png: white RGB with the stain in alpha, tiling
along u. Everything is built from wide, smooth shapes (Gaussians, low sine terms) and blurred,
so there's no fine grain: the picture has to stay clear.

    python3 tools/make_weather.py
"""
import os

import numpy as np
from PIL import Image, ImageFilter

OUT = os.path.join(os.path.dirname(__file__), "..", "assets", "textures", "weather")
rng = np.random.default_rng(20)


def wrap_dist(u, c, n):
    d = np.abs(u - c)
    return np.minimum(d, n - d)


def save(alpha, name, blur):
    a = Image.fromarray((np.clip(alpha, 0, 1) * 255).astype(np.uint8), "L")
    # Blur with wrap-around in u by tiling three copies side by side.
    w = a.width
    big = Image.new("L", (w * 3, a.height))
    for i in range(3):
        big.paste(a, (i * w, 0))
    big = big.filter(ImageFilter.GaussianBlur(blur)).crop((w, 0, 2 * w, a.height))
    rgba = Image.merge("RGBA", [Image.new("L", big.size, 255)] * 3 + [big])
    rgba.save(os.path.join(OUT, name))


# Rain streaks hanging from a sill or coping (v = 0 at the top edge).
W, H = 128, 128
u = np.arange(W)[None, :].astype(np.float32)
v = (np.arange(H)[:, None].astype(np.float32) + 0.5) / H
a = 0.30 * np.clip(1.0 - v / 0.22, 0, 1) ** 2  # a darker lip right under the edge
for _ in range(11):
    c = rng.uniform(0, W)
    sigma = rng.uniform(4.0, 11.0)
    length = rng.uniform(0.35, 1.0)
    strength = rng.uniform(0.2, 0.55)
    across = np.exp(-(wrap_dist(u, c, W) ** 2) / (2 * sigma**2))
    down = np.clip(1.0 - v / length, 0, 1) ** 1.6
    a = a + strength * across * down
a = 0.62 * (1 - np.exp(-1.6 * a))  # soft saturation so overlaps don't go black
save(a, "streaks.png", 2.0)

# Dirt rising from the ground (v = 0 at the top, ground at the bottom), with a wavy edge.
W, H = 128, 64
u = np.arange(W)[None, :].astype(np.float32) / W
v = (np.arange(H)[:, None].astype(np.float32) + 0.5) / H
edge = 0.42 + 0.12 * np.sin(2 * np.pi * (2 * u + 0.13)) + 0.07 * np.sin(2 * np.pi * (5 * u + 0.6))
t = np.clip((v - (edge - 0.3)) / 0.55, 0, 1)
a = t * t * (3 - 2 * t)
# A few soft splash marks rising higher.
for _ in range(4):
    c = rng.uniform(0, 1) * W
    sigma = rng.uniform(5, 10)
    across = np.exp(-(wrap_dist(u * W, c, W) ** 2) / (2 * sigma**2))
    a = np.maximum(a, 0.5 * across * np.clip((v - 0.15) / 0.85, 0, 1))
save(0.5 * a, "base.png", 1.5)
print("wrote", os.listdir(OUT))
