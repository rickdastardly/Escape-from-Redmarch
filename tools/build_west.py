"""Guns from the other side of the sea, modelled here from nothing but their measurements: no
downloads, no makers' marks.

    blender -b --python tools/build_west.py -- OUT_DIR [names...] [--draft] [--pictures DIR]

Everything's in grip space like the rest (see src/arsenal.rs): metres, +Y up, the muzzle along -Z
and the origin at the top of the grip. Moving parts are named as the game looks for them (`NAMED`
in src/gun_anim.rs).
"""
import math
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import bmesh
from gunsmith import *  # noqa: F401,F403
from gunsmith import _b, _obj

argv = sys.argv[sys.argv.index("--") + 1:]
DRAFT = "--draft" in argv
PICTURES = argv[argv.index("--pictures") + 1] if "--pictures" in argv else None
argv = [a for a in argv if a not in ("--draft", "--pictures", PICTURES)]
OUT, ONLY = argv[0], set(argv[1:])


def rail(name, mat, z0, z1, y, wide=0.0212, pitch=0.01, x=0.0):
    """A sight rail along z, its flat top at `y`: the slots cut across it."""
    h = 0.0094
    w = wide / 2
    prof = [(-w + 0.0026, y), (w - 0.0026, y), (w, y - 0.0026), (w, y - 0.0044), (w - 0.0028, y - 0.0072), (w - 0.0028, y - h), (-w + 0.0028, y - h), (-w + 0.0028, y - 0.0072), (-w, y - 0.0044), (-w, y - 0.0026)]
    o = loft(name, mat, [[(x + a, b, z) for a, b in prof] for z in (z0, z1)], bevel=0.0003)
    n = int((z1 - z0) / pitch)
    slots = [box("s", mat, (x - w - 0.002, y - 0.0030, z0 + (i + 0.5) * pitch - 0.0026 + ((z1 - z0) - n * pitch) / 2), (x + w + 0.002, y + 0.003, z0 + (i + 0.5) * pitch + 0.0026 + ((z1 - z0) - n * pitch) / 2)) for i in range(n)]
    c = slots[0]
    if len(slots) > 1:
        bpy.ops.object.select_all(action="DESELECT")
        for s in slots:
            s.select_set(True)
        bpy.context.view_layer.objects.active = c
        bpy.ops.object.join()
    return cut(o, c)


def screw(mat, x, y, z, r, side=1):
    """A slotted head on the side of something."""
    o = pin("screw", mat, x, x + 0.0012 * side, y, z, r, 16, 0.0003)
    return cut(o, box("s", mat, (min(x + 0.0004 * side, x + 0.003 * side), y - r * 1.2, z - r * 0.13), (max(x + 0.0004 * side, x + 0.003 * side), y + r * 1.2, z + r * 0.13)))


def spikes(name, mat, at, across, along, out):
    """A field of four-sided points: chequering."""
    bm = bmesh.new()
    for p in at:
        c = [bm.verts.new(_b(q)) for q in (p - across, p - along, p + across, p + along)]
        t = bm.verts.new(_b(p + out))
        for i in range(4):
            bm.faces.new((c[i], c[(i + 1) % 4], t))
        bm.faces.new(c[::-1])
    return _obj(bm, name, mat)


def stipple(name, mat, rings_at, t0, t1, rows, cols, spread, size=0.0011, out=0.00045):
    """Points moulded into both sides of a grip, following its shape. `rings_at(t)` is the ring that
    far down it, as a function from an angle (0 is out to the right) to where that is."""
    objs = []
    for s in (0, math.pi):
        tips = []
        for i in range(rows):
            for k in range(cols):
                a = s + (((k + (i % 2) * 0.5) / (cols - 1)) - 0.5) * spread
                tips.append(Vector(rings_at(t0 + (t1 - t0) * i / (rows - 1))(a)))
        objs.append(spikes(name, mat, tips, Vector((0, 0, size)), Vector((0, size, 0)), Vector((out if s == 0 else -out, 0, 0))))
    return objs


def mag_shape(name, mat, top, down, wide, deep, curve, ribs=3, lean=0.0, floor=0.004):
    """A box magazine that bends forward: `top` is (y, z of its middle), `down` how long."""
    rings = []
    n = 14
    for i in range(n + 1):
        t = i / n
        y = top[0] - down * t
        z = top[1] - curve * t * t - lean * t
        # Square across where it's going.
        s = -(2 * curve * t + lean) / down
        w, d = wide / 2, deep / 2
        c = 0.0022
        pts = [(-w + c, -d), (w - c, -d), (w, -d + c), (w, d - c), (w - c, d), (-w + c, d), (-w, d - c), (-w, -d + c)]
        rings.append([(a, y - s * b * -1 * 0.9, z + b) for a, b in pts])
    o = loft(name, mat, rings, bevel=0.0006)
    out = [o]
    for k in range(ribs):
        for side in (-1, 1):
            q = (k + 0.5) / ribs * 0.62 - 0.31
            path = [(side * (wide / 2 + 0.00005), top[0] - down * t, top[1] - curve * t * t - lean * t + deep * q) for t in [0.22 + 0.7 * j / 10 for j in range(11)]]
            out.append(rod("rib", mat, path, 0.0011, 8))
    base = rings[-1]
    s = -(2 * curve + lean) / down
    d = deep / 2 + 0.0022
    w = wide / 2 + 0.0016
    yb, zb = top[0] - down, top[1] - curve - lean
    foot = slab("floor", mat, [(zb - d, yb - s * d * 0.9), (zb + d, yb + s * d * 0.9), (zb + d, yb + s * d * 0.9 - floor), (zb - d, yb - s * d * 0.9 - floor)], -w, w, 0.0009)
    out.append(foot)
    return out


def rounds(y, z, r=0.0048, long=0.045, x=0.003):
    """The top round, just showing between the lips."""
    return round_z("round", "brass", [(z - long * 0.62, 0.0006), (z - long * 0.52, r * 0.38), (z - long * 0.32, r * 0.62), (z - long * 0.28, r), (z + long * 0.38, r)], (x, y), 14)


