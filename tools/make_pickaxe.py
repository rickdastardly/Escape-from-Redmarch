"""tools/make_pickaxe.py <out>: a miner's pick, forged head on an ash handle, made from nothing but
sums. Writes assets/models/miners_pick (model.gltf, model.bin) and its pictures to <out>/models/
miners_pick; pack those with `tex_pipeline pack --dir <out> --out <folder>`.

In the game's own space for things in your hands: metres, handle up +y with the fist at y = 0, the
point towards -z and the chisel towards +z. The handle is as thick where it's held as the scanned
one the arms were posed on.
"""
import json
import os
import sys

import numpy as np
from PIL import Image, ImageDraw, ImageFilter, ImageFont

NAME = "miners_pick"
W, H = 2048, 1024
dice = np.random.default_rng(5)
# Where each part is in the picture: x, y, wide, high (pixels).
HANDLE, HEAD, EYE, ENDS = (0, 0, W, 256), (0, 264, W, 480), (0, 752, 1024, 264), (1040, 752, 1000, 264)


# --- the shape ----------------------------------------------------------------------------------

pos, nrm, uvs, idx = [], [], [], []


def squircle(n, k):
    """Once round a rounded square, and how sharp a corner each step is on (0 to 1)."""
    a = np.arange(k + 1) / k * 2 * np.pi
    c, s = np.cos(a), np.sin(a)
    r = (np.abs(c) ** n + np.abs(s) ** n) ** (-1 / n)
    return np.stack([c * r, s * r], 1)


def loft(rings, box, flip=False):
    """Skin over a row of rings (each m x 3, the last point on the first)."""
    r = np.asarray(rings, np.float64)
    n, m = r.shape[:2]
    along = np.gradient(r, axis=0)
    closed = np.concatenate([r[:, -2:-1], r, r[:, 1:2]], 1)
    around = closed[:, 2:] - closed[:, :-2]
    k = np.cross(around, along)
    # A ring that's shrunk to nothing has the normals of the one before.
    size = np.linalg.norm(k, axis=2, keepdims=True)
    k = np.where(size > 1e-12, k / np.maximum(size, 1e-12), 0)
    if flip:
        k = -k
    d = np.r_[0, np.cumsum(np.linalg.norm(np.diff(r.mean(1), axis=0), axis=1))]
    d = d / d[-1]
    x, y, w, h = box
    first = sum(len(p) for p in pos)
    u, v = np.meshgrid((y + 3 + (h - 6) * np.arange(m) / (m - 1)) / H, (x + 3 + (w - 6) * d) / W)
    pos.append(r.reshape(-1, 3))
    nrm.append(k.reshape(-1, 3))
    uvs.append(np.stack([v, u], 2).reshape(-1, 2))
    for i in range(n - 1):
        for j in range(m - 1):
            a, b, c, e = first + i * m + j, first + i * m + j + 1, first + (i + 1) * m + j + 1, first + (i + 1) * m + j
            idx.extend([a, e, c, a, c, b] if flip else [a, b, c, a, c, e])


def cap(ring, normal, box, flip=False):
    ring = np.asarray(ring)[:-1]
    c = ring.mean(0)
    first = sum(len(p) for p in pos)
    n = np.asarray(normal, float)
    p = np.vstack([c, ring])
    side = [i for i in range(3) if abs(n[i]) < 0.5]
    q = (p - c)[:, side]
    q = q / np.abs(q).max()
    x, y, w, h = box
    pos.append(p)
    nrm.append(np.repeat(n[None], len(p), 0))
    uvs.append(np.stack([(x + w / 2 + q[:, 0] * h * 0.46) / W, (y + h / 2 + q[:, 1] * h * 0.46) / H], 1))
    for i in range(len(ring)):
        t = [first, first + 1 + i, first + 1 + (i + 1) % len(ring)]
        idx.extend(t[::-1] if flip else t)


def handle_ring(y, grow=0.0):
    t = np.clip((y + 0.08) / 0.68, 0, 1)
    c = squircle(2.3, 28)
    a, b = 0.0111 + 0.0022 * t, 0.0162 + 0.0062 * t
    # A knob at the foot, so it can't slide out of your hand.
    foot = np.exp(-(((y + 0.066) / 0.02) ** 2)) * 0.0022
    return np.stack([-0.003 + 0.0092 * t + c[:, 0] * (a + grow + foot), np.full(len(c), y), 0.0006 + 0.0006 * t + c[:, 1] * (b + grow + foot)], 1)


