"""What's been fitted to the pickups: instruments, radio, trim, mats, and the kit bolted on outside.

python3 tools/build_cab.py <assets/vehicles> <folder for the pictures>

Everything here is made by this script, from nothing but the fonts the game already uses. It writes
the meshes (`cab_*.glb`, `kit_*.glb`: metres, the truck's own origin, front towards -Z; parts that
move have their origin at what they turn about) and, for each kind of truck, the pictures for
tools/tex_pipeline: `<folder>/<kind>/{albedo,glow}.png` and the `normal.png` and `orm.png` they share.
Numbers that drive.rs and cab.rs need (where needles turn, where things hang) are in PLACES.
"""
import json, math, struct, sys, os
import numpy as np
from PIL import Image, ImageDraw, ImageFilter, ImageFont

OUT, PICS = sys.argv[1:3]
FONTS = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "assets", "fonts")
N = 2048            # what's kept
S = 2               # drawn this much bigger
rng = np.random.default_rng(7)

# --- the sheet: name -> x, y, w, h ---------------------------------------------------------------
AT = dict(
    dials=(0, 0, 1240, 496), radio=(1250, 0, 500, 250), switches=(1250, 260, 500, 236), knob=(1760, 0, 140, 140), speaker=(1760, 150, 280, 280),
    quilt=(0, 506, 640, 640), mat=(650, 506, 640, 640), canvas=(1300, 506, 420, 640), trim=(0, 1156, 1280, 300), glove=(1290, 1156, 600, 260),
    tread=(1730, 506, 310, 640), plate=(1290, 1426, 420, 150), photo=(1290, 1586, 260, 180), map=(1560, 1586, 300, 220), art=(1720, 1426, 320, 150),
    ply=(0, 1466, 640, 320), crate=(650, 1466, 630, 320), vent=(1870, 1586, 170, 150), can=(1290, 1816, 200, 230), compass=(1500, 1816, 512, 60),
    black=(0, 1800, 120, 120), chrome=(130, 1800, 120, 120), paint=(260, 1800, 120, 120), leather=(390, 1800, 120, 120), steel=(520, 1800, 120, 120),
    rubber=(650, 1800, 120, 120), red=(780, 1800, 120, 120), glow=(910, 1800, 120, 120), lens=(1040, 1800, 120, 120), rope=(1170, 1800, 110, 120),
    brass=(0, 1926, 120, 120), white=(130, 1926, 120, 120), dark=(260, 1926, 120, 120), wood=(390, 1926, 250, 120), amber=(650, 1926, 120, 120),
)

def font(name, size): return ImageFont.truetype(os.path.join(FONTS, name + ".ttf"), int(size * S))
COND, BOLD, BODY = "BarlowCondensed-SemiBold", "Barlow-SemiBold", "Barlow-Medium"

def noise(w, h, cell, oct=3, tile=False):
    out = np.zeros((h, w), np.float32); amp = 1.0; tot = 0
    for _ in range(oct):
        g = rng.random((max(2, round(h / cell)), max(2, round(w / cell))), np.float32)
        if tile: g[-1] = g[0]; g[:, -1] = g[:, 0]
        out += amp * np.asarray(Image.fromarray(g).resize((w, h), Image.BICUBIC)); tot += amp; amp *= .5; cell = max(2, cell / 2)
    return out / tot

class Sheet:
    """Four pictures drawn as one: colour, height, roughness and metal, and what glows."""
    def __init__(s):
        n = N * S
        s.c = Image.new("RGB", (n, n), (28, 28, 28)); s.h = Image.new("L", (n, n), 128); s.r = Image.new("L", (n, n), 170); s.m = Image.new("L", (n, n), 0); s.g = Image.new("RGB", (n, n), (0, 0, 0))
        s.d = {k: ImageDraw.Draw(getattr(s, k)) for k in "chrmg"}
    def at(s, name): s.o = AT[name]; return s
    def box(s, b): return [(s.o[0] + b[0]) * S, (s.o[1] + b[1]) * S, (s.o[0] + b[2]) * S - 1, (s.o[1] + b[3]) * S - 1]
    def paint(s, fn, c=None, h=None, r=None, m=None, g=None):
        for k, v in zip("chrmg", (c, h, r, m, g)):
            if v is not None: fn(s.d[k], v)
    def rect(s, b, rad=0, **k): s.paint(lambda d, v: d.rounded_rectangle(s.box(b), rad * S, fill=v), **k)
    def disc(s, x, y, rr, **k): s.paint(lambda d, v: d.ellipse(s.box((x - rr, y - rr, x + rr, y + rr)), fill=v), **k)
    def ring(s, x, y, rr, w, **k): s.paint(lambda d, v: d.ellipse(s.box((x - rr, y - rr, x + rr, y + rr)), outline=v, width=int(w * S)), **k)
    def arc(s, x, y, rr, a, b, w, **k): s.paint(lambda d, v: d.arc(s.box((x - rr, y - rr, x + rr, y + rr)), a, b, fill=v, width=int(w * S)), **k)
    def line(s, p, w, **k): s.paint(lambda d, v: d.line([((s.o[0] + x) * S, (s.o[1] + y) * S) for x, y in p], fill=v, width=int(w * S), joint="curve"), **k)
    def poly(s, p, **k): s.paint(lambda d, v: d.polygon([((s.o[0] + x) * S, (s.o[1] + y) * S) for x, y in p], fill=v), **k)
    def text(s, x, y, t, f, size, anchor="mm", **k): s.paint(lambda d, v: d.text(((s.o[0] + x) * S, (s.o[1] + y) * S), t, font=font(f, size), fill=v, anchor=anchor), **k)
    def lay(s, which, arr, b=None):
        """Put a picture made with numpy (0..1) over a box of one of the sheets."""
        b = b or (0, 0, s.o[2], s.o[3]); q = s.box(b); a = np.clip(arr * 255, 0, 255).astype(np.uint8)
        im = Image.fromarray(a).resize((q[2] - q[0] + 1, q[3] - q[1] + 1), Image.BICUBIC); getattr(s, which).paste(im, q[:2])
    def size(s): return s.o[2], s.o[3]

# --- the kinds -----------------------------------------------------------------------------------
KINDS = dict(
    pickup=dict(leather=(.33, .17, .09), stitch=(214, 178, 120), trim="walnut", face=(18, 18, 17), mark=(238, 226, 196), lit=(255, 206, 128), hand=(224, 74, 40), paint=(.27, .29, .16), name="RIDGEBACK", sub="4 x 4   HEAVY DUTY", mat=(.10, .095, .09), chrome=1),
    farm=dict(leather=(.50, .40, .27), stitch=(92, 70, 44), trim="cream", face=(232, 224, 200), mark=(40, 34, 28), lit=(255, 224, 160), hand=(190, 34, 24), paint=(.72, .66, .52), name="HAYMAKER", sub="ONE TON", mat=(.17, .13, .09), chrome=1),
    rover=dict(leather=(.17, .19, .12), stitch=(222, 122, 40), trim="ply", face=(14, 17, 16), mark=(210, 236, 216), lit=(120, 255, 180), hand=(255, 138, 30), paint=(.26, .30, .20), name="LONG RANGE", sub="EXPEDITION", mat=(.075, .08, .07), chrome=0),
    raider=dict(leather=(.052, .05, .055), stitch=(214, 26, 30), trim="carbon", face=(9, 9, 11), mark=(255, 74, 66), lit=(255, 44, 40), hand=(255, 236, 226), paint=(.06, .062, .068), name="RED TIDE", sub="NO BRAKES  NO MASTERS", mat=(.045, .045, .05), chrome=0),
    patrol=dict(leather=(.23, .24, .17), stitch=(140, 140, 104), trim="steel", face=(22, 25, 19), mark=(226, 220, 176), lit=(196, 255, 110), hand=(240, 196, 60), paint=(.31, .33, .22), name="UNIT 7", sub="GARRISON MOTOR POOL", mat=(.10, .105, .085), chrome=0),
)

SWEEP = (135, 405)  # degrees clockwise from straight right, as PIL draws them
DIALS = dict(speed=(420, 262, 186), revs=(820, 262, 186), fuel=(128, 262, 96), engine=(1112, 262, 96))