def m4():
    """The American service carbine, 14.5 inch barrel, collapsing stock."""
    bore = 0.0370
    al, st, po = "anodised", "phosphate", "polymer"
    B = (0, bore)
    # Upper receiver: a round body under a flat rail.
    up = loft("upper", al, [[(0.0162 * math.cos(a) if abs(math.cos(a)) > 0.0 else 0, bore + 0.0175 * math.sin(a), z) for a in [2 * math.pi * i / 28 for i in range(28)]] for z in (0.026, -0.171)], bevel=0.0008)
    up = fuse(up, box("deck", al, (-0.0098, bore + 0.006, -0.171), (0.0098, bore + 0.0225, 0.026), 0.0008))
    up = fuse(up, box("lugs", al, (-0.0152, bore - 0.0180, -0.150), (0.0152, bore, 0.018), 0.0008))
    # The ejection port, its door hanging open under it, and the lump that throws the brass forward.
    up = cut(up, box("port", al, (0.0060, bore - 0.0062, -0.112), (0.030, bore + 0.0082, -0.047)))
    defl = slab("deflector", al, [(-0.0445, bore + 0.0095), (-0.0300, bore + 0.0095), (-0.0215, bore - 0.0035), (-0.0445, bore - 0.0055)], 0.010, 0.0235, 0.0012)
    door = slab("door", st, [(-0.1125, bore - 0.0085), (-0.0465, bore - 0.0085), (-0.0475, bore - 0.0245), (-0.1115, bore - 0.0245)], 0.0172, 0.0184, 0.0005)
    hinge = round_z("hinge", st, [(-0.117, 0.0013), (-0.043, 0.0013)], (0.0176, bore - 0.0080), 10)
    # Forward assist.
    fa = round_z("assist", st, [(0.0215, 0.0056), (0.0065, 0.0062), (-0.006, 0.0075)], (0.0168, bore + 0.0030), 18, bevel=0.0005)
    fa_b = round_z("assist_b", al, [(0.010, 0.0082), (-0.024, 0.0076)], (0.0152, bore + 0.0030), 18, bevel=0.0010)
    top_y = bore + 0.0320
    top = rail("toprail", al, -0.171, 0.026, top_y)
    # The bolt, through the port.
    bolt = round_z("bolt", "bright", [(-0.118, 0.0096), (-0.040, 0.0096)], (0, bore), 24, bevel=0.0005)
    bolt = cut(bolt, box("n", "bright", (0.0082, bore - 0.004, -0.098), (0.02, bore + 0.0045, -0.084), 0.0))
    # The charging handle, a T at the back.
    ch = [box("ch_bar", al, (-0.0055, bore + 0.0135, -0.02), (0.0055, bore + 0.0205, 0.0330), 0.0007),
          slab("ch_t", al, [(0.0270, bore + 0.0130), (0.0270, bore + 0.0210), (0.0355, bore + 0.0200), (0.0365, bore + 0.0140)], -0.0225, 0.0225, 0.0012),
          box("ch_latch", al, (-0.0262, bore + 0.0140, 0.0235), (-0.0165, bore + 0.0200, 0.0345), 0.0010)]
    # Lower receiver: magazine well, trigger housing, and round the back for the buffer.
    low = slab("lower", al, [(-0.1560, bore - 0.0175), (0.0240, bore - 0.0175), (0.0262, bore - 0.006), (0.0300, bore + 0.0060), (0.0350, bore + 0.0060), (0.0350, bore - 0.0150), (0.0290, bore - 0.0260), (0.0200, bore - 0.0335), (0.0060, bore - 0.0380), (-0.0050, bore - 0.0395), (-0.0560, bore - 0.0395), (-0.0800, bore - 0.0420), (-0.0800, bore - 0.0660), (-0.0830, bore - 0.0700), (-0.1500, bore - 0.0820), (-0.1540, bore - 0.0790)], -0.0116, 0.0116, 0.0014)
    well = slab("well", al, [(-0.1545, bore - 0.0195), (-0.0830, bore - 0.0195), (-0.0815, bore - 0.0665), (-0.0840, bore - 0.0700), (-0.1495, bore - 0.0812), (-0.1535, bore - 0.0785)], -0.0142, 0.0142, 0.0018)
    low = fuse(low, well)
    low = cut(low, slab("mouth", "hole", [(-0.1470, bore - 0.060), (-0.0885, bore - 0.050), (-0.0885, bore - 0.0900), (-0.1470, bore - 0.0950)], -0.0112, 0.0112))
    ring = round_z("ring", al, [(0.0372, 0.0182), (0.0275, 0.0182), (0.0215, 0.0150)], (0, bore - 0.0012), 28, bevel=0.0008)
    fence = [slab("fence", al, [(-0.0900, bore - 0.0275), (-0.0560, bore - 0.0275), (-0.0545, bore - 0.0405), (-0.0885, bore - 0.0425)], 0.0110, 0.0156, 0.0010),
             pin("mag_button", st, 0.0140, 0.0178, bore - 0.0345, -0.0715, 0.0052, 18, 0.0006)]
    # Left side: the bolt catch, the selector, and the pins.
    catch = [slab("catch", st, [(-0.0820, bore - 0.0110), (-0.0665, bore - 0.0110), (-0.0655, bore - 0.0215), (-0.0700, bore - 0.0350), (-0.0775, bore - 0.0350), (-0.0800, bore - 0.0215)], -0.0166, -0.0140, 0.0008)]
    sel = [pin("sel", st, -0.0150, -0.0112, bore - 0.0275, -0.0130, 0.0058, 20, 0.0004), turn(box("lever", st, (-0.0172, bore - 0.0305, -0.0310), (-0.0142, bore - 0.0245, -0.0130), 0.0010), (1, 0, 0), 6, (0, bore - 0.0275, -0.0130)),
           pin("sel_r", st, 0.0112, 0.0128, bore - 0.0275, -0.0130, 0.0050, 20, 0.0004)]
    pins = []
    for y, z, r in ((bore - 0.0215, -0.0395, 0.0021), (bore - 0.0280, -0.0600 + 0.012, 0.0021), (bore - 0.0215, 0.0185, 0.0036), (bore - 0.0225, -0.1480, 0.0036)):
        for s in (-1, 1):
            pins.append(pin("pin", st, *sorted((s * 0.0112, s * (0.0126 if r < 0.003 else 0.0158))), y, z, r, 16, 0.0004))
    # The gap between the two halves, and the ribs that stiffen the well.
    pins += [box("line", "hole", tuple(sorted((s * 0.0147, s * 0.01555)))[:1] + (bore - 0.0184, -0.1490), tuple(sorted((s * 0.0147, s * 0.01555)))[1:] + (bore - 0.0178, 0.0170), 0.0) for s in (-1, 1)]
    pins += [slab("lip", al, [(-0.1530, bore - 0.0790), (-0.0850, bore - 0.0672), (-0.0850, bore - 0.0712), (-0.1530, bore - 0.0830)], *sorted((s * 0.0120, s * 0.0156)), 0.0010) for s in (-1, 1)]
    # Trigger and its guard.
    trig = rod("trigger", st, bend([(0, bore - 0.0370, -0.0455), (0, bore - 0.0470, -0.0480), (0, bore - 0.0560, -0.0490), (0, bore - 0.0640, -0.0530)], 5), 0.0030, 12)
    guard = slab("guard", al, [(-0.0830, bore - 0.0665), (-0.0830, bore - 0.0700), (-0.0600, bore - 0.0725), (-0.0300, bore - 0.0725), (-0.0140, bore - 0.0645), (-0.0140, bore - 0.0600), (-0.0310, bore - 0.0697), (-0.0600, bore - 0.0697), (-0.0800, bore - 0.0670)], -0.0058, 0.0058, 0.0008)
    # The grip: leans back, a shelf for one finger, points moulded into the sides.
    def held(t):
        y = bore - 0.0385 - 0.0930 * t
        zc = -0.0065 + 0.0290 * t + 0.004 * math.sin(math.pi * t)
        dep = 0.0225 - 0.0010 * math.sin(math.pi * t) + 0.0015 * t
        front = 0.0055 * math.exp(-((t - 0.40) / 0.05) ** 2)
        wid = 0.0118 + 0.0028 * math.sin(math.pi * min(t * 1.25, 1)) + 0.0006 * t
        return lambda a: (wid * math.copysign(abs(math.cos(a)) ** 0.72, math.cos(a)), y + 0.30 * (dep * math.sin(a)), zc + dep * math.copysign(abs(math.sin(a)) ** 0.85, math.sin(a)) - (front if math.sin(a) < -0.5 else 0))
    grip = loft("grip", po, [[held(i / 14)(2 * math.pi * k / 26) for k in range(26)] for i in range(15)], bevel=0.0012, limit=55)
    grip_rib = stipple("points", po, held, 0.20, 0.86, 26, 11, 1.7)
    # Ridges up the back of it, for the heel of your hand.
    for i in range(12):
        x, y, z = held(0.18 + 0.055 * i)(math.pi / 2)
        grip_rib.append(box("ridge", po, (-0.0062, y - 0.0009, z - 0.0020), (0.0062, y + 0.0009, z + 0.0006), 0.0004))
    # Barrel, gas block with the front sight on it, and the flash hider.
    ba = round_z("barrel", st, [(-0.165, 0.0125), (-0.172, 0.0125), (-0.1725, 0.0098), (-0.366, 0.0098), (-0.367, 0.0094), (-0.402, 0.0094), (-0.4025, 0.0080), (-0.432, 0.0080), (-0.4325, 0.0092), (-0.5325, 0.0092)], B, 32, bevel=0.0004)
    hid = pipe_z("hider", st, -0.5745, -0.5310, 0.0109, 0.0046, B, 32, 0.0008)
    cuts = []
    for k in range(5):
        a = math.radians(90 + (k - 2) * 60)
        c = box("c", "hole", (0.004, bore - 0.0021, -0.5660), (0.016, bore + 0.0021, -0.5430))
        cuts.append(turn(c, (0, 0, 1), math.degrees(a), (0, bore, 0)))
    hid = cut(hid, *cuts)
    nut = round_z("washer", st, [(-0.5312, 0.0102), (-0.5275, 0.0102)], B, 6, bevel=0.0004)
    # The front sight: a tapering A with a hole through it, on two bands round the barrel.
    a_fr = slab("a_frame", st, [(-0.4180, bore + 0.0060), (-0.3745, bore + 0.0060), (-0.3830, bore + 0.0290), (-0.3895, bore + 0.0530), (-0.4040, bore + 0.0530), (-0.4085, bore + 0.0290)], -0.0056, 0.0056, 0.0010)
    a_fr = cut(a_fr, slab("hole", st, [(-0.4085, bore + 0.0150), (-0.3860, bore + 0.0150), (-0.3910, bore + 0.0290), (-0.3945, bore + 0.0400), (-0.4000, bore + 0.0400), (-0.4025, bore + 0.0290)], -0.02, 0.02))
    ears = [slab("ear", st, [(-0.4045, bore + 0.0500), (-0.3890, bore + 0.0500), (-0.3905, bore + 0.0700), (-0.3945, bore + 0.0735), (-0.4030, bore + 0.0735)], s * 0.0072 - 0.0012, s * 0.0072 + 0.0012, 0.0006) for s in (-1, 1)]
    ear_foot = box("ear_foot", st, (-0.0084, bore + 0.0490, -0.4045), (0.0084, bore + 0.0540, -0.3890), 0.0008)
    post = pin("post", st, -0.0009, 0.0009, bore + 0.0600, -0.3965, 0.0009)
    post = box("post", st, (-0.0009, bore + 0.0530, -0.3974), (0.0009, bore + 0.0660, -0.3956), 0.0002)
    bands = [round_z("band", st, [(z - 0.0058, 0.0142), (z + 0.0058, 0.0142)], B, 28, bevel=0.0009) for z in (-0.4115, -0.3815)]
    lug = box("lug", st, (-0.0046, bore - 0.0245, -0.4170), (0.0046, bore - 0.0100, -0.3960), 0.0010)
    sw = rod("swivel", st, bend([(-0.010, bore - 0.0150, -0.3800), (-0.0145, bore - 0.0240, -0.3790), (-0.0125, bore - 0.0310, -0.3785), (0.0125, bore - 0.0310, -0.3785), (0.0145, bore - 0.0240, -0.3790), (0.010, bore - 0.0150, -0.3800)], 5), 0.0014, 8)
    gas = rod("gas_tube", "bright", bend([(0, bore + 0.0190, -0.165), (0, bore + 0.0190, -0.330), (0, bore + 0.0160, -0.356), (0, bore + 0.0150, -0.376)], 6), 0.0024, 10)
    # Hand guards: an alloy frame with a sight rail down each side of it, covers clipped over three.
    hz0, hz1 = -0.3600, -0.1935
    c8 = [(0.0208 * math.cos(math.radians(22.5 + 45 * i)), 0.0208 * math.sin(math.radians(22.5 + 45 * i))) for i in range(8)]
    hg = loft("hand", al, [[(x, bore + y, z) for x, y in c8] for z in (hz0, hz1)], bevel=0.0010)
    hg = cut(hg, pipe_z("hollow", "hole", -0.40, -0.15, 0.0162, 0.0001, (0, bore), 28, 0))
    # Slots between the rails to let the heat out.
    holes = []
    for i in range(6):
        for a in (45, 135, 225, 315):
            z = -0.2130 - i * 0.0255
            holes.append(turn(box("h", "hole", (0.010, bore - 0.0030, z - 0.0085), (0.040, bore + 0.0030, z + 0.0085), 0.0), (0, 0, 1), a, (0, bore, 0)))
    hg = cut(hg, *holes)
    seam = []
    for a in (0, 90, 180, 270):
        seam.append(turn(rail("side", al, hz0 + 0.001, hz1 - 0.001, bore + 0.0288), (0, 0, 1), a, (0, bore, 0)))
        if a == 0:
            continue
        # A ribbed cover, softer on the hand, short enough to leave some rail at the front.
        z0 = -0.3260
        while z0 < -0.2060:
            seam.append(turn(box("cover", po, (-0.0128, bore + 0.0225, z0), (0.0128, bore + 0.0312, z0 + 0.0098), 0.0013), (0, 0, 1), a, (0, bore, 0)))
            z0 += 0.0106
        seam.append(turn(box("cover_foot", po, (-0.0122, bore + 0.0220, -0.3268), (0.0122, bore + 0.0296, -0.2050), 0.0010), (0, 0, 1), a, (0, bore, 0)))
    cap = round_z("cap", st, [(-0.3700, 0.0190), (-0.3685, 0.0232), (-0.3600, 0.0240), (-0.3590, 0.0215)], B, 32, (0.98, 1.05), bevel=0.0006)
    delta = round_z("delta", al, [(-0.1730, 0.0205), (-0.1755, 0.0222), (-0.1790, 0.0262), (-0.1900, 0.0282), (-0.1925, 0.0278), (-0.1925, 0.0240)], B, 36, (0.98, 1.05), bevel=0.0006)
    # The rear sight: folded up, two wings and a ring to look through at the height of the post.
    sy = bore + 0.0660
    base = slab("sight_base", al, [(-0.0080, top_y - 0.0010), (0.0215, top_y - 0.0010), (0.0215, top_y + 0.0065), (0.0160, top_y + 0.0100), (-0.0010, top_y + 0.0100), (-0.0080, top_y + 0.0050)], -0.0135, 0.0135, 0.0012)
    wings = [slab("wing", al, [(0.0000, top_y + 0.0060), (0.0150, top_y + 0.0060), (0.0136, top_y + 0.0130), (0.0112, sy + 0.0020), (0.0092, sy + 0.0078), (0.0066, sy + 0.0078), (0.0050, sy + 0.0020), (0.0026, top_y + 0.0130)], s * 0.0106 - 0.0011, s * 0.0106 + 0.0011, 0.0007) for s in (-1, 1)]
    eye = pipe_z("eye", st, 0.0066, 0.0096, 0.0090, 0.0060, (0, sy), 26, 0.0004)
    leaf = box("leaf", st, (-0.0032, top_y + 0.0060, 0.0066), (0.0032, sy - 0.0080, 0.0096), 0.0005)
    knob = pin("knob", al, 0.0128, 0.0190, top_y + 0.0060, 0.0085, 0.0062, 14, 0.0008)
    # Buffer tube and stock.
    tube = round_z("tube", al, [(0.034, 0.0146), (0.198, 0.0146)], (0, bore - 0.0012), 28, bevel=0.0008)
    spine = box("spine", al, (-0.0050, bore - 0.0212, 0.040), (0.0050, bore - 0.0120, 0.192), 0.0008)
    castle = round_z("castle", st, [(0.0365, 0.0176), (0.0440, 0.0176)], (0, bore - 0.0012), 14, bevel=0.0006)
    butt = slab("butt", po, [(0.0880, bore + 0.0190), (0.2380, bore + 0.0190), (0.2520, bore + 0.0170), (0.2580, bore + 0.0120), (0.2580, bore - 0.0980), (0.2540, bore - 0.1060), (0.2440, bore - 0.1060), (0.2300, bore - 0.0960), (0.1960, bore - 0.0580), (0.1700, bore - 0.0420), (0.1240, bore - 0.0350), (0.1180, bore - 0.0230), (0.0880, bore - 0.0200)], -0.0165, 0.0165, 0.0050, 3)
    butt = cut(butt, slab("w", "hole", [(0.1900, bore - 0.0310), (0.2300, bore - 0.0310), (0.2300, bore - 0.0800), (0.2240, bore - 0.0780), (0.2000, bore - 0.0500)], -0.03, -0.0095), slab("w", "hole", [(0.1900, bore - 0.0310), (0.2300, bore - 0.0310), (0.2300, bore - 0.0800), (0.2240, bore - 0.0780), (0.2000, bore - 0.0500)], 0.0095, 0.03))
    shell = round_z("cheek", po, [(0.0860, 0.0188), (0.0900, 0.0200), (0.2360, 0.0200), (0.2480, 0.0170)], (0, bore), 28, bevel=0.0010)
    pad = slab("pad", "rubber", [(0.2560, bore + 0.0130), (0.2660, bore + 0.0090), (0.2670, bore - 0.0950), (0.2560, bore - 0.1020)], -0.0158, 0.0158, 0.0030, 3)
    ribs = [box("pr", "rubber", (-0.0150, bore - 0.0930 + k * 0.0088, 0.2655), (0.0150, bore - 0.0890 + k * 0.0088, 0.2678), 0.0008) for k in range(12)]
    lever = slab("lever", po, [(0.1240, bore - 0.0370), (0.1700, bore - 0.0430), (0.1640, bore - 0.0490), (0.1300, bore - 0.0440)], -0.0060, 0.0060, 0.0014)
    loop = [box("slot", "hole", (-0.0170, bore - 0.0900, 0.2425), (0.0170, bore - 0.0620, 0.2465), 0.0)]
    # What's stamped on it.
    words = [letters('CARBINE', -1, 0.0142, bore - 0.0330, -0.1190, 0.0036),
             letters('CAL 5.56 MM', -1, 0.0142, bore - 0.0400, -0.1190, 0.0036),
             letters('SER W417732', -1, 0.0142, bore - 0.0480, -0.1190, 0.0044),
             letters('SAFE', -1, 0.0116, bore - 0.0290, -0.0385, 0.0027),
             letters('SEMI', -1, 0.0116, bore - 0.0195, -0.0125, 0.0027),
             letters('AUTO', -1, 0.0116, bore - 0.0280, 0.0030, 0.0027)]
    part("body", up, defl, door, hinge, fa, fa_b, top, low, ring, *fence, *catch, *sel, *pins, guard, grip, *grip_rib, *words)
    part("barrel", ba, hid, nut, a_fr, *ears, ear_foot, post, *bands, lug, sw, gas, hg, *seam, cap, delta)
    part("sight", base, *wings, eye, leaf, knob)
    part("stock", tube, spine, castle, butt, shell, pad, *ribs, lever, *loop)
    part("trigger", trig)
    part("Shutter_m4", bolt)
    part("handle/m4", *ch)
    part("Magazine_m4", *mag_shape("mag", "anodised", (bore - 0.022, -0.1190), 0.172, 0.0222, 0.0600, 0.0300, 3, 0.006), rounds(bore - 0.0200, -0.1190))