TOP = 0.655
ys = np.r_[np.linspace(-0.0795, -0.04, 9), np.linspace(-0.03, TOP, 44)]
rings = [handle_ring(-0.0815) * [0.86, 1, 0.86]] + [handle_ring(y) for y in ys]
loft(rings, HANDLE, flip=False)
cap(rings[0], (0, -1, 0), (1040, 752, 330, 264), flip=False)
cap(rings[-1], (0, 1, 0), (1040, 752, 330, 264), flip=True)
# Two iron wedges driven into the top of it.
MID = np.array([0.0062, 0.0, 0.0012])


def smooth(x, pts):
    """Through these points without a corner."""
    xs, vs = zip(*pts)
    fine = np.interp(np.linspace(xs[0], xs[-1], 400), xs, vs)
    k = np.exp(-(np.linspace(-2.2, 2.2, 31) ** 2))
    soft = np.convolve(np.pad(fine, 15, mode="edge"), k / k.sum(), "valid")
    return np.interp(x, np.linspace(xs[0], xs[-1], 400), soft)


TIP, BIT = -0.222, 0.205
zs = np.r_[TIP, TIP + 0.0025, np.linspace(TIP + 0.008, -0.03, 26), np.linspace(-0.02, 0.02, 5), np.linspace(0.03, BIT - 0.004, 26), BIT]
HEAD_Y = 0.616
sect = squircle(5.0, 32)
rings = []
for z in zs:
    high = smooth(z, [(TIP, 0.0022), (-0.17, 0.0066), (-0.05, 0.0150), (0, 0.0185), (0.05, 0.0150), (0.15, 0.0062), (BIT, 0.0011)])
    wide = smooth(z, [(TIP, 0.0018), (-0.17, 0.0062), (-0.05, 0.0125), (0, 0.0165), (0.05, 0.0125), (0.13, 0.0150), (BIT, 0.0235)])
    if z == TIP:
        high = wide = 0.0004
    drop = 0.95 * z * z
    lean = 2 * 0.95 * z
    c = np.array([MID[0], HEAD_Y - drop, z + MID[2]])
    up = np.array([0, 1, lean]) / np.hypot(1, lean)
    rings.append(c + np.outer(sect[:, 0] * wide, [1, 0, 0]) + np.outer(sect[:, 1] * high, up))
loft(rings, HEAD, flip=True)
cap(rings[-1], (0, 0, 1), (1390, 752, 200, 264), flip=False)
# The eye: a collar round the handle, lipped top and bottom.
sect = squircle(3.2, 32)
rings = []
for y, a, b in [(0.5735, 0.0158, 0.0252), (0.5735, 0.0205, 0.0300), (0.5760, 0.0222, 0.0318), (0.582, 0.0226, 0.0322), (0.588, 0.0212, 0.0310), (0.600, 0.0214, 0.0325), (0.616, 0.0220, 0.0345), (0.632, 0.0214, 0.0325), (0.641, 0.0212, 0.0310), (0.6455, 0.0218, 0.0314), (0.6490, 0.0206, 0.0302), (0.6490, 0.0150, 0.0246)]:
    rings.append(MID + np.stack([sect[:, 0] * a, np.full(len(sect), y), sect[:, 1] * b], 1))
loft(rings, EYE, flip=False)
box = squircle(9.0, 16)
for z, w in [(-0.006, 0.0095), (0.0085, 0.0085)]:
    ring = lambda y, g: MID + np.stack([box[:, 0] * (w + g), np.full(len(box), y), z + box[:, 1] * (0.0016 + g)], 1)
    loft([ring(TOP - 0.003, 0), ring(TOP + 0.0018, 0), ring(TOP + 0.0024, -0.0006)], (1600, 752, 200, 264))
    cap(ring(TOP + 0.0024, -0.0006), (0, 1, 0), (1600, 752, 200, 264), flip=True)

P, N, T, I = np.vstack(pos).astype(np.float32), np.vstack(nrm).astype(np.float32), np.vstack(uvs).astype(np.float32), np.array(idx, np.uint32)
# Whichever way round each part came out, its faces agree with its normals.
tri = I.reshape(-1, 3)
face = np.cross(P[tri[:, 1]] - P[tri[:, 0]], P[tri[:, 2]] - P[tri[:, 0]])
bad = (face * N[tri].sum(1)).sum(1) < 0
tri[bad] = tri[bad][:, ::-1]
tri = tri[np.linalg.norm(face, axis=1) > 1e-13]
# And its normals point outwards: away from the middle line of whatever it's part of.
start = 0
for p in pos:
    n = len(p)
    c = P[start : start + n]
    ring = c - c.mean(0)
    if (ring * N[start : start + n]).sum() < 0:
        N[start : start + n] *= -1
        own = (tri[:, 0] >= start) & (tri[:, 0] < start + n)
        tri[own] = tri[own][:, ::-1]
    start += n
