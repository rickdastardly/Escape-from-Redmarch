"""What shops sell: assets/textures/home/stores.png (2048 x 2048), one sheet of cartons, tins,
bottles and posters, so that a whole shop's stock is one draw. Where each thing is on it, and how
big it is, is in `src/stores.rs`. Every brand is made up. Drawn with the fonts the game has; soft
shapes and wear, never grain.

    python3 tools/make_stores.py
"""
import math
import os
import random

import numpy as np
from PIL import Image, ImageChops, ImageDraw, ImageFilter, ImageFont

HERE = os.path.join(os.path.dirname(__file__), "..", "assets")
FONTS = {k: os.path.join(HERE, "fonts", f) for k, f in {"b": "Barlow-SemiBold.ttf", "m": "Barlow-Medium.ttf", "c": "BarlowCondensed-SemiBold.ttf", "l": "BarlowCondensed-Medium.ttf"}.items()}
S = 2048
rng = random.Random(29)
sheet = Image.new("RGB", (S, S), (96, 90, 82))

CREAM, INK, WHITE = (232, 224, 204), (30, 30, 34), (236, 236, 232)
RED, NAVY, GREEN, MUST, TEAL, BROWN = (160, 40, 34), (34, 52, 92), (46, 92, 58), (204, 152, 46), (40, 112, 116), (92, 58, 36)
ORANGE, SKY, GREY, PINK, BLACK, OLIVE = (204, 96, 34), (112, 158, 186), (140, 142, 140), (206, 138, 134), (34, 34, 36), (98, 100, 58)


