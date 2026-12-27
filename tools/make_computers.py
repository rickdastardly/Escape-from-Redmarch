"""What computers look like: assets/textures/home/computers.png (2048 x 2048, one sheet for every
screen, case, keyboard and server), computers_glow.png (what's lit of it) and computers_shine.png
(how rough and how metal each part of it is). Where each thing is on the sheet is in
`src/computers.rs`. All of it's drawn here.

    python3 tools/make_computers.py
"""
import colorsys
import math
import os
import random

from PIL import Image, ImageDraw, ImageFilter, ImageFont

ROOT = os.path.join(os.path.dirname(__file__), "..", "assets")
OUT = os.path.join(ROOT, "textures", "home")
S = 2048
K = 2
rng = random.Random(23)
sheet = Image.new("RGB", (S, S), (24, 24, 26))
glow = Image.new("RGB", (S, S))
shine = Image.new("RGB", (S, S), (255, 128, 0))


def font(size, bold=True):
    return ImageFont.truetype(os.path.join(ROOT, "fonts", "BarlowCondensed-SemiBold.ttf" if bold else "Barlow-Regular.ttf"), size)


class Cell:
    """A patch of the sheet, drawn at twice the size, and what's lit of it."""

    def __init__(self, x, y, w, h, bg, rough, metal=0.0):
        self.at, self.w, self.h, self.rough, self.metal = (x, y), w, h, rough, metal
        self.im = Image.new("RGB", (w * K, h * K), bg)
        self.lit = Image.new("RGB", (w * K, h * K))
        self.d, self.l = ImageDraw.Draw(self.im), ImageDraw.Draw(self.lit)

    def box(self, x, y, w, h, fill, r=0, lit=None):
        for d, c in ((self.d, fill), (self.l, lit)):
            if c:
                d.rounded_rectangle([x * K, y * K, (x + w) * K - 1, (y + h) * K - 1], r * K, fill=c)

    def dot(self, x, y, r, fill, lit=None):
        for d, c in ((self.d, fill), (self.l, lit)):
            if c:
                d.ellipse([(x - r) * K, (y - r) * K, (x + r) * K, (y + r) * K], fill=c)

    def ring(self, x, y, r, wide, fill, lit=None):
        for d, c in ((self.d, fill), (self.l, lit)):
            if c:
                d.ellipse([(x - r) * K, (y - r) * K, (x + r) * K, (y + r) * K], outline=c, width=round(wide * K))

    def line(self, pts, fill, wide, lit=None):
        for d, c in ((self.d, fill), (self.l, lit)):
            if c:
                d.line([(x * K, y * K) for x, y in pts], fill=c, width=round(wide * K), joint="curve")

    def text(self, x, y, s, size, fill, bold=True, mid=False, lit=None):
        for d, c in ((self.d, fill), (self.l, lit)):
            if c:
                d.text((x * K, y * K), s, font=font(size * K, bold), fill=c, anchor="mm" if mid else "ls")

    def fade(self, top, bottom, across=0.0):
        """Shaded from one colour at the top left to another at the bottom right."""
        g = Image.linear_gradient("L").resize((64, 64))
        if across:
            g = Image.blend(g, g.rotate(90), across)
        self.im = Image.composite(Image.new("RGB", self.im.size, bottom), Image.new("RGB", self.im.size, top), g.resize(self.im.size, Image.BICUBIC))
        self.d = ImageDraw.Draw(self.im)

    def bloom(self, r):
        """What's lit shines on what's round it."""
        q = self.lit.resize((self.w // 2, self.h // 2)).filter(ImageFilter.GaussianBlur(r / 2)).resize(self.im.size, Image.BICUBIC)
        self.lit = Image.composite(self.lit, q, self.lit.convert("L").point(lambda v: 255 if v > 8 else 0))
        self.l = ImageDraw.Draw(self.lit)

    def done(self, all_lit=False):
        put = (self.w, self.h)
        # (A picture on a screen is all light: the glass itself is black.)
        sheet.paste(self.im.resize(put, Image.LANCZOS).point(lambda v: v * 0.12 if all_lit else v), self.at)
        glow.paste((self.im if all_lit else self.lit).resize(put, Image.LANCZOS), self.at)
        shine.paste((255, round(self.rough * 255), round(self.metal * 255)), (*self.at, self.at[0] + self.w, self.at[1] + self.h))


def rgb(h, s=0.85, v=1.0):
    return tuple(round(c * 255) for c in colorsys.hsv_to_rgb(h % 1, s, v))


# --- screens --------------------------------------------------------------------------------------
# Locked, hills at dusk behind the time.
c = Cell(0, 0, 1024, 576, (0, 0, 0), 0.16)
c.fade((22, 44, 92), (214, 126, 96), 0.12)
for k, col in enumerate([(92, 84, 124), (60, 66, 104), (34, 46, 78), (16, 26, 48)]):
    y0 = 330 + k * 58
    c.d.polygon([(0, S), *[(x * K, (y0 - 46 * math.sin(x / (170 - k * 22) + k * 2.1) - 18 * math.sin(x / 61 + k)) * K) for x in range(0, 1025, 8)], (1024 * K, S)], fill=col)
c.text(512, 190, "11:47", 128, (244, 246, 250), mid=True)
c.text(512, 268, "Monday 14 October", 30, (228, 232, 240), False, True)
c.box(402, 470, 220, 38, (28, 38, 62), 19)
c.text(512, 488, "Sign in", 20, (214, 220, 232), False, True)
c.done(True)
# Somebody's accounts, left half done.
c = Cell(1024, 0, 1024, 576, (246, 247, 249), 0.16)
c.box(0, 0, 1024, 34, (28, 104, 84))
c.text(16, 24, "Stores_October", 20, (240, 248, 244))
c.box(0, 34, 1024, 56, (232, 235, 238))
for i in range(22):
    c.box(18 + i * 34, 50, 22, 22, (168, 176, 184) if i % 5 else (64, 132, 112), 4)
c.box(0, 90, 1024, 24, (255, 255, 255))
c.text(16, 108, "=SUM(F4:F21)", 15, (60, 66, 74), False)
c.box(0, 114, 1024, 22, (222, 226, 230))
for i in range(12):
    c.text(76 + i * 84, 125, "ABCDEFGHIJKL"[i], 14, (90, 96, 104), False, True)
for j in range(19):
    y = 136 + j * 22
    c.box(0, y, 34, 22, (232, 235, 238))
    c.text(17, y + 11, str(j + 1), 13, (110, 116, 124), False, True)
    c.box(34, y + 21, 990, 1, (218, 222, 226))
    if j in (1, 2):
        c.box(34, y, 588, 22, (206, 230, 222))
    if j > 0:
        c.text(40, y + 16, "Item" if j == 1 else ["Blankets", "Tinned veg", "Water 5 l", "Diesel", "Bandages", "Rice", "Batteries", "Soap"][j % 8], 14, (50, 56, 64), j == 1)
        for i in range(1, 7):
            c.text(80 + i * 84, y + 16, ["", "Mon", "Tue", "Wed", "Thu", "Fri", "Total"][i] if j == 1 else str(rng.randrange(2, 900)), 14, (190, 60, 50) if i == 6 and j % 6 == 3 else (50, 56, 64), j == 1)
for i in range(12):
    c.box(34 + i * 84, 136, 1, 418, (226, 229, 233))
c.box(648, 190, 340, 220, (255, 255, 255), 4)
for i in range(6):
    h = [150, 132, 138, 96, 60, 22][i]
    c.box(676 + i * 50, 386 - h, 32, h, (64, 150, 126) if i < 4 else (214, 104, 72), 2)
c.box(0, 554, 1024, 22, (32, 36, 44))
c.done(True)
# Off: nearly black, and a little of the room in it.
c = Cell(0, 576, 512, 288, (0, 0, 0), 0.14)
c.fade((26, 29, 34), (8, 9, 11), 0.4)
c.done()
# Waiting for somebody to press start.
c = Cell(0, 864, 640, 288, (0, 0, 0), 0.16)
c.fade((58, 16, 92), (8, 60, 96), 0.35)
c.dot(320, 150, 84, (255, 176, 92))
for i in range(5):
    c.box(220, 164 + i * 15, 200, 3 + i * 1.6, (66, 28, 98))
c.d.polygon([(0, 576), *[(x * K, (226 - abs((x * 7919 // 40) % 60 - 30) * 1.4) * K) for x in range(0, 641, 40)], (1280, 576)], fill=(16, 10, 34))
for i in range(-14, 15):
    c.line([(320 + i * 14, 226), (320 + i * 70, 288)], (196, 60, 200), 1)
for i in range(6):
    c.line([(0, 228 + i * i * 2.2), (640, 228 + i * i * 2.2)], (196, 60, 200), 1)
c.text(320, 84, "NIGHT CIRCUIT", 60, (250, 240, 255), mid=True)
c.text(320, 262, "PRESS START", 18, (120, 250, 240), mid=True)
c.done(True)

# --- cases ----------------------------------------------------------------------------------------
# An office one, from in front: brushed plastic, a mesh, a button and some sockets.
c = Cell(640, 576, 256, 576, (26, 27, 30), 0.42)
c.box(8, 8, 240, 560, (34, 35, 39), 10)
c.box(22, 150, 212, 396, (14, 14, 16), 8)
for j in range(48):
    for i in range(26):
        c.dot(30 + i * 7.8 + (j % 2) * 3.9, 158 + j * 8, 2.3, (44, 45, 50))
c.box(22, 26, 212, 3, (64, 66, 72))
c.ring(208, 62, 15, 3, (120, 124, 132), None)
c.dot(208, 62, 10, (48, 50, 56))
c.box(32, 50, 34, 9, (6, 6, 8), 2)
c.box(32, 68, 34, 9, (20, 60, 130), 2)
c.box(32, 86, 20, 9, (6, 6, 8), 4)
c.dot(92, 56, 6, (4, 4, 6))
c.box(32, 116, 192, 10, (18, 18, 21), 2)
c.done()


# One for games, from in front: three fans behind a mesh.
def fans(x, on):
    c = Cell(x, 576, 256, 576, (16, 16, 19), 0.3)
    c.box(6, 6, 244, 564, (22, 22, 26), 12)
    for k in range(3):
        cx, cy = 128, 104 + k * 184
        c.dot(cx, cy, 86, (10, 10, 12))
        for b in range(9):
            a = b * math.tau / 9 + k
            pts = [(cx + r * math.cos(a + t), cy + r * math.sin(a + t)) for r, t in ((22, 0), (74, 0.3), (74, 0.72), (22, 0.5))]
            c.d.polygon([(p * K, q * K) for p, q in pts], fill=(44, 46, 52))
        for i in range(60):
            a = i * math.tau / 60
            col = rgb(0.5 + 0.36 * k / 3 + 0.1 * math.sin(a))
            p = [(cx + 81 * math.cos(a + e), cy + 81 * math.sin(a + e)) for e in (0, 0.06, 0.13)]
            c.line(p, col if on else (62, 66, 74), 7, col if on else None)
        c.dot(cx, cy, 23, (30, 31, 36))
        c.ring(cx, cy, 17, 2, rgb(0.5 + 0.12 * k) if on else (52, 54, 60), rgb(0.5 + 0.12 * k) if on else None)
    if on:
        c.bloom(14)
    for i in range(0, 250, 8):
        c.line([(i + 6, 8), (i + 6, 568)], (12, 12, 14), 1.4, (0, 0, 0))
    c.done()


fans(896, True)
fans(1152, False)


# What you see through the glass in the side of it.
def inside(x, on):
    c = Cell(x, 576, 320, 320, (13, 13, 16), 0.08)
    c.box(6, 6, 308, 308, (20, 20, 24), 6)
    c.box(38, 24, 196, 206, (24, 30, 34), 3)
    for i in range(26):
        a = (44 + rng.randrange(180), 30 + rng.randrange(190))
        c.line([a, (a[0] + rng.randrange(8, 30), a[1]), (a[0] + rng.randrange(20, 40), a[1] + rng.randrange(6, 20))], (38, 48, 52), 1)
    for i in range(18):
        c.box(44 + rng.randrange(180), 30 + rng.randrange(190), 7, 5, (52, 56, 62))
    c.box(44, 28, 26, 74, (62, 64, 70), 3)
    # The cooler, and memory standing beside it.
    c.box(84, 40, 78, 78, (54, 56, 62), 5)
    c.dot(123, 79, 35, (16, 16, 19))
    for b in range(7):
        a = b * math.tau / 7
        c.line([(123, 79), (123 + 30 * math.cos(a), 79 + 30 * math.sin(a))], (48, 50, 56), 8)
    c.ring(123, 79, 36, 4, rgb(0.55) if on else (70, 74, 82), rgb(0.55) if on else None)
    for i in range(4):
        c.box(176 + i * 12, 34, 8, 92, (40, 41, 46), 1)
        for j in range(6):
            col = rgb(0.5 + j * 0.06 + i * 0.03)
            c.box(176 + i * 12, 34 + j * 15, 8, 14, col if on else (84, 88, 96), 0, col if on else None)
    # The graphics card, lying across.
    c.box(40, 146, 216, 46, (46, 47, 53), 5)
    c.box(40, 146, 216, 5, (92, 95, 104), 2)
    for i in range(3):
        c.dot(76 + i * 68, 171, 18, (18, 18, 21))
        c.ring(76 + i * 68, 171, 18, 2, (70, 73, 80))
    c.box(210, 183, 40, 4, rgb(0.82) if on else (100, 104, 112), 1, rgb(0.82) if on else None)
    # Leads, and the lid over the power supply.
    for i in range(7):
        c.line([(262, 60 + i * 7), (244 - i, 70 + i * 6), (232, 66 + i * 7)], (36, 38, 44) if i % 2 else (150, 154, 162), 3)
    for i in range(4):
        c.line([(234 + i * 6, 192), (240 + i * 6, 214), (262, 222 + i * 3)], (150, 154, 162) if i % 2 else (40, 42, 48), 3)
    c.box(6, 240, 308, 74, (28, 28, 33), 3)
    for i in range(16):
        c.box(30 + i * 9, 262, 4, 30, (12, 12, 14), 1)
    for y in (52, 128, 204):
        col = rgb(0.5 + y / 600)
        c.box(284, y - 32, 14, 64, (26, 27, 32), 3)
        c.box(280, y - 30, 4, 60, col if on else (72, 76, 84), 1, col if on else None)
    if on:
        c.bloom(12)
    # The room in the glass.
    veil = Image.new("L", c.im.size)
    v = ImageDraw.Draw(veil)
    v.polygon([(120, 0), (270, 0), (30, 640), (-120, 640)], fill=20)
    v.polygon([(300, 0), (336, 0), (96, 640), (60, 640)], fill=14)
    c.im.paste((190, 204, 220), (0, 0), veil)
    for p in ((14, 14), (306, 14), (14, 306), (306, 306)):
        c.d.ellipse([(p[0] - 6) * K, (p[1] - 6) * K, (p[0] + 6) * K, (p[1] + 6) * K], fill=(120, 124, 132))
    c.done()


inside(1408, True)
inside(1728, False)

# Round the back.
c = Cell(1408, 896, 160, 320, (40, 41, 45), 0.4, 0.5)
c.box(10, 12, 62, 112, (92, 95, 102), 2)
for i, col in enumerate([(24, 70, 150), (24, 70, 150), (10, 10, 12), (10, 10, 12), (24, 150, 140)]):
    c.box(18, 20 + i * 19, 24, 12, col, 2)
for i, col in enumerate([(60, 170, 90), (70, 110, 200), (220, 110, 140)]):
    c.dot(58, 30 + i * 22, 6, col)
c.dot(116, 62, 36, (18, 18, 20))
for r in (12, 20, 28, 35):
    c.ring(116, 62, r, 2, (76, 78, 84))
for i in range(6):
    c.box(12, 138 + i * 14, 92, 9, (70, 72, 78), 1)
c.box(18, 153, 78, 7, (12, 12, 14), 2)
c.box(10, 236, 140, 74, (22, 22, 25), 3)
c.box(20, 250, 42, 34, (8, 8, 9), 3)
c.dot(110, 272, 27, (12, 12, 13))
c.ring(110, 272, 20, 2, (60, 62, 68))
c.done()
# Its lid: a filter to keep the dust out.
c = Cell(1568, 896, 160, 160, (26, 27, 30), 0.5)
c.box(16, 16, 128, 128, (12, 12, 14), 6)
for j in range(20):
    for i in range(20):
        c.dot(22 + i * 6.1, 22 + j * 6.1, 1.8, (40, 41, 46))
c.done()


# --- keyboards ------------------------------------------------------------------------------------
def keys(x, lit):
    c = Cell(x, 1216, 1024, 304, (22, 23, 26) if not lit else (12, 12, 15), 0.5)
    rows = [
        [("esc", 1), (None, 0.5), *[(f"F{i}", 0.96) for i in range(1, 13)], (None, 0.44)],
        [*[(k, 1) for k in "`1234567890-="], ("back", 2)],
        [("tab", 1.5), *[(k, 1) for k in "QWERTYUIOP[]"], ("\\", 1.5)],
        [("caps", 1.75), *[(k, 1) for k in "ASDFGHJKL;'"], ("enter", 2.25)],
        [("shift", 2.25), *[(k, 1) for k in "ZXCVBNM,./"], ("shift", 2.75)],
        [("ctrl", 1.25), ("fn", 1.25), ("alt", 1.25), ("", 6.25), ("alt", 1.25), ("fn", 1.25), ("menu", 1.25), ("ctrl", 1.25)],
    ]
    side = [["prt", "scr", "brk"], ["ins", "hm", "pu"], ["del", "end", "pd"], [], [None, "^", None], ["<", "v", ">"]]
    pad = [["", "", "", ""], ["num", "/", "*", "-"], ["7", "8", "9", "+"], ["4", "5", "6", "+"], ["1", "2", "3", "ok"], ["0", "0", ".", "ok"]]
    u, top = 44.0, 14

    def key(px, py, w, h, s):
        col = rgb(0.92 - px / 1024 * 0.9 + py / 1400, 0.8)
        if lit:
            c.box(px, py, w, h, tuple(v // 3 for v in col), 7, tuple(v // 2 for v in col))
        a, b, e = ((56, 58, 64), (44, 46, 51), (74, 76, 83)) if not lit else ((38, 39, 45), (28, 29, 34), (50, 52, 60))
        c.box(px + 3, py + 3, w - 6, h - 6, b, 6, (0, 0, 0) if lit else None)
        c.box(px + 5, py + 3, w - 10, h - 11, e, 5)
        c.box(px + 5, py + 5, w - 10, h - 13, a, 5)
        if s:
            c.text(px + w / 2, py + h / 2 - 2, s, 19 if len(s) == 1 else 12, (206, 210, 216) if not lit else col, mid=True, lit=col if lit else None)

    for j, row in enumerate(rows):
        y, x0 = top + j * 46, 14.0
        for s, w in row:
            if s is not None:
                key(x0, y, w * u, 46, s)
            x0 += w * u
        for i, s in enumerate(side[j]):
            if s is not None:
                key(684 + i * u, y, u, 46, s)
        for i, s in enumerate(pad[j]):
            if j:
                key(828 + i * u, y, u, 46, s)
    c.done()


keys(0, False)
keys(1024, True)


# --- servers --------------------------------------------------------------------------------------
def unit(n, x, y):
    c = Cell(x, y, 1024, 144, (30, 31, 35), 0.4, 0.3)
    c.box(2, 3, 1020, 138, (38, 39, 44), 4)
    green, blue, amber = (90, 255, 120), (80, 170, 255), (255, 170, 50)
    for ex in (6, 990):
        c.box(ex, 10, 28, 124, (84, 87, 94), 4)
        for dy in (28, 116):
            c.dot(ex + 14, dy, 6, (20, 20, 22))
    if n in (0, 1):
        # Drives in a row, each with its lights.
        for i in range(12 if n == 0 else 8):
            w = 76 if n == 0 else 92
            px = 44 + i * w
            c.box(px, 12, w - 4, 120, (20, 20, 23), 3)
            for k in range(12):
                c.box(px + 8, 20 + k * 8, w - 30, 4, (54, 56, 62))
            c.box(px + w - 20, 18, 9, 96, (112, 116, 124), 2)
            on = green if rng.random() < 0.85 else amber
            c.dot(px + 12, 122, 3.6, on, on)
            if rng.random() < 0.6:
                c.dot(px + 24, 122, 3.6, blue, blue)
        if n == 1:
            c.box(790, 14, 190, 116, (24, 25, 28), 4)
            c.box(806, 28, 104, 34, (8, 40, 50), 3, (6, 60, 76))
            c.text(858, 45, "NODE 07", 20, (130, 236, 255), mid=True, lit=(130, 236, 255))
            c.ring(948, 46, 14, 3, blue, blue)
    elif n in (2, 3):
        # A switch: sockets, two deep, some with something in them.
        for i in range(24):
            px = 50 + i * 34 + i // 6 * 12
            for j in range(2):
                c.box(px, 26 + j * 52, 28, 32, (8, 8, 10), 3)
                c.box(px + 5, 30 + j * 52, 18, 5, (170, 140, 70))
                if rng.random() < 0.6:
                    c.box(px + 5, 36 + j * 52, 18, 20, [(40, 96, 190), (210, 170, 40), (160, 44, 44), (120, 124, 130)][(i // 5 + n) % 4], 3)
                    c.dot(px + 6, 18 + j * 104 - (0 if j == 0 else 2), 3, green, green)
        c.box(930, 30, 44, 84, (16, 16, 18), 4)
        c.dot(952, 50, 5, green, green)
        c.dot(952, 76, 5, blue, blue)
    elif n == 4:
        # Only a mesh, and a stripe of light.
        c.box(44, 12, 936, 120, (14, 14, 16), 5)
        for j in range(12):
            for i in range(92):
                c.dot(54 + i * 10 + (j % 2) * 5, 20 + j * 9.6, 3, (52, 54, 60))
        c.box(450, 64, 124, 12, (30, 60, 80), 6, blue)
        c.box(450, 64, 124, 12, (120, 200, 255), 6)
    else:
        # A blank, where one was taken out.
        c.box(44, 12, 936, 120, (34, 35, 39), 4)
        for i in range(30):
            c.box(70 + i * 30, 34, 16, 76, (18, 18, 20), 6)
    c.done()


for n in range(6):
    unit(n, 1024 * (n % 2), 1520 + 144 * (n // 2))

# --- and what the rest of it's made of ------------------------------------------------------------
for i, (col, rough, metal, lit) in enumerate([
    ((30, 31, 34), 0.45, 0.0, None),  # black plastic
    ((58, 60, 66), 0.38, 0.6, None),  # painted steel
    ((168, 171, 178), 0.32, 0.9, None),  # aluminium
    ((20, 21, 24), 0.95, 0.0, None),  # a mouse mat
    ((236, 214, 92), 0.9, 0.0, None),  # a note stuck on
    ((228, 128, 156), 0.9, 0.0, None),  # another
    ((38, 92, 184), 0.55, 0.0, None),  # leads
    ((206, 164, 40), 0.55, 0.0, None),
    ((90, 255, 130), 0.4, 0.0, (90, 255, 130)),  # a light that's on
    ((60, 190, 255), 0.4, 0.0, (60, 190, 255)),
]):
    c = Cell(i * 96, 1952, 96, 96, col, rough, metal)
    if i in (4, 5):
        for k in range(5):
            c.line([(14, 26 + k * 13), (40 + rng.randrange(40), 26 + k * 13 + rng.randrange(-2, 3))], (60, 56, 60), 2)
    c.done(lit is not None)

sheet.save(os.path.join(OUT, "computers.png"))
glow.resize((1024, 1024), Image.LANCZOS).save(os.path.join(OUT, "computers_glow.png"))
shine.resize((256, 256), Image.NEAREST).save(os.path.join(OUT, "computers_shine.png"))
