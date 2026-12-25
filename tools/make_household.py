"""What's in people's homes: assets/textures/home/things.png (2048 x 2048, one sheet for every
fitting so a whole house of furniture is one draw), shine.png (how rough and how metal each part of
it is) and three wallpapers that repeat. Where each thing is on the sheet is in `src/household.rs`.
Wood and cloth start from textures the game already has; the rest is drawn here. Soft shapes only,
never grain.

    python3 tools/make_household.py
"""
import math
import os
import random

import numpy as np
from PIL import Image, ImageChops, ImageDraw, ImageFilter

TEX = os.path.join(os.path.dirname(__file__), "..", "assets", "textures")
OUT = os.path.join(TEX, "home")
S = 2048
rng = random.Random(11)
sheet = Image.new("RGB", (S, S), (90, 80, 70))
shine = Image.new("RGB", (S, S), (255, 200, 0))


def put(im, x, y, rough, metal=0.0):
    sheet.paste(im, (x, y))
    shine.paste((255, round(rough * 255), round(metal * 255)), (x, y, x + im.width, y + im.height))


def photo(name, box=None, size=None):
    im = Image.open(os.path.join(TEX, name, "diff.jpg")).convert("RGB")
    im = im.crop(box) if box else im
    return im.resize(size, Image.LANCZOS) if size else im


def tint(im, by):
    return Image.fromarray(np.clip(np.asarray(im, np.float32) * np.array(by), 0, 255).astype(np.uint8))