def fit(d, box, text, font, colour, anchor="mm", most=400):
    """As big as goes in the box."""
    x0, y0, x1, y1 = box
    size = most
    while size > 6:
        f = ImageFont.truetype(FONTS[font], size)
        a = d.multiline_textbbox((0, 0), text, font=f, spacing=size * 0.05, align="center")
        if a[2] - a[0] <= x1 - x0 and a[3] - a[1] <= y1 - y0:
            break
        size -= max(1, size // 24)
    d.multiline_text(((x0 + x1) / 2, (y0 + y1) / 2), text, font=f, fill=colour, anchor=anchor, spacing=size * 0.05, align="center")


def small_print(d, box, colour, rows=6):
    """Lines too small to read: what's in it and how to keep it."""
    x0, y0, x1, y1 = box
    step = (y1 - y0) / rows
    for r in range(rows):
        x = x0
        while x < x1 - 8:
            w = rng.uniform(8, 34)
            d.rounded_rectangle([x, y0 + r * step, min(x + w, x1), y0 + r * step + max(2, step * 0.42)], 1, fill=colour)
            x += w + 5


def bars(d, box):
    x0, y0, x1, y1 = box
    d.rectangle([x0 - 3, y0 - 3, x1 + 3, y1 + 3], fill=(238, 238, 234))
    x = x0
    while x < x1 - 1:
        w = rng.choice([1, 1, 2, 3])
        d.rectangle([x, y0, x + w - 1, y1], fill=(26, 26, 28))
        x += w + rng.choice([1, 2, 2, 3])


def mix(a, b, t):
    return tuple(round(p + (q - p) * t) for p, q in zip(a, b))


def aged(im, deep=0.16, edges=0.22):
    """Faded, a little grubby, rubbed along the edges."""
    w, h = im.size
    m = Image.new("L", (max(w // 4, 8), max(h // 4, 8)), 0)
    d = ImageDraw.Draw(m)
    for _ in range(9):
        r = rng.uniform(0.06, 0.3) * min(m.size)
        x, y = rng.uniform(0, m.width), rng.uniform(0, m.height)
        d.ellipse([x - r, y - r * 0.6, x + r, y + r * 0.6], fill=rng.randrange(50, 210))
    m = m.filter(ImageFilter.GaussianBlur(min(m.size) * 0.09)).resize((w, h), Image.BICUBIC)
    a = np.asarray(im, np.float32)
    dirt = np.asarray(m, np.float32)[..., None] / 255 * deep
    a = a * (1 - dirt * np.array([0.8, 1.0, 1.35]))
    y, x = np.mgrid[0:h, 0:w].astype(np.float32)
    rim = np.minimum(np.minimum(x, w - 1 - x) / w, np.minimum(y, h - 1 - y) / h)
    a = a * (1 - np.clip(1 - rim / 0.035, 0, 1)[..., None] * edges)
    grey = a.mean(-1, keepdims=True)
    a = grey + (a - grey) * 0.84
    return Image.fromarray(np.clip(a * 0.93 + 4, 0, 255).astype(np.uint8))


# --- little pictures for the fronts ---------------------------------------------------------------
def emblem(d, box, what, a, b):
    x0, y0, x1, y1 = box
    cx, cy, r = (x0 + x1) / 2, (y0 + y1) / 2, min(x1 - x0, y1 - y0) / 2
    if what == "sun":
        for i in range(16):
            t = i / 16 * math.tau
            d.polygon([(cx + math.cos(t - 0.07) * r * 0.6, cy + math.sin(t - 0.07) * r * 0.6), (cx + math.cos(t) * r, cy + math.sin(t) * r), (cx + math.cos(t + 0.07) * r * 0.6, cy + math.sin(t + 0.07) * r * 0.6)], fill=a)
        d.ellipse([cx - r * 0.52, cy - r * 0.52, cx + r * 0.52, cy + r * 0.52], fill=a)
    elif what == "wheat":
        d.line([(cx, y1), (cx, y0 + r * 0.3)], fill=a, width=max(2, int(r * 0.06)))
        for k in range(6):
            y = y0 + r * 0.25 + k * r * 0.24
            for s in (-1, 1):
                d.polygon([(cx, y + r * 0.2), (cx + s * r * 0.34, y - r * 0.02), (cx + s * r * 0.1, y - r * 0.12)], fill=a)
    elif what == "cup":
        d.rounded_rectangle([cx - r * 0.6, cy - r * 0.2, cx + r * 0.4, cy + r * 0.6], r * 0.2, fill=a)
        d.arc([cx + r * 0.2, cy - r * 0.1, cx + r * 0.75, cy + r * 0.4], -90, 90, fill=a, width=max(3, int(r * 0.12)))
        for k in range(3):
            x = cx - r * 0.35 + k * r * 0.25
            d.arc([x - r * 0.1, cy - r * 0.85, x + r * 0.1, cy - r * 0.3], 90, 270, fill=b, width=max(2, int(r * 0.07)))
    elif what == "cross":
        for s in ((0.28, 0.85), (0.85, 0.28)):
            d.rectangle([cx - r * s[0], cy - r * s[1], cx + r * s[0], cy + r * s[1]], fill=a)
    elif what == "fish":
        d.ellipse([cx - r * 0.8, cy - r * 0.34, cx + r * 0.45, cy + r * 0.34], fill=a)
        d.polygon([(cx + r * 0.3, cy), (cx + r * 0.9, cy - r * 0.4), (cx + r * 0.9, cy + r * 0.4)], fill=a)
        d.ellipse([cx - r * 0.6, cy - r * 0.12, cx - r * 0.48, cy], fill=b)
    elif what == "fruit":
        for x, y in ((-0.35, 0.1), (0.35, 0.1), (0, -0.25), (0, 0.4)):
            d.ellipse([cx + (x - 0.36) * r, cy + (y - 0.36) * r, cx + (x + 0.36) * r, cy + (y + 0.36) * r], fill=mix(a, b, 0.25 * (y + 0.3)))
        d.polygon([(cx, cy - r * 0.55), (cx + r * 0.45, cy - r * 0.95), (cx + r * 0.2, cy - r * 0.5)], fill=GREEN)
    elif what == "pill":
        d.rounded_rectangle([cx - r * 0.8, cy - r * 0.28, cx + r * 0.8, cy + r * 0.28], r * 0.28, fill=a)
        d.rounded_rectangle([cx, cy - r * 0.28, cx + r * 0.8, cy + r * 0.28], r * 0.28, fill=b)
        d.rectangle([cx, cy - r * 0.28, cx + r * 0.3, cy + r * 0.28], fill=b)
    elif what == "drop":
        d.polygon([(cx, cy - r * 0.9), (cx + r * 0.52, cy + r * 0.2), (cx - r * 0.52, cy + r * 0.2)], fill=a)
        d.ellipse([cx - r * 0.56, cy - r * 0.2, cx + r * 0.56, cy + r * 0.85], fill=a)
    elif what == "gear":
        for i in range(10):
            t = i / 10 * math.tau
            d.polygon([(cx + math.cos(t + k) * r * q, cy + math.sin(t + k) * r * q) for k, q in ((-0.16, 0.6), (-0.1, 0.92), (0.1, 0.92), (0.16, 0.6))], fill=a)
        d.ellipse([cx - r * 0.7, cy - r * 0.7, cx + r * 0.7, cy + r * 0.7], fill=a)
        d.ellipse([cx - r * 0.3, cy - r * 0.3, cx + r * 0.3, cy + r * 0.3], fill=b)
    elif what == "spark":
        d.polygon([(cx + r * 0.2, cy - r), (cx - r * 0.5, cy + r * 0.12), (cx - r * 0.02, cy + r * 0.12), (cx - r * 0.2, cy + r), (cx + r * 0.5, cy - r * 0.15), (cx + r * 0.04, cy - r * 0.15)], fill=a)
    elif what == "leaf":
        d.polygon([(cx - r * 0.8, cy + r * 0.6), (cx - r * 0.3, cy - r * 0.6), (cx + r * 0.8, cy - r * 0.7), (cx + r * 0.4, cy + r * 0.4)], fill=a)
        d.line([(cx - r * 0.8, cy + r * 0.6), (cx + r * 0.5, cy - r * 0.4)], fill=b, width=max(2, int(r * 0.07)))
    elif what == "hill":
        d.polygon([(x0, y1), (cx - r * 0.3, cy - r * 0.6), (cx + r * 0.2, y1)], fill=a)
        d.polygon([(cx - r * 0.4, y1), (cx + r * 0.4, cy - r * 0.2), (x1, y1)], fill=mix(a, b, 0.35))
    elif what == "star":
        d.polygon([(cx + math.sin(i / 10 * math.tau) * r * (0.9 if i % 2 == 0 else 0.4), cy - math.cos(i / 10 * math.tau) * r * (0.9 if i % 2 == 0 else 0.4)) for i in range(10)], fill=a)
    elif what == "wash":
        for x, y, q in ((-0.3, 0.2, 0.5), (0.35, 0.0, 0.42), (0.0, -0.5, 0.28), (0.5, -0.6, 0.16)):
            d.ellipse([cx + (x - q) * r, cy + (y - q) * r, cx + (x + q) * r, cy + (y + q) * r], outline=a, width=max(2, int(r * 0.08)))


# --- cartons: eight across, 256 square: the front, then one side ------------------------------------
# (brand, what it is, how much, back colour, band colour, ink, emblem, layout, width, height)
CARTONS = [
    ("SUNFIELD", "CORN\nFLAKES", "500 g", MUST, RED, WHITE, "sun", 0, 19, 28),
    ("OLD MILL", "PORRIDGE\nOATS", "1 kg", CREAM, BROWN, BROWN, "wheat", 1, 15, 22),
    ("CARRICK'S", "BREAKFAST\nTEA", "80 BAGS", RED, MUST, CREAM, "cup", 2, 13, 11),
    ("NORTHGATE", "CREAM\nCRACKERS", "200 g", NAVY, WHITE, WHITE, "star", 2, 20, 9),
    ("DOVE FARM", "PLAIN\nFLOUR", "1.5 kg", WHITE, NAVY, NAVY, "wheat", 1, 13, 20),
    ("PERLA", "SPAGHETTI", "500 g", TEAL, CREAM, CREAM, "wheat", 0, 9, 27),
    ("FROSTDALE", "MILK\nPOWDER", "400 g", SKY, WHITE, NAVY, "drop", 1, 13, 18),
    ("BRIGHTSIDE", "WASHING\nPOWDER", "2 kg", ORANGE, NAVY, WHITE, "wash", 0, 20, 26),
    ("LINDEN", "SUGAR\nCUBES", "500 g", WHITE, PINK, RED, "leaf", 2, 14, 8),
    ("MATCHLESS", "KITCHEN\nMATCHES", "250", MUST, BLACK, BLACK, "spark", 2, 12, 7),
    ("KESTREL", "SHORTBREAD", "300 g", GREEN, RED, CREAM, "hill", 2, 19, 9),
    ("RED MARCH", "RICE", "1 kg", CREAM, RED, RED, "hill", 1, 12, 19),
    ("PARALEX", "500 mg\nPARACETAMOL", "16 TABLETS", WHITE, TEAL, NAVY, "pill", 3, 11, 6),
    ("IBUREL", "200 mg\nIBUPROFEN", "24 TABLETS", WHITE, RED, NAVY, "pill", 3, 11, 6),
    ("ALLERCLEAR", "HAYFEVER\nRELIEF", "7 TABLETS", WHITE, GREEN, GREEN, "leaf", 3, 10, 7),
    ("CORVIN", "VITAMIN C\n1000 mg", "60 TABLETS", ORANGE, WHITE, WHITE, "fruit", 1, 8, 12),
    ("STERIFIX", "FABRIC\nPLASTERS", "40 ASSORTED", CREAM, RED, NAVY, "cross", 3, 12, 8),
    ("MERIDIAN", "COUGH\nSYRUP", "150 ml", WHITE, MUST, BROWN, "drop", 1, 6, 14),
    ("DENTAL-X", "FRESH MINT\nTOOTHPASTE", "100 ml", TEAL, WHITE, WHITE, "wash", 3, 19, 5),
    ("STERIFIX", "COTTON\nWOOL", "100 g", SKY, WHITE, NAVY, "cross", 1, 12, 16),
    ("CORVIN", "THROAT\nLOZENGES", "24", MUST, RED, RED, "leaf", 3, 10, 7),
    ("MEDILINE", "GLOVES\nLARGE", "100", WHITE, SKY, NAVY, "cross", 3, 22, 9),
    ("HALLDEN", "OIL FILTER\nHF 204", "1", NAVY, MUST, WHITE, "gear", 0, 10, 12),
    ("HALLDEN", "AIR FILTER\nHA 77", "1", NAVY, MUST, WHITE, "gear", 2, 25, 12),
    ("VOLTRA", "SPARK\nPLUGS", "SET OF 4", BLACK, ORANGE, WHITE, "spark", 0, 10, 10),
    ("VOLTRA", "HEADLAMP\nBULB H4", "12 V 60/55 W", BLACK, MUST, WHITE, "sun", 0, 7, 9),
    ("STAGG", "BRAKE\nPADS", "FRONT", RED, BLACK, WHITE, "gear", 2, 18, 9),
    ("STAGG", "WHEEL\nBEARING", "KIT", RED, BLACK, WHITE, "gear", 0, 11, 11),
    ("IRONSIDE", "WOOD SCREWS\n5 x 60", "200", OLIVE, CREAM, CREAM, "gear", 2, 14, 8),
    ("IRONSIDE", "NAILS\n75 mm", "2.5 kg", OLIVE, CREAM, CREAM, "gear", 1, 13, 13),
    ("GRIPWELL", "WORK\nGLOVES", "12 PAIRS", BROWN, MUST, CREAM, "star", 2, 26, 12),
    ("VOLTRA", "FUSES\nASSORTED", "120", CREAM, ORANGE, BLACK, "spark", 3, 12, 7),
]


def carton(n):
    brand, what, much, back, band, ink, pic, how, w, h = CARTONS[n]
    k = 4
    H = 256 * 2 if h >= w else round(176 * 2 * h / w)
    W = round(H * w / h)
    im = Image.new("RGB", (W, H), back)
    d = ImageDraw.Draw(im)
    second = mix(band, back, 0.12)
    on = WHITE if sum(band) < 330 else INK
    p = min(W, H) * 0.06
    if how == 0:
        d.polygon([(0, 0), (W, 0), (W, H * 0.24), (0, H * 0.34)], fill=band)
        fit(d, (p, p * 0.6, W - p, H * 0.23), brand, "b", on)
        fit(d, (p, H * 0.36, W - p, H * 0.60), what, "c", ink)
        emblem(d, (p, H * 0.62, W - p, H * 0.92), pic, mix(band, ink, 0.2), back)
        fit(d, (W * 0.58, H * 0.90, W - p, H - p * 0.6), much, "m", ink)
    elif how == 1:
        d.rectangle([0, H * 0.40, W, H * 0.68], fill=band)
        fit(d, (p, p, W - p, H * 0.13), brand, "b", ink)
        emblem(d, (p, H * 0.14, W - p, H * 0.38), pic, second, ink)
        fit(d, (p, H * 0.42, W - p, H * 0.66), what, "c", on)
        small_print(d, (p * 2, H * 0.73, W - p * 2, H * 0.86), mix(back, ink, 0.45), 4)
        fit(d, (p, H * 0.88, W - p, H - p), much, "m", ink)
    elif how == 2:
        d.rectangle([0, 0, W * 0.32, H], fill=band)
        emblem(d, (p, p, W * 0.32 - p, H - p), pic, mix(back, on, 0.3), band)
        fit(d, (W * 0.35, p, W - p, H * 0.27), brand, "b", ink)
        fit(d, (W * 0.35, H * 0.30, W - p, H * 0.78), what, "c", ink)
        fit(d, (W * 0.62, H * 0.81, W - p, H - p), much, "m", ink)
    else:
        d.rectangle([0, H * 0.80, W, H], fill=band)
        d.polygon([(W * 0.66, 0), (W, 0), (W, H * 0.80), (W * 0.76, H * 0.80)], fill=mix(back, band, 0.35))
        emblem(d, (W * 0.74, H * 0.12, W - p, H * 0.68), pic, band, back)
        fit(d, (p, p, W * 0.66, H * 0.34), brand, "b", ink)
        fit(d, (p, H * 0.38, W * 0.68, H * 0.76), what, "l", ink)
        fit(d, (p, H * 0.83, W * 0.6, H - p * 0.5), much, "m", on)
    front = aged(im.resize((176, 256), Image.LANCZOS))
    im = Image.new("RGB", (160, 512), mix(back, (0, 0, 0), 0.08))
    d = ImageDraw.Draw(im)
    d.rectangle([0, 0, 160, 80], fill=band)
    fit(d, (8, 8, 152, 72), brand, "b", on)
    small_print(d, (14, 104, 146, 330), mix(back, ink, 0.5), 14)
    bars(d, (24, 400, 136, 480))
    side = aged(im.resize((80, 256), Image.LANCZOS))
    out = Image.new("RGB", (256, 256))
    out.paste(front, (0, 0))
    out.paste(side, (176, 0))
    return out


for n in range(32):
    sheet.paste(carton(n), (n % 8 * 256, n // 8 * 256))

# --- labels that go round tins, then round bottles ---------------------------------------------------
TINS = [
    ("RED MARCH", "BAKED BEANS", ORANGE, TEAL, "star"), ("LARDER", "CHOPPED TOMATOES", RED, CREAM, "fruit"), ("LARDER", "PEACHES IN SYRUP", MUST, GREEN, "fruit"), ("KESTREL", "BEEF STEW", BROWN, MUST, "hill"),
    ("NORSUND", "SARDINES", NAVY, SKY, "fish"), ("KESTREL", "CHICKEN SOUP", CREAM, RED, "cup"), ("LARDER", "GARDEN PEAS", GREEN, CREAM, "leaf"), ("LARDER", "SWEETCORN", TEAL, MUST, "sun"),
    ("OLD MILL", "RICE PUDDING", WHITE, NAVY, "wheat"), ("CARRICK'S", "INSTANT COFFEE", BROWN, CREAM, "cup"), ("HALLDEN", "WHEEL GREASE", MUST, BLACK, "gear"), ("IRONSIDE", "RED OXIDE PRIMER", RED, WHITE, "drop"),
    ("IRONSIDE", "GLOSS WHITE", WHITE, BLACK, "drop"), ("IRONSIDE", "GARDEN GREEN", GREEN, WHITE, "drop"), ("VOLTRA", "CONTACT CLEANER", SKY, BLACK, "spark"), ("STAGG", "MATT BLACK", BLACK, RED, "spark"),
]
BOTTLES = [
    ("MERIDIAN", "COUGH SYRUP", CREAM, RED, "drop"), ("STERIFIX", "ANTISEPTIC", WHITE, GREEN, "cross"), ("CORVIN", "MULTIVITAMINS", ORANGE, WHITE, "fruit"), ("PARALEX", "CHILDREN'S 120 mg", PINK, WHITE, "pill"),
    ("SILKA", "SHAMPOO", TEAL, WHITE, "leaf"), ("SILKA", "HAND SOAP", GREEN, WHITE, "wash"), ("HALLDEN", "MOTOR OIL 10W-40", NAVY, MUST, "drop"), ("HALLDEN", "ANTIFREEZE", GREEN, WHITE, "star"),
    ("STAGG", "BRAKE FLUID", RED, WHITE, "gear"), ("BRIGHTSIDE", "BLEACH", NAVY, WHITE, "wash"), ("ORCHARD", "APPLE JUICE", GREEN, MUST, "fruit"), ("ORCHARD", "TOMATO KETCHUP", RED, WHITE, "fruit"),
    ("HIGHWELL", "SPRING WATER", SKY, WHITE, "hill"), ("CARRICK'S", "MALT VINEGAR", BROWN, CREAM, "wheat"), ("FENWICK", "PALE ALE", MUST, BLACK, "wheat"), ("DOVE FARM", "HONEY", MUST, WHITE, "sun"),
]


def label(brand, what, back, band, pic):
    """Twice round, so that whichever way it's turned there's some of its name showing."""
    im = Image.new("RGB", (512, 256), back)
    d = ImageDraw.Draw(im)
    d.rectangle([0, 0, 512, 22], fill=band)
    d.rectangle([0, 234, 512, 256], fill=band)
    ink = WHITE if sum(back) < 390 else INK
    for x in (0, 256):
        fit(d, (x + 14, 30, x + 242, 78), brand, "b", mix(band, ink, 0.55))
        fit(d, (x + 10, 84, x + 246, 142), what.replace(" ", "\n", 1) if len(what) > 11 else what, "c", ink)
        emblem(d, (x + 60, 150, x + 196, 228), pic, band, back)
    return aged(im.resize((256, 128), Image.LANCZOS), 0.14, 0.12)


for n, t in enumerate(TINS):
    sheet.paste(label(*t), (n % 8 * 256, 1024 + n // 8 * 128))
for n, t in enumerate(BOTTLES):
    sheet.paste(label(*t), (n % 8 * 256, 1280 + n // 8 * 128))

# --- posters, 256 by 384 ------------------------------------------------------------------------------
POSTERS = [
    ("SUNFIELD", "Start the day\nthe bright way", MUST, RED, "sun"), ("CARRICK'S TEA", "Put the\nkettle on", RED, CREAM, "cup"), ("STERIFIX", "Wash it.\nCover it.\nLeave it alone.", TEAL, WHITE, "cross"), ("CORVIN", "Winter's coming.\nAre you\ntaking yours?", ORANGE, WHITE, "fruit"),
    ("HALLDEN", "The oil\nthe trade uses", NAVY, MUST, "drop"), ("STAGG", "Stops when\nyou say so", BLACK, RED, "gear"), ("FENWICK ALE", "Brewed on the\nRedmarch\nsince 1884", GREEN, MUST, "wheat"), ("BY ORDER", "ONE LOAF EACH.\nCASH ONLY.\nNO EXCEPTIONS.", CREAM, INK, ""),
]
for n, (who, words, back, front, pic) in enumerate(POSTERS):
    im = Image.new("RGB", (512, 768), back)
    d = ImageDraw.Draw(im)
    if pic:
        d.ellipse([-120, 250, 632, 1000], fill=mix(back, front, 0.22))
        emblem(d, (96, 300, 416, 640), pic, front, back)
        fit(d, (36, 40, 476, 262), words, "c", front)
        d.rectangle([0, 668, 512, 768], fill=front)
        fit(d, (40, 684, 472, 752), who, "b", back)
    else:
        d.rectangle([18, 18, 494, 750], outline=front, width=8)
        fit(d, (50, 50, 462, 190), who, "b", front)
        d.line([(60, 214), (452, 214)], fill=front, width=6)
        fit(d, (50, 240, 462, 620), words, "c", front)
        small_print(d, (80, 660, 432, 710), mix(back, front, 0.6), 3)
    im = aged(im.resize((256, 384), Image.LANCZOS), 0.3, 0.3)
    # Folded once, and creased.
    a = np.asarray(im, np.float32).copy()
    a[190:192] *= 1.1
    a[192:194] *= 0.84
    sheet.paste(Image.fromarray(np.clip(a, 0, 255).astype(np.uint8)), (n * 256, 1536))

# --- plain stuff, 128 square, and the strip along a shelf's edge -----------------------------------------
PLAIN = [(166, 168, 166), (214, 214, 208), (74, 40, 18), (52, 76, 44), (148, 118, 82), (24, 24, 26), (150, 36, 30), (188, 142, 50)]
for n, c in enumerate(PLAIN):
    im = Image.new("RGB", (128, 128), c)
    d = ImageDraw.Draw(im)
    if n == 0:
        # A tin's lid: rings.
        for r in (56, 48, 40):
            d.ellipse([64 - r, 64 - r, 64 + r, 64 + r], outline=mix(c, (60, 60, 60), 0.35), width=2)
    if n == 4:
        for y in range(6, 128, 12):
            d.line([(0, y), (128, y)], fill=mix(c, (90, 66, 40), 0.22), width=3)
    sheet.paste(aged(im, 0.2, 0.0), (n * 128, 1920))
im = Image.new("RGB", (1024, 128), (196, 194, 184))
d = ImageDraw.Draw(im)
d.rectangle([0, 0, 1024, 14], fill=(150, 148, 140))
d.rectangle([0, 114, 1024, 128], fill=(120, 118, 112))
x = 12
while x < 930:
    w = rng.choice([92, 104, 118])
    if rng.random() < 0.8:
        c = rng.choice([(236, 234, 224), (236, 234, 224), (222, 178, 60), (226, 224, 214)])
        d.rectangle([x, 20, x + w, 108], fill=c)
        fit(d, (x + 6, 28, x + w - 6, 80), f"{rng.randint(0, 6)}.{rng.choice(['20', '49', '75', '95', '99', '10'])}", "c", INK if c[0] > 200 else RED)
        small_print(d, (x + 8, 88, x + w - 8, 102), (120, 118, 112), 2)
    x += w + rng.randint(4, 60)
sheet.paste(aged(im, 0.22, 0.0), (1024, 1920))
sheet.save(os.path.join(HERE, "textures", "home", "stores.png"), optimize=True)

# --- a shop's ceiling: panels in a metal grid, four by four, 0.6 m each, that repeats -----------------------
N, C = 1024, 256
im = Image.new("RGB", (N, N), (186, 183, 172))
d = ImageDraw.Draw(im)
for i in range(4):
    for k in range(4):
        x, y = i * C, k * C
        c = 184 + rng.randint(-9, 7)
        d.rectangle([x, y, x + C, y + C], fill=(c, c - 3, c - 14))
        # The pinholes in rows that these have.
        for u in range(22, C - 16, 15):
            for v in range(22, C - 16, 15):
                d.ellipse([x + u - 1.6, y + v - 1.6, x + u + 1.6, y + v + 1.6], fill=(c - 34, c - 38, c - 48))
a = np.asarray(im, np.float32)
# Where it's been wet: brown at the rim of each stain, as it dries. (Round the edges too, so it repeats.)
y, x = np.mgrid[0:N, 0:N].astype(np.float32)
for cx, cy, r in ((390, 610, 120), (850, 180, 80), (130, 60, 60)):
    dx, dy = (x - cx + N / 2) % N - N / 2, (y - cy + N / 2) % N - N / 2
    t = np.arctan2(dy, dx)
    q = np.hypot(dx, dy) / (r * (1 + 0.16 * np.sin(3 * t + cx) + 0.09 * np.sin(5 * t + cy)))
    wet = 0.10 * np.clip(1 - q, 0, 1) ** 0.3 + 0.13 * np.exp(-((q - 1) / 0.055) ** 2)
    a *= 1 - wet[..., None] * np.array([0.55, 0.85, 1.35])
im = Image.fromarray(np.clip(a, 0, 255).astype(np.uint8))
d = ImageDraw.Draw(im)
for i in range(5):
    p = i * C
    for w, c in ((7, (120, 117, 108)), (4, (204, 203, 196))):
        d.rectangle([p - w, 0, p + w, N], fill=c)
        d.rectangle([0, p - w, N, p + w], fill=c)
im.save(os.path.join(HERE, "textures", "home", "panels.png"), optimize=True)
