"""Small white status and stance icons for the HUD, drawn at 4x and scaled down (the game tints
them). python3 tools/hud_icons.py assets/icons/hud"""
import sys, math
from PIL import Image, ImageDraw
OUT = sys.argv[1]
S = 64; K = 8; N = S * K
def new():
    im = Image.new("L", (N, N), 0); return im, ImageDraw.Draw(im)
def save(im, name):
    a = im.resize((S, S), Image.LANCZOS)
    w = Image.new("RGBA", (S, S), (255, 255, 255, 0)); w.putalpha(a); w.save(f"{OUT}/{name}.png")
def p(*xy): return [(x * K, y * K) for x, y in xy]
def disc(d, x, y, r, f=255): d.ellipse([(x - r) * K, (y - r) * K, (x + r) * K, (y + r) * K], fill=f)
def limb(d, a, b, r, f=255):
    d.line(p(a, b), fill=f, width=int(2 * r * K)); disc(d, *a, r, f); disc(d, *b, r, f)
def drop(d, cx, cy, r, f=255):
    disc(d, cx, cy, r, f)
    t = math.radians(35)
    d.polygon(p((cx - r * math.cos(t), cy - r * math.sin(t)), (cx, cy - r * 2.3), (cx + r * math.cos(t), cy - r * math.sin(t))), fill=f)
# Bleeding: one drop, or three.
im, d = new(); drop(d, 32, 39, 14); save(im, "bleed")
im, d = new(); drop(d, 32, 30, 11); drop(d, 16, 49, 8); drop(d, 48, 49, 8); save(im, "bleed_heavy")
# A bone snapped in the middle.
im, d = new()
limb(d, (17, 47), (28, 36), 4.2); disc(d, 13, 45, 5.6); disc(d, 19, 51, 5.6)
limb(d, (36, 28), (47, 17), 4.2); disc(d, 45, 13, 5.6); disc(d, 51, 19, 5.6)
d.polygon(p((22, 32), (30, 26), (34, 32), (40, 38), (32, 42), (30, 34)), fill=0)
limb(d, (18, 24), (23, 27), 1.8); limb(d, (41, 42), (46, 46), 1.8)
save(im, "bone")
# Pain: a jagged bolt.
im, d = new(); d.polygon(p((37, 6), (15, 36), (29, 36), (24, 58), (49, 25), (34, 25)), fill=255); save(im, "pain")
# Painkillers: a capsule.
im, d = new(); limb(d, (20, 44), (44, 20), 11); d.line(p((22, 22), (42, 42)), fill=0, width=3 * K); save(im, "pill")
# Adrenaline: a heartbeat.
im, d = new(); d.line(p((4, 34), (18, 34), (25, 16), (35, 50), (42, 28), (47, 34), (60, 34)), fill=255, width=5 * K, joint="curve"); save(im, "pulse")
# Blood low: a drop, part empty.
im, d = new(); drop(d, 32, 40, 16); drop(d, 32, 39, 11, 0)
m, md = new(); drop(md, 32, 40, 11); md.rectangle([0, 0, N, 43 * K], fill=0); im.paste(255, (0, 0), m); save(im, "blood")
# Stances, side on, facing right.
im, d = new(); disc(d, 33, 11, 6.5); limb(d, (32, 24), (31, 37), 6); limb(d, (31, 38), (36, 49), 3.6); limb(d, (36, 49), (35, 59), 3.2); limb(d, (30, 38), (27, 49), 3.6); limb(d, (27, 49), (23, 59), 3.2); limb(d, (33, 23), (43, 29), 3); save(im, "stand")
im, d = new(); disc(d, 37, 21, 6.5); limb(d, (33, 32), (26, 43), 6); limb(d, (27, 45), (41, 45), 3.6); limb(d, (41, 45), (40, 58), 3.2); limb(d, (25, 46), (29, 57), 3.6); limb(d, (29, 57), (17, 58), 3); limb(d, (35, 31), (47, 34), 3); save(im, "crouch")
im, d = new(); disc(d, 50, 36, 6.2); limb(d, (39, 43), (24, 46), 5.2); limb(d, (23, 47), (6, 50), 3.4); limb(d, (41, 43), (52, 50), 3); save(im, "prone")
