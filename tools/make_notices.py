"""What's been pasted and sprayed on the walls of the towns: notices, posters and graffiti.

Writes assets/textures/weather/notices.png (2048 x 2048): two rows of eight posters, 256 x 384 each,
then four rows of four scrawls, 512 x 320 each. Alpha is where there's paper or paint. Everything
is drawn here from words, shapes and strokes; the wear on it is wide and soft, never grain.

    python3 tools/make_notices.py
"""
import math
import os
import random

import numpy as np
from PIL import Image, ImageChops, ImageDraw, ImageFilter, ImageFont

HERE = os.path.dirname(__file__)
OUT = os.path.join(HERE, "..", "assets", "textures", "weather", "notices.png")
FONTS = os.path.join(HERE, "..", "assets", "fonts")
random.seed(11)
W, H, S = 256, 384, 2  # drawn at twice the size


def font(size, heavy=True):
    return ImageFont.truetype(os.path.join(FONTS, "BarlowCondensed-SemiBold.ttf" if heavy else "BarlowCondensed-Medium.ttf"), size * S)


def fit(d, text, wide, size, heavy=True):
    while size > 8 and d.textlength(text, font=font(size, heavy)) > wide * S:
        size -= 1
    return font(size, heavy)


def words(d, y, text, size, fill, wide=220, heavy=True, x=W / 2):
    f = fit(d, text, wide, size, heavy)
    d.text((x * S, y * S), text, font=f, fill=fill, anchor="ma")
    return y + (f.size / S) * 1.06


def blob(w, h, cells, lo, hi):
    """Wide soft light and dark."""
    g = Image.fromarray((np.random.default_rng(random.randrange(1 << 30)).random((cells, cells)) * 255).astype(np.uint8), "L")
    return g.resize((w, h), Image.BICUBIC).point(lambda v: int(lo + (hi - lo) * v / 255))


def paper(colour):
    im = Image.new("RGB", (W * S, H * S), colour)
    return im, ImageDraw.Draw(im)