I = tri.reshape(-1).astype(np.uint16)
to = f"assets/models/{NAME}"
os.makedirs(to, exist_ok=True)
blob = P.tobytes() + N.tobytes() + T.tobytes() + I.tobytes()
n = len(P)
views, at = [], 0
for size, target in [(n * 12, 34962), (n * 12, 34962), (n * 8, 34962), (len(I) * 2, 34963)]:
    views.append({"buffer": 0, "byteLength": size, "byteOffset": at, "target": target})
    at += size
gltf = {
    "asset": {"version": "2.0", "generator": "tools/make_pickaxe.py"},
    "scene": 0,
    "scenes": [{"nodes": [0]}],
    "nodes": [{"mesh": 0, "name": NAME}],
    "materials": [{"name": NAME}],
    "meshes": [{"name": NAME, "primitives": [{"attributes": {"POSITION": 0, "NORMAL": 1, "TEXCOORD_0": 2}, "indices": 3, "material": 0}]}],
    "accessors": [
        {"bufferView": 0, "componentType": 5126, "count": n, "type": "VEC3", "min": P.min(0).tolist(), "max": P.max(0).tolist()},
        {"bufferView": 1, "componentType": 5126, "count": n, "type": "VEC3"},
        {"bufferView": 2, "componentType": 5126, "count": n, "type": "VEC2"},
        {"bufferView": 3, "componentType": 5123, "count": len(I), "type": "SCALAR"},
    ],
    "bufferViews": views,
    "buffers": [{"byteLength": len(blob), "uri": "model.bin"}],
}
open(f"{to}/model.bin", "wb").write(blob)
json.dump(gltf, open(f"{to}/model.gltf", "w"))
print(f"{n} points, {len(I) // 3} faces, {P.min(0)} to {P.max(0)}")

# --- the pictures -------------------------------------------------------------------------------


