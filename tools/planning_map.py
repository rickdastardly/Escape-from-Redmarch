"""The map on the planning tables: assets/textures/weather/map.png, drawn from the site's map data.
   python3 tools/planning_map.py MAP.json"""
import json, random, sys
import numpy as np
from PIL import Image, ImageDraw, ImageFilter, ImageFont

m = json.load(open(sys.argv[1]))
random.seed(4); rng = np.random.default_rng(4)
W, H, K = 1024, 704, 2
SPAN = 5200.0; CX, CZ = 250.0, 150.0
def at(x, z): return ((x - CX) / SPAN + 0.5) * W * K, ((z - CZ) / SPAN * W / H + 0.5) * H * K

# Paper, and hills by contour lines.
def noise(n):
    g = rng.random((n, n * 3 // 2))
    return np.asarray(Image.fromarray((g * 255).astype('uint8')).resize((W * K, H * K), Image.BICUBIC), float) / 255
hill = noise(6) * 0.62 + noise(13) * 0.28 + noise(30) * 0.10
steps = np.floor(hill * 26)
edge = (np.abs(np.diff(steps, axis=0, prepend=steps[:1])) + np.abs(np.diff(steps, axis=1, prepend=steps[:, :1]))) > 0
thick = np.asarray(Image.fromarray((edge * 255).astype('uint8')).filter(ImageFilter.MaxFilter(3)), float) / 255
paper = np.array([206, 198, 172.0]) * (0.94 + 0.1 * noise(9))[..., None]
wood = (hill < 0.47)[..., None]
paper = np.where(wood, paper * [0.86, 0.93, 0.80], paper)
paper = paper * (1 - 0.34 * thick[..., None] * np.array([0.35, 0.75, 1.0]))
im = Image.fromarray(paper.clip(0, 255).astype('uint8')); d = ImageDraw.Draw(im)
font = lambda s: ImageFont.truetype('assets/fonts/BarlowCondensed-SemiBold.ttf', s * K)
for _, p in m['lakes']:
    pts = [at(p[i], p[i + 1]) for i in range(0, len(p) - 1, 2)]
    d.polygon(pts, fill=(140, 163, 170), outline=(84, 106, 118))
for kind, p in m['roads']:
    pts = [at(p[i], p[i + 1]) for i in range(0, len(p) - 1, 2)]
    d.line(pts, fill=(96, 78, 62), width=5 * K if kind else 3 * K); d.line(pts, fill=(196, 150, 104) if kind else (222, 214, 190), width=3 * K if kind else K)
h = m['houses']
for i in range(0, len(h) - 4, 5):
    x, y = at(h[i], h[i + 1]); r = 2.2 * K
    if 0 < x < W * K and 0 < y < H * K: d.rectangle([x - r, y - r, x + r, y + r], fill=(66, 58, 54))
# The grid.
for i in range(1, 11): x = W * K * i / 11; d.line([(x, 0), (x, H * K)], fill=(120, 126, 132), width=1)
for i in range(1, 8): y = H * K * i / 8; d.line([(0, y), (W * K, y)], fill=(120, 126, 132), width=1)
marks = []
for name, kind, x, z, *_ in m['places']:
    x, y = at(x, z)
    if not (40 < x < W * K - 160 and 30 < y < H * K - 40): continue
    if kind in ('city', 'town'):
        d.text((x + (44 if kind == 'city' else 24) * K, y - (66 if kind == 'city' else 30) * K), name.upper() if kind == 'city' else name, font=font(22 if kind == 'city' else 17), fill=(38, 34, 32)); marks.append((x, y))
# What somebody's drawn on it.
RED = (158, 34, 26)
def ring(x, y, r):
    a = np.linspace(0.3, 6.9, 40); k = r * K * (1 + 0.06 * np.sin(a * 2 + x))
    d.line([(x + k[i] * np.cos(a[i]), y + k[i] * 0.9 * np.sin(a[i])) for i in range(40)], fill=RED, width=3 * K)
def arrow(p, q):
    p, q = np.array(p), np.array(q); mid = (p + q) / 2 + np.array([q[1] - p[1], p[0] - q[0]]) * 0.14
    pts = [tuple((1 - t) ** 2 * p + 2 * t * (1 - t) * mid + t * t * q) for t in np.linspace(0.1, 0.86, 20)]
    d.line(pts, fill=RED, width=4 * K); e = np.array(pts[-1]); w = e - np.array(pts[-3]); w /= np.linalg.norm(w)
    for s in (-1, 1): d.line([tuple(e), tuple(e - 15 * K * (w * 0.85 + s * 0.55 * np.array([-w[1], w[0]])))], fill=RED, width=4 * K)
for p in marks[:3]: ring(*p, random.uniform(24, 34))
if len(marks) > 3: arrow(marks[3], marks[0]); arrow(marks[1], marks[2])
im = im.resize((W, H), Image.LANCZOS)
# Folded in eight, and kept in a pocket.
a = np.asarray(im, float)
y, x = np.mgrid[0:H, 0:W]
for i in (1, 2, 3): a *= (1 - 0.20 * np.exp(-((x - W * i / 4) / 2.0) ** 2) + 0.05 * np.exp(-((x - W * i / 4 - 5) / 4.0) ** 2))[..., None]
a *= (1 - 0.22 * np.exp(-((y - H / 2) / 2.0) ** 2))[..., None]
a *= (1 - 0.25 * np.clip(1 - np.minimum(np.minimum(x, W - x), np.minimum(y, H - y)) / 26.0, 0, 1) ** 2)[..., None]
# (Square, as the game wants its sheets; the table squeezes it back.)
Image.fromarray(a.clip(0, 255).astype('uint8')).resize((1024, 1024), Image.LANCZOS).save('assets/textures/weather/map.png')