def finish(im):
    """Sun, damp and torn edges."""
    im = im.resize((W, H), Image.LANCZOS)
    shade = blob(W, H, 5, 165, 255)
    im = ImageChops.multiply(im, Image.merge("RGB", [shade, shade.point(lambda v: int(v * 0.97)), shade.point(lambda v: int(v * 0.90))]))
    # Creases where it was folded, and a tide mark of damp from below.
    d = ImageDraw.Draw(im, "RGBA")
    d.line([(0, H // 2 + random.randint(-9, 9)), (W, H // 2 + random.randint(-9, 9))], fill=(255, 250, 235, 46), width=2)
    d.line([(W // 2 + random.randint(-7, 7), 0), (W // 2 + random.randint(-7, 7), H)], fill=(30, 24, 18, 40), width=2)
    # Corners and strips gone.
    a = Image.new("L", (W, H), 0)
    m = 9
    edge = []
    for t in range(0, 25):
        edge.append((m + (W - 2 * m) * t / 24, m + random.uniform(-3, 3)))
    for t in range(1, 25):
        edge.append((W - m + random.uniform(-3, 3), m + (H - 2 * m) * t / 24))
    for t in range(1, 25):
        edge.append((W - m - (W - 2 * m) * t / 24, H - m + random.uniform(-3, 3)))
    for t in range(1, 24):
        edge.append((m + random.uniform(-3, 3), H - m - (H - 2 * m) * t / 24))
    ad = ImageDraw.Draw(a)
    ad.polygon(edge, fill=255)
    for cx, cy in random.sample([(0, 0), (W, 0), (0, H), (W, H)], random.choice([1, 1, 2])):
        r1, r2 = random.uniform(40, 110), random.uniform(40, 110)
        sx, sy = (1 if cx == 0 else -1), (1 if cy == 0 else -1)
        mid = (cx + sx * r1 * random.uniform(0.3, 0.55), cy + sy * r2 * random.uniform(0.3, 0.55))
        ad.polygon([(cx, cy), (cx + sx * r1, cy), (cx + sx * r1 * 0.85, cy + sy * 14), mid, (cx + sx * 12, cy + sy * r2 * 0.9), (cx, cy + sy * r2)], fill=0)
    a = a.filter(ImageFilter.GaussianBlur(0.8))
    im.putalpha(a)
    return im


INK, RED, CREAM = (28, 27, 26), (150, 28, 22), (222, 212, 186)


def curfew():
    im, d = paper((218, 208, 180))
    d.rectangle([0, 0, W * S, 92 * S], fill=RED)
    words(d, 12, "CURFEW", 72, CREAM)
    y = words(d, 104, "20:00 TO 06:00", 44, INK)
    for t in ["ANYONE ON THE STREETS", "AFTER DARK WILL BE", "FIRED UPON"]:
        y = words(d, y + 3, t, 27, INK)
    d.line([(30 * S, (y + 14) * S), ((W - 30) * S, (y + 14) * S)], fill=INK, width=3 * S)
    y = words(d, y + 24, "BY ORDER OF THE GARRISON", 22, RED)
    words(d, y + 4, "FORT ALDOUS", 20, INK, heavy=False)
    return im


def missing(name, age, seen, hair, coat):
    im, d = paper((232, 230, 220))
    words(d, 10, "MISSING", 66, INK)
    x0, y0, x1, y1 = 58 * S, 88 * S, 198 * S, 242 * S
    d.rectangle([x0, y0, x1, y1], fill=(150, 150, 142))
    cx = (x0 + x1) // 2
    d.ellipse([cx - 82, y1 - 92, cx + 82, y1 + 90], fill=coat)
    d.rectangle([cx - 20, y1 - 120, cx + 20, y1 - 74], fill=(172, 146, 126))
    d.ellipse([cx - 56, y0 + 26, cx + 56, y0 + 168], fill=hair)
    d.ellipse([cx - 44, y0 + 50, cx + 44, y0 + 178], fill=(196, 168, 146))
    d.pieslice([cx - 52, y0 + 28, cx + 52, y0 + 128], 180, 360, fill=hair)
    for e in (-18, 18):
        d.ellipse([cx + e - 6, y0 + 104, cx + e + 6, y0 + 112], fill=(50, 40, 36))
    d.line([(cx - 14, y0 + 150), (cx + 14, y0 + 150)], fill=(126, 84, 76), width=4)
    d.rectangle([x0 - 30, y1, x1 + 30, y1 + 96], fill=(232, 230, 220))
    d.rectangle([x0, y0, x1, y1], outline=INK, width=3)
    y = words(d, 248, name, 36, INK)
    y = words(d, y, age, 24, INK, heavy=False)
    words(d, y, seen, 22, RED)
    return im


def rations():
    im, d = paper((70, 92, 70))
    d.rectangle([14 * S, 14 * S, (W - 14) * S, (H - 14) * S], outline=CREAM, width=4 * S)
    # A loaf.
    d.rounded_rectangle([66 * S, 60 * S, 190 * S, 128 * S], 34 * S, fill=(206, 150, 80))
    for i in range(4):
        x = (88 + i * 26) * S
        d.line([(x, 72 * S), (x - 14 * S, 100 * S)], fill=(150, 98, 46), width=5 * S)
    y = words(d, 146, "RATION POINT", 46, CREAM, 200)
    y = words(d, y + 4, "ONE LOAF, ONE TIN,", 27, CREAM, 200)
    y = words(d, y, "ONE LITRE A HEAD", 27, CREAM, 200)
    y = words(d, y + 16, "BRING YOUR CARD", 30, (232, 190, 96), 200)
    words(d, y + 6, "NO CARD, NO BREAD", 24, CREAM, 200)
    return im


def tide():
    im, d = paper((140, 26, 20))
    for i in range(5):
        y = (226 + i * 34) * S
        pts = [(x * S, y + math.sin(x / 26 + i * 1.3) * 11 * S) for x in range(-4, W + 8, 4)]
        d.line(pts, fill=(28, 14, 12), width=(10 + i * 2) * S, joint="curve")
    d.ellipse([78 * S, 84 * S, 178 * S, 184 * S], fill=CREAM)
    d.ellipse([92 * S, 78 * S, 192 * S, 178 * S], fill=(140, 26, 20))
    words(d, 18, "THE TIDE", 58, CREAM)
    words(d, 330, "TAKES IT ALL BACK", 32, CREAM)
    return im


def union():
    im, d = paper((30, 62, 98))
    c, y = W / 2 * S, 150 * S
    d.ellipse([c - 18 * S, y - 92 * S, c + 18 * S, y - 56 * S], outline=CREAM, width=8 * S)
    d.line([(c, y - 56 * S), (c, y + 60 * S)], fill=CREAM, width=12 * S)
    d.line([(c - 42 * S, y - 34 * S), (c + 42 * S, y - 34 * S)], fill=CREAM, width=11 * S)
    d.arc([c - 70 * S, y - 70 * S, c + 70 * S, y + 64 * S], 15, 165, fill=CREAM, width=12 * S)
    y = words(d, 236, "HARBOUR UNION", 42, CREAM)
    y = words(d, y + 2, "WORK. FUEL. A DRY BED.", 27, (232, 190, 96))
    words(d, y + 4, "ASK ON THE QUAY, PORT MERROW", 21, CREAM, heavy=False)
    return im


def evacuate():
    im, d = paper((226, 178, 52))
    d.rectangle([0, 0, W * S, 70 * S], fill=INK)
    words(d, 8, "EVACUATION", 54, (226, 178, 52))
    y = 92
    d.polygon([(38 * S, 150 * S), (150 * S, 150 * S), (150 * S, 118 * S), (222 * S, 172 * S), (150 * S, 226 * S), (150 * S, 194 * S), (38 * S, 194 * S)], fill=INK)
    words(d, 76, "ASSEMBLY POINT", 34, INK)
    y = words(d, 240, "ONE BAG EACH", 34, INK)
    y = words(d, y, "NO ANIMALS. NO VEHICLES.", 25, INK)
    words(d, y + 8, "BUSES LEAVE ON THE HOUR", 23, RED)
    return im


def water():
    im, d = paper((214, 222, 218))
    d.polygon([(128 * S, 40 * S), (178 * S, 126 * S), (78 * S, 126 * S)], fill=(34, 108, 112))
    d.ellipse([74 * S, 86 * S, 182 * S, 190 * S], fill=(34, 108, 112))
    d.line([(66 * S, 186 * S), (190 * S, 54 * S)], fill=RED, width=13 * S)
    y = words(d, 208, "DO NOT DRINK", 48, RED)
    y = words(d, y, "FROM THE TAPS", 36, INK)
    y = words(d, y + 6, "CLEAN WELLS ARE MARKED", 24, INK)
    words(d, y, "THE WELLKEEPERS", 22, (34, 108, 112))
    return im


def gig():
    im, d = paper((26, 24, 30))
    for i in range(9):
        a = math.radians(200 + i * 17.5)
        d.polygon([(128 * S, 208 * S), ((128 + 330 * math.cos(a - 0.07)) * S, (208 + 330 * math.sin(a - 0.07)) * S), ((128 + 330 * math.cos(a + 0.07)) * S, (208 + 330 * math.sin(a + 0.07)) * S)], fill=(196, 84, 44))
    d.ellipse([80 * S, 160 * S, 176 * S, 256 * S], fill=(232, 190, 96))
    d.rectangle([0, 212 * S, W * S, H * S], fill=(26, 24, 30))
    y = words(d, 222, "MIDSUMMER DANCE", 42, (232, 190, 96))
    y = words(d, y, "PINEWICK CORN HALL", 28, CREAM)
    y = words(d, y + 4, "SATURDAY 21 JUNE, 7.30", 24, CREAM, heavy=False)
    words(d, y + 4, "BAR. BAND. BUS HOME.", 24, (196, 84, 44))
    return im


def circus():
    im, d = paper((226, 214, 186))
    for i in range(0, 16, 2):
        d.polygon([(128 * S, 60 * S), ((i * 16) * S, 200 * S), ((i * 16 + 16) * S, 200 * S)], fill=(168, 40, 34))
    d.line([(128 * S, 60 * S), (128 * S, 34 * S)], fill=INK, width=4 * S)
    d.polygon([(128 * S, 34 * S), (160 * S, 43 * S), (128 * S, 52 * S)], fill=(34, 80, 120))
    d.rectangle([18 * S, 200 * S, 238 * S, 238 * S], fill=(34, 80, 120))
    y = words(d, 246, "BELLWETHER'S", 40, (168, 40, 34))
    y = words(d, y, "TRAVELLING CIRCUS", 32, INK)
    words(d, y + 6, "QUEENSWELL GREEN, ONE WEEK", 22, INK, heavy=False)
    return im


def soap():
    im, d = paper((86, 142, 150))
    d.ellipse([34 * S, 74 * S, 222 * S, 230 * S], fill=(236, 226, 200))
    d.rounded_rectangle([78 * S, 122 * S, 178 * S, 186 * S], 22 * S, fill=(218, 126, 96))
    words(d, 134, "HOLM'S", 34, CREAM, 90)
    y = words(d, 18, "BRIGHT AS MORNING", 34, CREAM)
    y = words(d, 246, "HOLM'S SOAP", 48, CREAM)
    words(d, y + 2, "MADE IN CINDERBROOK SINCE 1904", 21, CREAM, heavy=False)
    return im


def rail():
    im, d = paper((222, 206, 164))
    d.rectangle([14 * S, 14 * S, 242 * S, 220 * S], fill=(112, 160, 176))
    d.polygon([(14 * S, 170 * S), (92 * S, 70 * S), (140 * S, 128 * S), (182 * S, 84 * S), (242 * S, 160 * S), (242 * S, 220 * S), (14 * S, 220 * S)], fill=(64, 96, 88))
    d.polygon([(92 * S, 70 * S), (72 * S, 96 * S), (92 * S, 104 * S), (110 * S, 92 * S)], fill=(236, 234, 226))
    d.polygon([(104 * S, 220 * S), (124 * S, 150 * S), (132 * S, 150 * S), (166 * S, 220 * S)], fill=(150, 118, 76))
    y = words(d, 228, "SEE SAINT ORRIN", 42, (120, 40, 30))
    y = words(d, y, "BY RAIL", 34, INK)
    words(d, y + 6, "DAILY FROM VARNHOLT CENTRAL", 21, INK, heavy=False)
    return im


def wanted():
    im, d = paper((206, 188, 146))
    words(d, 10, "WANTED", 70, INK)
    d.rectangle([66 * S, 92 * S, 190 * S, 226 * S], fill=(120, 108, 84))
    c = 128 * S
    d.ellipse([c - 70, 186 * S, c + 70, 300 * S], fill=(44, 42, 38))
    d.ellipse([c - 48, 108 * S, c + 48, 200 * S], fill=(44, 42, 38))
    d.rectangle([c - 40, 140 * S, c + 40, 152 * S], fill=(188, 164, 136))
    for e in (-18, 18):
        d.ellipse([c + e - 6, 143 * S, c + e + 6, 149 * S], fill=INK)
    d.rectangle([66 * S, 226 * S, 190 * S, 306 * S], fill=(206, 188, 146))
    d.rectangle([66 * S, 92 * S, 190 * S, 226 * S], outline=INK, width=4)
    y = words(d, 232, "THE SEXTON", 44, RED)
    y = words(d, y, "FOR MURDER AND GRAVE ROBBING", 22, INK)
    words(d, y + 6, "REWARD PAID IN MEDICINE", 26, INK)
    return im


def lines():
    im, d = paper((32, 32, 34))
    d.polygon([(148 * S, 36 * S), (84 * S, 148 * S), (124 * S, 148 * S), (104 * S, 236 * S), (178 * S, 112 * S), (136 * S, 112 * S)], fill=(228, 140, 34))
    y = words(d, 248, "POWER COMES BACK", 40, CREAM)
    y = words(d, y, "STREET BY STREET", 32, (228, 140, 34))
    words(d, y + 6, "THE VARNHOLT LINEMEN", 23, CREAM, heavy=False)
    return im


def chapter():
    im, d = paper((236, 230, 208))
    c = 128 * S
    d.ellipse([c - 74 * S, 42 * S, c + 74 * S, 190 * S], outline=(122, 96, 44), width=7 * S)
    for i in range(8):
        a = math.radians(i * 45)
        d.line([(c, 116 * S), (c + 70 * S * math.cos(a), 116 * S + 70 * S * math.sin(a))], fill=(122, 96, 44), width=5 * S)
    d.ellipse([c - 18 * S, 98 * S, c + 18 * S, 134 * S], fill=(122, 96, 44))
    y = words(d, 210, "THE DOOR IS OPEN", 40, INK)
    y = words(d, y, "BREAD, BANDAGES", 30, INK)
    y = words(d, y, "AND NO QUESTIONS", 30, INK)
    words(d, y + 8, "THE CHAPTER OF ORRIN", 23, (122, 96, 44))
    return im


# Letters as strokes, on a grid 4 wide and 6 tall (y down).
GLYPHS = {
    "A": ["06 20 46", "14 34"], "B": ["06 00 30 41 32 02", "32 44 36 06"], "C": ["41 20 01 05 26 45"], "D": ["00 06 26 44 42 20 00"], "E": ["40 00 06 46", "03 33"],
    "F": ["40 00 06", "03 33"], "G": ["41 20 01 05 26 45 43 23"], "H": ["00 06", "40 46", "03 43"], "I": ["20 26"], "J": ["40 45 26 05"], "K": ["00 06", "40 03 46"],
    "L": ["00 06 46"], "M": ["06 00 23 40 46"], "N": ["06 00 46 40"], "O": ["20 01 05 26 45 41 20"], "P": ["06 00 30 41 32 03"], "Q": ["20 01 05 26 45 41 20", "34 46"],
    "R": ["06 00 30 41 32 03 46"], "S": ["41 20 01 13 34 45 26 05"], "T": ["00 40", "20 26"], "U": ["00 05 26 45 40"], "V": ["00 26 40"], "W": ["00 16 22 36 40"],
    "X": ["00 46", "40 06"], "Y": ["00 23 40", "23 26"], "Z": ["00 40 06 46"], "0": ["20 01 05 26 45 41 20", "41 05"], "1": ["11 20 26"], "2": ["01 20 41 42 06 46"],
    "3": ["00 40 23 44 35 26 05"], "7": ["00 40 16"], ".": ["25 26"], "'": ["20 21"], "?": ["01 20 41 23 24", "26 26"], ">": ["01 43 05"], "-": ["13 33"],
}


def smooth(pts, n=10):
    p = [pts[0]] + pts + [pts[-1]]
    out = []
    for i in range(1, len(p) - 2):
        for k in range(n):
            t = k / n
            q = []
            for a, b, c, d in zip(p[i - 1], p[i], p[i + 1], p[i + 2]):
                # A tight Catmull-Rom, so letters keep their corners but were made by an arm.
                m0, m1 = (c - a) * 0.28, (d - b) * 0.28
                q.append((2 * t**3 - 3 * t**2 + 1) * b + (t**3 - 2 * t**2 + t) * m0 + (-2 * t**3 + 3 * t**2) * c + (t**3 - t**2) * m1)
            out.append(tuple(q))
    out.append(p[-2])
    return out


def scrawl(rows, colour, brush=13, extra=None):
    """Words put up with a spray can: soft edges, runs where it was held too long."""
    w, h = 512 * S, 320 * S
    a = Image.new("L", (w, h), 0)
    d = ImageDraw.Draw(a)
    drips = []

    def stroke(pts):
        for x, y in pts:
            r = brush * S * 0.5 * random.uniform(0.94, 1.06)
            d.ellipse([x - r, y - r, x + r, y + r], fill=255)
        if random.random() < 0.34:
            drips.append(max(pts, key=lambda p: p[1]))

    if rows:
        tall = min(150, 270 / len(rows) - 22)
        for ri, row in enumerate(rows):
            step = min(tall * 0.86, 460 / len(row))
            x0 = (512 - step * len(row)) / 2 + random.uniform(-10, 10)
            y0 = (320 - (tall + 26) * len(rows)) / 2 + ri * (tall + 26) + 10
            lean = random.uniform(-0.05, 0.03)
            for ci, ch in enumerate(row):
                for s in GLYPHS.get(ch, []):
                    pts = []
                    for g in s.split():
                        gx, gy = int(g[0]) / 4, int(g[1]) / 6
                        x = x0 + (ci + 0.08 + gx * 0.74) * step + random.uniform(-0.03, 0.03) * step - gy * step * 0.06
                        y = y0 + gy * tall + random.uniform(-0.035, 0.035) * tall + (x - 256) * lean
                        pts.append((x * S, y * S))
                    dense = smooth(pts, 26)
                    stroke(dense)
    if extra:
        extra(stroke)
    for x, y in drips:
        long = random.uniform(16, 62) * S
        r = brush * S * 0.16
        d.line([(x, y), (x, y + long)], fill=235, width=int(r * 2))
        d.ellipse([x - r * 1.3, y + long - r, x + r * 1.3, y + long + r * 1.6], fill=235)
    # A mist of paint round it, and thin where the can ran low.
    core = a.filter(ImageFilter.GaussianBlur(1.6 * S))
    mist = a.filter(ImageFilter.GaussianBlur(9 * S)).point(lambda v: int(v * 0.42))
    a = ImageChops.lighter(core, mist).resize((512, 320), Image.LANCZOS)
    a = ImageChops.multiply(a, blob(512, 320, 6, 150, 240))
    edge = Image.new("L", (512, 320), 0)
    ImageDraw.Draw(edge).rectangle([6, 6, 505, 313], fill=255)
    a = ImageChops.multiply(a, edge.filter(ImageFilter.GaussianBlur(3)))
    im = Image.new("RGBA", (512, 320), colour + (0,))
    im.putalpha(a)
    return im


def waves(stroke):
    for i in range(3):
        stroke([(x * S, (110 + i * 52 + math.sin(x / 34 + i) * 17) * S) for x in range(90, 424, 3)])


def ring(stroke):
    stroke([((256 + 98 * math.cos(t / 40) * (1 + t / 6000)) * S, (160 + 98 * math.sin(t / 40)) * S) for t in range(0, 262)])
    stroke([((256 + 60 * (t / 50 - 1)) * S, (160 + 60 * (t / 50 - 1)) * S) for t in range(0, 100, 2)])
    stroke([((256 - 60 * (t / 50 - 1)) * S, (160 + 60 * (t / 50 - 1)) * S) for t in range(0, 100, 2)])


def arrow(stroke):
    stroke([(x * S, (170 + math.sin(x / 60) * 7) * S) for x in range(80, 420, 3)])
    stroke(smooth([(350 * S, 100 * S), (432 * S, 172 * S), (344 * S, 240 * S)], 40))


def bolt(stroke):
    stroke(smooth([(290 * S, 44 * S), (196 * S, 172 * S), (290 * S, 160 * S), (222 * S, 278 * S)], 50))


def tally(stroke):
    for g in range(3):
        for i in range(4):
            x = 84 + g * 124 + i * 23
            stroke([((x + random.uniform(-2, 2)) * S, y * S) for y in range(100, 226, 3)])
        if g < 2:
            stroke([((74 + g * 124 + k) * S, (206 - k * 0.86) * S) for k in range(0, 100, 2)])


BLACK, WHITE, BLOOD, BLUE, AMBER = (22, 22, 24), (214, 210, 200), (142, 22, 18), (28, 66, 112), (206, 128, 34)

posters = [
    curfew(), missing("ELSIE MARLOW", "AGED 9, RED COAT", "LAST SEEN PINEWICK", (74, 50, 34), (132, 36, 32)), rations(), tide(), union(), evacuate(), water(), gig(),
    circus(), soap(), rail(), wanted(), lines(), chapter(), missing("TOM HARGREAVE", "AGED 34, WALKS WITH A LIMP", "LAST SEEN HARROW END", (42, 38, 36), (58, 66, 78)), missing("RUTH & DAN COLE", "BROTHER AND SISTER", "WE ARE AT THE CHAPTER", (120, 84, 48), (70, 92, 74)),
]
scrawls = [
    scrawl(["THE TIDE", "IS COMING"], BLOOD), scrawl([], BLOOD, 17, waves), scrawl(["NO FOOD", "NO FUEL", "NO GOD"], BLACK), scrawl(["WHERE IS", "THE ARMY?"], WHITE),
    scrawl(["KEEP OUT"], BLOOD, 16), scrawl([], WHITE, 16, ring), scrawl(["LOOTERS", "WILL BE", "SHOT"], BLACK), scrawl([], BLACK, 18, arrow),
    scrawl(["MUM WE", "WENT NORTH"], WHITE, 11), scrawl(["DEAD", "INSIDE"], BLOOD, 15), scrawl([], AMBER, 19, bolt), scrawl([], BLACK, 11, tally),
    scrawl(["STAY AWAY", "FROM THE", "WATER"], BLUE, 12), scrawl(["CLEARED", "3-11"], AMBER, 12), scrawl(["REDMARCH", "BELONGS", "TO US"], WHITE, 12), scrawl(["GO HOME"], BLACK, 15),
]
sheet = Image.new("RGBA", (2048, 2048), (90, 84, 74, 0))
for i, p in enumerate(posters):
    sheet.paste(finish(p), (i % 8 * W, i // 8 * H))
for i, s in enumerate(scrawls):
    sheet.paste(s, (i % 4 * 512, 768 + i // 4 * 320))
sheet.save(OUT, compress_level=9)
print("notices", os.path.getsize(OUT) // 1024, "KB")
if os.environ.get("LOOK"):
    back = Image.new("RGBA", sheet.size, (138, 128, 112, 255))
    back.alpha_composite(sheet)
    back.convert("RGB").resize((1400, 1400), Image.LANCZOS).save(os.environ["LOOK"], quality=90)