def m1911():
    """The American .45: eighty years of holsters have taken the blue off its corners."""
    bore = 0.0240
    bl, st = "blued", "phosphate"
    B = (0, bore)
    # The slide: slab sides, a round top.
    def section(z, w=0.0116, top=0.0128, low=-0.0122):
        arc = [(w * math.cos(a), bore + 0.0030 + (top - 0.0030) * math.sin(a)) for a in [math.pi * i / 14 for i in range(15)]]
        return [(x, y, z) for x, y in arc] + [(-w, bore + low, z), (w, bore + low, z)]
    sl = loft("slide", bl, [section(0.0240), section(-0.1660), section(-0.1705, 0.0110, 0.0121, -0.0117)], bevel=0.0007)
    sl = cut(sl, box("port", bl, (0.0015, bore + 0.0005, -0.0950), (0.02, bore + 0.02, -0.0500)), box("port_top", bl, (-0.0042, bore + 0.0070, -0.0950), (0.02, bore + 0.02, -0.0500)))
    sl = cut(sl, round_z("bore", "hole", [(-0.20, 0.0089), (-0.150, 0.0089)], B, 24))
    for side in (-1, 1):
        sl = cut(sl, *[turn(box("serr", bl, (min(side * 0.0110, side * 0.0135), bore - 0.0100, 0.0010 + k * 0.0025), (max(side * 0.0110, side * 0.0135), bore + 0.0062, 0.0021 + k * 0.0025)), (1, 0, 0), 9, (0, bore, 0.012)) for k in range(8)])
    # A cut along each side of the front of it.
    rear = slab("rear", bl, [(0.0195, bore + 0.0115), (0.0195, bore + 0.0178), (0.0135, bore + 0.0178), (0.0085, bore + 0.0115)], -0.0090, 0.0090, 0.0004)
    rear = cut(rear, box("notch", bl, (-0.0016, bore + 0.0150, 0.0), (0.0016, bore + 0.0200, 0.03)))
    front = slab("front", bl, [(-0.1530, bore + 0.0120), (-0.1545, bore + 0.0178), (-0.1605, bore + 0.0172), (-0.1650, bore + 0.0120)], -0.0014, 0.0014, 0.0003)
    ext = slab("extractor", st, [(0.0215, bore + 0.0010), (0.0215, bore + 0.0044), (-0.0480, bore + 0.0044), (-0.0480, bore + 0.0010)], 0.0113, 0.0119, 0.0003)
    bush = pipe_z("bushing", st, -0.1722, -0.1640, 0.0088, 0.0064, B, 28, 0.0005)
    barrel = pipe_z("tube", "bright", -0.1745, -0.0480, 0.0064, 0.0047, B, 28, 0.0005)
    hood = box("hood", "bright", (-0.0060, bore - 0.004, -0.0940), (0.0072, bore + 0.0092, -0.0510), 0.0020)
    plug = round_z("plug", st, [(-0.1715, 0.0050), (-0.1600, 0.0056)], (0, bore - 0.0098 + 0.0008), 20, bevel=0.0006)
    # The frame, all one side view: dust cover, trigger guard's root, grip and tang.
    fr = slab("frame", bl, [(-0.1310, bore - 0.0120), (0.0195, bore - 0.0120), (0.0215, bore - 0.0150), (0.0140, bore - 0.0215), (0.0080, bore - 0.0290), (0.0085, bore - 0.0400), (0.0330, bore - 0.1200), (-0.0165, bore - 0.1245), (-0.0390, bore - 0.0480), (-0.0400, bore - 0.0310), (-0.0420, bore - 0.0265), (-0.0920, bore - 0.0265), (-0.0960, bore - 0.0235), (-0.1290, bore - 0.0225), (-0.1310, bore - 0.0200)], -0.0098, 0.0098, 0.0016, 3)
    spring = round_z("dust", bl, [(-0.1305, 0.0098), (-0.0880, 0.0098)], (0, bore - 0.0150), 24, (1, 0.85), bevel=0.0010)
    guard = rod("guard", bl, bend([(0, bore - 0.0255, -0.0890), (0, bore - 0.0420, -0.0905), (0, bore - 0.0525, -0.0820), (0, bore - 0.0540, -0.0600), (0, bore - 0.0520, -0.0440), (0, bore - 0.0500, -0.0360)], 7), 0.0034, 12)
    for v in guard.data.vertices:
        v.co.x *= 1.35
    # Grip safety's tang, the mainspring housing and the hammer.
    tang = slab("tang", bl, [(0.0040, bore - 0.0230), (0.0300, bore - 0.0140), (0.0375, bore - 0.0140), (0.0360, bore - 0.0185), (0.0240, bore - 0.0275), (0.0175, bore - 0.0370), (0.0220, bore - 0.0560), (0.0140, bore - 0.0580)], -0.0076, 0.0076, 0.0022, 3)
    house = slab("house", st, [(0.0110, bore - 0.0575), (0.0205, bore - 0.0585), (0.0375, bore - 0.1165), (0.0340, bore - 0.1215), (0.0260, bore - 0.1200)], -0.0084, 0.0084, 0.0020, 3)
    grooves = [turn(box("gr", st, (-0.0066 + k * 0.0020, bore - 0.1130, 0.0190), (-0.0054 + k * 0.0020, bore - 0.0640, 0.0212), 0.0002), (1, 0, 0), -16.5, (0, bore - 0.0600, 0.0205)) for k in range(7)]
    ham = slab("hammer", st, [(0.0170, bore - 0.0120), (0.0260, bore - 0.0110), (0.0330, bore + 0.0010), (0.0390, bore + 0.0060), (0.0375, bore + 0.0100), (0.0300, bore + 0.0085), (0.0215, bore - 0.0010)], -0.0038, 0.0038, 0.0009)
    trig = slab("trigger", "bright", [(-0.0480, bore - 0.0265), (-0.0400, bore - 0.0265), (-0.0400, bore - 0.0440), (-0.0465, bore - 0.0460), (-0.0510, bore - 0.0445), (-0.0485, bore - 0.0360)], -0.0036, 0.0036, 0.0008)
    trig = cut(trig, *[pin("h", "hole", -0.01, 0.01, bore - 0.0320 - k * 0.0048, -0.0440 - k * 0.0004, 0.0013, 12, 0) for k in range(3)])
    # The levers down the left, and the magazine's button.
    stop = slab("stop", st, [(-0.0600, bore - 0.0135), (-0.0600, bore - 0.0215), (-0.0500, bore - 0.0215), (-0.0300, bore - 0.0190), (-0.0180, bore - 0.0190), (-0.0180, bore - 0.0140), (-0.0310, bore - 0.0135)], -0.0122, -0.0098, 0.0006)
    safety = slab("safety", st, [(0.0120, bore - 0.0130), (0.0170, bore - 0.0130), (0.0170, bore - 0.0200), (0.0060, bore - 0.0225), (-0.0110, bore - 0.0215), (-0.0110, bore - 0.0175), (0.0070, bore - 0.0175)], -0.0128, -0.0098, 0.0006)
    button = pin("button", st, -0.0125, -0.0095, bore - 0.0420, -0.0310, 0.0040, 18, 0.0005)
    pivot = pin("pivot", st, 0.0096, 0.0108, bore - 0.0180, -0.0580, 0.0030, 16, 0.0004)
    # Walnut, cut in diamonds, with two screws.
    scales = []
    for s in (-1, 1):
        q = [(-0.0290, bore - 0.0330), (0.0040, bore - 0.0360), (0.0055, bore - 0.0420), (0.0275, bore - 0.1150), (-0.0130, bore - 0.1185), (-0.0325, bore - 0.0520)]
        w = slab("scale", "walnut", q, *sorted((s * 0.0096, s * 0.0148)), 0.0024, 3)
        scales.append(w)
        ax = Vector((0, -math.cos(math.radians(16.5)), math.sin(math.radians(16.5))))
        # Little pyramids, in a field between the screws.
        over = Vector((0, 0.284, 0.959))
        origin = Vector((s * 0.01478, bore - 0.0545, -0.0095))
        tips = []
        for row in range(33):
            for k in range(-6, 7):
                u, v = (k + (row % 2) * 0.5) * 0.0026, row * 0.00140
                if abs(u) < 0.0133 - 0.0035 * abs(v / 0.0224 - 1) ** 3:
                    tips.append(origin + over * u + ax * v)
        scales.append(spikes("cut", "walnut", tips, over * 0.00125, ax * 0.00135, Vector((s * 0.00055, 0, 0))))
        for y, z in ((bore - 0.0445, -0.0125), (bore - 0.1075, 0.0060)):
            scales.append(screw(st, s * 0.0146, y, z, 0.0034, s))
    stamp = [letters("AUTOMATIC  CAL .45", -1, 0.0116, bore - 0.0045, -0.1000, 0.0034)]
    part("Slider1_m1911", sl, rear, front, ext, *stamp)
    part("Barrel_m1911", bush, barrel, hood, plug)
    # What's stamped on it.
    words = [letters('No 921704', 1, 0.0098, bore - 0.0190, -0.0830, 0.0030)]
    part("body", fr, spring, guard, tang, house, *grooves, ham, stop, safety, button, pivot, *scales, *words)
    part("trigger", trig)
    lean = turn(box("mag", "bright", (-0.0068, bore - 0.1260, -0.0190), (0.0068, bore - 0.0200, 0.0120), 0.0016), (1, 0, 0), 0, (0, 0, 0))
    m = slab("mag", "bright", [(-0.0290, bore - 0.0150), (0.0040, bore - 0.0170), (0.0310, bore - 0.1225), (-0.0045, bore - 0.1255)], -0.0066, 0.0066, 0.0014)
    bpy.data.objects.remove(lean)
    lip = slab("lip", st, [(-0.0125, bore - 0.1245), (0.0335, bore - 0.1205), (0.0345, bore - 0.1240), (-0.0125, bore - 0.1282)], -0.0080, 0.0080, 0.0008)
    part("Magazine_m1911", m, lip, rounds(bore - 0.0135, -0.0120, 0.0057, 0.030, 0.0))


