"""tools/iron_ore.py <out>: rock with iron in it, from the mossy boulders' own pictures (Poly Haven's
`rock_moss_set_02`, CC0): the moss gone, the stone darker, rust-red bands through it and veins of
bright ore in those. Pack with `tex_pipeline pack --dir <out> --out <folder>`."""
import os
import sys

import numpy as np
from PIL import Image, ImageFilter

SIZE = 2048
SRC = "assets/models/rock_moss_set_02/"
dice = np.random.default_rng(26)


def cloud(cells):
    """Smooth lumps about 1/cells of the picture across, from -1 to 1 or so, meeting at the edges."""
    n = dice.standard_normal((cells, cells)).astype(np.float32)
    n = np.pad(n, 2, mode="wrap")
    big = Image.fromarray(n).resize(((cells + 4) * SIZE // cells,) * 2, Image.BICUBIC)
    m = 2 * SIZE // cells
    a = np.asarray(big)[m : m + SIZE, m : m + SIZE]
    return a / a.std()


def step(a, lo, hi):
    t = np.clip((a - lo) / (hi - lo), 0, 1)
    return t * t * (3 - 2 * t)


def main(out):
    load = lambda n: np.asarray(Image.open(SRC + n).convert("RGB").resize((SIZE, SIZE), Image.LANCZOS), np.float32) / 255
    diff, nor, arm = load("diff.jpg"), load("nor.jpg"), load("arm.jpg")
    # Moss reads as greener than it is red or blue.
    green = step(diff[..., 1] - np.maximum(diff[..., 0], diff[..., 2]) * 0.98, -0.01, 0.035)[..., None]
    light = diff.mean(2, keepdims=True)
    stone = light * np.array([0.92, 0.88, 0.86]) * 0.82
    base = diff * 0.72 * (1 - green) + stone * green
    warp = 0.6 * cloud(9) + 0.35 * cloud(24) + 0.16 * cloud(70)
    # Bands of red where the lumps cross zero, and thin veins down the middle of some of them.
    band = np.exp(-(((warp + 0.12 * cloud(120)) / 0.62) ** 2))
    band = step(band * (0.7 + 0.3 * step(cloud(30), -1, 1)) + 0.10 * cloud(170), 0.22, 0.85)
    wide = 0.05 + 0.10 * step(cloud(60), -0.4, 1.6)
    vein = np.exp(-(((warp + 0.09 * cloud(130) + 0.05 * cloud(330)) / wide) ** 2)) * step(cloud(40) + 0.4 * cloud(150), -0.1, 0.7)
    fleck = step(cloud(330) + 0.5 * cloud(120), 1.5, 2.1) * band
    ore = np.clip(0.9 * vein + 0.7 * fleck, 0, 1)[..., None]
    rust = np.clip(band * (0.86 + 0.14 * cloud(160)), 0, 1)[..., None]
    detail = np.clip(light / np.maximum(np.asarray(Image.fromarray((light[..., 0] * 255).astype(np.uint8)).filter(ImageFilter.GaussianBlur(14)), np.float32)[..., None] / 255, 0.06), 0.55, 1.6)
    tone = step(cloud(48), -1, 1)[..., None]
    red = np.array([0.235, 0.115, 0.078]) * (1 - tone) + np.array([0.37, 0.205, 0.115]) * tone
    metal = np.array([0.40, 0.385, 0.385])
    c = base * (1 - 0.84 * rust) + red * detail * 0.84 * rust
    c = c * (1 - ore) + metal * detail * ore
    rough = arm[..., 1:2] * (1 - ore) + (0.34 + 0.18 * tone) * ore
    to = out + "/models/iron_ore"
    os.makedirs(to, exist_ok=True)
    save = lambda a, n: Image.fromarray((np.clip(a, 0, 1) * 255).astype(np.uint8)).save(f"{to}/{n}.jpg", quality=88)
    save(c, "diff")
    # The ore stands a little proud of the stone.
    high = np.asarray(Image.fromarray((ore[..., 0] * 255).astype(np.uint8)).filter(ImageFilter.GaussianBlur(1.6)), np.float32) / 255
    xy = nor[..., :2] * 2 - 1
    xy[..., 0] -= (np.roll(high, -1, 1) - np.roll(high, 1, 1)) * 1.1
    xy[..., 1] += (np.roll(high, -1, 0) - np.roll(high, 1, 0)) * 1.1
    xy = np.clip(xy, -0.93, 0.93)
    z = np.sqrt(np.maximum(0.06, 1 - (xy**2).sum(2)))
    save(np.dstack([xy, z]) * 0.5 + 0.5, "nor")
    save(np.concatenate([arm[..., :1], rough, 0.92 * ore], 2), "arm")


if __name__ == "__main__":
    main(sys.argv[1])
