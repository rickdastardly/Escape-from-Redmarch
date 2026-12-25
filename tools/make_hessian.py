"""tools/make_hessian.py <out>: the sacking that sandbags are sewn from, drawn from nothing.

A plain weave, half a metre to the tile: uneven threads that go over and under each other, thick
slubs, and the dirt that soaks in. Writes `textures/hessian/{diff,nor,arm}.jpg`, and the same cloth
clean and grey as `textures/canvas`, for tents and bedding: their colour comes from elsewhere, and
stains would show how often it repeats.
"""
import os
import sys

import numpy as np
from PIL import Image

N, THREADS = 1024, 128
rng = np.random.default_rng(7)


def noise(*waves):
    """Smooth noise that tiles, 0 to 1. `waves` is how fine it is each way, at a few sizes."""
    out = np.zeros((N, N), np.float32)
    fy = np.fft.fftfreq(N)[:, None] * N
    fx = np.fft.fftfreq(N)[None, :] * N
    for (wx, wy), much in waves:
        keep = np.exp(-((fx / wx) ** 2) - (fy / wy) ** 2)
        n = np.fft.ifft2(np.fft.fft2(rng.standard_normal((N, N))) * keep).real
        out += (n / n.std() * much).astype(np.float32)
    lo, hi = np.percentile(out, [1, 99])
    return np.clip((out - lo) / (hi - lo), 0, 1)


def main(out):
    y, x = np.mgrid[0:N, 0:N].astype(np.float32)
    # The threads wander a little, and each is thick in some places and thin in others.
    sway_x, sway_y = noise(((6, 24), 1)) - 0.5, noise(((24, 6), 1)) - 0.5
    u, v = x * THREADS / N + sway_x * 0.9, y * THREADS / N + sway_y * 0.9
    fat_x, fat_y = noise(((90, 9), 1)), noise(((9, 90), 1))
    warp = np.clip(1 - (np.abs(u % 1 - 0.5) * 2 / (0.72 + 0.4 * fat_x)) ** 2, 0, 1) ** 0.5
    weft = np.clip(1 - (np.abs(v % 1 - 0.5) * 2 / (0.72 + 0.4 * fat_y)) ** 2, 0, 1) ** 0.5
    over = np.sin(np.pi * u) * np.sin(np.pi * v)
    # Which of the two is on top swaps from one crossing to the next.
    side = np.where((np.floor(u) + np.floor(v)) % 2 == 0, 1.0, -1.0) * np.abs(over)
    high = np.maximum(warp * (0.6 + 0.4 * side), weft * (0.6 - 0.4 * side))
    lumps = noise(((5, 5), 1), ((14, 14), 0.5))
    fibre = noise(((300, 40), 1), ((40, 300), 1))

    def bumps(relief):
        dx = (np.roll(relief, -1, 1) - np.roll(relief, 1, 1)) * 0.55
        dy = (np.roll(relief, -1, 0) - np.roll(relief, 1, 0)) * 0.55
        n = np.dstack([-dx, dy, np.ones_like(dx)])
        return n / np.linalg.norm(n, axis=2, keepdims=True) * 127.5 + 127.5

    weave = high * 1.7 + fibre * 0.5
    thread = 0.86 + 0.28 * np.where(warp * (0.6 + 0.4 * side) > weft * (0.6 - 0.4 * side), fat_x, fat_y)
    soil, damp = noise(((3, 3), 1), ((9, 9), 0.6), ((40, 40), 0.25)), noise(((2, 4), 1), ((12, 12), 0.5))
    shade = (0.34 + 0.66 * high) * thread * (0.9 + 0.2 * fibre)
    colour = np.array([176, 150, 112], np.float32) * shade[..., None]
    mud = np.array([96, 80, 60], np.float32) * shade[..., None]
    k = (np.clip(soil - 0.45, 0, 1) * 1.1)[..., None]
    colour = colour * (1 - k) + mud * k
    colour *= (0.82 + 0.3 * damp)[..., None]

    arm = np.dstack([0.45 + 0.55 * high, 0.86 + 0.12 * (1 - damp), np.zeros_like(high)])
    clean = np.repeat((186 * (0.5 + 0.5 * high) * (0.7 + 0.3 * thread) * (0.92 + 0.16 * fibre))[..., None], 3, 2)
    for cloth, c, relief in (("hessian", colour, weave + lumps * 10), ("canvas", clean, weave)):
        to = f"{out}/textures/{cloth}"
        os.makedirs(to, exist_ok=True)
        for name, a in (("diff", c), ("nor", bumps(relief)), ("arm", arm * 255)):
            Image.fromarray(a.clip(0, 255).astype(np.uint8)).save(f"{to}/{name}.jpg", quality=93, subsampling=0)
        print(cloth, "average, linear:", (((c / 255) ** 2.2).mean((0, 1))).round(3))


if __name__ == "__main__":
    main(sys.argv[1])