def mp5():
    """The German police submachine gun, its stock out."""
    bore = 0.0300
    pt, st, po = "paint", "phosphate", "polymer"
    B = (0, bore)
    # A pressed receiver: a tube with a flat-sided box hung under it.
    def shape_at(z, r=0.0170):
        arc = [(r * math.cos(a), bore + 0.0010 + r * math.sin(a)) for a in [math.radians(-20 + 220 * i / 18) for i in range(19)]]
        return [(x, y, z) for x, y in arc] + [(-0.0135, bore - 0.0150, z), (-0.0135, bore - 0.0290, z), (0.0135, bore - 0.0290, z), (0.0135, bore - 0.0150, z)]
    rec = loft("rec", pt, [shape_at(0.0520), shape_at(-0.1800)], bevel=0.0010)
    rec = cut(rec, box("port", "hole", (0.0085, bore - 0.0050, -0.1250), (0.03, bore + 0.0090, -0.0800)))
    bolt = round_z("bolt", "bright", [(-0.1300, 0.0118), (-0.0750, 0.0118)], (0, bore), 24, bevel=0.0006)
    # Pressed grooves along it.
    grooves = [rod("groove", pt, [(s * 0.0170, bore + 0.0010 + y, z0), (s * 0.0170, bore + 0.0010 + y, z1)], 0.0011, 8) for s in (-1, 1) for y, z0, z1 in ((0.0, 0.040, -0.066), (0.0, -0.140, -0.176))]
    ribs = [slab("rib", pt, [(0.030, bore + 0.0130), (-0.060, bore + 0.0130), (-0.062, bore + 0.0112), (0.032, bore + 0.0112)], *sorted((s * 0.0112, s * 0.0136)), 0.0008) for s in (-1, 1)]
    # The tube the cocking handle runs in, over the barrel, and the handle folded out to the left.
    ct = pipe_z("cock_tube", pt, -0.3100, -0.1700, 0.0104, 0.0082, (0, bore + 0.0225), 28, 0.0006)
    # Where it runs into the receiver there's a hump over the join.
    hump = loft("hump", pt, [[(hw * math.cos(a), bore + 0.0010 + hy * max(math.sin(a), -0.05), z) for a in [math.radians(-10 + 200 * i / 20) for i in range(21)]] for z, hw, hy in ((-0.1800, 0.0168, 0.0330), (-0.1640, 0.0168, 0.0322), (-0.1520, 0.0169, 0.0262), (-0.1440, 0.0169, 0.0172))], bevel=0.0010)
    ct = cut(ct, box("slot", "hole", (-0.02, bore + 0.0205, -0.2900), (-0.004, bore + 0.0245, -0.1950)))
    capc = round_z("cap", pt, [(-0.3160, 0.0070), (-0.3130, 0.0100), (-0.3050, 0.0104)], (0, bore + 0.0225), 24, bevel=0.0006)
    knob = [rod("arm", st, [(-0.0060, bore + 0.0225, -0.2800), (-0.0260, bore + 0.0240, -0.2830)], 0.0032, 12), loft("knob", po, [[(-0.0200 - 0.0230 * t, bore + 0.0238 + (0.0058 + 0.0014 * math.sin(math.pi * t)) * math.cos(a), -0.2825 + (0.0062 + 0.0014 * math.sin(math.pi * t)) * math.sin(a)) for a in [2 * math.pi * i / 18 for i in range(18)]] for t in [k / 6 for k in range(7)]], bevel=0.0010)]
    # Barrel with its three lugs, and the ring of the front sight.
    ba = pipe_z("barrel", st, -0.3560, -0.1750, 0.0080, 0.0046, B, 28, 0.0006)
    lugs = [turn(box("lug", st, (-0.0022, bore + 0.0070, -0.3420), (0.0022, bore + 0.0108, -0.3360), 0.0005), (0, 0, 1), k * 120, (0, bore, 0)) for k in range(3)]
    fs = slab("front", pt, [(-0.3160, bore - 0.0105), (-0.3010, bore - 0.0105), (-0.3010, bore + 0.0420), (-0.3160, bore + 0.0420)], -0.0070, 0.0070, 0.0022, 3)
    fs = cut(fs, round_z("h", pt, [(-0.33, 0.0082), (-0.29, 0.0082)], B, 20), round_z("h", pt, [(-0.33, 0.0098), (-0.29, 0.0098)], (0, bore + 0.0225), 20))
    sy = bore + 0.0480
    hood = pipe_z("hood", pt, -0.3170, -0.3000, 0.0115, 0.0096, (0, sy), 30, 0.0006)
    post = box("post", st, (-0.0009, sy - 0.0100, -0.3095), (0.0009, sy, -0.3075), 0.0002)
    # The drum at the back, tilted, on its own block.
    block = slab("block", pt, [(0.0080, bore + 0.0150), (0.0480, bore + 0.0150), (0.0460, bore + 0.0270), (0.0380, bore + 0.0330), (0.0180, bore + 0.0330), (0.0100, bore + 0.0270)], -0.0125, 0.0125, 0.0018)
    cheeks = [slab("cheek", pt, [(0.0130, bore + 0.0260), (0.0430, bore + 0.0260), (0.0390, sy + 0.0020), (0.0170, sy + 0.0020)], *sorted((s * 0.0128, s * 0.0162)), 0.0016) for s in (-1, 1)]
    drum = pipe_z("drum", st, 0.0215, 0.0335, 0.0125, 0.0088, (0, sy - 0.0040), 28, 0.0008)
    eye = pipe_z("eye", st, 0.0325, 0.0350, 0.0078, 0.0052, (0, sy), 22, 0.0003)
    # Trigger housing and grip, one moulding.
    house = slab("house", po, [(-0.0900, bore - 0.0260), (0.0500, bore - 0.0260), (0.0500, bore - 0.0420), (0.0300, bore - 0.0450), (0.0180, bore - 0.0470), (-0.0900, bore - 0.0470)], -0.0148, 0.0148, 0.0022, 3)
    def held(t):
        y, zc = bore - 0.0420 - 0.0900 * t, -0.0040 + 0.0265 * t
        dep, wid = 0.0230 - 0.0022 * math.sin(math.pi * t) + 0.0034 * t * t, 0.0132 + 0.0030 * math.sin(math.pi * min(1.2 * t, 1))
        # A shelf under the guard for the middle finger, and a lip at the bottom for the last.
        front = 0.0042 * math.exp(-((t - 0.22) / 0.055) ** 2) + 0.0050 * math.exp(-((t - 0.99) / 0.07) ** 2)
        return lambda a: (wid * math.copysign(abs(math.cos(a)) ** 0.75, math.cos(a)), y + 0.28 * dep * math.sin(a), zc + dep * math.copysign(abs(math.sin(a)) ** 0.85, math.sin(a)) - (front if math.sin(a) < -0.5 else 0))
    grip = loft("grip", po, [[held(i / 18)(2 * math.pi * k / 26) for k in range(26)] for i in range(19)], bevel=0.0012, limit=55)
    points = stipple("points", po, held, 0.16, 0.90, 30, 12, 1.8)
    guard = slab("guard", po, [(-0.0880, bore - 0.0460), (-0.0880, bore - 0.0640), (-0.0820, bore - 0.0740), (-0.0400, bore - 0.0770), (-0.0230, bore - 0.0730), (-0.0230, bore - 0.0690), (-0.0400, bore - 0.0728), (-0.0790, bore - 0.0700), (-0.0840, bore - 0.0620), (-0.0840, bore - 0.0460)], -0.0070, 0.0070, 0.0010)
    trig = rod("trigger", st, bend([(0, bore - 0.0450, -0.0480), (0, bore - 0.0540, -0.0500), (0, bore - 0.0630, -0.0505), (0, bore - 0.0690, -0.0550)], 5), 0.0031, 12)
    sel = [pin("sel", st, -0.0176, -0.0146, bore - 0.0355, 0.0030, 0.0078, 20, 0.0006), turn(box("lever", st, (-0.0182, bore - 0.0385, -0.0200), (-0.0160, bore - 0.0325, 0.0030), 0.0010), (1, 0, 0), -14, (0, bore - 0.0355, 0.0030)), pin("sel_r", st, 0.0146, 0.0160, bore - 0.0355, 0.0030, 0.0060, 20, 0.0005)]
    marks = [pin("mark", "white", -0.01505, -0.0146, bore - 0.0425 + 0.0035 * k, -0.0230 + 0.0022 * abs(k - 1), 0.0009, 10, 0) for k in range(3)]
    pins = [pin("pin", st, *sorted((s * 0.0130, s * (0.0160 if y > bore - 0.03 else 0.0155))), y, z, 0.0030, 16, 0.0005) for s in (-1, 1) for y, z in ((bore - 0.0215, -0.1600), (bore - 0.0330, -0.0790), (bore - 0.0215, 0.0420))]
    # The well, its flap of a catch, and the magazine.
    well = slab("well", pt, [(-0.1500, bore - 0.0260), (-0.0900, bore - 0.0260), (-0.0905, bore - 0.0590), (-0.1500, bore - 0.0540)], -0.0148, 0.0148, 0.0016)
    well = cut(well, slab("mouth", "hole", [(-0.1450, bore - 0.0420), (-0.1010, bore - 0.0420), (-0.1010, bore - 0.0700), (-0.1450, bore - 0.0700)], -0.0118, 0.0118))
    catch = slab("catch", st, [(-0.0985, bore - 0.0520), (-0.0905, bore - 0.0520), (-0.0890, bore - 0.0700), (-0.0920, bore - 0.0730), (-0.0975, bore - 0.0700)], -0.0070, 0.0070, 0.0010)
    # The hand guard: a wide one, flat-sided, flaring at the front, with grooves along it.
    def hand_at(z, w, h, y=-0.0065):
        ring = []
        for i in range(40):
            a = 2 * math.pi * i / 40
            ring.append((w * math.copysign(abs(math.cos(a)) ** 0.70, math.cos(a)), bore + y + h * math.copysign(abs(math.sin(a)) ** 0.80, math.sin(a)), z))
        return ring
    hg = loft("hand", po, [hand_at(-0.1775, 0.0205, 0.0215), hand_at(-0.1830, 0.0232, 0.0238), hand_at(-0.2350, 0.0240, 0.0250), hand_at(-0.2820, 0.0246, 0.0262), hand_at(-0.2930, 0.0266, 0.0284), hand_at(-0.2990, 0.0256, 0.0272)], bevel=0.0014, limit=40)
    hg = cut(hg, round_z("c", "hole", [(-0.4, 0.0118), (-0.1, 0.0118)], (0, bore + 0.0225), 24), box("t", "hole", (-0.03, bore + 0.0135, -0.4), (0.03, bore + 0.05, -0.1)))
    hg = cut(hg, *[box("g", po, tuple([min(s * 0.0226, s * 0.04), bore + y - 0.0011, -0.2800]), tuple([max(s * 0.0226, s * 0.04), bore + y + 0.0011, -0.1910]), 0.0) for s in (-1, 1) for y in (0.0065, 0.0005, -0.0055, -0.0115, -0.0175)])
    hand_pin = pin("hand_pin", st, -0.0238, 0.0238, bore - 0.0240, -0.2965, 0.0024, 14, 0.0004)
    # The stock: a cap, two rails and a butt.
    cap = loft("end", po, [shape_at(0.0500, 0.0182), shape_at(0.0640, 0.0176)], bevel=0.0024, seg=3)
    bars = [slab("bar", st, [(-0.0600, bore + 0.0046), (0.2050, bore + 0.0046), (0.2050, bore - 0.0052), (-0.0600, bore - 0.0052)], *sorted((s * 0.0168, s * 0.0206)), 0.0010) for s in (-1, 1)]
    butt = slab("butt", po, [(0.1980, bore + 0.0170), (0.2120, bore + 0.0190), (0.2220, bore + 0.0140), (0.2230, bore - 0.0820), (0.2150, bore - 0.0920), (0.2040, bore - 0.0880), (0.2010, bore - 0.0300), (0.1960, bore - 0.0140)], -0.0205, 0.0205, 0.0038, 3)
    ridges = [box("r", po, (-0.0180, bore - 0.0780 + k * 0.0085, 0.2215), (0.0180, bore - 0.0740 + k * 0.0085, 0.2242), 0.0008) for k in range(11)]
    sling = rod("sling", st, bend([(-0.0100, bore - 0.0030, -0.3180), (-0.0165, bore - 0.0050, -0.3200), (-0.0170, bore - 0.0180, -0.3200), (-0.0100, bore - 0.0190, -0.3180)], 5), 0.0013, 8)
    # What's stamped on it.
    words = [letters('KAL 9 MM x 19', -1, 0.0148, bore - 0.0345, -0.1200, 0.0030),
             letters('62 308314', -1, 0.0148, bore - 0.0410, -0.1200, 0.0038)]
    part("body", rec, *grooves, *ribs, ct, capc, fs, hood, post, block, *cheeks, drum, eye, house, grip, guard, *points, hump, hand_pin, *sel, *marks, *pins, well, catch, hg, sling, *words)
    part("barrel", ba, *lugs)
    part("stock", cap, *bars, butt, *ridges)
    part("trigger", trig)
    part("Shutter_mp5", bolt)
    part("handle/mp5", *knob)
    part("Magazine_mp5", *mag_shape("mag", "phosphate", (bore - 0.0200, -0.1235), 0.190, 0.0205, 0.0400, 0.0340, 2, 0.004), rounds(bore - 0.0180, -0.1235, 0.0049, 0.028, 0.0025))


