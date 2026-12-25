"""tools/sharpen_rocks.py <out>: the boulders' pictures at 4K, for tools/tex_pipeline to pack.

Poly Haven's rock sets are 2K for a dozen rocks, which goes soft when you stand next to a big one.
This doubles them and lays the fine grain of `textures/rock_boulder_dry` (CC0 as well) over the top.
Pack them with `tex_pipeline pack --dir <out> --out <folder>` and take the `diff` and `nor`.
"""
import os
import sys

import numpy as np
from PIL import Image, ImageFilter

GRAIN = "assets/textures/rock_boulder_dry/"
SIZE, TILE = 4096, 1024


def grain(name):
    """A tile of the grain, and the same tile blurred (as if it went on for ever)."""
    tile = Image.open(GRAIN + name).convert("RGB").resize((TILE, TILE), Image.LANCZOS)
    around = Image.new("RGB", (TILE * 3, TILE * 3))
    for x in range(3):
        for y in range(3):
            around.paste(tile, (x * TILE, y * TILE))
    soft = around.filter(ImageFilter.GaussianBlur(20)).crop((TILE, TILE, TILE * 2, TILE * 2))
    return np.asarray(tile, np.float32), np.asarray(soft, np.float32)


def doubled(path):
    return np.asarray(Image.open(path).convert("RGB").resize((SIZE, SIZE), Image.LANCZOS), np.uint8).copy()


def main(out):
    colour, soft = grain("diff.jpg")
    shade = colour.mean(2) / np.maximum(soft.mean(2), 8)
    shade = np.clip(shade / shade.mean(), 0.45, 1.7)[..., None]
    bumps, soft = grain("nor.jpg")
    lean = (bumps - soft)[..., :2] * 0.9
    for name in ("rock_moss_set_01", "rock_moss_set_02"):
        diff, nor = (doubled(f"assets/models/{name}/{p}.jpg") for p in ("diff", "nor"))
        for y in range(0, SIZE, TILE):
            for x in range(0, SIZE, TILE):
                at = np.s_[y : y + TILE, x : x + TILE]
                diff[at] = np.clip(diff[at] * shade, 0, 255)
                xy = np.clip((nor[at][..., :2] + lean) / 127.5 - 1, -0.95, 0.95)
                z = np.sqrt(np.maximum(0.05, 1 - (xy**2).sum(2)))
                nor[at] = (np.dstack([xy, z]) * 127.5 + 127.5).clip(0, 255)
        to = f"{out}/models/{name}"
        os.makedirs(to, exist_ok=True)
        Image.fromarray(diff).save(f"{to}/diff.jpg", quality=96, subsampling=0)
        Image.fromarray(nor).save(f"{to}/nor.jpg", quality=96, subsampling=0)
        # The packer wants the set whole, at one size.
        Image.open(f"assets/models/{name}/arm.jpg").resize((SIZE, SIZE)).save(f"{to}/arm.jpg", quality=90)


if __name__ == "__main__":
    main(sys.argv[1])