def blotch(w, h, n, deep, big=0.25):
    """Soft stains: one where it's clean, less where it isn't."""
    k = 4
    im = Image.new("L", (w // k, h // k), 0)
    d = ImageDraw.Draw(im)
    for _ in range(n):
        r = rng.uniform(0.04, big) * min(w, h) / k
        x, y = rng.uniform(0, w / k), rng.uniform(0, h / k)
        d.ellipse([x - r, y - r * rng.uniform(0.4, 1), x + r, y + r], fill=rng.randrange(60, 200))
    im = im.filter(ImageFilter.GaussianBlur(min(w, h) / k * 0.05)).resize((w, h), Image.BICUBIC)
    return 1 - np.asarray(im, np.float32)[..., None] / 255 * deep


def stained(im, n=10, deep=0.25, colour=(0.85, 0.72, 0.5), big=0.25):
    m = blotch(im.width, im.height, n, 1.0, big)
    dirt = 1 - (1 - m) * deep * (1.4 - np.array(colour))
    return Image.fromarray(np.clip(np.asarray(im, np.float32) * dirt, 0, 255).astype(np.uint8))


def edged(im, wide, deep):
    """Darker in towards the edges, where hands and mops don't get."""
    y, x = np.mgrid[0:im.height, 0:im.width].astype(np.float32)
    e = np.minimum(np.minimum(x, im.width - 1 - x), np.minimum(y, im.height - 1 - y))
    m = 1 - deep * np.exp(-e / wide)
    return Image.fromarray((np.asarray(im, np.float32) * m[..., None]).astype(np.uint8))


def cloth(im, name="canvas", much=0.55):
    """Woven, instead of flat colour."""
    w = np.asarray(photo(name, (0, 0, im.width, im.height)).convert("L"), np.float32)
    w = 1 + (w / w.mean() - 1) * much
    return Image.fromarray(np.clip(np.asarray(im, np.float32) * w[..., None], 0, 255).astype(np.uint8))


def big_draw(w, h, bg, k=2):
    im = Image.new("RGB", (w * k, h * k), bg)
    return im, ImageDraw.Draw(im)


def small(im, w, h):
    return im.resize((w, h), Image.LANCZOS)


# --- wood, tiles and paint ------------------------------------------------------------------------
put(tint(photo("gun_wood", (0, 0, 1024, 1024), (512, 512)), (1.0, 0.98, 0.95)), 0, 0, 0.5)
put(tint(photo("laminate_floor_02", (0, 0, 1024, 1024), (512, 512)), (0.98, 0.86, 0.68)), 512, 0, 0.6)

im, d = big_draw(512, 512, (128, 122, 110))
for j in range(4):
    for i in range(4):
        v = rng.randrange(-7, 5)
        d.rounded_rectangle([i * 256 + 5, j * 256 + 5, i * 256 + 250, j * 256 + 250], 7, fill=(204 + v, 203 + v, 192 + v))
        d.line([i * 256 + 12, j * 256 + 11, i * 256 + 244, j * 256 + 11], fill=(224, 223, 214), width=5)
put(stained(small(im, 512, 512), 12, 0.35), 1024, 0, 0.25)


def painted(c, w=256, h=512):
    im = Image.new("RGB", (w, h), c)
    d = ImageDraw.Draw(im)
    for _ in range(26):  # brush strokes
        x, v = rng.randrange(w), rng.choice((-4, -3, 3, 4))
        d.line([x, 0, x + rng.randrange(-6, 7), h], fill=tuple(a + v for a in c), width=rng.randrange(2, 9))
    im = im.filter(ImageFilter.GaussianBlur(1.6))
    return stained(im, 9, 0.22)


put(painted((197, 187, 160)), 1536, 0, 0.5)
put(painted((116, 132, 108)), 1792, 0, 0.5)
put(painted((92, 112, 124)), 1536, 512, 0.5)
im = Image.new("RGB", (256, 256), (148, 150, 151))
d = ImageDraw.Draw(im)
for y in range(0, 256, 3):
    v = rng.randrange(-7, 8)
    d.line([0, y, 256, y], fill=(148 + v, 150 + v, 151 + v), width=3)
put(im.filter(ImageFilter.GaussianBlur(1)), 1792, 768, 0.36, 0.85)

# --- cloth ----------------------------------------------------------------------------------------


def rug(ground, border, light, dark, kind):
    """A Persian-ish rug: borders within borders, a lozenge or rows of flowers in the middle."""
    w, h, k = 512, 768, 2
    im, d = big_draw(w, h, border, k)

    def box(m, c):
        d.rectangle([m * k, m * k, (w - m) * k, (h - m) * k], fill=c)

    box(16, dark); box(22, border); box(74, light); box(80, dark); box(88, ground)

    def flower(x, y, r, a, b):
        for i in range(8):
            t = i * math.tau / 8
            px, py = x + math.cos(t) * r * 0.62, y + math.sin(t) * r * 0.62
            d.ellipse([(px - r * 0.3) * k, (py - r * 0.3) * k, (px + r * 0.3) * k, (py + r * 0.3) * k], fill=a)
        d.ellipse([(x - r * 0.36) * k, (y - r * 0.36) * k, (x + r * 0.36) * k, (y + r * 0.36) * k], fill=b)

    def diamond(x, y, rx, ry, c):
        d.polygon([(x * k, (y - ry) * k), ((x + rx) * k, y * k), (x * k, (y + ry) * k), ((x - rx) * k, y * k)], fill=c)

    n, m = 9, 14
    for i in range(n):
        for y in (48, h - 48):
            x = 48 + (w - 96) * i / (n - 1)
            flower(x, y, 17, light if i % 2 else ground, dark)
    for i in range(1, m):
        for x in (48, w - 48):
            y = 48 + (h - 96) * i / m
            flower(x, y, 17, light if i % 2 else ground, dark)
    if kind == 0:
        for r, c in ((1.0, border), (0.93, light), (0.89, dark), (0.72, ground), (0.52, light), (0.47, border), (0.28, dark)):
            diamond(w / 2, h / 2, 150 * r, 235 * r, c)
        flower(w / 2, h / 2, 34, light, ground)
        for sx in (-1, 1):
            for sy in (-1, 1):
                x, y = w / 2 + sx * 168, h / 2 + sy * 296
                for r, c in ((84, border), (74, light), (68, dark), (40, border)):  # a corner cut off
                    d.polygon([(x * k, y * k), ((x - sx * r) * k, y * k), (x * k, (y - sy * r) * k)], fill=c)
                flower(w / 2 + sx * 118, h / 2 + sy * 180, 22, light, dark)
        d.rectangle([80 * k, 80 * k, 88 * k, (h - 80) * k], fill=dark)
        d.rectangle([(w - 88) * k, 80 * k, (w - 80) * k, (h - 80) * k], fill=dark)
        d.rectangle([80 * k, 80 * k, (w - 80) * k, 88 * k], fill=dark)
        d.rectangle([80 * k, (h - 88) * k, (w - 80) * k, (h - 80) * k], fill=dark)
    else:
        for j in range(9):
            for i in range(5):
                x, y = 128 + i * 64, 128 + j * 64
                diamond(x, y, 31, 31, border if (i + j) % 2 else dark)
                flower(x, y, 17, light, ground)
    # The fringe.
    for i in range(0, w, 7):
        for y0, y1 in ((0, 13), (h - 13, h)):
            d.line([i * k, y0 * k, (i + rng.randrange(-3, 4)) * k, y1 * k], fill=(196, 182, 150), width=8)
    im = small(im, w, h)
    im = Image.fromarray(np.uint8(np.asarray(im, np.float32) * 0.92 + 8))
    return stained(cloth(im, "canvas", 0.6), 16, 0.35)


put(rug((112, 34, 30), (44, 50, 74), (190, 166, 116), (30, 26, 32), 0), 0, 512, 0.95)
put(rug((66, 84, 70), (120, 82, 46), (196, 178, 136), (42, 34, 28), 1), 512, 512, 0.95)

# A patchwork quilt.
im, d = big_draw(512, 512, (190, 180, 160))
cols = [(148, 64, 58), (196, 178, 140), (84, 104, 122), (120, 132, 98), (186, 134, 82), (172, 160, 150)]
for j in range(8):
    for i in range(8):
        a, b = cols[(i * 2 + j * 3) % 6], cols[(i + j * 2 + 3) % 6]
        x, y = i * 128, j * 128
        d.rectangle([x, y, x + 128, y + 128], fill=a)
        d.polygon([(x + 64, y + 8), (x + 120, y + 64), (x + 64, y + 120), (x + 8, y + 64)], fill=b)
        d.rectangle([x + 46, y + 46, x + 82, y + 82], fill=a)
        d.rectangle([x, y, x + 128, y + 128], outline=tuple(int(v * 0.6) for v in a), width=3)
put(stained(cloth(small(im, 512, 512)), 10, 0.25), 1024, 512, 0.95)
# A tartan blanket, and plain bed linen.
im = np.zeros((256, 512, 3), np.float32) + np.array((74, 82, 70), np.float32)
for at, wide, c in ((20, 26, (120, 44, 40)), (66, 6, (190, 176, 130)), (92, 14, (34, 40, 48))):
    c = np.array(c, np.float32)
    for o in range(0, 512, 128):
        im[:, o + at:o + at + wide] = im[:, o + at:o + at + wide] * 0.45 + c * 0.55
        if o < 256:
            im[o + at:o + at + wide] = im[o + at:o + at + wide] * 0.45 + c * 0.55
put(stained(cloth(Image.fromarray(im.astype(np.uint8))), 8, 0.25), 1024, 1024, 0.97)
put(stained(cloth(Image.new("RGB", (512, 256), (190, 184, 168)), much=0.35), 10, 0.4), 1536, 1024, 0.95)


def curtain(ground, a, b, kind):
    im, d = big_draw(256, 512, ground)
    if kind:
        for x in range(0, 512, 64):
            d.rectangle([x + 8, 0, x + 22, 1024], fill=a)
            d.rectangle([x + 34, 0, x + 38, 1024], fill=b)
    else:
        for j in range(17):
            for i in range(9):
                x, y = i * 64 + (32 if j % 2 else 0), j * 64
                for t in range(5):
                    u = t * math.tau / 5 + j
                    d.ellipse([x + math.cos(u) * 11 - 8, y + math.sin(u) * 11 - 8, x + math.cos(u) * 11 + 8, y + math.sin(u) * 11 + 8], fill=a)
                d.ellipse([x - 6, y - 6, x + 6, y + 6], fill=(206, 180, 104))
                d.line([x + 12, y + 14, x + 24, y + 28], fill=b, width=6)
    return stained(cloth(small(im, 256, 512), much=0.4), 8, 0.3)


put(curtain((176, 164, 134), (150, 74, 64), (96, 112, 82), 0), 0, 1280, 0.95)
put(curtain((104, 58, 50), (150, 118, 76), (60, 34, 32), 1), 256, 1280, 0.95)


# --- books, pictures, and the fronts of things ------------------------------------------------------
def books(w=512, h=256):
    im, d = big_draw(w, h, (18, 15, 13))
    x = 4
    while x < w * 2 - 20:
        bw = rng.randrange(26, 66)
        bh = rng.randrange(int(h * 2 * 0.66), int(h * 2 * 0.94))
        c = rng.choice([(96, 38, 32), (40, 58, 78), (50, 70, 50), (146, 118, 74), (70, 50, 40), (170, 160, 136), (112, 72, 40), (52, 42, 60), (30, 32, 36)])
        top = h * 2 - bh
        d.rectangle([x, top, x + bw - 3, h * 2], fill=c)
        d.rectangle([x, top, x + 5, h * 2], fill=tuple(int(v * 0.6) for v in c))
        d.rectangle([x + bw - 9, top, x + bw - 3, h * 2], fill=tuple(int(v * 0.6) for v in c))
        gilt = (188, 158, 92) if sum(c) < 330 else (70, 48, 36)
        for y in (0.08, 0.12, 0.84):
            d.rectangle([x + 7, top + bh * y, x + bw - 11, top + bh * y + 4], fill=gilt)
        if bw > 34:
            for i in range(rng.randrange(4, 9)):  # a title, too worn to read
                yy = top + bh * 0.22 + i * 24
                d.rectangle([x + bw * 0.38, yy, x + bw * 0.62, yy + rng.randrange(8, 18)], fill=gilt)
        x += bw
    return stained(small(im, w, h), 6, 0.3)


put(books(), 512, 1280, 0.75)
put(books(), 512, 1536, 0.75)


def picture(n):
    w = h = 256
    k = 2
    im, d = big_draw(w, h, (150, 160, 160))
    y = np.linspace(0, 1, h * k)[:, None, None]
    skies = [((132, 150, 164), (214, 198, 160)), ((90, 98, 110), (190, 150, 110)), ((160, 172, 176), (216, 212, 196)), ((60, 46, 36), (92, 68, 48))][n]
    im = Image.fromarray((np.array(skies[0]) * (1 - y) + np.array(skies[1]) * y).repeat(w * k, 1).astype(np.uint8))
    d = ImageDraw.Draw(im)

    def hills(base, amp, c, p):
        pts = [(x, (base + amp * math.sin(x / 512 * p + n) + amp * 0.4 * math.sin(x / 512 * p * 2.7)) * 512) for x in range(0, 513, 8)]
        d.polygon(pts + [(512, 512), (0, 512)], fill=c)

    if n == 0:  # hills and a church
        hills(0.52, 0.05, (110, 124, 120), 5); hills(0.62, 0.04, (92, 108, 76), 7)
        d.rectangle([318, 236, 350, 330], fill=(120, 112, 100)); d.polygon([(314, 238), (334, 176), (354, 238)], fill=(74, 70, 68))
        d.rectangle([350, 282, 420, 330], fill=(134, 124, 108)); d.polygon([(346, 284), (366, 254), (412, 254), (426, 284)], fill=(84, 70, 60))
        hills(0.68, 0.03, (74, 92, 54), 4)
        for x, r in ((90, 46), (150, 34), (452, 40)):
            d.rectangle([x - 5, 330, x + 5, 400], fill=(52, 40, 30)); d.ellipse([x - r, 268, x + r, 268 + r * 2.1], fill=(54, 72, 42))
        hills(0.84, 0.02, (110, 112, 60), 3)
    elif n == 1:  # a ship
        d.rectangle([0, 320, 512, 512], fill=(64, 82, 88))
        for i in range(26):
            yy = 326 + i * 7
            x = rng.randrange(0, 460)
            d.line([x, yy, x + rng.randrange(30, 120), yy], fill=(124, 132, 126), width=3)
        d.polygon([(150, 330), (372, 330), (344, 372), (176, 372)], fill=(52, 34, 26))
        for x, t in ((206, 130), (262, 96), (318, 140)):
            d.line([x, 330, x, t], fill=(44, 32, 26), width=5)
            for i in range(3):
                a = t + 14 + i * 58
                d.polygon([(x - 28, a), (x + 26, a), (x + 34, a + 48), (x - 22, a + 48)], fill=(216, 204, 176))
    elif n == 2:  # flowers in a jug
        d.rectangle([0, 372, 512, 512], fill=(134, 104, 76))
        d.polygon([(206, 290), (306, 290), (330, 372), (300, 430), (212, 430), (182, 372)], fill=(80, 106, 128))
        for _ in range(24):
            x, yy = 256 + rng.gauss(0, 62), 206 + rng.gauss(0, 46)
            d.line([256, 292, x, yy], fill=(74, 92, 56), width=4)
        for _ in range(34):
            x, yy, r = 256 + rng.gauss(0, 70), 198 + rng.gauss(0, 48), rng.randrange(13, 25)
            c = rng.choice([(176, 66, 58), (214, 186, 96), (222, 212, 200), (150, 86, 120)])
            d.ellipse([x - r, yy - r, x + r, yy + r], fill=c)
            d.ellipse([x - r / 3, yy - r / 3, x + r / 3, yy + r / 3], fill=(96, 66, 36))
    else:  # somebody's grandfather
        d.ellipse([70, 40, 442, 560], fill=(108, 82, 58))
        d.polygon([(110, 512), (150, 372), (226, 340), (290, 340), (364, 372), (404, 512)], fill=(38, 38, 44))
        d.polygon([(226, 342), (290, 342), (258, 440)], fill=(206, 198, 182)); d.polygon([(250, 356), (268, 356), (274, 440), (258, 460), (244, 440)], fill=(92, 34, 32))
        d.ellipse([196, 146, 320, 320], fill=(178, 136, 108)); d.pieslice([186, 124, 330, 280], 178, 362, fill=(92, 86, 80))
        d.polygon([(214, 262), (258, 250), (302, 262), (290, 330), (258, 346), (226, 330)], fill=(134, 122, 110)); d.line([242, 296, 276, 296], fill=(128, 78, 68), width=5)
        for x in (232, 284):
            d.ellipse([x - 7, 219, x + 7, 227], fill=(74, 56, 48)); d.line([x - 13, 208, x + 13, 206], fill=(110, 98, 88), width=6)
        d.line([258, 222, 252, 252], fill=(144, 104, 82), width=8)
    # Brushwork: nothing's quite straight.
    im = im.filter(ImageFilter.ModeFilter(9)).filter(ImageFilter.GaussianBlur(1.4))
    return edged(small(im, w, h), 16, 0.35)


for n in range(4):
    put(picture(n), 1024 + n * 256, 1280, 0.6)

# The front of a cooker: knobs along the top, and an oven door with a window in it.
im, d = big_draw(256, 256, (206, 203, 192))
d.rectangle([0, 0, 512, 84], fill=(58, 56, 54))
for i in range(5):
    x = 58 + i * 99
    d.ellipse([x - 25, 17, x + 25, 67], fill=(28, 27, 26)); d.ellipse([x - 19, 21, x + 19, 59], fill=(170, 168, 162)); d.line([x, 24, x, 40], fill=(30, 28, 28), width=5)
d.rectangle([16, 98, 496, 432], outline=(120, 116, 106), width=5)
d.rounded_rectangle([84, 176, 428, 372], 16, fill=(22, 20, 19)); d.rounded_rectangle([84, 176, 428, 372], 16, outline=(96, 92, 86), width=8)
d.polygon([(120, 368), (220, 180), (262, 180), (162, 368)], fill=(44, 42, 40))
d.rectangle([16, 442, 496, 500], outline=(120, 116, 106), width=5)
im = stained(small(im, 256, 256), 9, 0.45)
put(im, 1024, 1536, 0.3)
# Its hob, seen from above.
im, d = big_draw(256, 256, (196, 193, 183))
d.rounded_rectangle([20, 20, 492, 492], 26, fill=(178, 175, 165))
for x, y, r in ((148, 150, 74), (364, 150, 60), (148, 364, 60), (364, 364, 74)):
    d.ellipse([x - r - 9, y - r - 9, x + r + 9, y + r + 9], fill=(92, 90, 86)); d.ellipse([x - r, y - r, x + r, y + r], fill=(26, 24, 23))
    for q in range(18, r, 17):
        d.ellipse([x - q, y - q, x + q, y + q], outline=(56, 52, 50), width=6)
put(stained(small(im, 256, 256), 12, 0.6), 1280, 1536, 0.4)
# A television nobody can watch.
im, d = big_draw(256, 256, (20, 24, 23))
y, x = np.mgrid[0:512, 0:512].astype(np.float32) / 512
g = np.clip(1.25 - np.hypot(x - 0.42, y - 0.36) * 1.3, 0, 1)
im = Image.fromarray(np.uint8(np.stack([18 + g * 26, 22 + g * 34, 21 + g * 31], -1)))
put(edged(small(im, 256, 256), 9, 0.7), 1536, 1536, 0.1)
# A clock that's stopped.
im, d = big_draw(256, 256, (60, 40, 26))
d.ellipse([8, 8, 504, 504], fill=(150, 116, 60)); d.ellipse([30, 30, 482, 482], fill=(214, 206, 184))
for i in range(60):
    t = i * math.tau / 60
    a, wide = (170, 11) if i % 5 == 0 else (200, 4)
    d.line([256 + math.sin(t) * a, 256 - math.cos(t) * a, 256 + math.sin(t) * 212, 256 - math.cos(t) * 212], fill=(34, 28, 24), width=wide)
for t, r, wide in ((4.35, 118, 15), (0.95, 176, 9)):
    d.line([256 - math.sin(t) * 26, 256 + math.cos(t) * 26, 256 + math.sin(t) * r, 256 - math.cos(t) * r], fill=(24, 20, 18), width=wide)
d.ellipse([242, 242, 270, 270], fill=(24, 20, 18))
put(small(im, 256, 256), 1792, 1536, 0.45)

# --- odds and ends ----------------------------------------------------------------------------------
HALF = (128, 128)
put(stained(Image.new("RGB", HALF, (26, 24, 22)), 14, 0.7), 0, 1792, 0.95)  # soot
put(Image.new("RGB", HALF, (34, 34, 36)), 128, 1792, 0.45)  # black plastic
put(stained(Image.new("RGB", HALF, (168, 128, 66)), 10, 0.4), 0, 1920, 0.36, 0.9)  # brass
im = Image.new("RGB", (256, 256), (196, 176, 134))
d = ImageDraw.Draw(im)
for x in range(0, 256, 16):
    d.line([x, 0, x, 256], fill=(176, 154, 112), width=3)
put(edged(stained(im.filter(ImageFilter.GaussianBlur(1)), 6, 0.3), 14, 0.35).resize(HALF, Image.LANCZOS), 128, 1920, 0.9)  # a lampshade
put(stained(Image.new("RGB", HALF, (124, 118, 108)), 16, 0.3), 256, 1792, 0.85)  # stone
# Packets: tea, porridge, soap powder, biscuits (nobody's real ones).
im, d = big_draw(256, 256, (0, 0, 0))
for i, (c, e) in enumerate((((120, 40, 34), (206, 176, 102)), ((206, 186, 134), (60, 84, 60)), ((44, 84, 130), (214, 210, 196)), ((190, 128, 50), (92, 44, 32)))):
    x = i * 128
    d.rectangle([x, 0, x + 128, 512], fill=c)
    d.ellipse([x + 16, 120, x + 112, 250], fill=e); d.ellipse([x + 26, 132, x + 102, 238], outline=c, width=5)
    for j, wide in enumerate((84, 60, 70)):
        d.rectangle([x + 64 - wide / 2, 300 + j * 34, x + 64 + wide / 2, 316 + j * 34], fill=e)
    d.rectangle([x, 0, x + 128, 40], fill=e); d.rectangle([x, 470, x + 128, 512], fill=tuple(int(v * 0.7) for v in c))
put(stained(small(im, 256, 256), 8, 0.3), 1280, 1792, 0.8)
put(stained(Image.new("RGB", HALF, (206, 204, 196)), 5, 0.2), 384, 1792, 0.22)  # china
# Yesterday's paper, whenever yesterday was.
im, d = big_draw(256, 256, (188, 178, 152))
d.rectangle([24, 20, 488, 74], fill=(44, 40, 36)); d.rectangle([24, 84, 488, 88], fill=(60, 54, 48))
d.rectangle([24, 104, 300, 260], fill=(112, 106, 94)); d.ellipse([90, 124, 190, 224], fill=(76, 72, 64)); d.polygon([(24, 260), (120, 190), (220, 240), (300, 180), (300, 260)], fill=(62, 58, 52))
for cx, top in ((24, 276), (184, 276), (344, 104)):
    for y in range(top, 490, 11):
        d.line([cx, y, cx + rng.randrange(112, 142), y], fill=(104, 98, 86), width=4)
put(stained(small(im, 256, 256), 8, 0.4), 1792, 1792, 0.95)


put(stained(Image.new("RGB", HALF, (212, 210, 200)), 8, 0.28), 256, 1920, 0.28)  # enamel

# --- offices, schools and hospitals ------------------------------------------------------------------
# A blackboard, the last lesson still on it.
im, d = big_draw(512, 256, (38, 52, 46))
smear = Image.new("L", im.size, 0)
sd = ImageDraw.Draw(smear)
for _ in range(16):
    x, y = rng.randrange(-60, 900), rng.randrange(20, 480)
    sd.line([x, y, x + rng.randrange(120, 340), y + rng.randrange(-60, 60)], fill=rng.randrange(14, 34), width=rng.randrange(30, 70))
im.paste((150, 158, 150), (0, 0), smear.filter(ImageFilter.GaussianBlur(14)))
d = ImageDraw.Draw(im)
chalk = (206, 210, 200)


def scrawl(x, y, wide, tall):
    """A word, joined up, that nobody will ever read."""
    pts = [(x + i * 5, y + math.sin(i * 1.9 + x) * tall * (0.5 + 0.5 * math.sin(i * 0.7 + y))) for i in range(int(wide / 5))]
    d.line(pts, fill=chalk, width=4, joint="curve")


x = 40
for wide in (150, 90, 190):
    scrawl(x, 52, wide, 17)
    x += wide + 34
d.line([40, 88, 500, 92], fill=chalk, width=4)
for j in range(5):
    x = 48
    while x < 470:
        wide = rng.randrange(36, 110)
        scrawl(x, 136 + j * 56, wide, 11)
        x += wide + 24
for i, (a, b) in enumerate((((640, 400), (900, 400)), ((900, 400), (900, 190)), ((900, 190), (640, 400)))):  # a triangle
    d.line([*a, *b], fill=chalk, width=5)
d.rectangle([872, 372, 900, 400], outline=chalk, width=4)
d.arc([590, 350, 690, 450], -40, 0, fill=(204, 176, 110), width=4)
scrawl(740, 436, 60, 9); scrawl(926, 290, 50, 9); scrawl(700, 262, 60, 9)
put(small(im, 512, 256), 512, 1792, 0.85)
# An eye test, and how a person's put together.
im, d = big_draw(128, 256, (206, 200, 180), 4)
y = 60
for j, size in enumerate((150, 104, 76, 54, 38, 26, 18)):
    n = j + 1
    for i in range(n):  # tumbling Es
        x = 256 + (i - (n - 1) / 2) * size * 1.6
        e = size / 2
        k = (i * 3 + j) % 4
        bars = [(-e, -e, -e * 0.6, e)] + [(-e, q * e - e * 0.2, e, q * e + e * 0.2) for q in (-0.8, 0, 0.8)]
        for a, b, c, f in bars:
            for _ in range(k):
                a, b, c, f = -b, a, -f, c
            d.rectangle([x + min(a, c), y + e + min(b, f), x + max(a, c), y + e + max(b, f)], fill=(28, 26, 26))
    y += size + 44
put(stained(small(im, 128, 256), 6, 0.3), 1024, 1792, 0.9)
im, d = big_draw(128, 256, (210, 200, 174), 4)
bone, flesh = (226, 218, 196), (176, 92, 78)
d.rectangle([24, 24, 488, 84], fill=(70, 88, 96))
d.ellipse([206, 120, 306, 250], fill=flesh); d.rectangle([236, 240, 276, 290], fill=flesh)
d.polygon([(150, 290), (362, 290), (330, 560), (182, 560)], fill=flesh)
for s in (-1, 1):
    d.line([256 + s * 96, 305, 256 + s * 134, 450, 256 + s * 150, 600], fill=flesh, width=40, joint="curve")
    d.line([256 + s * 40, 545, 256 + s * 50, 740, 256 + s * 46, 940], fill=flesh, width=58, joint="curve")
    d.line([256 + s * 40, 565, 256 + s * 50, 740, 256 + s * 46, 930], fill=bone, width=13)
    for j in range(6):
        d.arc([256 - 66 if s < 0 else 256 - 8, 316 + j * 26, 256 + 8 if s < 0 else 256 + 66, 356 + j * 26], 180 if s < 0 else 270, 270 if s < 0 else 360, fill=bone, width=8)
    for j in range(5):
        yy = 190 + j * 150
        d.line([256 + s * 60, yy, 256 + s * 172, yy - 20], fill=(60, 56, 52), width=3)
        d.rectangle([256 + s * 206 - 32, yy - 28, 256 + s * 206 + 32, yy - 20], fill=(60, 56, 52)); d.rectangle([256 + s * 206 - 32, yy - 12, 256 + s * 206 + 16, yy - 4], fill=(60, 56, 52))
d.line([256, 290, 256, 550], fill=bone, width=15)
put(stained(small(im, 128, 256), 6, 0.3), 1152, 1792, 0.9)
# A map of somewhere else.
im, d = big_draw(256, 256, (124, 150, 158), 2)
for g in range(0, 512, 64):
    d.line([g, 0, g, 512], fill=(108, 134, 142), width=2); d.line([0, g, 512, g], fill=(108, 134, 142), width=2)
for cx, cy, r, c in ((150, 170, 110, (188, 178, 128)), (330, 130, 86, (170, 156, 112)), (360, 330, 120, (150, 164, 112)), (170, 390, 66, (196, 160, 120))):
    p = [rng.uniform(0, 6) for _ in range(3)]
    pts = [(cx + math.cos(t) * r * (1 + 0.24 * math.sin(3 * t + p[0]) + 0.13 * math.sin(7 * t + p[1]) + 0.05 * math.sin(17 * t + p[2])), cy + math.sin(t) * r * 0.8 * (1 + 0.24 * math.sin(3 * t + p[0]) + 0.13 * math.sin(7 * t + p[1]))) for t in np.linspace(0, math.tau, 160)]
    d.polygon(pts, fill=c); d.line(pts + pts[:1], fill=(92, 84, 66), width=3)
    x, y = cx - r * 0.4, cy - r * 0.3
    run = [(x, y)]
    for _ in range(9):
        x += r * 0.09; y += rng.uniform(-0.04, 0.13) * r
        run.append((x, y))
    d.line(run, fill=(92, 122, 138), width=4)
    for _ in range(4):
        x, y = cx + rng.uniform(-0.4, 0.4) * r, cy + rng.uniform(-0.3, 0.3) * r
        d.ellipse([x - 4, y - 4, x + 4, y + 4], fill=(120, 40, 34)); d.rectangle([x + 9, y - 3, x + 34, y + 1], fill=(64, 56, 46))
d.rectangle([4, 4, 507, 507], outline=(74, 62, 48), width=8)
put(stained(small(im, 256, 256), 9, 0.35), 1536, 1792, 0.9)
# A cork board with everything that was ever pinned to it.
im = cloth(Image.new("RGB", (512, 512), (150, 108, 68)), "hessian", 0.35)
for _ in range(17):
    w, h = rng.randrange(70, 130), rng.randrange(80, 150)
    c = rng.choice([(206, 200, 182), (206, 200, 182), (196, 184, 140), (150, 170, 176), (190, 140, 124)])
    slip = Image.new("RGBA", (w, h), c + (255,))
    e = ImageDraw.Draw(slip)
    e.rectangle([10, 12, w - 24, 19], fill=(50, 46, 44))
    for y in range(32, h - 10, 10):
        e.line([10, y, w - rng.randrange(10, 34), y], fill=(112, 106, 98), width=3)
    e.ellipse([w / 2 - 6, 1, w / 2 + 6, 13], fill=rng.choice([(150, 36, 30), (40, 70, 120), (180, 150, 50)]))
    slip = slip.rotate(rng.uniform(-9, 9), expand=True, resample=Image.BICUBIC)
    at = (rng.randrange(8, 500 - slip.width), rng.randrange(8, 500 - slip.height))
    im.paste((58, 40, 26), (at[0] + 5, at[1] + 6), slip.getchannel("A").point(lambda v: v // 3))
    im.paste(slip, at, slip)
put(stained(small(im, 256, 256), 7, 0.25), 1792, 512, 0.95)


# --- wallpaper ----------------------------------------------------------------------------------------
def paper(kind):
    n, k = 512, 2
    g = 256
    bg = [(186, 176, 146), (140, 152, 146), (190, 172, 152)][kind]
    im, d = big_draw(n, n, bg)
    m = n * k
    if kind == 0:  # stripes
        for x in range(0, m, 128):
            d.rectangle([x, 0, x + 56, m], fill=(168, 162, 128)); d.rectangle([x + 64, 0, x + 67, m], fill=(142, 116, 76)); d.rectangle([x + 117, 0, x + 120, m], fill=(142, 116, 76))
    else:
        def sprig(x, y, r, a, b):
            for dx in (-m, 0, m):
                for dy in (-m, 0, m):
                    if not (-r * 2 < x + dx < m + r * 2 and -r * 2 < y + dy < m + r * 2):
                        continue
                    X, Y = x + dx, y + dy
                    if kind == 1:  # a trellis, with a leafy sprig in each gap
                        for q in (-1, 1):
                            for o in (0, 9):
                                d.line([X - g / 2, Y + o - g / 2 * q, X + g / 2, Y + o + g / 2 * q], fill=a, width=5)
                        for t in (-0.95, -0.45, 0.45, 0.95):
                            px, py = X + math.sin(t) * 34, Y + 14 - math.cos(t) * 40
                            d.line([X, Y + 46, px, py], fill=b, width=4)
                            d.ellipse([px - 10, py - 13, px + 10, py + 13], fill=a)
                        d.line([X, Y + 46, X, Y - 34], fill=b, width=4)
                        d.ellipse([X - 12, Y - 52, X + 12, Y - 26], fill=a)
                    else:  # roses
                        for s in (-1, 1):
                            d.polygon([(X, Y + r * 0.3), (X + s * r * 1.1, Y + r * 0.15), (X + s * r * 0.9, Y + r * 0.75)], fill=b)
                        d.line([X, Y, X, Y + r * 1.7], fill=b, width=6)
                        for q, c in ((0.72, a), (0.5, tuple(int(v * 1.12) for v in a)), (0.26, tuple(int(v * 0.8) for v in a))):
                            d.ellipse([X - r * q, Y - r * q, X + r * q, Y + r * q], fill=c)
        for j in range(m // g):
            for i in range(m // g):
                sprig(i * g + g / 2 + (g / 2 if j % 2 else 0), j * g + g / 2, 96 if kind == 1 else 44, (172, 184, 178) if kind == 1 else (164, 92, 84), (112, 130, 122) if kind == 1 else (112, 122, 88))
    im = small(im, n, n)
    # Faded unevenly, the same at both edges.
    y, x = np.mgrid[0:n, 0:n].astype(np.float32) / n * math.tau
    fade = 1 + 0.035 * np.sin(x + 1.3 * np.sin(y)) + 0.03 * np.sin(2 * y + np.sin(x))
    return Image.fromarray(np.clip(np.asarray(im, np.float32) * fade[..., None], 0, 255).astype(np.uint8))


os.makedirs(OUT, exist_ok=True)
sheet.save(os.path.join(OUT, "things.png"))
shine.resize((256, 256), Image.NEAREST).save(os.path.join(OUT, "shine.png"))
for k in range(3):
    paper(k).save(os.path.join(OUT, f"paper{k}.png"))