def sterling():
    """The British submachine gun: a tube full of holes with the magazine out of the side."""
    bore = 0.0310
    pt, st = "paint", "phosphate"
    B = (0, bore)
    body = pipe_z("tube", pt, -0.3350, 0.0700, 0.0190, 0.0172, B, 40, 0.0006)
    holes = []
    for i in range(8):
        for k in range(6):
            holes.append(turn(pin("h", pt, 0.010, 0.030, bore, -0.3180 + i * 0.0150, 0.0046, 16, 0), (0, 0, 1), k * 60 + 30, (0, bore, 0)))
    body = cut(body, *holes)
    body = cut(body, box("port", pt, (0.0080, bore - 0.0040, -0.1810), (0.03, bore + 0.0120, -0.1430)), box("slot", pt, (0.0100, bore + 0.0005, -0.1350), (0.03, bore + 0.0062, 0.0050)))
    inside = pipe_z("inside", "hole", -0.3300, 0.066, 0.0171, 0.0165, B, 28, 0)
    ba = pipe_z("barrel", st, -0.3330, -0.1850, 0.0092, 0.0046, B, 24, 0.0006)
    nose = round_z("nose", st, [(-0.3365, 0.0180), (-0.3335, 0.0196), (-0.3240, 0.0196)], B, 36, bevel=0.0006)
    nose = cut(nose, round_z("b", "hole", [(-0.35, 0.0058), (-0.31, 0.0058)], B, 20))
    screws = [pin("sc", st, s * 0.0110 - 0.0024, s * 0.0110 + 0.0024, bore, -0.3372, 0.0024, 12, 0) for s in (-1, 1)]
    bolt = round_z("bolt", "bright", [(-0.1800, 0.0164), (-0.0560, 0.0164)], B, 32, bevel=0.0008)
    for k in range(6):
        bolt = cut(bolt, turn(box("g", "bright", (0.0140, bore - 0.0012, -0.2), (0.02, bore + 0.0012, -0.05)), (0, 0, 1), k * 60 + 45, (0, bore, 0)))
    handle = [rod("ch", st, [(0.0140, bore + 0.0034, -0.1180), (0.0330, bore + 0.0060, -0.1190)], 0.0034, 14), loft("chk", st, [[(0.0330 + 0.0075 * t, bore + 0.0060 + (0.0046 + 0.0022 * math.sin(math.pi * t)) * math.cos(a), -0.1190 + (0.0046 + 0.0022 * math.sin(math.pi * t)) * math.sin(a)) for a in [2 * math.pi * i / 16 for i in range(16)]] for t in [k / 5 for k in range(6)]], bevel=0.0005)]
    # The housing on the left, and the magazine out of it, curving forward.
    well = box("well", pt, (-0.0540, bore - 0.0160, -0.1880), (-0.0120, bore + 0.0160, -0.1300), 0.0022)
    well = cut(well, box("m", "hole", (-0.07, bore - 0.0112, -0.1820), (-0.0250, bore + 0.0112, -0.1385)))
    press = [box("press", st, (-0.0530, bore + 0.0150, -0.1360), (-0.0360, bore + 0.0190, -0.1270), 0.0012)]
    collar = round_z("collar", pt, [(-0.1920, 0.0202), (-0.1260, 0.0202)], B, 36, bevel=0.0010)
    collar = cut(collar, box("port", pt, (0.0080, bore - 0.0040, -0.1810), (0.03, bore + 0.0120, -0.1430)), round_z("h", pt, [(-0.2, 0.0189), (-0.1, 0.0189)], B, 28))
    # Trigger housing, grip and guard.
    house = slab("house", pt, [(-0.0850, bore - 0.0140), (0.0330, bore - 0.0140), (0.0330, bore - 0.0330), (0.0180, bore - 0.0400), (-0.0800, bore - 0.0400), (-0.0850, bore - 0.0350)], -0.0128, 0.0128, 0.0022, 3)
    rings = []
    for t in [i / 14 for i in range(15)]:
        y, zc = bore - 0.0360 - 0.0960 * t, -0.0060 + 0.0250 * t + 0.0030 * math.sin(math.pi * t)
        dep, wid = 0.0228 + 0.0016 * t - 0.0012 * math.sin(2 * math.pi * t), 0.0134 + 0.0018 * math.sin(math.pi * t)
        rings.append([(wid * math.copysign(abs(math.cos(a)) ** 0.8, math.cos(a)), y + 0.27 * dep * math.sin(a), zc + dep * math.copysign(abs(math.sin(a)) ** 0.9, math.sin(a))) for a in [2 * math.pi * i / 26 for i in range(26)]])
    grip = loft("grip", "polymer", rings, bevel=0.0014, limit=55)
    guard = rod("guard", pt, bend([(0, bore - 0.0390, -0.0790), (0, bore - 0.0560, -0.0800), (0, bore - 0.0680, -0.0700), (0, bore - 0.0700, -0.0450), (0, bore - 0.0660, -0.0240)], 7), 0.0026, 10)
    for v in guard.data.vertices:
        v.co.x *= 2.4
    trig = rod("trigger", st, bend([(0, bore - 0.0380, -0.0480), (0, bore - 0.0480, -0.0500), (0, bore - 0.0570, -0.0500), (0, bore - 0.0630, -0.0545)], 5), 0.0032, 12)
    sel = [pin("sel", st, -0.0150, -0.0126, bore - 0.0270, -0.0050, 0.0062, 18, 0.0005), turn(box("lever", st, (-0.0158, bore - 0.0295, -0.0230), (-0.0138, bore - 0.0245, -0.0050), 0.0009), (1, 0, 0), 12, (0, bore - 0.0270, -0.0050))]
    # Sights: a blade between ears, and a flip of two rings.
    sy = bore + 0.0405
    fbase = slab("fbase", pt, [(-0.3180, bore + 0.0150), (-0.2880, bore + 0.0150), (-0.2930, bore + 0.0240), (-0.3130, bore + 0.0240)], -0.0080, 0.0080, 0.0014)
    ears = [slab("ear", pt, [(-0.3140, bore + 0.0220), (-0.2920, bore + 0.0220), (-0.2960, sy + 0.0060), (-0.3100, sy + 0.0060)], *sorted((s * 0.0072, s * 0.0092)), 0.0008) for s in (-1, 1)]
    blade = slab("blade", st, [(-0.3080, bore + 0.0220), (-0.2970, bore + 0.0220), (-0.3000, sy), (-0.3035, sy)], -0.0009, 0.0009, 0.0002)
    rbase = slab("rbase", pt, [(-0.0020, bore + 0.0150), (0.0340, bore + 0.0150), (0.0320, bore + 0.0235), (0.0010, bore + 0.0235)], -0.0125, 0.0125, 0.0016)
    rears = [slab("rear", pt, [(0.0030, bore + 0.0220), (0.0300, bore + 0.0220), (0.0260, sy + 0.0050), (0.0080, sy + 0.0050)], *sorted((s * 0.0100, s * 0.0124)), 0.0009) for s in (-1, 1)]
    eye = pipe_z("eye", st, 0.0150, 0.0178, 0.0092, 0.0060, (0, sy), 26, 0.0004)
    leaf = box("leaf", st, (-0.0050, bore + 0.0220, 0.0150), (0.0050, sy - 0.0062, 0.0178), 0.0005)
    # The stock: a triangle of tube, open, from the end cap to a plate.
    cap = round_z("cap", st, [(0.0660, 0.0204), (0.0800, 0.0204), (0.0860, 0.0160)], B, 32, bevel=0.0012)
    frame = [rod("st_top", st, bend([(s * 0.0110, bore - 0.0100, 0.0780), (s * 0.0125, bore - 0.0150, 0.1500), (s * 0.0100, bore - 0.0160, 0.2540)], 6), 0.0046, 12) for s in (-1, 1)]
    strut = rod("strut", st, bend([(0, bore - 0.0140, 0.1200), (0, bore - 0.0500, 0.1900), (0, bore - 0.0900, 0.2500)], 6), 0.0050, 12)
    butt = slab("butt", st, [(0.2480, bore + 0.0080), (0.2570, bore + 0.0120), (0.2620, bore + 0.0060), (0.2640, bore - 0.0980), (0.2590, bore - 0.1060), (0.2510, bore - 0.1000), (0.2550, bore - 0.0400)], -0.0170, 0.0170, 0.0026, 3)
    # What's stamped on it.
    words = [letters('GUN SUB-MACHINE 9 MM', -1, 0.0128, bore - 0.0230, -0.0480, 0.0028),
             letters('KR 74119', -1, 0.0128, bore - 0.0300, -0.0480, 0.0038)]
    part("body", body, inside, nose, *screws, well, *press, collar, house, grip, guard, *sel, fbase, *ears, blade, rbase, *rears, eye, leaf, *words)
    part("barrel", ba)
    part("stock", cap, *frame, strut, butt)
    part("trigger", trig)
    part("Shutter_sterling", bolt)
    part("handle/sterling", *handle)
    # Built hanging down like any other, then laid over on its side.
    pieces = mag_shape("mag", "phosphate", (0.0, 0.0), 0.196, 0.0205, 0.0400, 0.0330, 2, 0.004) + [rounds(0.0020, 0.0, 0.0049, 0.028, 0.0025)]
    for o in pieces:
        turn(o, (0, 0, 1), -90, (0, 0, 0))
        shift(o, (-0.0170, bore, -0.1600))
    part("Magazine_sterling", *pieces)


