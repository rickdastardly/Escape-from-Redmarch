"""hatchet_steel.py <original folder> <out folder>: gives the scanned hatchet's plain grey steel a
dark finish, worn along its edges, with a bright ground cutting edge. (The scan is Poly Haven's
`hatchet`, CC0.) Run it on the original diff.jpg and arm.jpg."""
import sys
import numpy as np
from PIL import Image, ImageDraw, ImageFilter

src, out = sys.argv[1:3]
diff = np.asarray(Image.open(src + "/diff.jpg").convert("RGB")).astype(np.float32)
arm = np.asarray(Image.open(src + "/arm.jpg").convert("RGB")).astype(np.float32)
h, w = diff.shape[:2]
soft = lambda a, r: np.asarray(Image.fromarray(np.clip(a, 0, 255).astype(np.uint8)).filter(ImageFilter.GaussianBlur(r))).astype(np.float32)
steel = soft((arm[..., 2] > 128) * 255, 1.2) / 255
light = diff.mean(2)
rng = np.random.default_rng(4)
def clouds(n):
    """Smooth patches n across, 0 to 1."""
    im = Image.fromarray((rng.random((n, n)) * 255).astype(np.uint8)).resize((w, h), Image.BICUBIC)
    a = np.asarray(im).astype(np.float32); return (a - a.min()) / (a.max() - a.min())
patch = 0.65 * clouds(7) + 0.35 * clouds(19)

# The two sides of the head: the cutting edge runs down the left of one and along the top of the
# other. How far each point is from it, in pixels.
y, x = np.mgrid[0:h, 0:w].astype(np.float32)
def edge_distance(box, across):
    """From the first steel met going across (x or y) inside the box."""
    l, t, r, b = [int(v * w / 600) for v in box]
    d = np.full((h, w), 1e4, np.float32); m = (arm[t:b, l:r, 2] > 128) & (arm[t:b, l:r, 0] > 100)  # (the empty space is metal too, but unlit)
    n = m.shape[1] if across == "x" else m.shape[0]
    first = np.where(m.any(1 if across == "x" else 0), m.argmax(1 if across == "x" else 0), n).astype(np.float32)
    k = np.ones(31) / 31; first = np.convolve(np.pad(first, 15, "edge"), k, "valid")
    at = np.arange(n, dtype=np.float32)
    d[t:b, l:r] = at[None, :] - first[:, None] if across == "x" else at[:, None] - first[None, :]
    # (Just outside the edge counts too, or the dark would bleed in when the picture is shrunk.)
    d[t:b, l:r][~m & (d[t:b, l:r] > 0)] = 1e4
    return d
near = np.minimum(edge_distance((0, 415, 270, 598), "x"), edge_distance((212, 326, 396, 590), "y"))
wide = 52 + 14 * (clouds(9) - 0.5)
ground = np.clip((wide - near) / 5, 0, 1) * (near < 1e3)

# Where the scan has lighter rims, the finish has rubbed off. Smoothed, or its grain would show
# as speckles.
rim = np.clip((soft(light, 3) - soft(light, 16) - 4) / 14, 0, 1)
worn = np.clip(rim * 0.9 + np.clip((patch - 0.66) * 3.2, 0, 1) * 0.35, 0, 1)
im = Image.new("L", (w, h), 0); dr = ImageDraw.Draw(im)
for _ in range(46):
    cx, cy = rng.random(2) * (w, h); a = rng.normal(0.5, 0.5); L = rng.uniform(25, 130)
    dr.line((cx, cy, cx + np.cos(a) * L, cy + np.sin(a) * L), fill=int(rng.uniform(50, 150)), width=1)
scratch = soft(np.asarray(im).astype(np.float32), 0.7) / 255

dark = np.float32([80, 81, 85]) * (0.86 + 0.28 * patch[..., None])
bare = np.float32([150, 149, 146]) * (0.93 + 0.12 * patch[..., None])
bright = np.float32([176, 176, 174]) * (0.95 + 0.08 * patch[..., None])
show = np.clip(worn + scratch * 0.8, 0, 1)[..., None]
metal = dark * (1 - show) + bare * show
rust = np.clip((0.36 - patch) * 3.0, 0, 1)[..., None] * 0.45 * (1 - ground[..., None])
metal = metal * (1 - rust) + np.float32([92, 62, 42]) * rust
metal = metal * (1 - ground[..., None]) + bright * ground[..., None]
diff = diff * (1 - steel[..., None]) + metal * steel[..., None]
rough = np.clip(134 - 44 * show[..., 0] + 60 * rust[..., 0], 0, 255) * (1 - ground) + 74 * ground
arm[..., 1] = arm[..., 1] * (1 - steel) + rough * steel
arm[..., 2] = arm[..., 2] * (1 - steel * rust[..., 0] * 0.8)
Image.fromarray(np.clip(diff, 0, 255).astype(np.uint8)).save(out + "/diff.jpg", quality=93)
Image.fromarray(np.clip(arm, 0, 255).astype(np.uint8)).save(out + "/arm.jpg", quality=93)
