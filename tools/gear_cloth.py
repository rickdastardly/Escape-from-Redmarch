"""The cloth, webbing, zips and plastic that make_gear.py makes everything out of: one sheet of bands
that run on for ever sideways, as colour, bumps and roughness, and the same with camouflage printed
on the cloth. Everything's near grey, because each thing is dyed its own colour as it's made.

    python3 tools/gear_cloth.py OUT_DIR
"""
import sys
import numpy as np

N = 1024
CM = 16.0  # pixels to a centimetre of cloth
# Where each band is, top and bottom.
BANDS = {"cloth": (0, 640), "molle": (640, 700), "web": (700, 760), "tape": (760, 792), "zip": (792, 832), "mesh": (832, 896), "velcro": (896, 928), "hard": (928, 960), "steel": (960, 984), "brass": (984, 1004), "rubber": (1004, 1024)}
rng = np.random.default_rng(32)


def noise(h, w, cell, seed, octaves=4):
    """Smooth lumps from -1 to 1 that join up at every edge."""
    r, out, amp = np.random.default_rng(seed), np.zeros((h, w)), 1.0
    for k in range(octaves):
        gy, gx = max(2, round(h / cell * 2**k)), max(2, round(w / cell * 2**k))
        g = r.uniform(-1, 1, (gy, gx))
        y, x = np.arange(h) * gy / h, np.arange(w) * gx / w
        yi, xi = y.astype(int), x.astype(int)
        fy, fx = y - yi, x - xi
        fy, fx = fy * fy * (3 - 2 * fy), fx * fx * (3 - 2 * fx)
        a = g[yi % gy][:, xi % gx] * (1 - fx) + g[yi % gy][:, (xi + 1) % gx] * fx
        b = g[(yi + 1) % gy][:, xi % gx] * (1 - fx) + g[(yi + 1) % gy][:, (xi + 1) % gx] * fx
        out += amp * (a * (1 - fy)[:, None] + b * fy[:, None])
        amp *= 0.5
    return out / 1.6