def grip_round(name, mat, top, down, lean, deep, wide, start=0.0, bow=0.002):
    """An upright grip that leans back: from `top` (y, z of its middle), `down` long."""
    rings = []
    for t in [i / 14 for i in range(15)]:
        y, zc = top[0] - down * t, top[1] + lean * t
        dep, wid = deep - bow * math.sin(math.pi * t), wide + 0.0020 * math.sin(math.pi * min(1.2 * t, 1))
        rings.append([(wid * math.copysign(abs(math.cos(a)) ** 0.75, math.cos(a)), y + 0.28 * dep * math.sin(a), zc + dep * math.copysign(abs(math.sin(a)) ** 0.85, math.sin(a))) for a in [2 * math.pi * i / 26 for i in range(26)]])
    return loft(name, mat, rings, bevel=0.0012, limit=55)


def l85():
    """The British service rifle: everything that matters is behind the trigger."""
    bore = 0.0420
    pt, st, gr = "paint", "phosphate", "green"
    B = (0, bore)
    # The upper: a pressed box with a rounded top, one long piece from the hand guard to the butt.
    def section(z, w=0.0172, top=0.0215, low=-0.0190):
        arc = [(w * math.copysign(abs(math.cos(a)) ** 0.6, math.cos(a)), bore + top * abs(math.sin(a)) ** 0.8) for a in [math.pi * i / 16 for i in range(17)]]
        return [(x, y, z) for x, y in arc] + [(-w, bore + low, z), (w, bore + low, z)]
    up = loft("upper", pt, [section(0.3000), section(-0.1200)], bevel=0.0012)
    up = cut(up, box("port", "hole", (0.0090, bore - 0.0080, 0.0800), (0.03, bore + 0.0120, 0.1420)), box("slot", "hole", (0.0120, bore + 0.0045, 0.1500), (0.03, bore + 0.0105, 0.2350)))
    seams = [rod("seam", pt, [(s * 0.0172, bore - 0.0060, z0), (s * 0.0172, bore - 0.0060, z1)], 0.0010, 8) for s in (-1, 1) for z0, z1 in ((0.0600, -0.1100), (0.2900, 0.1560))]
    bolt = round_z("bolt", "bright", [(0.0700, 0.0125), (0.1500, 0.0125)], B, 24, bevel=0.0006)
    handle = [rod("ch", st, [(0.0120, bore + 0.0075, 0.1560), (0.0330, bore + 0.0080, 0.1560)], 0.0040, 14), round_x("chk", st, 0.0270, 0.0420, bore + 0.0080, 0.1560, 0.0062)]
    # The lower: trigger housing in front, the magazine's well behind it, and on into the butt.
    low = slab("lower", pt, [(-0.0980, bore - 0.0170), (0.2900, bore - 0.0170), (0.2900, bore - 0.0400), (0.1640, bore - 0.0420), (0.1620, bore - 0.0640), (0.0830, bore - 0.0580), (0.0800, bore - 0.0420), (0.0200, bore - 0.0400), (-0.0900, bore - 0.0400), (-0.0980, bore - 0.0340)], -0.0150, 0.0150, 0.0018)
    low = cut(low, slab("mouth", "hole", [(0.0930, bore - 0.0450), (0.1540, bore - 0.0450), (0.1540, bore - 0.0900), (0.0930, bore - 0.0900)], -0.0114, 0.0114))
    catch = [slab("catch", st, [(0.0840, bore - 0.0300), (0.0980, bore - 0.0300), (0.0980, bore - 0.0500), (0.0860, bore - 0.0500)], -0.0178, -0.0145, 0.0010)]
    grip = grip_round("grip", gr, (bore - 0.0360, -0.0040), 0.0960, 0.0230, 0.0235, 0.0140)
    guard = slab("guard", gr, [(-0.0960, bore - 0.0390), (-0.0960, bore - 0.0600), (-0.0880, bore - 0.0720), (-0.0420, bore - 0.0760), (-0.0230, bore - 0.0730), (-0.0230, bore - 0.0690), (-0.0420, bore - 0.0718), (-0.0850, bore - 0.0680), (-0.0915, bore - 0.0590), (-0.0915, bore - 0.0390)], -0.0085, 0.0085, 0.0012)
    trig = rod("trigger", st, bend([(0, bore - 0.0380, -0.0480), (0, bore - 0.0480, -0.0500), (0, bore - 0.0570, -0.0500), (0, bore - 0.0640, -0.0550)], 5), 0.0032, 12)
    safe = [pin("safe", st, 0.0140, 0.0205, bore - 0.0300, -0.0600, 0.0040, 16, 0.0006), pin("safe_l", st, -0.0205, -0.0140, bore - 0.0300, -0.0600, 0.0040, 16, 0.0006)]
    sel = [pin("sel", st, -0.0180, -0.0145, bore - 0.0290, 0.1950, 0.0062, 18, 0.0006), box("lever", st, (-0.0192, bore - 0.0315, 0.1780), (-0.0172, bore - 0.0265, 0.1950), 0.0009)]
    pins = [pin("pin", st, *sorted((s * 0.0145, s * 0.0172)), bore - 0.0260, z, 0.0034, 16, 0.0005) for s in (-1, 1) for z in (-0.0850, 0.2700)]
    # The butt, a cheek piece over it, and a rubber end.
    butt = slab("butt", gr, [(0.2480, bore + 0.0225), (0.3180, bore + 0.0225), (0.3260, bore + 0.0170), (0.3260, bore - 0.0880), (0.3180, bore - 0.0940), (0.3000, bore - 0.0900), (0.2620, bore - 0.0560), (0.2480, bore - 0.0440)], -0.0196, 0.0196, 0.0050, 3)
    pad = slab("pad", "rubber", [(0.3240, bore + 0.0160), (0.3400, bore + 0.0120), (0.3400, bore - 0.0820), (0.3240, bore - 0.0880)], -0.0188, 0.0188, 0.0040, 3)
    ridges = [box("r", "rubber", (-0.0170, bore - 0.0780 + k * 0.0090, 0.3385), (0.0170, bore - 0.0738 + k * 0.0090, 0.3412), 0.0008) for k in range(10)]
    cheek = loft("cheek", gr, [section(z, 0.0200, 0.0245, -0.0120) for z in (0.2380, 0.1720)], bevel=0.0026, seg=3)
    # The hand guard: green plastic, round-shouldered, narrower at the front, with slots to let the heat out.
    def grips(z, w, top, low, k=0.62):
        return [(w * math.copysign(abs(math.cos(a)) ** k, math.cos(a)), bore + (top if math.sin(a) > 0 else low) * math.copysign(abs(math.sin(a)) ** k, math.sin(a)), z) for a in [2 * math.pi * i / 40 for i in range(40)]]
    hg = loft("hand", gr, [grips(*q) for q in (
        (-0.0990, 0.0205, 0.0215, 0.0375), (-0.1010, 0.0228, 0.0242, 0.0405), (-0.1080, 0.0236, 0.0250, 0.0420), (-0.1190, 0.0236, 0.0250, 0.0420),
        (-0.1220, 0.0222, 0.0236, 0.0405), (-0.2560, 0.0212, 0.0226, 0.0370), (-0.2590, 0.0224, 0.0238, 0.0380), (-0.2740, 0.0220, 0.0234, 0.0370), (-0.2830, 0.0205, 0.0215, 0.0330), (-0.2860, 0.0180, 0.0190, 0.0290))], bevel=0.0009, limit=22)
    # (Long slots with round ends, in two rows a side, and a row of little ones along the top.)
    def slot(x0, x1, y, z, long, r):
        return slab("s", "hole", [(z + sx * (long / 2 - r) + r * math.cos(a), y + r * math.sin(a)) for sx, start in ((1, -0.5), (-1, 0.5)) for a in [math.pi * (start + i / 6) for i in range(7)]], x0, x1)
    slots = [slot(*sorted((s * 0.0165, s * 0.03)), y, -0.1400 - k * 0.0245, 0.0170, 0.0034) for s in (-1, 1) for y in (bore + 0.0095, bore - 0.0080) for k in range(5)]
    hg = cut(hg, *slots)
    # A finer grip between the slots and underneath: raised lines along the sides.
    lines = [rod("ln", gr, [(s * 0.0214, bore + y, -0.1290), (s * 0.0205, bore + y, -0.2500)], 0.0009, 8) for s in (-1, 1) for y in (0.0008, -0.0165, -0.0200, -0.0235)]
    ribs = [box("rb", gr, (-0.0130, bore - 0.0418 + 0.0034 * k / 9, -0.1290 - k * 0.0130 - 0.0036), (0.0130, bore - 0.0370 + 0.0034 * k / 9, -0.1290 - k * 0.0130), 0.0008) for k in range(10)]
    ba = round_z("barrel", st, [(-0.2000, 0.0098), (-0.4000, 0.0094)], B, 32, bevel=0.0004)
    gasb = slab("gas", st, [(-0.3080, bore - 0.0120), (-0.2860, bore - 0.0120), (-0.2860, bore + 0.0260), (-0.3080, bore + 0.0230)], -0.0095, 0.0095, 0.0018)
    plug = round_z("plug", st, [(-0.3200, 0.0056), (-0.3040, 0.0062)], (0, bore + 0.0165), 18, bevel=0.0006)
    hid = pipe_z("hider", st, -0.4400, -0.3950, 0.0109, 0.0046, B, 32, 0.0008)
    hid = cut(hid, *[turn(box("c", "hole", (0.004, bore - 0.0020, -0.4320), (0.016, bore + 0.0020, -0.4080)), (0, 0, 1), 30 + k * 72, (0, bore, 0)) for k in range(5)])
    # A carrying handle with a ring at the back of it, and a post on the gas block.
    sy = bore + 0.0680
    foot = slab("foot", pt, [(0.0240, bore + 0.0190), (-0.0980, bore + 0.0190), (-0.0980, bore + 0.0260), (0.0240, bore + 0.0260)], -0.0110, 0.0110, 0.0012)
    carry = slab("carry", pt, [(0.0220, bore + 0.0230), (0.0220, bore + 0.0540), (0.0150, bore + 0.0600), (-0.0820, bore + 0.0560), (-0.0960, bore + 0.0230), (-0.0840, bore + 0.0230), (-0.0740, bore + 0.0460), (0.0040, bore + 0.0480), (0.0090, bore + 0.0440), (0.0090, bore + 0.0230)], -0.0090, 0.0090, 0.0030, 3)
    ears = [slab("ear", pt, [(0.0040, bore + 0.0560), (0.0200, bore + 0.0560), (0.0170, sy + 0.0090), (0.0070, sy + 0.0090)], *sorted((s * 0.0100, s * 0.0124)), 0.0009) for s in (-1, 1)]
    bridge = box("bridge", pt, (-0.0120, bore + 0.0530, 0.0040), (0.0120, bore + 0.0590, 0.0200), 0.0010)
    eye = pipe_z("eye", st, 0.0100, 0.0130, 0.0092, 0.0060, (0, sy), 26, 0.0004)
    mast = slab("mast", st, [(-0.3060, bore + 0.0200), (-0.2880, bore + 0.0200), (-0.2930, bore + 0.0560), (-0.3010, bore + 0.0560)], -0.0050, 0.0050, 0.0010)
    fears = [slab("fear", st, [(-0.3030, bore + 0.0520), (-0.2910, bore + 0.0520), (-0.2930, sy + 0.0080), (-0.3010, sy + 0.0080)], *sorted((s * 0.0064, s * 0.0086)), 0.0006) for s in (-1, 1)]
    ffoot = box("ffoot", st, (-0.0086, bore + 0.0500, -0.3030), (0.0086, bore + 0.0550, -0.2910), 0.0008)
    post = box("post", st, (-0.0009, bore + 0.0540, -0.2980), (0.0009, sy, -0.2962), 0.0002)
    sling = rod("sling", st, bend([(-0.0190, bore - 0.0500, 0.2960), (-0.0225, bore - 0.0560, 0.2960), (-0.0225, bore - 0.0760, 0.2960), (-0.0190, bore - 0.0800, 0.2960)], 5), 0.0014, 8)
    # What's stamped on it.
    words = [letters('RIFLE 5.56 MM', -1, 0.0150, bore - 0.0255, 0.0250, 0.0034),
             letters('UE 85 A 448213', -1, 0.0150, bore - 0.0320, 0.0250, 0.0030)]
    part("body", up, *seams, low, *catch, grip, guard, *safe, *sel, *pins, foot, carry, *ears, bridge, eye, sling, *words)
    part("barrel", ba, gasb, plug, hid, mast, *fears, ffoot, post, hg, *lines, *ribs)
    part("stock", butt, pad, *ridges, cheek)
    part("trigger", trig)
    part("Shutter_l85", bolt)
    part("handle/l85", *handle)
    part("Magazine_l85", *mag_shape("mag", "anodised", (bore - 0.022, 0.1235), 0.172, 0.0222, 0.0600, 0.0300, 3, 0.006), rounds(bore - 0.0200, 0.1235))