def cloud(w, h, across, down):
    """Smooth lumps so many pixels across and down, spread of 1."""
    a = dice.standard_normal((max(2, h // down) + 3, max(2, w // across) + 3)).astype(np.float32)
    a = np.asarray(Image.fromarray(a).resize((w + 2 * across, h + 2 * down), Image.BICUBIC))[down : down + h, across : across + w]
    return (a - a.mean()) / a.std()


def step(a, lo, hi):
    t = np.clip((a - lo) / (hi - lo), 0, 1)
    return t * t * (3 - 2 * t)


def mix(a, b, k):
    return a * (1 - k[..., None]) + np.asarray(b, np.float32) * k[..., None]


def lines(w, h, many, long, deg):
    """Scratches, roughly the one way."""
    im = Image.new("L", (w, h))
    d = ImageDraw.Draw(im)
    for _ in range(many):
        x, y, a, l = dice.uniform(0, w), dice.uniform(0, h), np.radians(deg + dice.normal(0, 14)), dice.exponential(long)
        d.line((x, y, x + np.cos(a) * l, y + np.sin(a) * l), fill=int(dice.uniform(60, 255)), width=1)
    return np.asarray(im.filter(ImageFilter.GaussianBlur(0.6)), np.float32) / 255


colour = np.zeros((H, W, 3), np.float32) + 0.2
rough, metal, shade, bump = (np.zeros((H, W), np.float32) + v for v in (0.6, 0.0, 1.0, 0.0))


def put(box, c, r, m, a, b):
    x, y, w, h = box
    at = np.s_[y : y + h, x : x + w]
    colour[at], rough[at], metal[at], shade[at], bump[at] = np.clip(c, 0, 1), np.clip(r, 0.05, 1), m, np.clip(a, 0, 1), b


def wood(w, h, up):
    """Ash: pale, with long dark pores. `up` is how far up the handle each column is, metres."""
    grain = 0.55 * cloud(w, h, 420, 5) + 0.3 * cloud(w, h, 200, 2) + 0.35 * cloud(w, h, 900, 26)
    pores = step(cloud(w, h, 60, 2), 1.1, 2.2)
    c = np.zeros((h, w, 3), np.float32) + np.array([0.60, 0.455, 0.30])
    c = c * (1 + 0.13 * grain[..., None])
    c = mix(c, [0.27, 0.175, 0.105], 0.65 * pores)
    # Where hands go it's dark and smooth, and there's dirt ground in further up.
    held = np.exp(-(((up - 0.02) / 0.09) ** 2)) + 0.8 * np.exp(-(((up - 0.27) / 0.10) ** 2))
    k = np.clip(held * (0.72 + 0.16 * cloud(w, h, 90, 30)), 0, 1)
    c = mix(c, [0.265, 0.175, 0.11], 0.62 * k)
    dirt = step(cloud(w, h, 160, 40) + 0.6 * cloud(w, h, 40, 14), 0.2, 2.0)
    c = mix(c, [0.20, 0.15, 0.11], 0.5 * dirt)
    dents = step(cloud(w, h, 34, 20), 2.0, 2.8)
    c = c * (1 - 0.35 * dents[..., None])
    cut = lines(w, h, 130, 26, 70)
    c = mix(c, [0.70, 0.56, 0.40], 0.35 * cut)
    r = 0.70 - 0.30 * k + 0.08 * grain * 0.4 + 0.12 * dirt
    return c, r, -0.5 * pores - 0.9 * dents + 0.12 * grain - 0.4 * cut


def steel(w, h, bright, damp, sx=1.0):
    """Forged black, hammered, worn to bare metal by `bright` and rusted by `damp`."""
    # `sx`: how many times more pixels to a centimetre there are along than round.
    lumps = lambda s: cloud(w, h, max(2, int(s * sx)), max(2, s))
    blows = lumps(58)
    scale = lumps(9)
    c = np.zeros((h, w, 3), np.float32) + np.array([0.155, 0.150, 0.150])
    c = c * (1 + 0.10 * blows[..., None] + 0.07 * scale[..., None])
    k = np.clip(damp + 0.22 * lumps(50) + 0.10 * lumps(22) + 0.16 * lumps(9), 0, 1)
    rust = step(k, 0.35, 0.85)
    red = np.array([0.255, 0.130, 0.075]) + lumps(18)[..., None] * np.array([0.05, 0.028, 0.014])
    c = c * (1 - 0.8 * rust[..., None]) + red * 0.8 * rust[..., None]
    scratch = lines(w, h, 900, 60, 4) if sx < 2 else lines(w, h, 200, 60, 4)
    worn = step(bright + 0.13 * blows + 0.09 * lumps(24) + 0.10 * scale + 0.35 * scratch, 0.40, 0.98)
    c = mix(c, [0.55, 0.545, 0.54], worn * (0.80 + 0.12 * scratch))
    pits = step(lumps(6), 2.0, 2.8) * (1 - 0.5 * worn)
    c = c * (1 - 0.45 * pits[..., None])
    r = 0.60 + 0.22 * rust - 0.27 * worn + 0.12 * scratch * worn
    m = np.clip(0.88 * (1 - 0.85 * rust) + 0.95 * worn, 0, 0.97)
    return c, r, m, 1.5 * blows * (1 - 0.4 * worn) - 1.0 * pits + 0.5 * rust * scale - 0.35 * scratch


# The handle, with cord bound round it under the head where it catches the rock.
x, y, w, h = HANDLE
up = np.linspace(-0.082, TOP, w)[None].repeat(h, 0)
c, r, b = wood(w, h, up)
a = np.ones((h, w), np.float32)
m = np.zeros((h, w), np.float32)
bound = step(up, 0.462, 0.4635) * (1 - step(up, 0.5545, 0.556))
row = np.arange(h)[:, None] / h
turn = (up / 0.00265 + row + 0.05 * cloud(w, h, 200, 60)) % 1.0
round_ = np.sin(np.pi * turn)
twist = np.sin((up / 0.0011 + row * 95) * 2 * np.pi) * 0.5 + 0.5
cord = np.array([0.30, 0.245, 0.175])[None, None] * (0.45 + 0.75 * round_[..., None]) * (0.84 + 0.22 * twist[..., None]) * (1 + 0.10 * cloud(w, h, 70, 40)[..., None])
c = c * (1 - bound[..., None]) + cord * bound[..., None]
r = r * (1 - bound) + 0.93 * bound
b = b * (1 - bound) + (7.0 * round_ + 1.0 * twist) * bound
a *= 1 - 0.55 * np.exp(-(((up - 0.574) / 0.012) ** 2)) - 0.3 * (np.exp(-(((up - 0.461) / 0.003) ** 2)) + np.exp(-(((up - 0.557) / 0.003) ** 2)))
put(HANDLE, c, r, m, a, b)

# The head. Its corners and its ends are bare metal, and it's rusty up by the eye.
x, y, w, h = HEAD
z = np.interp(np.linspace(0, 1, w), np.linspace(0, 1, len(zs)), np.interp(np.linspace(0, 1, len(zs)), (zs - zs[0]) / (zs[-1] - zs[0]), zs))[None].repeat(h, 0)
ang = (np.arange(h) / h * 2 * np.pi)[:, None].repeat(w, 1)
corner = np.abs(np.sin(2 * ang)) ** 5
ends = np.clip(1.25 * step(-z, 0.105, 0.20) + 1.25 * step(z, 0.115, 0.195), 0, 1)
damp = 0.62 * np.exp(-((z / 0.075) ** 2)) + 0.10
c, r, m, b = steel(w, h, 0.50 * corner + 0.85 * ends, damp * (1 - 0.6 * corner))
a = 1 - 0.55 * np.exp(-(((np.abs(z) - 0.030) / 0.010) ** 2))
# The maker's stamp, on both cheeks.
stamp = Image.new("L", (w, h))
font = ImageFont.truetype("/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf", 34)
for row_ in (0.0, 0.5):
    text = Image.new("L", (420, 60))
    d = ImageDraw.Draw(text)
    d.text((210, 30), "HARROW FORGE", font=font, fill=255, anchor="mm")
    if row_:
        text = text.rotate(180)
    cy = int(row_ * h)
    for off in (0, h):
        stamp.paste(text, (int(w * 0.70) - 210, cy - 30 + off))
        stamp.paste(text, (int(w * 0.70) - 210, cy - 30 - off)) if off else None
s = np.asarray(stamp.filter(ImageFilter.GaussianBlur(1.1)), np.float32) / 255
c = c * (1 - 0.55 * s[..., None])
put(HEAD, c, r, m, a * (1 - 0.3 * s), b - 5.0 * s)

# The eye.
x, y, w, h = EYE
along = np.linspace(0, 1, w)[None].repeat(h, 0)
lip = np.exp(-(((along - 0.16) / 0.05) ** 2)) + np.exp(-(((along - 0.88) / 0.05) ** 2))
c, r, m, b = steel(w, h, 0.50 * lip, 0.50 - 0.2 * lip, 5.5)
put(EYE, c, r, m, 1 - 0.35 * np.exp(-(((along - 0.35) / 0.10) ** 2)) - 0.35 * np.exp(-(((along - 0.72) / 0.08) ** 2)), b)

# End grain, the chisel's edge and the wedges.
h = 264
yy, xx = np.mgrid[0:h, 0:330].astype(np.float32)
ring = np.sin((np.hypot(xx - 40, (yy - 330) * 0.9) + 5 * cloud(330, h, 60, 60)) * 0.42)
c = (np.array([0.40, 0.29, 0.185]) * (1 + 0.16 * ring[..., None])) * (1 + 0.12 * cloud(330, h, 5, 5)[..., None])
put((1040, 752, 330, h), c, np.full((h, 330), 0.85), 0, np.ones((h, 330)), 0.8 * ring)
for x0, w0, k in [(1390, 200, 1.0), (1600, 200, 0.55)]:
    c, r, m, b = steel(w0, h, np.full((h, w0), k), np.full((h, w0), 0.3))
    put((x0, 752, w0, h), c, r, m, np.ones((h, w0)), b)

# Past the edge of each part its last pixels go on, for the small mips.
for x, y, w, h in (HANDLE, HEAD, EYE):
    if y + h < H:
        n = min(8, H - y - h)
        for t in (colour, rough, metal, shade, bump):
            t[y + h : y + h + n, x : x + w] = t[y + h - 1 : y + h, x : x + w]

soft = sum(k * np.roll(bump, (i, j), (0, 1)) for i, j, k in [(0, 0, 0.36)] + [(i, j, 0.11) for i, j in ((0, 1), (0, -1), (1, 0), (-1, 0))] + [(i, j, 0.05) for i in (-1, 1) for j in (-1, 1)])
gx = (np.roll(soft, -1, 1) - np.roll(soft, 1, 1)) * 0.22
gy = (np.roll(soft, -1, 0) - np.roll(soft, 1, 0)) * 0.22
nor = np.dstack([-gx, gy, np.ones_like(gx)])
nor /= np.linalg.norm(nor, axis=2, keepdims=True)
out = f"{sys.argv[1]}/models/{NAME}"
os.makedirs(out, exist_ok=True)
save = lambda a, n: Image.fromarray((np.clip(a, 0, 1) * 255).astype(np.uint8)).save(f"{out}/{n}.jpg", quality=93)
save(colour, "diff")
save(nor * 0.5 + 0.5, "nor")
save(np.dstack([shade, rough, metal]), "arm")