def weave(h, w, thread):
    """Over and under."""
    y, x = np.mgrid[0:h, 0:w]
    a, b = np.abs(np.sin(np.pi * x / thread)), np.abs(np.sin(np.pi * y / thread))
    over = ((x // thread + y // thread) % 2).astype(bool)
    return np.where(over, a, b)


def sheet():
    height, tone, rough, metal = np.zeros((N, N)), np.ones((N, N)), np.full((N, N), 0.9), np.zeros((N, N))

    def band(name):
        t, b = BANDS[name]
        return slice(t, b), b - t

    s, h = band("cloth")
    dirt, crease = noise(h, N, 260, 1, 5), noise(h, N, 90, 2, 3)
    w = weave(h, N, 4)
    height[s] = 0.35 * w + 1.5 * crease
    tone[s] = 0.93 + 0.09 * w + 0.11 * dirt + 0.05 * crease - 0.16 * np.clip(noise(h, N, 120, 3, 5) - 0.35, 0, 1)
    rough[s] = 0.90 + 0.05 * dirt

    y = lambda h: (np.arange(h)[:, None] + 0.5) / h
    x = np.arange(N)[None, :]

    def ribbed(name, lines, seed):
        s, h = band(name)
        v = y(h)
        edge = np.clip(np.minimum(v, 1 - v) * h / 3.0, 0, 1)
        rib = np.abs(np.sin(np.pi * v * lines)) * 0.5 + 0.5 * np.abs(np.sin(np.pi * x / 3))
        height[s] = 2.2 * edge + 0.5 * rib
        tone[s] = 0.86 + 0.15 * rib * edge + 0.07 * noise(h, N, 160, seed)
        rough[s] = 0.82
        return s, h, v

    # Webbing sewn down every inch and a half, so that it stands off the cloth in between.
    s, h, v = ribbed("molle", 9, 5)
    step = N / 16
    d = np.abs((x % step) - step / 2)
    bow = np.clip(1 - (1 - d / (step / 2)) ** 3, 0, 1)
    seam = np.exp(-((step / 2 - d) / 2.4) ** 2)
    height[s] += 3.0 * (1 - seam) * (1 - 0.0 * bow)
    zig = (np.sin(np.arange(h)[:, None] * 1.6 + 0 * x) * 0.5 + 0.5) * seam
    tone[s] = tone[s] * (1 - 0.42 * seam) + 0.20 * zig * seam
    ribbed("web", 11, 6)
    s, h, v = ribbed("tape", 5, 7)
    stitch = np.exp(-((v - 0.5) * h / 1.6) ** 2) * ((x % 12) < 8)
    height[s] += 1.0 * stitch
    tone[s] += 0.16 * stitch - 0.10 * np.exp(-((v - 0.5) * h / 3.0) ** 2) * ((x % 12) >= 8)

    s, h = band("zip")
    v = y(h)
    teeth = (np.abs(v - 0.5) < 0.16)
    tooth = ((x // 4 + (v > 0.5)) % 2) * teeth
    fold = np.abs(v - 0.5) > 0.30
    height[s] = np.where(teeth, 1.6 * tooth, np.where(fold, 3.0, 0.4))
    tone[s] = np.where(teeth, 0.42 + 0.5 * tooth, np.where(fold, 0.90, 0.55))
    rough[s] = np.where(teeth, 0.42, 0.88)

    s, h = band("mesh")
    hy, hx = np.mgrid[0:h, 0:N]
    hole = np.sqrt((((hx + 8 * ((hy // 8) % 2)) % 16) - 8.0) ** 2 / 2 + ((hy % 8) - 4.0) ** 2 * 1.2) < 3.0
    height[s] = np.where(hole, 0, 1.6)
    tone[s] = np.where(hole, 0.42, 0.92)

    s, h = band("velcro")
    fuzz = np.random.default_rng(9).uniform(0, 1, (h, N))
    fuzz = (fuzz + np.roll(fuzz, 1, 0) + np.roll(fuzz, 1, 1)) / 3
    height[s], tone[s], rough[s] = 1.2 * fuzz, 0.70 + 0.4 * fuzz, 0.98
    for name, ro, me, scuff in (("hard", 0.48, 0.0, 0.10), ("steel", 0.42, 1.0, 0.18), ("brass", 0.30, 1.0, 0.12), ("rubber", 0.78, 0.0, 0.06)):
        s, h = band(name)
        n = noise(h, N, 60, len(name), 5)
        tone[s], rough[s], metal[s], height[s] = 0.92 + scuff * n, ro + 0.12 * n, me, 0.10 * n
    return height, np.clip(tone, 0, 1.1), np.clip(rough, 0.05, 1), metal


def bumps(height, k=0.55):
    gx, gy = (np.roll(height, -1, 1) - np.roll(height, 1, 1)) * 0.5 * k, (np.roll(height, -1, 0) - np.roll(height, 1, 0)) * 0.5 * k
    n = np.stack([-gx, gy, np.ones_like(gx)], -1)
    n /= np.linalg.norm(n, axis=-1, keepdims=True)
    return n * 0.5 + 0.5


def hexes(*names):
    return np.array([[int(n[i:i + 2], 16) / 255 for i in (0, 2, 4)] for n in names])


def lin(c):
    return np.where(c <= 0.04045, c / 12.92, ((c + 0.055) / 1.055) ** 2.4)


def srgb(c):
    return np.where(c <= 0.0031308, c * 12.92, 1.055 * np.clip(c, 1e-6, None) ** (1 / 2.4) - 0.055)


def camo(name, h):
    """Four of our own, in the manner of a wood, a dry hillside, a city at night and wet leaves."""
    out = np.zeros((h, N, 3))
    if name == "woodland":
        cols = hexes("6b6a4a", "3f4a2f", "4a3a29", "1f211c")
        out[:] = cols[0]
        for k, (cell, cut) in enumerate(((120, 0.02), (105, 0.20), (85, 0.36))):
            out[noise(h, N, cell, 40 + k, 3) > cut] = cols[k + 1]
    elif name == "arid":
        cols = hexes("a08f6c", "8a7c58", "6d7048", "7a6040", "c4b796", "4b3a28")
        a = noise(h, N, 170, 50, 2)[..., None] * 0.5 + 0.5
        out = cols[0] * a + cols[1] * (1 - a)
        for k, (cell, cut) in enumerate(((90, 0.24), (80, 0.32), (46, 0.50), (40, 0.52))):
            soft = np.clip((noise(h, N, cell, 53 + k, 3) - cut) * (5 if k < 2 else 30), 0, 1)[..., None] * (0.8 if k < 2 else 1)
            out = out * (1 - soft) + cols[k + 2] * soft
    elif name == "night":
        cols = hexes("3c3f42", "2a2c2f", "17181a", "55585a")
        q = 8
        big = lambda cell, seed: np.kron(noise(h // q, N // q, cell / q, seed, 3), np.ones((q, q)))
        out[:] = cols[0]
        for k, (cell, cut) in enumerate(((130, 0.0), (90, 0.22), (60, 0.44))):
            out[big(cell, 60 + k) > cut] = cols[k + 1]
    else:
        cols = hexes("55603a", "2f3b22", "7d7a4c", "23241b")
        out[:] = cols[0]
        r = np.random.default_rng(70)
        yy, xx = np.mgrid[0:h, 0:N]
        for k, n in ((1, 420), (2, 260), (3, 210)):
            for _ in range(n):
                cx, cy, rr = r.uniform(0, N), r.uniform(0, h), r.uniform(4, 13)
                dx = np.abs(xx[0] - cx)
                dx = np.minimum(dx, N - dx)
                dy = np.abs(yy[:, 0] - cy)
                dy = np.minimum(dy, h - dy)
                i, j = np.where(dy < rr)[0], np.where(dx < rr)[0]
                m = (dy[i][:, None] ** 2 + (dx[j][None] * r.uniform(1, 1.8)) ** 2) < rr * rr
                block = out[np.ix_(i, j)]
                block[m] = cols[k]
                out[np.ix_(i, j)] = block
    return out


# Average brightness of the plain cloth, linear: make_gear.py divides its dyes by it.
GREY = 0.62
PRINTS = ["plain", "woodland", "arid", "night", "leaf"]


def main(out):
    from PIL import Image
    height, tone, rough, metal = sheet()
    save = lambda a, n: Image.fromarray((np.clip(a, 0, 1) * 255 + 0.5).astype("u1")).save(f"{out}/gear_{n}.png")
    save(bumps(height), "normal")
    save(np.stack([np.ones_like(rough), rough, metal], -1), "rough")
    grey = srgb(tone * GREY)
    t, b = BANDS["cloth"]
    for p in PRINTS:
        c = np.repeat(grey[..., None], 3, -1)
        if p != "plain":
            c[t:b] = srgb(lin(camo(p, b - t)) * tone[t:b][..., None])
        save(c, p)


if __name__ == "__main__":
    main(sys.argv[1])