def round_x(name, mat, x0, x1, y, z, r):
    """A knob across the gun, fuller in the middle."""
    return loft(name, mat, [[(x0 + (x1 - x0) * t, y + r * (0.80 + 0.2 * math.sin(math.pi * t)) * math.cos(a), z + r * (0.80 + 0.2 * math.sin(math.pi * t)) * math.sin(a)) for a in [2 * math.pi * i / 18 for i in range(18)]] for t in [k / 6 for k in range(7)]], bevel=0.0006)


def sorted_box(a, b):
    return tuple(min(p, q) for p, q in zip(a, b)), tuple(max(p, q) for p, q in zip(a, b))


def no4():
    """The British bolt-action of two wars: wood to the muzzle, ten rounds, and a turned-down bolt."""
    bore = 0.0440
    bl, st, wd = "blued", "phosphate", "walnut"
    B = (0, bore)
    # The body, the bolt in it, and the round knob beside the trigger.
    body = slab("body", bl, [(0.0100, bore + 0.0100), (0.0140, bore - 0.0040), (0.0120, bore - 0.0240), (-0.1900, bore - 0.0240), (-0.1900, bore + 0.0060), (-0.1720, bore + 0.0130), (-0.1560, bore + 0.0130), (-0.1500, bore + 0.0010), (-0.0620, bore + 0.0010), (-0.0560, bore + 0.0130), (-0.0040, bore + 0.0130)], -0.0145, 0.0145, 0.0022, 3)
    body = cut(body, round_z("way", bl, [(-0.1600, 0.0092), (0.05, 0.0092)], B, 28))
    ring = round_z("ring", bl, [(-0.1960, 0.0140), (-0.1600, 0.0148)], B, 32, bevel=0.0010)
    ring = cut(ring, box("top", "hole", (-0.03, bore - 0.0040, -0.1595), (0.03, bore + 0.03, -0.15)))
    bridge = slab("charger", bl, [(-0.0640, bore + 0.0060), (-0.0460, bore + 0.0060), (-0.0460, bore + 0.0160), (-0.0640, bore + 0.0160)], -0.0158, 0.0158, 0.0016)
    bridge = cut(bridge, box("n", bl, (-0.0070, bore + 0.0080, -0.1), (0.0070, bore + 0.03, 0.0)))
    bolt = round_z("bolt", "bright", [(-0.1600, 0.0084), (0.0160, 0.0084)], B, 28, bevel=0.0006)
    rib = box("rib", "bright", (0.0030, bore + 0.0060, -0.1500), (0.0100, bore + 0.0112, -0.0140), 0.0010)
    cock = [round_z("cock", st, [(0.0150, 0.0062), (0.0400, 0.0058), (0.0420, 0.0078), (0.0500, 0.0078)], B, 22, bevel=0.0007), box("cockp", st, (-0.0040, bore - 0.0130, 0.0180), (0.0040, bore - 0.0040, 0.0420), 0.0010)]
    arm = rod("arm", "bright", bend([(0.0060, bore + 0.0030, 0.0040), (0.0170, bore - 0.0020, 0.0050), (0.0270, bore - 0.0140, 0.0070), (0.0320, bore - 0.0260, 0.0080)], 6), 0.0043, 14)
    knob = round_z("knob", "bright", [(-0.0030 - 0.0088 * math.cos(math.pi * i / 10) + 0.0112, max(0.0088 * math.sin(math.pi * i / 10), 0.0004)) for i in range(11)], (0.0338, bore - 0.0320), 22)
    # The trigger guard and the magazine, just showing under the wood.
    guard = slab("guard", bl, [(-0.0960, bore - 0.0500), (-0.0960, bore - 0.0545), (-0.0860, bore - 0.0700), (-0.0640, bore - 0.0775), (-0.0400, bore - 0.0740), (-0.0240, bore - 0.0600), (-0.0060, bore - 0.0560), (-0.0060, bore - 0.0525), (-0.0260, bore - 0.0560), (-0.0420, bore - 0.0705), (-0.0640, bore - 0.0738), (-0.0835, bore - 0.0670), (-0.0920, bore - 0.0500)], -0.0068, 0.0068, 0.0010)
    trig = rod("trigger", st, bend([(0, bore - 0.0420, -0.0480), (0, bore - 0.0530, -0.0530), (0, bore - 0.0620, -0.0530), (0, bore - 0.0690, -0.0600)], 5), 0.0030, 12)
    catch = slab("catch", st, [(-0.0960, bore - 0.0480), (-0.0900, bore - 0.0480), (-0.0885, bore - 0.0640), (-0.0930, bore - 0.0650)], -0.0045, 0.0045, 0.0008)
    safe = [pin("safe", st, -0.0190, -0.0140, bore - 0.0030, 0.0020, 0.0058, 18, 0.0006), box("lev", st, (-0.0200, bore - 0.0020, -0.0010), (-0.0175, bore + 0.0140, 0.0050), 0.0008)]
    # The fore-end: one long piece of walnut, a hand guard over the barrel, two bands and a nose.
    def wood(z, w, low, top):
        return [(w * math.copysign(abs(math.cos(a)) ** 0.7, math.cos(a)), bore + (top if math.sin(a) > 0 else -low) * abs(math.sin(a)) ** 0.8, z) for a in [2 * math.pi * i / 30 for i in range(30)]]
    fore = loft("fore", wd, [wood(z, w, l, 0.0010) for z, w, l in ((0.0030, 0.0184, 0.0498), (-0.0400, 0.0190, 0.0505), (-0.1020, 0.0195, 0.0510), (-0.1700, 0.0200, 0.0420), (-0.1900, 0.0204, 0.0370), (-0.3000, 0.0200, 0.0330), (-0.4300, 0.0186, 0.0270), (-0.5900, 0.0166, 0.0215), (-0.6400, 0.0160, 0.0200))], bevel=0.0020, limit=50)
    fore = cut(fore, box("mw", "hole", (-0.0125, bore - 0.08, -0.1720), (0.0125, bore - 0.0100, -0.0980)), box("bw", "hole", (-0.0150, bore - 0.0230, -0.1880), (0.0150, bore + 0.03, 0.02)), box("tw", "hole", (-0.0050, bore - 0.08, -0.0800), (0.0050, bore - 0.0200, -0.0300)))
    top = loft("hand", wd, [wood(z, w, -0.0004, t) for z, w, t in ((-0.1990, 0.0185, 0.0165), (-0.2100, 0.0192, 0.0180), (-0.4300, 0.0180, 0.0172), (-0.6380, 0.0156, 0.0152))], bevel=0.0012, limit=50)
    bands = [loft("band", bl, [wood(z + d, w, l, t) for d in (0.0075, -0.0075)], bevel=0.0010) for z, w, l, t in ((-0.4300, 0.0197, 0.0282, 0.0184), (-0.6330, 0.0174, 0.0214, 0.0165))]
    loops = [rod("loop", st, bend([(-0.0120, bore - l, z), (-0.0190, bore - l - 0.0060, z), (-0.0190, bore - l - 0.0180, z), (0.0190, bore - l - 0.0180, z), (0.0190, bore - l - 0.0060, z), (0.0120, bore - l, z)], 5), 0.0016, 8) for z, l in ((-0.4300, 0.0260),)]
    ba = pipe_z("barrel", bl, -0.7120, -0.1900, 0.0082, 0.0039, B, 30, 0.0006)
    fsb = slab("fsb", bl, [(-0.6900, bore + 0.0060), (-0.6620, bore + 0.0060), (-0.6660, bore + 0.0170), (-0.6860, bore + 0.0170)], -0.0085, 0.0085, 0.0014)
    sy = bore + 0.0360
    ears = [slab("ear", bl, [(-0.6880, bore + 0.0140), (-0.6650, bore + 0.0140), (-0.6700, sy + 0.0070), (-0.6830, sy + 0.0070)], *sorted((s * 0.0076, s * 0.0096)), 0.0008) for s in (-1, 1)]
    blade = slab("blade", st, [(-0.6810, bore + 0.0150), (-0.6720, bore + 0.0150), (-0.6745, sy), (-0.6780, sy)], -0.0008, 0.0008, 0.0002)
    # The rear sight, folded up at the back of the body: a ring in a frame.
    rs = slab("rs", bl, [(-0.0160, bore + 0.0110), (0.0080, bore + 0.0110), (0.0080, bore + 0.0190), (-0.0120, bore + 0.0190)], -0.0150, 0.0150, 0.0014)
    rs = cut(rs, box("n", "hole", (-0.0070, bore + 0.0010, -0.03), (0.0110, bore + 0.0135, 0.03)))
    wings = [slab("wing", bl, [(-0.0080, bore + 0.0170), (0.0080, bore + 0.0170), (0.0050, sy + 0.0050), (-0.0040, sy + 0.0050)], *sorted((s * 0.0122, s * 0.0148)), 0.0010) for s in (-1, 1)]
    eye = pipe_z("eye", st, 0.0000, 0.0030, 0.0098, 0.0062, (0, sy), 26, 0.0004)
    leaf = box("leaf", st, (-0.0060, bore + 0.0180, 0.0000), (0.0060, sy - 0.0080, 0.0030), 0.0005)
    # The butt: a wrist you hold, a drop, and a brass plate. In this gun your hand goes round the wrist.
    def ring_at(z, y, h, w):
        return [(w * math.copysign(abs(math.cos(a)) ** 0.8, math.cos(a)), y + h * math.copysign(abs(math.sin(a)) ** 0.9, math.sin(a)), z) for a in [2 * math.pi * i / 30 for i in range(30)]]
    socket = loft("socket", bl, [ring_at(0.0020, bore - 0.0290, 0.0210, 0.0168), ring_at(0.0160, bore - 0.0310, 0.0215, 0.0172)], bevel=0.0014)
    butt = loft("butt", wd, [ring_at(*q) for q in ((0.0160, bore - 0.0310, 0.0205, 0.0164), (0.0420, bore - 0.0390, 0.0205, 0.0166), (0.0700, bore - 0.0470, 0.0230, 0.0170), (0.1000, bore - 0.0530, 0.0300, 0.0184), (0.1500, bore - 0.0620, 0.0420, 0.0200), (0.2300, bore - 0.0740, 0.0540, 0.0212), (0.3200, bore - 0.0850, 0.0630, 0.0215))], bevel=0.0016, limit=50)
    plate = slab("plate", "brass", [(0.3190, bore - 0.0230), (0.3240, bore - 0.0220), (0.3245, bore - 0.0850), (0.3240, bore - 0.1470), (0.3190, bore - 0.1470)], -0.0205, 0.0205, 0.0016)
    disc = pin("disc", "brass", 0.0205, 0.0220, bore - 0.0800, 0.2600, 0.0120, 28, 0.0005)
    swv = rod("swv", st, bend([(-0.0100, bore - 0.1200, 0.2500), (-0.0160, bore - 0.1290, 0.2500), (-0.0160, bore - 0.1400, 0.2500), (0.0160, bore - 0.1400, 0.2500), (0.0160, bore - 0.1290, 0.2500), (0.0100, bore - 0.1200, 0.2500)], 5), 0.0016, 8)
    # What's stamped on it.
    words = [letters('No 4  .303', -1, 0.0145, bore - 0.0055, -0.1000, 0.0032),
             letters('K 20774', -1, 0.0145, bore - 0.0110, -0.1000, 0.0036)]
    part("body", body, ring, bridge, guard, catch, *safe, rs, *wings, eye, leaf, socket, *words)
    part("wood", fore, top, *bands, *loops, butt, plate, disc, swv)
    part("barrel", ba, fsb, *ears, blade)
    part("trigger", trig)
    part("Shutter_no4", bolt, rib, *cock, arm, knob)
    part("Magazine_no4", *mag_shape("mag", "blued", (bore - 0.0160, -0.1350), 0.0750, 0.0230, 0.0680, 0.0060, 0, 0.004), rounds(bore - 0.0140, -0.1350, 0.0058, 0.066, 0.003))


MAKES = {f.__name__: f for f in (m4, m1911, mp5, sterling, l85, no4)}

for name, make in MAKES.items():
    if ONLY and name not in ONLY:
        continue
    clear()
    make()
    bake(1024 if DRAFT else 2048, 2 if DRAFT else 6)
    save(os.path.join(OUT, name + ".glb"))
    if PICTURES:
        for v in ("left", "right", "over"):
            picture(os.path.join(PICTURES, f"{name}_{v}.jpg"), v, (1500, 1000 if name == "m1911" else 640))