def gauge(s, k, x, y, r, top, step, sub, text, unit, red=None, words=None):
    s.disc(x, y, r + 15, c=(150, 146, 138) if k["chrome"] else (44, 44, 46), h=178, r=60 if k["chrome"] else 110, m=230 if k["chrome"] else 40)
    s.disc(x, y, r + 7, c=(20, 20, 20), h=96, r=140, m=0)
    s.disc(x, y, r, c=k["face"], h=92, r=120, m=0)
    a0, a1 = SWEEP
    if red: s.arc(x, y, r - 8, a0 + (a1 - a0) * red[0], a0 + (a1 - a0) * red[1], r * .055, c=(196, 30, 22), g=(210, 26, 16))
    n = round(top / step); big = r > 120
    for i in range(n * sub + 1):
        a = math.radians(a0 + (a1 - a0) * i / (n * sub)); major = i % sub == 0
        l = r * (.17 if major else .09); q = lambda d: (x + math.cos(a) * d, y + math.sin(a) * d)
        s.line([q(r - 9), q(r - 9 - l)], (4.6 if major else 2.2) if big else (3.4 if major else 1.8), c=k["mark"], g=tuple(int(v * .8) for v in k["lit"]))
        if major and (words is None or words[i // sub]):
            t = words[i // sub] if words else str(int(i / sub * step)); d = r * (.655 if big else .60)
            s.text(*q(d), t, COND, r * (.205 if big else .30), c=k["mark"], g=k["lit"])
    s.text(x, y + r * (.40 if big else .52), text, COND, r * (.105 if big else .20), c=k["mark"], g=tuple(int(v * .7) for v in k["lit"]))
    if unit: s.text(x, y - r * .34, unit, COND, r * .125, c=k["mark"], g=tuple(int(v * .7) for v in k["lit"]))

def dials(s, k):
    s.at("dials"); w, h = s.size(); light = sum(k["face"]) > 300
    base = (52, 50, 46) if light else (24, 24, 25)
    s.rect((0, 0, w, h), c=base, h=120, r=150, m=0)
    g = noise(w, h, 3, 2); s.lay("h", .47 + (g - .5) * .05)
    s.rect((14, 14, w - 14, h - 14), 60, c=tuple(int(v * 1.25) for v in base), h=112, r=130)
    gauge(s, k, *DIALS["speed"], 120, 20, 4, "KM/H", None, (100 / 120, 1))
    gauge(s, k, *DIALS["revs"], 6, 1, 5, "x1000 RPM", None, (4.6 / 6, 1))
    gauge(s, k, *DIALS["fuel"], 4, 1, 2, "FUEL", None, (0, .125), ["E", "", "½", "", "F"])
    gauge(s, k, *DIALS["engine"], 4, 1, 2, "ENGINE", None, (0, .2), ["LOW", "", "", "", "OK"])
    # Between the big two: the maker's name, the mileage and the lamps.
    x, y, r = DIALS["speed"]; s.rect((x - 58, y + 98, x + 58, y + 128), 4, c=(8, 8, 8), h=70, r=70)
    for i, n in enumerate("187402"):
        s.rect((x - 54 + i * 18.4, y + 101, x - 38 + i * 18.4, y + 125), 2, c=(232, 228, 214) if i == 5 else (24, 24, 24), h=84); s.text(x - 46 + i * 18.4, y + 113, n, COND, 23, c=(20, 20, 20) if i == 5 else (235, 232, 222), g=(110, 104, 88) if i == 5 else (120, 116, 104))
    s.text(620, 38, k["name"], COND, 30, c=k["mark"], g=tuple(v // 2 for v in k["lit"]))
    for i, (c, t) in enumerate((((40, 150, 60), "HI"), ((190, 40, 26), "OIL"), ((200, 130, 24), "BAT"), ((190, 40, 26), "BRK"))):
        yy = 140 + i * 74; s.rect((600, yy, 640, yy + 34), 6, c=tuple(v // 3 for v in c), h=140, r=50); s.text(620, yy + 17, t, COND, 19, c=tuple(min(255, v + 50) for v in c))
    for x, y in ((40, 40), (w - 40, 40), (40, h - 40), (w - 40, h - 40)): screw(s, x, y, 10)

def screw(s, x, y, r):
    s.disc(x, y, r, c=(118, 116, 110), h=160, r=90, m=220); a = rng.random() * 3.1
    s.line([(x - math.cos(a) * r * .7, y - math.sin(a) * r * .7), (x + math.cos(a) * r * .7, y + math.sin(a) * r * .7)], r * .28, c=(30, 30, 30), h=90)

def radio(s, k):
    s.at("radio"); w, h = s.size(); metal = k["trim"] in ("carbon", "ply", "steel")
    s.rect((0, 0, w, h), c=(22, 22, 23), h=128, r=130, m=0); s.rect((8, 8, w - 8, h - 8), 12, c=(34, 34, 36) if metal else (150, 146, 136), h=150, r=120 if metal else 70, m=20 if metal else 220)
    s.rect((104, 26, w - 104, 122), 8, c=(6, 8, 8), h=90, r=30, m=0)
    if metal:
        dim = tuple(v // 6 for v in k["lit"]); s.rect((110, 32, w - 110, 116), 5, c=dim, g=tuple(v // 9 for v in k["lit"]))
        s.text(250, 66, "94.70", COND, 56, c=k["lit"], g=k["lit"]); s.text(120, 44, "FM", COND, 18, "lm", c=k["lit"], g=k["lit"]); s.text(380, 44, "SCAN", COND, 18, "rm", c=k["lit"], g=k["lit"])
        for i in range(22): bh = 4 + 14 * abs(math.sin(i * 1.7) * math.cos(i * .6)); s.rect((140 + i * 10, 110 - bh, 147 + i * 10, 110), c=k["lit"], g=tuple(int(v * .7) for v in k["lit"]))
    else:
        s.rect((110, 32, w - 110, 116), 5, c=(46, 40, 26), g=tuple(v // 5 for v in k["lit"]))
        for row, (lab, lo, hi, st) in enumerate((("FM", 88, 108, 4), ("AM", 5, 16, 2))):
            y = 54 + row * 40; s.text(122, y, lab, COND, 19, "lm", c=(240, 214, 160), g=k["lit"])
            for i, v in enumerate(range(lo, hi + 1, st)): xx = 164 + i * (210 / ((hi - lo) // st)); s.text(xx, y, str(v), COND, 21, c=(240, 224, 180), g=k["lit"]); s.line([(xx, y + 13), (xx, y + 19)], 2, c=(240, 224, 180), g=k["lit"])
        s.line([(262, 36), (262, 112)], 3.5, c=(226, 50, 28), g=(255, 60, 30))
    for i in range(5):
        x = 112 + i * 56; s.rect((x, 144, x + 48, 176), 5, c=(20, 20, 21) if metal else (206, 200, 184), h=188, r=100, m=0); s.text(x + 24, 160, str(i + 1), COND, 20, c=k["mark"] if metal else (40, 36, 30), g=tuple(v // 3 for v in k["lit"]) if metal else None)
    s.rect((112, 192, w - 112, 222), 4, c=(8, 8, 8), h=70, r=150, m=0); s.rect((120, 200, w - 120, 214), 2, c=(38, 38, 38), h=100)
    for x in (54, w - 54): s.disc(x, 100, 42, c=(14, 14, 14), h=100, r=150, m=0)
    s.text(54, 170, "VOL", COND, 19, c=(200, 196, 180) if metal else (40, 36, 30)); s.text(w - 54, 170, "TUNE", COND, 19, c=(200, 196, 180) if metal else (40, 36, 30))

def switches(s, k):
    s.at("switches"); w, h = s.size()
    trim(s, k, "switches"); 
    for i, t in enumerate(("LAMPS", "WIPERS", "FOGS", "HORN", "AUX")):
        x = 54 + i * 98; s.rect((x - 34, 26, x + 34, 108), 8, c=(12, 12, 13), h=90, r=130, m=0); s.rect((x - 24, 34, x + 24, 100), 5, c=(30, 30, 32), h=190 if i != 2 else 160, r=90)
        s.rect((x - 9, 42, x + 9, 48), 2, c=tuple(v // 2 for v in k["lit"]), g=k["lit"]); s.rect((x - 34, 114, x + 34, 134), 3, c=(16, 16, 16), h=130, r=120, m=0); s.text(x, 124, t, COND, 17, c=(226, 222, 208), g=tuple(v // 3 for v in k["lit"]))
    for y, t in ((166, "HEAT"), (204, "FAN")):
        s.rect((90, y - 7, w - 40, y + 7), 7, c=(8, 8, 8), h=76, r=120, m=0); s.rect((16, y - 13, 80, y + 13), 3, c=(16, 16, 16), h=130, r=120, m=0); s.text(48, y, t, COND, 19, c=(226, 222, 208), g=tuple(v // 3 for v in k["lit"]))
        for i in range(120): f = i / 119; c = (int(60 + 180 * f), int(90 - 40 * f), int(200 - 170 * f)) if t == "HEAT" else (150, 150, 146); s.rect((96 + f * (w - 146), y - 1.5, 98 + f * (w - 146), y + 1.5), c=c)

def trim(s, k, name="trim"):
    s.at(name); w, h = s.size(); W, H = w * S, h * S; kind = k["trim"]
    yy, xx = np.mgrid[0:H, 0:W].astype(np.float32)
    if kind == "walnut":
        warp = noise(W, H, 420, 3) * 9 + noise(W, H, 90, 2) * 1.2; v = np.sin((yy / S * .06 + warp * 2.6)) * .5 + .5; fine = noise(W, max(2, H // 1), 5, 2); fine = np.asarray(Image.fromarray(fine).resize((W // 24, H), Image.BOX).resize((W, H), Image.BICUBIC))
        t = np.clip(.62 * v + .5 * fine - .06, 0, 1)[..., None]; c = np.array([.115, .043, .018]) * (1 - t) + np.array([.42, .20, .085]) * t; ht = .5 + (fine - .5) * .05; ro, me = .24, 0
    elif kind == "carbon":
        cell = 13 * S; u, v2 = (xx // cell).astype(int), (yy // cell).astype(int); over = ((u + v2) % 4) < 2
        a = np.where(over, np.abs((yy % cell) / cell - .5), np.abs((xx % cell) / cell - .5)); sh = np.where(over, .085, .042) + (.5 - a) * .05
        c = np.repeat(sh[..., None], 3, 2) * np.array([1, 1, 1.06]); ht = .5 + (.5 - a) * .16; ro, me = .2, 0
    elif kind == "steel":
        br = np.asarray(Image.fromarray(noise(W, H, 3, 2)).resize((max(2, W // 60), H), Image.BOX).resize((W, H), Image.BICUBIC)); wear = np.clip((noise(W, H, 120, 4) - .60) * 9, 0, 1)[..., None]
        p = np.array(k["paint"]) * (.86 + .28 * noise(W, H, 200, 3)[..., None]); c = p * (1 - wear) + (np.array([.42, .41, .39]) * (.75 + .5 * br[..., None])) * wear; ht = .5 - wear[..., 0] * .09; ro, me = .58, wear[..., 0] * .9
    elif kind == "ply":
        warp = noise(W, H, 500, 3) * 14; v = (np.sin(yy / S * .16 + warp * 2.4) * .5 + .5); t = np.clip(v * .55 + noise(W, H, 8, 2) * .5, 0, 1)[..., None]; c = np.array([.34, .20, .10]) * (1 - t) + np.array([.62, .43, .25]) * t; ht = .5 + (v - .5) * .04; ro, me = .46, 0
    else:
        wear = np.clip((noise(W, H, 60, 4) - .66) * 12, 0, 1)[..., None]; c = np.array([.76, .69, .54]) * (.9 + .18 * noise(W, H, 260, 3)[..., None]); c = c * (1 - wear) + np.array([.30, .15, .08]) * wear; ht = .5 - wear[..., 0] * .1; ro, me = .3 + 0, 0
    s.lay("c", c); s.lay("h", np.broadcast_to(ht, (H, W))); s.lay("r", np.broadcast_to(np.float32(ro) + .10 * noise(W, H, 80, 3), (H, W))); s.lay("m", np.broadcast_to(np.float32(me), (H, W)))
    if name == "trim":
        for y in (9, h - 9): s.line([(0, y), (w, y)], 6, c=(196, 192, 182) if k["chrome"] else (52, 52, 54), h=190, r=50 if k["chrome"] else 90, m=235)

def leather(s, k, name, quilted):
    s.at(name); w, h = s.size(); W, H = w * S, h * S; base = np.array(k["leather"])
    grain = noise(W, H, 7, 2, True); big = noise(W, H, 160, 3, True); yy, xx = np.mgrid[0:H, 0:W].astype(np.float32); ht = .5 + (grain - .5) * .16; ao = np.ones((H, W), np.float32)
    if quilted:
        p = 80 * S; a, b = ((xx + yy) % p) / p, ((xx - yy) % p) / p; da, db = np.minimum(a, 1 - a), np.minimum(b, 1 - b); pad = (np.clip(np.minimum(da, db) * 3.4, 0, 1)) ** .5; ht = ht * .4 + pad * .55; ao = .45 + .55 * np.clip(pad * 1.25, 0, 1)
        st = np.zeros((H, W), np.float32)
        for q, along in ((da, xx - yy), (db, xx + yy)): st = np.maximum(st, ((np.abs(q - .045) < .011) & ((along % (9 * S)) < 6 * S)).astype(np.float32))
    c = base * (.78 + .44 * big[..., None]) * (.92 + .16 * grain[..., None]) * ao[..., None]
    if quilted: c = c * (1 - st[..., None]) + np.array(k["stitch"]) / 255 * st[..., None]; ht = np.maximum(ht, st * .72)
    s.lay("c", c); s.lay("h", ht); s.lay("r", .50 + .22 * (1 - big)); s.lay("m", np.zeros((H, W), np.float32))

def mat(s, k):
    s.at("mat"); w, h = s.size(); W, H = w * S, h * S; yy, xx = np.mgrid[0:H, 0:W].astype(np.float32); base = np.array(k["mat"])
    rib = (np.abs(((xx / S) % 16) - 8) < 4.5).astype(np.float32); mud = np.clip((noise(W, H, 110, 4) - .52) * 3.4, 0, 1); ht = .4 + rib * .3 * (1 - mud * .7) + mud * noise(W, H, 12, 2) * .15
    c = base * (.8 + .5 * rib[..., None]) * (1 - mud[..., None]) + np.array([.23, .17, .11]) * (.7 + .5 * noise(W, H, 14, 2)[..., None]) * mud[..., None]
    s.lay("c", c); s.lay("h", ht); s.lay("r", .78 + .18 * mud); s.lay("m", np.zeros((H, W), np.float32))
    col = tuple(int(v * 255) for v in base * 1.7); s.rect((70, 270, w - 70, 372), 10, c=tuple(int(v * 200) for v in base), h=150, r=200); s.text(w / 2, 322, k["name"], COND, 78, c=tuple(min(255, v + 34) for v in col), h=205)

def canvas(s, k, name, base, weave, stains=.35):
    s.at(name); w, h = s.size(); W, H = w * S, h * S; yy, xx = np.mgrid[0:H, 0:W].astype(np.float32)
    wv = (np.sin(xx / S * weave) * np.sin(yy / S * weave)) * .5 + .5; dirt = noise(W, H, 170, 4); c = np.array(base) * (.80 + .22 * wv[..., None]) * (1 - stains * np.clip((dirt[..., None] - .45) * 2.2, 0, 1)); c *= (.9 + .2 * noise(W, H, 40, 2)[..., None])
    s.lay("c", c); s.lay("h", .5 + (wv - .5) * .22 + (noise(W, H, 90, 2) - .5) * .25); s.lay("r", np.full((H, W), .90, np.float32)); s.lay("m", np.zeros((H, W), np.float32))

def planks(s, name, base, n):
    s.at(name); w, h = s.size(); W, H = w * S, h * S; yy, xx = np.mgrid[0:H, 0:W].astype(np.float32); p = H / n; row = (yy // p).astype(int); edge = np.minimum(yy % p, p - yy % p) / S
    warp = noise(W, H, 300, 3) * 8 + row * 1.7; g = np.sin(yy / S * .35 + warp * 3) * .5 + .5; streak = np.asarray(Image.fromarray(noise(W, H, 4, 2)).resize((W // 40, H), Image.BOX).resize((W, H), Image.BICUBIC)); t = (g * .4 + streak * .6)
    c = np.array(base) * (.62 + .62 * t[..., None]) * (.84 + .1 * ((row * 7) % 4)[..., None]) * np.clip(edge / 3 + .25, 0, 1)[..., None]; s.lay("c", c); s.lay("h", np.clip(edge / 4, 0, 1) * .5 + t * .12); s.lay("r", np.full((H, W), .82, np.float32)); s.lay("m", np.zeros((H, W), np.float32))

def flat(s, name, c, r, m, rough=.06, g=None, h=.03):
    s.at(name); w, hh = s.size(); W, H = w * S, hh * S; n = noise(W, H, 30, 4); f = noise(W, H, 4, 2)
    s.lay("c", np.array(c) * (.88 + .24 * n[..., None])); s.lay("h", .5 + (f - .5) * h); s.lay("r", r + (n - .5) * rough * 2); s.lay("m", np.full((H, W), m, np.float32))
    if g: s.rect((0, 0, w, hh), g=g)

def sheet(k):
    s = Sheet()
    dials(s, k); radio(s, k); switches(s, k); trim(s, k); leather(s, k, "quilt", True); leather(s, k, "leather", False); mat(s, k)
    canvas(s, k, "canvas", (.30, .31, .21) if k["name"] == "UNIT 7" else (.42, .36, .25), 1.15); planks(s, "crate", (.50, .36, .22), 4); planks(s, "ply", (.42, .30, .19), 5); planks(s, "wood", (.33, .21, .12), 2)
    # The glovebox lid: the same trim, with a latch, a keyhole and the maker's plate.
    trim(s, k, "glove"); w, h = s.size()
    s.line([(12, 12), (w - 12, 12), (w - 12, h - 12), (12, h - 12), (12, 12)], 5, c=(18, 18, 18), h=60); s.rect((w / 2 - 62, 22, w / 2 + 62, 62), 9, c=(170, 166, 156) if k["chrome"] else (40, 40, 42), h=206, r=60, m=230); s.disc(w / 2, 42, 9, c=(16, 16, 16), h=90)
    s.rect((150, 96, w - 150, 190), 8, c=(24, 24, 24), h=160, r=110, m=40); s.text(w / 2, 130, k["name"], COND, 50, c=k["mark"] if sum(k["face"]) < 300 else (232, 222, 196), h=200); s.text(w / 2, 172, k["sub"], COND, 20, c=(176, 170, 152))
    for x, y in ((166, 110), (w - 166, 110), (166, 176), (w - 166, 176)): screw(s, x, y, 6)
    # Diamond plate for the bed box and steps.
    flat(s, "tread", (.30, .30, .30), .42, .9); w, h = s.size()
    for j in range(int(h / 26) + 1):
        for i in range(int(w / 26) + 1):
            a = .78 if (i + j) % 2 else -.78; x, y = i * 26 + 8, j * 26 + 8; s.line([(x - math.cos(a) * 9, y - math.sin(a) * 9), (x + math.cos(a) * 9, y + math.sin(a) * 9)], 5.5, c=(118, 116, 112), h=200, r=80)
    s.at("speaker"); w, h = s.size(); flat(s, "speaker", (.05, .05, .05), .7, 0); s.disc(140, 140, 138, c=(150, 146, 138) if k["chrome"] else (38, 38, 40), h=180, r=80, m=220); s.disc(140, 140, 124, c=(16, 16, 16), h=110, r=170, m=0)
    for i in range(-9, 10):
        for j in range(-9, 10):
            if i * i + j * j < 82: s.disc(140 + i * 13, 140 + j * 13, 4.2, c=(3, 3, 3), h=40)
    s.disc(140, 140, 30, c=k["stitch"], h=150, r=90, m=100); s.disc(140, 140, 24, c=(20, 20, 20), h=140)
    # The top of the gear stick: which way each one is.
    s.at("knob"); s.rect((0, 0, 140, 140), c=(14, 14, 15), h=128, r=50, m=0); s.disc(70, 70, 66, c=(20, 20, 21) if k["chrome"] else k["stitch"], r=50); col = (240, 236, 224) if k["chrome"] else (12, 12, 12)
    for p in (((34, 44), (34, 96)), ((70, 44), (70, 96)), ((106, 44), (106, 70)), ((34, 70), (106, 70))): s.line(p, 5, c=col, h=150)
    for t, x, y in (("1", 34, 30), ("2", 34, 112), ("3", 70, 30), ("4", 70, 112), ("R", 106, 30)): s.text(x, y, t, COND, 25, c=col)
    # Paper and plates.
    s.at("plate"); s.rect((0, 0, 420, 150), 12, c=(206, 200, 178), h=140, r=120, m=30); s.rect((8, 8, 412, 142), 9, c=(44, 48, 44), h=128); s.text(210, 84, {"pickup": "RM 41 RDG", "farm": "FARM 208", "rover": "LR 90 OUT", "raider": "TIDE 13", "patrol": "GAR 0007"}[k["id"]], COND, 84, c=(236, 230, 208), h=205); s.text(210, 26, "HOLLOW PINES", COND, 21, c=(206, 200, 178))
    s.at("photo"); s.rect((0, 0, 260, 180), 3, c=(226, 218, 198), h=140, r=120, m=0)
    for y in range(12, 140): f = (y - 12) / 128; s.rect((12, y, 248, y + 1.2), c=(int(196 - 40 * f), int(160 - 20 * f), int(116 + 4 * f)))
    s.poly([(12, 104), (60, 62), (98, 92), (150, 48), (206, 88), (248, 70), (248, 140), (12, 140)], c=(84, 72, 56)); s.poly([(12, 122), (120, 106), (248, 124), (248, 140), (12, 140)], c=(58, 56, 38))
    for x, hh in ((96, 34), (118, 40), (138, 25)): s.disc(x, 130 - hh, 7, c=(38, 28, 22)); s.rect((x - 8, 137 - hh, x + 8, 140), 5, c=(44, 34, 30))
    s.text(130, 160, "home, before", BODY, 20, c=(70, 60, 84))
    s.at("map"); s.rect((0, 0, 300, 220), 0, c=(214, 202, 168), h=140, r=220, m=0)
    for i in range(8): s.line([(x, 20 + i * 22 + 13 * math.sin(x * .03 + i * .9) + 8 * math.sin(x * .011 * (i + 1))) for x in range(0, 301, 6)][:51], 1.6, c=(176, 156, 112))
    s.line([(0, 150), (80, 120), (150, 134), (220, 70), (300, 60)], 5, c=(168, 70, 44)); s.line([(120, 0), (150, 134), (170, 220)], 3.4, c=(92, 88, 78))
    s.ring(150, 134, 17, 3.4, c=(190, 26, 20)); s.line([(212, 60), (230, 82)], 4, c=(190, 26, 20)); s.line([(230, 60), (212, 82)], 4, c=(190, 26, 20))
    for x in (100, 200): s.line([(x, 0), (x, 220)], 2, c=(188, 176, 142), h=110)
    s.at("art"); s.rect((0, 0, 320, 150), c=(24, 24, 24), h=130, r=120, m=0)
    {"pickup": lambda: s.text(160, 76, "KEEP ON THE ROAD", COND, 38, c=(232, 190, 110)), "farm": lambda: s.text(160, 76, "FRESH EGGS  →", COND, 48, c=(238, 226, 190)), "rover": lambda: s.text(160, 76, "NORTH IS THAT WAY", COND, 36, c=(230, 130, 50)), "raider": lambda: s.text(160, 76, "TIDE'S IN", COND, 66, c=(224, 26, 28)), "patrol": lambda: s.text(160, 76, "SEAT BELTS SAVE BULLETS", COND, 28, c=(226, 214, 150))}[k["id"]]()
    s.at("vent"); flat(s, "vent", (.05, .05, .05), .5, 0)
    for i in range(6): s.rect((10, 12 + i * 22, 160, 26 + i * 22), 3, c=(26, 26, 27), h=70 + 20 * (i % 2) + 90, r=90); s.rect((10, 26 + i * 22, 160, 33 + i * 22), c=(3, 3, 3), h=40)
    flat(s, "can", tuple(v * .8 for v in ((.40, .06, .035) if k["id"] != "patrol" else (.24, .26, .16))), .5, .1); s.line([(24, 24), (176, 206)], 12, h=88); s.line([(176, 24), (24, 206)], 12, h=88); s.text(100, 115, "FUEL", COND, 44, c=(222, 210, 180))
    s.at("compass"); s.rect((0, 0, 512, 60), c=(10, 10, 11), h=128, r=60, m=0)
    for i in range(36):
        x = i * 512 / 36; s.line([(x, 40), (x, 60)], 2.4 if i % 3 else 4, c=k["mark"] if sum(k["face"]) < 300 else (238, 230, 200), g=tuple(v // 2 for v in k["lit"]))
        if i % 3 == 0: s.text(x + (0 if i else 9), 20, {0: "N", 9: "E", 18: "S", 27: "W"}.get(i, str(i)), COND, 34 if i % 9 == 0 else 24, c=(238, 230, 200), g=k["lit"])
    flat(s, "black", (.055, .055, .057), .52, 0, h=.25); flat(s, "chrome", (.62, .61, .58) if k["chrome"] else (.10, .10, .105), .16 if k["chrome"] else .38, .95 if k["chrome"] else .4); flat(s, "paint", k["paint"], .42, 0); flat(s, "steel", (.24, .235, .225), .48, .85, .1)
    flat(s, "rubber", (.035, .035, .036), .88, 0, h=.3); flat(s, "red", (.42, .03, .022), .3, 0); flat(s, "glow", tuple(v / 255 * .5 for v in k["lit"]), .4, 0, g=k["lit"]); flat(s, "lens", (.70, .69, .64), .12, .2); flat(s, "rope", (.45, .37, .24), .92, 0, h=.6); flat(s, "brass", (.55, .39, .16), .30, .95); flat(s, "white", (.72, .70, .64), .5, 0); flat(s, "dark", (.012, .012, .012), .8, 0); flat(s, "amber", (.62, .27, .03), .22, 0)
    return s

def seat(k):
    """The bench's leather, which repeats: the same stitching, laid out in metres."""
    global N, AT
    keep, N, AT = (N, AT), 1024, dict(quilt=(0, 0, 640, 640), **{}); s = Sheet(); leather(s, k, "quilt", True); N, AT = keep
    out = Sheet.__new__(Sheet); cut = lambda im: im.crop((0, 0, 640 * S, 640 * S)).resize((1024 * S, 1024 * S), Image.BICUBIC)
    out.c, out.h, out.r, out.m, out.g = (cut(getattr(s, q)) for q in "chrmg"); return out

def save_sheet(s, id, N=N):
    d = os.path.join(PICS, id); os.makedirs(d, exist_ok=True); half = lambda im: im.resize((N, N), Image.BOX)
    h = np.asarray(half(s.h)).astype(np.float32) / 255; blur = np.asarray(Image.fromarray((h * 255).astype(np.uint8)).filter(ImageFilter.GaussianBlur(9))).astype(np.float32) / 255
    cav = np.clip(1 + (h - blur) * 1.1, .35, 1)
    c = np.asarray(half(s.c)).astype(np.float32); Image.fromarray(np.clip(c * (.55 + .45 * cav[..., None]), 0, 255).astype(np.uint8)).save(f"{d}/albedo.png", compress_level=1)
    s.g.resize((1024, 1024), Image.BOX).save(f"{d}/glow.png", compress_level=1)
    k = 5.0; dx, dy = (np.roll(h, -1, 1) - np.roll(h, 1, 1)) * k, (np.roll(h, -1, 0) - np.roll(h, 1, 0)) * k; n = np.stack([-dx, dy, np.ones_like(h)], -1); n /= np.linalg.norm(n, axis=-1, keepdims=True)
    Image.fromarray(((n * .5 + .5) * 255).astype(np.uint8)).save(f"{d}/normal.png", compress_level=1)
    Image.merge("RGB", [Image.fromarray((cav * 255).astype(np.uint8)), half(s.r), half(s.m)]).save(f"{d}/orm.png", compress_level=1)

# --- the shapes ----------------------------------------------------------------------------------
def rot(ax, a):
    c, s = math.cos(a), math.sin(a); return np.array({"x": [[1, 0, 0], [0, c, -s], [0, s, c]], "y": [[c, 0, s], [0, 1, 0], [-s, 0, c]], "z": [[c, -s, 0], [s, c, 0], [0, 0, 1]]}[ax])

class Mesh:
    def __init__(s): s.p, s.n, s.u, s.c, s.t, s.i, s.k = [], [], [], [], [], [], 0
    def tri(s, p, n, uv, idx, name, light=.85, inset=3):
        x, y, w, h = AT[name]; uv = np.asarray(uv, float); u = np.c_[(x + inset + uv[:, 0] * (w - 2 * inset)) / N, (y + inset + uv[:, 1] * (h - 2 * inset)) / N]
        p, n, idx = np.asarray(p, float), np.asarray(n, float), np.asarray(idx)
        n = n / np.maximum(np.linalg.norm(n, axis=1, keepdims=True), 1e-9)
        # The way U runs, for the bumps.
        T = np.zeros_like(p); a, b, c = idx[:, 0], idx[:, 1], idx[:, 2]; e1, e2, d1, d2 = p[b] - p[a], p[c] - p[a], u[b] - u[a], u[c] - u[a]; det = d1[:, 0] * d2[:, 1] - d2[:, 0] * d1[:, 1]; det = np.where(np.abs(det) < 1e-12, 1e-12, det)
        t = (e1 * d2[:, 1:2] - e2 * d1[:, 1:2]) / det[:, None]; bt = (e2 * d1[:, 0:1] - e1 * d2[:, 0:1]) / det[:, None]; B = np.zeros_like(p)
        for q in (a, b, c): np.add.at(T, q, t); np.add.at(B, q, bt)
        T -= n * (T * n).sum(1, keepdims=True); l = np.linalg.norm(T, axis=1, keepdims=True); T = np.where(l > 1e-9, T / np.maximum(l, 1e-9), np.cross(n, [0, 1, .01])); w4 = np.where((np.cross(n, T) * -B).sum(1) >= 0, 1.0, -1.0)
        s.p.append(p); s.n.append(n); s.u.append(u); s.t.append(np.c_[T, w4]); s.c.append(np.tile([light, light, light, 1.0], (len(p), 1))); s.i.append(idx + s.k); s.k += len(p); return s
    def quad(s, c, x, y, name, uv=(0, 0, 1, 1), light=.85, inset=3):
        """Centre, half its width along `x`, half its height along `y`; facing x cross y."""
        c, x, y = (np.asarray(v, float) for v in (c, x, y)); n = np.cross(x, y); u0, v0, u1, v1 = uv
        return s.tri([c - x + y, c + x + y, c + x - y, c - x - y], [n] * 4, [(u0, v0), (u1, v0), (u1, v1), (u0, v1)], [(0, 2, 1), (0, 3, 2)], name, light, inset)
    def box(s, c, half, name, R=np.eye(3), faces=None, light=.85, tile=None):
        """`faces`: another part of the sheet for some of them, by axis ("+z")."""
        c, h = np.asarray(c, float), np.asarray(half, float); X, Y, Z = R[:, 0], R[:, 1], R[:, 2]; faces = faces or {}
        for key, n, x, y, hn, hx, hy in (("+x", X, -Z, Y, 0, 2, 1), ("-x", -X, Z, Y, 0, 2, 1), ("+y", Y, X, -Z, 1, 0, 2), ("-y", -Y, X, Z, 1, 0, 2), ("+z", Z, X, Y, 2, 0, 1), ("-z", -Z, -X, Y, 2, 0, 1)):
            nm = faces.get(key, name)
            if nm is None: continue
            uv = (0, 0, 1, 1) if nm != name or tile is None else (0, 0, min(1, h[hx] * 2 / tile), min(1, h[hy] * 2 / tile)); s.quad(c + n * h[hn], x * h[hx], y * h[hy], nm, uv, light * (.8 if key == "-y" else 1))
        return s
    def tube(s, pts, r, name, sides=10, light=.85, cap=True, along=1.0):
        pts = np.asarray(pts, float); r = np.broadcast_to(r, len(pts)); d = np.gradient(pts, axis=0); d /= np.linalg.norm(d, axis=1, keepdims=True); up = np.array([0, 1, 0]) if abs(d[0][1]) < .9 else np.array([1, 0, 0]); P, Nn, U, I = [], [], [], []
        for k, (q, t) in enumerate(zip(pts, d)):
            a = np.cross(t, up); a /= np.linalg.norm(a); b = np.cross(a, t); up = b
            for j in range(sides + 1): f = j / sides * math.tau; n = a * math.cos(f) + b * math.sin(f); P.append(q + n * r[k]); Nn.append(n); U.append((j / sides, k / (len(pts) - 1) * along))
        w = sides + 1
        for k in range(len(pts) - 1):
            for j in range(sides): a = k * w + j; I += [(a, a + 1, a + w), (a + 1, a + w + 1, a + w)]
        s.tri(P, Nn, U, I, name, light)
        if cap:
            for k, sg in ((0, -1), (len(pts) - 1, 1)): ring = np.array(P[k * w:k * w + sides]); s.fan(pts[k], ring if sg > 0 else ring[::-1], d[k] * sg, name, light)
        return s
    def fan(s, c, ring, n, name, light=.85, uv=None):
        m = len(ring); f = np.arange(m) / m * math.tau; uv = uv if uv is not None else np.c_[.5 + .5 * np.cos(f), .5 + .5 * np.sin(f)]
        I = [(0, 1 + j, 1 + (j + 1) % m) for j in range(m)]; P = np.r_[[c], ring]; g = np.cross(P[2] - P[0], P[1] - P[0])
        if g @ np.asarray(n) > 0: I = [(a, c2, b) for a, b, c2 in I]
        return s.tri(P, [n] * (m + 1), np.r_[[(.5, .5)], uv], I, name, light)
    def disc(s, c, x, y, r, name, sides=28, light=.85):
        """Flat and round, facing x cross y, with the picture the right way up."""
        x, y = np.asarray(x, float), np.asarray(y, float); f = np.arange(sides) / sides * math.tau; return s.fan(np.asarray(c, float), np.array([np.asarray(c) + (x * math.cos(a) + y * math.sin(a)) * r for a in f]), np.cross(x, y), name, light, np.c_[.5 + .5 * np.cos(f), .5 - .5 * np.sin(f)])
    def ball(s, c, r, name, light=.85, squash=(1, 1, 1), a=12, b=9, band=None):
        P, U, I = [], [], []
        for i in range(b + 1):
            t = math.pi * i / b
            for j in range(a + 1): f = math.tau * j / a; P.append((math.sin(t) * math.cos(f), math.cos(t), math.sin(t) * math.sin(f))); U.append((j / a, i / b))
        for i in range(b):
            for j in range(a): q = i * (a + 1) + j; I += [(q, q + 1, q + a + 1), (q + 1, q + a + 2, q + a + 1)]
        P = np.array(P); return s.tri(P * r * np.array(squash) + np.asarray(c), P / np.array(squash), U, I, name, light)
    def grid(s, fn, nu, nv, name, light=.85, flip=False, rep=(1, 1)):
        """A bent sheet: fn(u, v) -> point."""
        P = np.array([[fn(i / nu, j / nv) for i in range(nu + 1)] for j in range(nv + 1)], float); du, dv = np.gradient(P, axis=1), np.gradient(P, axis=0); n = np.cross(du, dv); n = n if flip else -n; I = []
        for j in range(nv):
            for i in range(nu): a = j * (nu + 1) + i; q = [(a, a + 1, a + nu + 1), (a + 1, a + nu + 2, a + nu + 1)]; I += q if flip else [(x, z, y) for x, y, z in q]
        U = [(i / nu, j / nv) for j in range(nv + 1) for i in range(nu + 1)]; return s.tri(P.reshape(-1, 3), n.reshape(-1, 3), U, I, name, light)
    def fix(s):
        """Wind every triangle the way its corners face."""
        p, n, i = np.concatenate(s.p), np.concatenate(s.n), np.concatenate(s.i); g = np.cross(p[i[:, 1]] - p[i[:, 0]], p[i[:, 2]] - p[i[:, 0]]); bad = (g * (n[i[:, 0]] + n[i[:, 1]] + n[i[:, 2]])).sum(1) < 0; i[bad] = i[bad][:, [0, 2, 1]]; return p, n, np.concatenate(s.u), np.concatenate(s.t), np.concatenate(s.c), i[np.linalg.norm(g, axis=1) > 1e-10]
    def write(s, name):
        p, n, u, t, c, i = s.fix(); parts = [(p, "f4", 5126, "VEC3"), (n, "f4", 5126, "VEC3"), (u, "f4", 5126, "VEC2"), (t, "f4", 5126, "VEC4"), (c, "f4", 5126, "VEC4"), (i.reshape(-1, 1), "u4", 5125, "SCALAR")]; blob, views, acc = b"", [], []
        for k, (a, ty, ct, kind) in enumerate(parts):
            b = a.astype("<" + ty).tobytes(); views.append(dict(buffer=0, byteOffset=len(blob), byteLength=len(b), target=34963 if k == 5 else 34962)); acc.append(dict(bufferView=k, componentType=ct, count=len(a), type=kind, **(dict(min=a.min(0).tolist(), max=a.max(0).tolist()) if k == 0 else {}))); blob += b
        j = json.dumps(dict(asset=dict(version="2.0", generator="tools/build_cab.py"), scene=0, scenes=[dict(nodes=[0])], nodes=[dict(mesh=0, name=name)], materials=[dict(name="fit")], meshes=[dict(name=name, primitives=[dict(attributes=dict(POSITION=0, NORMAL=1, TEXCOORD_0=2, TANGENT=3, COLOR_0=4), indices=5, material=0)])], buffers=[dict(byteLength=len(blob))], bufferViews=views, accessors=acc)).encode(); j += b" " * (-len(j) % 4)
        with open(f"{OUT}/{name}.glb", "wb") as f: f.write(struct.pack("<4sIIII", b"glTF", 2, 28 + len(j) + len(blob), len(j), 0x4E4F534A) + j + struct.pack("<II", len(blob), 0x004E4942) + blob)
        print(name, len(i), "triangles, from", p.min(0).round(3), "to", p.max(0).round(3))

X, Y, Z = np.eye(3)
# The instruments lean back towards the driver's eyes.
FACE, LEAN, WIDE, TALL = np.array([-.495, 1.372, -.945]), -.30, .262, .1048
R_FACE = rot("x", LEAN)
def on_face(px, py, out=0.0):
    w, h = AT["dials"][2:]; return FACE + R_FACE @ np.array([(px / w * 2 - 1) * WIDE, (1 - py / h * 2) * TALL, out])
PLACES = {n: [round(float(v), 4) for v in on_face(x, y, .004)] + [round(r / AT["dials"][2] * 2 * WIDE, 4)] for n, (x, y, r) in DIALS.items()}
PLACES |= dict(lean=LEAN, hang=[0.0, 1.70, -.985], knob=[0.0, 1.118, -.782], compass=[0.03, 1.452, -1.03])

def fit():
    m = Mesh(); w, h = WIDE, TALL
    # The cowl round the dials: a lip above, cheeks either side, and the back of it down to the dash.
    m.quad(FACE, X * w, R_FACE @ (Y * h), "dials", light=.95, inset=1)
    rim = [(-w, -h), (-w, h * .55), (-w * .90, h * .92), (-w * .6, h * 1.10), (0, h * 1.16), (w * .6, h * 1.10), (w * .90, h * .92), (w, h * .55), (w, -h)]
    at = lambda q, k, z: FACE + R_FACE @ np.array([q[0] * k + (0 if k == 1 else 0), q[1] * k, z])
    for a, b in zip(rim, rim[1:]):
        for k0, z0, k1, z1, inside in ((1.0, 0.0, 1.03, .062, True), (1.03, .062, 1.10, .058, False), (1.10, .058, 1.12, -.10, False)):
            P = [at(a, k0, z0), at(b, k0, z0), at(b, k1, z1), at(a, k1, z1)]; n = np.cross(P[1] - P[0], P[3] - P[0]); mid = sum(P) / 4 - (FACE + R_FACE @ np.array([0, 0, .03])); want = (-mid if inside else mid) if z0 != .062 else R_FACE @ Z
            m.tri(P, [n if n @ want > 0 else -n] * 4, [(0, 0), (1, 0), (1, 1), (0, 1)], [(0, 1, 2), (0, 2, 3)], "leather" if not inside else "black", .85 if not inside else .55)
    m.box(FACE + R_FACE @ np.array([0, -h - .012, .02]), (w * 1.08, .013, .042), "leather", R_FACE)
    # The middle of the dash: radio over switches, in one panel that leans back the same way.
    R = rot("x", -.12); c = np.array([.045, 1.222, -.972]); m.box(c, (.150, .128, .030), "black", R)
    f = lambda x, y, z=.0305: c + R @ np.array([x, y, z])
    m.quad(f(0, .052), X * .138, R @ (Y * .069), "radio", light=.95); m.quad(f(0, -.071), X * .138, R @ (Y * .052), "switches", light=.95)
    for x in (-.108, .108): m.tube([f(x, .055), f(x, .055, .048), f(x, .055, .050)], [.020, .019, .017], "chrome", 18); m.tube([f(x, .055, .050), f(x, .055, .052)], .0145, "black", 18)
    m.box(f(.03, -.0745, .036), (.006, .009, .007), "chrome", R); m.box(f(-.02, -.0925, .036), (.006, .009, .007), "chrome", R)
    # In front of the passenger: a strip of trim, the glovebox lid under it, and a handle to hold on to.
    m.box((.565, 1.262, -.980), (.325, .058, .012), "black", rot("x", -.10), {"+z": "trim"}, light=.95)
    m.box((.545, 1.118, -1.006), (.255, .080, .014), "black", rot("x", .06), {"+z": "glove"}, light=.95)
    m.tube([(.40, 1.268, -.966), (.41, 1.268, -.930), (.45, 1.268, -.915), (.66, 1.268, -.915), (.70, 1.268, -.930), (.71, 1.268, -.966)], .0105, "leather", 10)
    m.quad((-.825, 1.262, -.972), X * .045, Y * .04, "vent"); m.quad((.905, 1.262, -.968), X * .02, Y * .04, "vent")
    # On top: a leather roll along the edge, papers, and the compass's cradle.
    m.tube([(x, 1.392 + .006 * math.cos(x * 3), -.958 - .012 * abs(x) ** 2) for x in np.linspace(.0, .90, 14)], .020, "leather", 10); m.tube([(x, 1.392, -.968) for x in np.linspace(-.90, -.79, 4)], .020, "leather", 10)
    T = rot("x", -1.42) @ rot("z", .12); m.quad((.46, 1.4285, -1.045), T @ (X * .105), T @ (Y * .077), "map", light=1); T = rot("x", -.42) @ rot("z", -.06); m.quad((.72, 1.462, -1.03), T @ (X * .052), T @ (Y * .036), "photo", light=1); m.quad((.72, 1.462, -1.0305), T @ (-X * .052), T @ (Y * .036), "white")
    m.tube([(.03, 1.405, -1.03), (.03, 1.422, -1.03)], [.034, .026], "black", 16); m.tube([(.03 - .043, 1.415, -1.03), (.03 - .043, 1.452, -1.03)], .0045, "chrome", 8); m.tube([(.03 + .043, 1.415, -1.03), (.03 + .043, 1.452, -1.03)], .0045, "chrome", 8)
    # A strip of light under the dash, for your feet.
    m.box((-.45, 1.142, -.985), (.24, .004, .005), "glow"); m.box((.55, 1.020, -1.020), (.24, .004, .005), "glow")
    # The floor, the toe board and what's under your feet.
    m.box((0, .545, -.62), (.90, .012, .60), "mat", faces={"-y": "steel"}, light=.42); T = rot("x", .62); m.box((0, .66, -1.20), (.90, .012, .17), "mat", T, light=.5)
    for x in (-.49, .49): T = rot("x", .06); m.box((x, .5655, -.78), (.235, .006, .26), "rubber", T, {"+y": "mat"}, light=.62)
    # The doors' insides: quilted, with a speaker, an armrest and a handle.
    for sd in (-1, 1):
        a = lambda y, z, out=0.0: np.array([sd * (.842 - out - (.016 if y > .99 else 0)), y, z]); x = Z * -sd
        m.grid(lambda u, v: (sd * (.806 - .020 * math.sin(math.pi * v) - .006 * min(1, 14 * min(u, 1 - u))), 1.17 - .30 * v, (-.86 + .82 * u)), 14, 6, "quilt", .8)
        m.box((sd * .772, 1.045, -.36), (.040, .020, .20), "leather", light=.9); m.tube([(sd * .765, 1.10, -.62), (sd * .735, 1.10, -.60), (sd * .735, 1.10, -.52), (sd * .765, 1.10, -.50)], .008, "chrome", 8)
        m.disc((sd * .776, .965, -.70), x, Y, .072, "speaker", light=.95)
        m.tube([(sd * .815, .935, -.44), (sd * .775, .935, -.44)], .014, "chrome", 12); m.tube([(sd * .775, .935, -.44), (sd * .770, .905, -.385)], .007, "chrome", 8); m.ball((sd * .757, .905, -.385), .013, "black", a=10, b=7)
    # Sun visors, and what's tucked behind one of them.
    for x in (-.47, .47):
        T = rot("x", 1.32); m.box((x, 1.842, -.755), (.205, .064, .008), "leather", T, {"+z": "trim", "-z": "trim"}, light=.8)
        m.tube([(x - .19, 1.846, -.822), (x + .19, 1.846, -.822)], .005, "black", 8)
    T = rot("x", 1.32); m.quad(np.array((-.40, 1.842, -.755)) + T @ (Z * -.0125), T @ (-X * .045), T @ (Y * .031), "photo", light=.95)
    m.box((.70, 1.300, -.9665), (.058, .012, .001), "black", rot("x", -.10), {"+z": "art"}, light=1)
    m.write("cab_fit")

def movers():
    m = Mesh(); q = [(-.030, -.16), (.030, -.16), (.013, .92), (-.013, .92)]; m.tri([(x, y, 0) for x, y in q], [Z] * 4, [(0, 0), (1, 0), (1, 1), (0, 1)], [(0, 1, 2), (0, 2, 3)], "white"); m.write("cab_needle")
    m = Mesh(); m.tube([(0, 0, 0), (0, 0, .05)], [.12, .10], "black", 16); m.write("cab_cap")
    m = Mesh(); a = 24
    P = [(math.sin(f) * .030, y, math.cos(f) * .030) for f in np.linspace(0, math.tau, a + 1) for y in (.011, -.011)]; m.tri(P, [(p[0], 0, p[2]) for p in P], [(i / a, j) for i in range(a + 1) for j in (0, 1)], [t for i in range(a) for t in ((2 * i, 2 * i + 1, 2 * i + 2), (2 * i + 1, 2 * i + 3, 2 * i + 2))], "compass", 1, 0)
    m.ball((0, 0, 0), .029, "black", squash=(1, .72, 1), a=16); m.write("cab_compass")
    # The top of the gear stick.
    m = Mesh(); m.ball((0, 0, 0), .026, "black", squash=(1, .92, 1), a=18, b=12); m.disc((0, .0243, .002), X, -Z, .0175, "knob", light=1); m.tube([(0, -.04, 0), (0, -.018, 0)], [.010, .013], "chrome", 12); m.write("cab_knob")
    # What hangs from the mirror.
    cord = lambda m, y: m.tube([(0, 0, 0), (0, y, 0)], .0014, "rope", 6)
    m = Mesh()
    for x, y, z, r in ((-.024, -.115, .0, .5), (.026, -.145, .012, 1.1)):
        m.tube([(0, 0, 0), (x, y + .02, z)], .0014, "rope", 6); R = rot("y", r) @ rot("x", .5) @ rot("z", .3); m.box((x, y, z), (.021,) * 3, "red", R)
        for ax, dots in ((0, 1), (1, 5), (2, 3)):
            for sg in (-1, 1):
                for px, py in {1: [(0, 0)], 3: [(-1, -1), (0, 0), (1, 1)], 5: [(-1, -1), (1, 1), (0, 0), (1, -1), (-1, 1)]}[dots]:
                    n, u, v = np.roll(X, ax) * sg, np.roll(Y, ax), np.roll(Z, ax); v = np.cross(n, u); m.disc(np.array((x, y, z)) + R @ (n * .0213 + (u * px + v * py) * .011), R @ u, R @ v, .0042, "white", 10, 1)
    m.write("cab_hang_dice")
    m = Mesh(); cord(m, -.05)
    for k, (r, y) in enumerate(((.036, -.135), (.029, -.107), (.021, -.080))): m.tube([(0, y, 0), (0, y + .038, 0)], [r, .003], "canvas", 9)
    m.tube([(0, -.155, 0), (0, -.135, 0)], .006, "wood", 8); m.write("cab_hang_pine")
    m = Mesh(); m.tube([(0, 0, 0), (0, -.06, 0)], .0014, "brass", 6)
    for i, (z, r) in enumerate(((-.004, .2), (.004, -.35))): T = rot("y", r) @ rot("z", .12 * (1 - 2 * i)); m.box((.006 * (1 - 2 * i), -.085, z), (.0125, .023, .0010), "steel", T, {"+z": "plate", "-z": "plate"}, light=1)
    m.write("cab_hang_tags")
    m = Mesh(); m.tube([(0, 0, 0), (0, -.075, 0)], .0014, "brass", 6)
    for x in (-.022, 0, .022): m.tube([(x * .2, -.07, 0), (x, -.088, 0)], .0012, "brass", 5); m.tube([(x, -.140, 0), (x, -.1415, 0), (x, -.112, 0), (x, -.107, 0)], [.0066, .0060, .0060, .0046], "brass", 12); m.tube([(x, -.107, 0), (x, -.097, 0), (x, -.088, 0)], [.0044, .0038, .0006], "steel", 12)
    m.write("cab_hang_rounds")

def outside():
    # A rack over the cab, and what's strapped to it.
    m = Mesh(); y, z0, z1, w = 2.00, -.42, .52, .74
    for x in (-w, w):
        m.tube([(x, y, z0), (x, y, z1)], .018, "black", 8)
        for z in (z0 + .06, z1 - .06): m.tube([(x, y, z), (x * 1.04, 1.85, z)], .014, "black", 8)
        m.tube([(x, y + .15, z0), (x, y + .15, z1)], .014, "black", 8)
        for z in np.linspace(z0, z1, 4): m.tube([(x, y, z), (x, y + .15, z)], .011, "black", 6)
    for z in np.linspace(z0, z1, 7): m.tube([(-w, y, z), (w, y, z)], .013, "black", 8)
    for z in (z0, z1): m.tube([(-w, y + .15, z), (w, y + .15, z)], .014, "black", 8)
    m.box((-.40, y + .115, .05), (.28, .10, .40), "crate", tile=.8); m.box((-.40, y + .222, .05), (.29, .012, .41), "ply"); m.tube([(-.72, y + .02, .22), (-.71, y + .24, .22), (-.09, y + .24, .22), (-.08, y + .02, .22)], .006, "rope", 6); m.tube([(-.72, y + .02, -.12), (-.71, y + .24, -.12), (-.09, y + .24, -.12), (-.08, y + .02, -.12)], .006, "rope", 6)
    for x in (.12, .31): can(m, (x, y + .215, .28))
    m.tube([(.04, y + .09, -.18), (.66, y + .09, -.18)], .085, "canvas", 14)
    for x in (.16, .52): m.tube([(x + .001 * i, y + .09 + .089 * math.sin(a), -.18 + .089 * math.cos(a)) for i, a in enumerate(np.linspace(0, math.tau, 15))], .006, "leather", 6, cap=False)
    m.write("kit_rack")
    # A bar of lamps on the roof, a bull bar and a winch.
    m = Mesh(); m.tube([(-.60, 1.985, -.50), (.60, 1.985, -.50)], .016, "black", 10)
    for x in (-.52, .52): m.tube([(x, 1.985, -.50), (x, 1.87, -.44)], .014, "black", 8)
    for x in (-.42, -.14, .14, .42): m.tube([(x, 2.035, -.47), (x, 2.035, -.53), (x, 2.035, -.565)], [.045, .072, .076], "black", 18); m.disc((x, 2.035, -.5655), -X, Y, .070, "lens", light=1)
    m.write("kit_lamps")
    m = Mesh()
    for x in (-.42, .42): m.tube([(x, .42, -2.70), (x, .74, -2.80), (x, 1.02, -2.80), (x * .92, 1.14, -2.72)], .030, "black", 10); m.tube([(x, .70, -2.80), (x * 1.9, .74, -2.76), (x * 2.12, .86, -2.62), (x * 2.0, 1.02, -2.60), (x, 1.04, -2.80)], .022, "black", 8)
    for y in (.72, 1.04): m.tube([(-.42, y, -2.80), (.42, y, -2.80)], .024, "black", 10)
    m.box((0, .56, -2.76), (.36, .085, .05), "tread", light=.8); m.tube([(-.14, .62, -2.83), (.14, .62, -2.83)], .050, "rope", 14); m.box((0, .62, -2.80), (.20, .06, .035), "steel")
    m.write("kit_bar")
    # What the Tide bolts on: plates, spikes, and pipes up behind the cab.
    m = Mesh()
    for i, x in enumerate(np.linspace(-.80, .80, 9)): m.tube([(x, .60 + .02 * (i % 2), -2.70), (x, .58, -2.95 - .04 * (i % 2))], [.026, .002], "steel", 8)
    m.box((0, .60, -2.70), (.92, .10, .02), "tread", light=.8)
    for sd in (-1, 1):
        T = rot("z", sd * .05); m.box((sd * 1.035, .86, -.45), (.010, .19, .44), "tread", T)
        for y in (.72, 1.0):
            for z in (-.85, -.05): m.tube([(sd * 1.03, y, z), (sd * 1.058, y, z)], .014, "steel", 6)
        m.tube([(sd * .80, .75, .47), (sd * .80, 1.95, .47), (sd * .80, 2.12, .53), (sd * .80, 2.20, .64)], .042, "chrome", 14, cap=False); m.tube([(sd * .80, 1.25, .47), (sd * .80, 1.85, .47)], .056, "tread", 14)
        for z in np.linspace(.62, 2.35, 5): m.box((sd * .955, 1.42, z), (.012, .16, .15), "tread", rot("z", sd * -.12) @ rot("x", .1 * math.sin(z * 9)))
    for sd in (-1, 1): m.tube([(sd * .55, .235, -.8), (sd * .55, .235, .9)], .008, "glow", 6)
    m.write("kit_plates")
    # The patrol's canvas, over hoops.
    m = Mesh(); arch = lambda u: (-.94 + 1.88 * u, 1.24 + .86 * min(1, (1 - abs(2 * u - 1) ** 5) * 1.0) ** .8)
    def skin(u, v): x, y = arch(u); z = .56 + 1.98 * v; sag = .022 * abs(math.sin(v * math.pi * 3)) * (1 - abs(2 * u - 1) ** 4); return (x, y - sag, z)
    m.grid(skin, 26, 18, "canvas", .9); m.grid(lambda u, v: np.array(skin(u, v)) * (.985, 1, 1) - (0, .012, 0), 26, 18, "canvas", .45, flip=True)
    m.fan(np.array((0, 1.5, .56)), np.array([(*arch(u), .56) for u in np.linspace(0, 1, 27)]), -Z, "canvas", .8)
    for z in (.60, 1.22, 1.88, 2.50): m.tube([(*(np.array(arch(u)) * (.972, 1) - (0, .03)), z) for u in np.linspace(.0, 1, 19)], .013, "steel", 6, light=.5)
    m.write("kit_canvas")
    # Boards up the sides of the farm truck, and a bale.
    m = Mesh()
    for sd in (-1, 1):
        for y in (1.36, 1.54, 1.72): m.box((sd * .955, y, 1.52), (.014, .070, 1.00), "wood")
        for z in (.60, 1.50, 2.44): m.box((sd * .930, 1.42, z), (.016, .42, .035), "wood")
    for y in (1.36, 1.54, 1.72): m.box((0, y, .52), (.93, .070, .014), "wood")
    m.write("kit_boards")
    # A spare wheel's worth of tools behind the cab: a chest across the bed, for all of them.
    m = Mesh(); m.box((0, 1.02, .70), (.80, .20, .17), "tread"); m.box((0, 1.235, .70), (.82, .018, .185), "tread")
    for x in (-.45, .45): m.box((x, 1.19, .875), (.035, .035, .012), "chrome")
    can(m, (.70, 1.06, 1.02)); m.write("kit_chest")

def can(m, c):
    c = np.asarray(c, float); m.box(c, (.075, .20, .15), "can", faces={"+y": "black", "-y": "black", "+z": "red", "-z": "red"}); 
    for x in (-.04, 0, .04): m.tube([c + (x, .20, -.09), c + (x, .235, -.07), c + (x, .235, .05), c + (x, .20, .07)], .008, "black", 6)
    m.tube([c + (0, .19, .115), c + (0, .235, .130)], .022, "black", 10)

if __name__ == "__main__":
    fit(); movers(); outside(); print("PLACES", json.dumps(PLACES))
    if "--shapes" not in sys.argv:
        for id, k in KINDS.items():
            if len(sys.argv) > 3 and sys.argv[3].startswith("--only=") and id not in sys.argv[3]: continue
            rng = np.random.default_rng(7); save_sheet(sheet(dict(k, id=id)), id); save_sheet(seat(k), id + "_seat", 1024); print("sheet", id)
