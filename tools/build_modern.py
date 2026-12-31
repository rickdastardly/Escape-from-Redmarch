"""Newer guns, modelled here from their measurements like tools/build_west.py's, whose helpers these
use: no downloads and no makers' marks.

    blender -b --python tools/build_modern.py -- OUT_DIR [names...] [--draft]
"""
import os

HERE = os.path.dirname(os.path.abspath(__file__))
_src = open(os.path.join(HERE, "build_west.py")).read()
exec(compile(_src[: _src.index("def m4(")], os.path.join(HERE, "build_west.py"), "exec"))
exec(compile(_src[_src.index("def grip_round("): _src.index("def l85(")], "west", "exec"))
exec(compile(_src[_src.index("def round_x("): _src.index("def no4(")], "west", "exec"))
import numpy as np


def oval(z, w, top, low, cy, k=0.55, n=40):
    """A rounded box across the gun: half width, how far up and down from `cy`."""
    return [(w * math.copysign(abs(math.cos(a)) ** k, math.cos(a)), cy + (top if math.sin(a) > 0 else low) * math.copysign(abs(math.sin(a)) ** k, math.sin(a)), z) for a in [math.tau * i / n for i in range(n)]]


def held_grip(mat, top, down, lean, deep, wide, fingers=False):
    """A pistol grip with points moulded in: `top` is (y, z of its middle)."""
    def held(t):
        y = top[0] - down * t
        zc = top[1] + lean * t + 0.003 * math.sin(math.pi * t)
        d = deep * (1 - 0.05 * math.sin(math.pi * t) + 0.06 * t)
        f = sum(0.0022 * math.exp(-((t - c) / 0.05) ** 2) for c in (0.30, 0.52, 0.74)) if fingers else 0.0035 * math.exp(-((t - 0.36) / 0.05) ** 2)
        w = wide * (1 + 0.12 * math.sin(math.pi * min(t * 1.2, 1)))
        return lambda a: (w * math.copysign(abs(math.cos(a)) ** 0.7, math.cos(a)), y + lean / down * 0.75 * d * math.sin(a), zc + d * math.copysign(abs(math.sin(a)) ** 0.82, math.sin(a)) - (f if math.sin(a) < -0.5 else 0))
    g = loft("grip", mat, [[held(i / 16)(math.tau * k / 30) for k in range(30)] for i in range(17)], bevel=0.0012, limit=55)
    out = [g] + stipple("points", mat, held, 0.18, 0.88, 26, 11, 1.7)
    for i in range(12):
        x, y, z = held(0.16 + 0.06 * i)(math.pi / 2)
        out.append(box("ridge", mat, (-0.0060, y - 0.0009, z - 0.0020), (0.0060, y + 0.0009, z + 0.0006), 0.0004))
    return out


def ring_guard(mat, front, back, y0, low, w=0.0052, t=0.0040):
    """A trigger guard: from the front (z) round under to the back."""
    m = (front + back) / 2
    out = [(front, y0), (front, low + 0.012), (front + 0.008, low), (m, low - 0.002), (back - 0.012, low + 0.002), (back + t, low + 0.012), (back + t, y0 - 0.004)]
    out += [(back, y0 - 0.004), (back, low + 0.013), (back - 0.013, low + 0.002 + t), (m, low - 0.002 + t), (front + 0.008 + t * 0.5, low + t), (front + t, low + 0.012 + t * 0.4), (front + t, y0)]
    return slab("guard", mat, out, -w, w, 0.0008)


def trigger(y, z, mat="phosphate", long=0.026):
    return rod("trigger", mat, bend([(0, y, z), (0, y - long * 0.4, z - 0.002), (0, y - long * 0.75, z - 0.003), (0, y - long, z - 0.008)], 5), 0.0030, 12)


def cage(z0, z1, y, r=0.0112, hole=0.0046, n=5, mat="phosphate"):
    o = pipe_z("hider", mat, z0, z1, r, hole, (0, y), 32, 0.0008)
    long = z1 - z0
    return cut(o, *[turn(box("c", "hole", (hole * 0.8, y - 0.0021, z0 + long * 0.18), (r * 1.6, y + 0.0021, z0 + long * 0.70)), (0, 0, 1), 90 + k * 360 / n, (0, y, 0)) for k in range(n)])


def flip_sights(rail_y, line, back, front, mat="anodised"):
    """A pair that fold down: a ring at the back and a post at the front."""
    out = []
    for z in (back, front):
        out.append(slab("foot", mat, [(z - 0.012, rail_y - 0.0045), (z + 0.012, rail_y - 0.0045), (z + 0.011, rail_y + 0.0045), (z + 0.005, rail_y + 0.0080), (z - 0.005, rail_y + 0.0080), (z - 0.011, rail_y + 0.0045)], -0.0125, 0.0125, 0.0010))
        out.append(pin("k", "phosphate", -0.0142, 0.0142, rail_y, z, 0.0026, 12))
    eye = pipe_z("eye", mat, back - 0.0022, back + 0.0022, 0.0078, 0.0030, (0, line), 28, 0.0006)
    out += [eye, box("stem", mat, (-0.0052, rail_y + 0.004, back - 0.0022), (0.0052, line - 0.0062, back + 0.0022), 0.0008)]
    out += [slab("ear", mat, [(front - 0.005, rail_y + 0.004), (front + 0.005, rail_y + 0.004), (front + 0.0035, line + 0.0045), (front, line + 0.0080), (front - 0.0035, line + 0.0045)], s * 0.0072 - 0.0013, s * 0.0072 + 0.0013, 0.0006) for s in (-1, 1)]
    out += [box("fs", mat, (-0.0040, rail_y + 0.004, front - 0.003), (0.0040, line - 0.0110, front + 0.003), 0.0008), box("post", "phosphate", (-0.0009, line - 0.012, front - 0.0009), (0.0009, line, front + 0.0009), 0.0002)]
    return out


def slots_z(o, y, z0, z1, n, x0, x1, tall=0.0062):
    """A row of long holes down both sides of something."""
    step = (z1 - z0) / n
    cuts = []
    for i in range(n):
        c, h, r = z0 + step * (i + 0.5), step * 0.36, tall / 2
        prof = [(c + s * (h - r) + r * math.cos(a), y + r * math.sin(a)) for s, st in ((1, -0.5), (-1, 0.5)) for a in [math.pi * (st + j / 6) for j in range(7)]]
        cuts += [slab("s", "hole", prof, *sorted((sx * x0, sx * x1))) for sx in (-1, 1)]
    return cut(o, *cuts)


def p17():
    """A plastic-framed service pistol, seventeen rounds: all corners, and nothing to catch."""
    bore, po, st = 0.0170, "polymer", "phosphate"
    top, z0, z1 = 0.0300, -0.1540, 0.0300
    w = 0.0128
    sec = lambda z, e=0.0: [(-w + e, 0.0040, z), (w - e, 0.0040, z), (w - e, top - 0.0060, z), (w - 0.0034 - e, top - e, z), (-w + 0.0034 + e, top - e, z), (-w + e, top - 0.0060, z)]
    sl = loft("slide", st, [sec(z0, 0.0022), sec(z0 + 0.010), sec(z1 - 0.002), sec(z1, 0.0008)], bevel=0.0007)
    sl = cut(sl, box("port", "hole", (-0.0060, bore + 0.0010, -0.0640), (0.03, 0.05, -0.0320)), round_z("muz", "hole", [(-0.170, 0.0074), (-0.066, 0.0074)], (0, bore), 28))
    for i in range(7):
        z = z1 - 0.0070 - i * 0.0042
        cut(sl, *[box("ser", "hole", tuple(sorted((s * 0.0120, s * 0.02)))[:1] + (0.0075, z - 0.0010), tuple(sorted((s * 0.0120, s * 0.02)))[1:] + (0.0262, z + 0.0010), 0) for s in (-1, 1)])
    for i in range(4):
        z = z0 + 0.0180 + i * 0.0042
        cut(sl, *[box("ser", "hole", tuple(sorted((s * 0.0120, s * 0.02)))[:1] + (0.0095, z - 0.0010), tuple(sorted((s * 0.0120, s * 0.02)))[1:] + (0.0240, z + 0.0010), 0) for s in (-1, 1)])
    hood = box("hood", "bright", (-0.0075, bore + 0.0010, -0.0630), (0.0116, top - 0.0008, -0.0330), 0.0012)
    fs = [box("fs", st, (-0.0018, top - 0.001, -0.1470), (0.0018, 0.0345, -0.1410), 0.0005), pin("dot", "white", 0, 0.0001, 0, 0, 0.001, 8)][:1]
    dot = round_z("dot", "white", [(-0.1412, 0.0012), (-0.1406, 0.0012)], (0, 0.0325), 14)
    rs = cut(slab("rs", st, [(0.0120, top - 0.001), (0.0270, top - 0.001), (0.0270, 0.0345), (0.0215, 0.0345)], -0.0100, 0.0100, 0.0006), box("n", "hole", (-0.0018, 0.0312, 0.0), (0.0018, 0.05, 0.04)))
    rd = [round_z("d", "white", [(0.0268, 0.0011), (0.0274, 0.0011)], (x, 0.0325), 14) for x in (-0.0052, 0.0052)]
    ext = box("ext", st, (0.0122, bore + 0.0010, -0.0310), (0.0132, bore + 0.0050, -0.0110), 0.0004)
    # The frame, with a rail for a light, and the barrel in it.
    fr = slab("frame", po, [(-0.1480, 0.0045), (0.0290, 0.0045), (0.0330, 0.0010), (0.0300, -0.0040), (0.0120, -0.0060), (-0.0250, -0.0090), (-0.0820, -0.0090), (-0.0880, -0.0060), (-0.1480, -0.0060)], -0.0120, 0.0120, 0.0012)
    fr = cut(fr, *[box("r", "hole", tuple(sorted((s * 0.0095, s * 0.02)))[:1] + (-0.0028, -0.150), tuple(sorted((s * 0.0095, s * 0.02)))[1:] + (0.0002, -0.0960), 0) for s in (-1, 1)], box("r2", "hole", (-0.02, -0.02, -0.1230), (0.02, -0.0030, -0.1180)))
    tang = slab("tang", po, [(0.0120, 0.0040), (0.0330, 0.0020), (0.0400, -0.0020), (0.0330, -0.0110), (0.0160, -0.0160)], -0.0085, 0.0085, 0.0030, 3)
    grip = held_grip(po, (-0.0020, 0.0060), 0.0950, 0.0290, 0.0255, 0.0138, True)
    guard = ring_guard(po, -0.0880, -0.0190, -0.0050, -0.0370, 0.0060, 0.0048)
    ba = pipe_z("barrel", "bright", -0.1560, -0.0600, 0.0068, 0.0046, (0, bore), 28, 0.0005)
    rodz = round_z("rod", st, [(-0.1545, 0.0036), (-0.1400, 0.0036)], (0, 0.0090), 18, bevel=0.0006)
    bits = [pin("p", st, *sorted((s * 0.0118, s * 0.0126)), y, z, 0.0021, 12, 0.0003) for s in (-1, 1) for y, z in ((-0.0010, -0.0440), (0.0000, -0.0200))]
    lever = slab("rel", st, [(-0.0480, 0.0005), (-0.0250, 0.0020), (-0.0250, 0.0045), (-0.0480, 0.0030)], -0.0136, -0.0118, 0.0006)
    mr = box("mr", po, (-0.0146, -0.0230, -0.0225), (-0.0118, -0.0160, -0.0155), 0.0012)
    words = [letters("9x19", 1, 0.0128, 0.0140, -0.1050, 0.0036), letters("R 41 772", 1, 0.0118, 0.0005, -0.0800, 0.0030)]
    part("Slider1_p17", sl, hood, *fs, dot, rs, *rd, ext, words[0])
    part("body", fr, tang, *grip, guard, ba, rodz, *bits, lever, mr, words[1])
    part("trigger", trigger(-0.0060, -0.0480, po, 0.0230), box("tl", po, (-0.0012, -0.0260, -0.0555), (0.0012, -0.0120, -0.0500), 0.0005))
    lean = lambda y: 0.0060 + 0.0290 * (-0.002 - y) / 0.095
    m = loft("mag", "phosphate", [[(x, y + 0.23 * dz, lean(y) + dz) for x, dz in ((-0.0095, -0.0165), (0.0095, -0.0165), (0.0108, 0.0), (0.0100, 0.0170), (-0.0100, 0.0170), (-0.0108, 0.0))] for y in (0.0080, -0.0980)], bevel=0.0010)
    foot = slab("foot", po, [(lean(-0.0975) - 0.0255, -0.1040), (lean(-0.0975) + 0.0275, -0.0915), (lean(-0.0975) + 0.0285, -0.0990), (lean(-0.0975) - 0.0245, -0.1115)], -0.0135, 0.0135, 0.0016)
    part("Magazine_p17", m, foot, rounds(0.0100, 0.0060, 0.0048, 0.029, 0.0))


def scar():
    """A tan battle rifle: one tall alloy box from end to end, and a boot for a butt."""
    bore, t, bl, st = 0.0480, "tan", "anodised", "phosphate"
    B = (0, bore)
    line = 0.0860
    up = loft("upper", t, [oval(z, 0.0195, 0.0300, 0.0230, bore, 0.32) for z in (0.0480, -0.3560)], bevel=0.0016, limit=50)
    up = cut(up, round_z("in", "hole", [(-0.40, 0.0160), (-0.30, 0.0160)], B, 32), box("port", "hole", (0.0080, bore - 0.0085, -0.1500), (0.04, bore + 0.0100, -0.0800)))
    up = slots_z(up, bore + 0.0130, -0.3450, -0.2000, 5, 0.0120, 0.04)
    chan = [box("ch", "hole", *sorted_box((s * 0.0192, bore + 0.0010, -0.1900), (s * 0.0198, bore + 0.0062, -0.0250)), 0) for s in (-1, 1)]
    top = rail("top", bl, -0.3560, 0.0480, line)
    side = []
    for s in (-1, 1):
        r = rail("side", bl, -0.3500, -0.2100, 0.0)
        side.append(turn(shift(r, (0, 0.0265, 0)) or r, (0, 0, 1), -90 * s, (0, 0, 0)))
        shift(side[-1], (0, bore - 0.0030, 0))
    under = shift(turn(rail("under", bl, -0.3500, -0.2000, 0.0), (0, 0, 1), 180, (0, 0, 0)), (0, bore - 0.0320, 0)) or None
    bolt = round_z("bolt", "bright", [(-0.1500, 0.0110), (-0.0780, 0.0110)], B, 26, bevel=0.0006)
    # Lower half: plastic, with the well for twenty big rounds.
    low = slab("lower", t, [(-0.1900, bore - 0.0210), (0.0480, bore - 0.0210), (0.0480, bore - 0.0360), (0.0250, bore - 0.0450), (-0.0660, bore - 0.0450), (-0.0790, bore - 0.0500), (-0.0800, bore - 0.0760), (-0.1830, bore - 0.0820), (-0.1900, bore - 0.0760)], -0.0150, 0.0150, 0.0022, 3)
    low = cut(low, box("mouth", "hole", (-0.0122, bore - 0.12, -0.1780), (0.0122, bore - 0.050, -0.0920)))
    web = [box("w", t, *sorted_box((s * 0.0140, bore - 0.0740, z - 0.0016), (s * 0.0162, bore - 0.0250, z + 0.0016)), 0.0008) for s in (-1, 1) for z in (-0.1700, -0.1500, -0.1300, -0.1100)]
    grip = held_grip(bl if False else t, (bore - 0.0440, 0.0020), 0.0980, 0.0300, 0.0225, 0.0130)
    guard = ring_guard(t, -0.0800, -0.0190, bore - 0.0450, bore - 0.0770, 0.0060, 0.0046)
    sel = [pin("sel", st, *sorted((s * 0.0148, s * 0.0178)), bore - 0.0300, -0.0080, 0.0056, 18, 0.0006) for s in (-1, 1)] + [box("lev", st, *sorted_box((s * 0.0172, bore - 0.0325, -0.0260), (s * 0.0192, bore - 0.0275, -0.0060)), 0.0010) for s in (-1, 1)]
    rel = pin("rel", st, 0.0148, 0.0180, bore - 0.0360, -0.0820, 0.0052, 18, 0.0006)
    pins = [pin("pin", st, *sorted((s * 0.0148, s * 0.0162)), y, z, 0.0032, 16, 0.0005) for s in (-1, 1) for y, z in ((bore - 0.0300, 0.0360), (bore - 0.0300, -0.0420), (bore - 0.0290, -0.1830))]
    screws = [screw(st, s * 0.0195, bore - 0.0140, z, 0.0032, s) for s in (-1, 1) for z in (-0.1950, -0.2100)]
    # Barrel, gas block and brake.
    ba = round_z("barrel", st, [(-0.5600, 0.0092), (-0.4400, 0.0092), (-0.4390, 0.0105), (-0.3000, 0.0112)], B, 32, bevel=0.0004)
    gasb = slab("gas", st, [(-0.4300, bore - 0.0140), (-0.3880, bore - 0.0140), (-0.3820, bore + 0.0140), (-0.3820, bore + 0.0310), (-0.4260, bore + 0.0310), (-0.4300, bore + 0.0200)], -0.0110, 0.0110, 0.0022)
    plug = round_z("plug", st, [(-0.4420, 0.0080), (-0.4260, 0.0080)], (0, bore + 0.0200), 20, bevel=0.0010)
    hid = cage(-0.6050, -0.5540, bore, 0.0118, 0.0050, 3)
    handle = [rod("ch", st, [(-0.0190, bore + 0.0036, -0.1750), (-0.0420, bore + 0.0040, -0.1750)], 0.0040, 14), round_x("chk", "polymer", -0.0470, -0.0330, bore + 0.0040, -0.1750, 0.0066)]
    # The boot.
    hinge = slab("hinge", t, [(0.0480, bore + 0.0260), (0.0640, bore + 0.0240), (0.0640, bore - 0.0340), (0.0480, bore - 0.0360)], -0.0165, 0.0165, 0.0030, 3)
    butt = slab("butt", t, [(0.0660, bore + 0.0220), (0.2560, bore + 0.0240), (0.2640, bore + 0.0160), (0.2680, bore - 0.0920), (0.2600, bore - 0.1000), (0.2340, bore - 0.0980), (0.1900, bore - 0.0560), (0.1500, bore - 0.0400), (0.0660, bore - 0.0300)], -0.0170, 0.0170, 0.0050, 3)
    butt = cut(butt, slab("hole", "hole", [(0.2080, bore - 0.0420), (0.2360, bore - 0.0420), (0.2400, bore - 0.0760), (0.2340, bore - 0.0760)], -0.03, 0.03))
    cheek = loft("cheek", t, [oval(z, 0.0205, 0.0170, 0.0100, bore + 0.0160, 0.5) for z in (0.2080, 0.0820)], bevel=0.0030, limit=50)
    pad = slab("pad", "rubber", [(0.2650, bore + 0.0170), (0.2800, bore + 0.0130), (0.2820, bore - 0.0890), (0.2670, bore - 0.0960)], -0.0165, 0.0165, 0.0035, 3)
    lines = [box("r", t, *sorted_box((s * 0.0168, bore - 0.0240 + 0.0100 * k, 0.0900), (s * 0.0180, bore - 0.0215 + 0.0100 * k, 0.1900 - 0.008 * k)), 0.0006) for s in (-1, 1) for k in range(3)]
    ribs = [box("r", "rubber", (-0.0150, bore - 0.0840 + k * 0.0092, 0.2800), (0.0150, bore - 0.0800 + k * 0.0092, 0.2832), 0.0008) for k in range(10)]
    words = [letters("CAL 7.62x51", -1, 0.0195, bore - 0.0120, -0.0900, 0.0036), letters("H 0 21 884", -1, 0.0150, bore - 0.0350, -0.1600, 0.0032)]
    part("body", up, *chan, top, *side, *([under] if under else []), low, *web, guard, *sel, rel, *pins, *screws, *words)
    part("grip/scar", *grip)
    part("barrel", ba, gasb, plug)
    part("muzzle/scar", hid)
    part("stock/scar", hinge, butt, cheek, pad, *lines, *ribs)
    part("trigger", trigger(bore - 0.0440, -0.0470))
    part("Shutter_scar", bolt)
    part("handle/scar", *handle)
    part("Magazine_scar", *mag_shape("mag", st, (bore - 0.012, -0.1350), 0.150, 0.0230, 0.0800, 0.0060, 2, 0.004), rounds(bore - 0.0100, -0.1350, 0.0060, 0.066, 0.003))
    part("front/flip", *flip_sights(line, 0.1180, 0.0300, -0.3380))


def vector():
    """A .45 built round a sliding weight, so the barrel's in line with your hand and it hardly climbs."""
    bore, po, bl, st = 0.0180, "polymer", "anodised", "phosphate"
    B = (0, bore)
    line = 0.0760
    body = slab("shell", po, [(0.0560, 0.0660), (-0.1880, 0.0660), (-0.1980, 0.0560), (-0.1980, -0.0020), (-0.1860, -0.0180), (-0.1700, -0.0640), (-0.0960, -0.0560), (-0.0860, -0.0180), (-0.0820, -0.0080), (0.0200, -0.0020), (0.0480, 0.0140), (0.0560, 0.0260)], -0.0165, 0.0165, 0.0040, 3)
    body = cut(body, box("mouth", "hole", (-0.0112, -0.10, -0.1540), (0.0112, -0.04, -0.1080)), box("port", "hole", (0.0060, 0.0330, -0.1500), (0.04, 0.0480, -0.1080)))
    plates = [slab("plate", bl, [(0.0440, 0.0600), (-0.1760, 0.0600), (-0.1860, 0.0500), (-0.1860, 0.0260), (-0.0860, 0.0260), (-0.0760, 0.0120), (0.0240, 0.0120), (0.0440, 0.0280)], *sorted((s * 0.0160, s * 0.0180)), 0.0014) for s in (-1, 1)]
    plates[1] = cut(plates[1], box("port", "hole", (0.0060, 0.0330, -0.1500), (0.04, 0.0480, -0.1080)))
    scr = [screw(st, s * 0.0180, y, z, 0.0034, s) for s in (-1, 1) for y, z in ((0.0530, 0.0320), (0.0520, -0.1660), (0.0330, -0.1760), (0.0200, 0.0100), (0.0530, -0.0700))]
    bolt = box("bolt", "bright", (0.0020, 0.0335, -0.1480), (0.0120, 0.0475, -0.1000), 0.0010)
    top = rail("top", bl, -0.1900, 0.0500, line)
    foot = box("foot", bl, (-0.0095, 0.0600, -0.1880), (0.0095, 0.0680, 0.0480), 0.0010)
    nose = slab("nose", po, [(-0.1960, 0.0060), (-0.2100, 0.0060), (-0.2100, 0.0320), (-0.1960, 0.0400)], -0.0140, 0.0140, 0.0030, 3)
    under = shift(turn(rail("under", bl, -0.1950, -0.1720, 0.0), (0, 0, 1), 180, (0, 0, 0)), (0, -0.0220, 0))
    ba = pipe_z("barrel", st, -0.2820, -0.1900, 0.0088, 0.0058, B, 30, 0.0006)
    nut = pipe_z("nut", st, -0.2280, -0.2080, 0.0120, 0.0080, B, 30, 0.0010)
    grip = held_grip(po, (0.0010, 0.0060), 0.0960, 0.0220, 0.0230, 0.0135, True)
    guard = ring_guard(po, -0.0880, -0.0180, -0.0040, -0.0370, 0.0058, 0.0046)
    sel = [pin("sel", st, *sorted((s * 0.0160, s * 0.0190)), 0.0060, -0.0040, 0.0052, 18, 0.0006) for s in (-1, 1)] + [box("lev", st, *sorted_box((s * 0.0182, 0.0036, -0.0220), (s * 0.0202, 0.0084, -0.0030)), 0.0010) for s in (-1, 1)]
    rel = slab("rel", st, [(-0.0960, -0.0380), (-0.0880, -0.0400), (-0.0860, -0.0540), (-0.0940, -0.0560)], -0.0060, 0.0060, 0.0012)
    handle = [box("ch", st, (-0.0290, 0.0480, -0.1420), (-0.0160, 0.0550, -0.1300), 0.0014)]
    # Folding stock.
    hinge = [box("h", st, (-0.0140, 0.0200, 0.0540), (0.0140, 0.0620, 0.0680), 0.0024), pin("hp", "bright", -0.0155, -0.0100, 0.0410, 0.0610, 0.0040, 16)]
    arm = slab("arm", po, [(0.0660, 0.0580), (0.2180, 0.0580), (0.2300, 0.0520), (0.2320, -0.0540), (0.2180, -0.0600), (0.2080, -0.0540), (0.2020, 0.0120), (0.1900, 0.0260), (0.0660, 0.0260)], -0.0125, 0.0125, 0.0040, 3)
    arm = cut(arm, slab("hole", "hole", [(0.0860, 0.0340), (0.1860, 0.0340), (0.1980, 0.0440), (0.1980, 0.0500), (0.0860, 0.0500)], -0.03, 0.03))
    pad = slab("pad", "rubber", [(0.2290, 0.0530), (0.2420, 0.0490), (0.2440, -0.0520), (0.2300, -0.0560)], -0.0135, 0.0135, 0.0030, 3)
    ribs = [box("r", "rubber", (-0.0120, -0.0440 + k * 0.0095, 0.2425), (0.0120, -0.0400 + k * 0.0095, 0.2452), 0.0008) for k in range(10)]
    words = [letters(".45", -1, 0.0180, 0.0430, -0.1000, 0.0060), letters("V 003 1190", -1, 0.0180, 0.0180, -0.0600, 0.0030)]
    part("body", body, *plates, *scr, top, foot, nose, under, *grip, guard, *sel, rel, *words)
    part("barrel", ba, nut)
    part("stock/vector", *hinge, arm, pad, *ribs)
    part("trigger", trigger(-0.0030, -0.0470))
    part("Shutter_vector", bolt)
    part("handle/vector", *handle)
    part("Magazine_vector", *mag_shape("mag", po, (0.0100, -0.1310), 0.190, 0.0205, 0.0400, 0.0000, 2, 0.0), rounds(0.0120, -0.1310, 0.0057, 0.032, 0.0))
    part("front/flip", *flip_sights(line, 0.1050, 0.0360, -0.1760))


def g36():
    """The German plastic one: a handle with a sight in it, a clear magazine, a stock with a hole through it."""
    bore, po, st = 0.0480, "polymer", "phosphate"
    B = (0, bore)
    def sec(z, w=0.0185, top=0.0260, low=0.0220):
        return oval(z, w, top, low, bore, 0.42)
    up = loft("upper", po, [sec(0.0700), sec(-0.1980)], bevel=0.0018, limit=50)
    up = cut(up, box("port", "hole", (0.0070, bore - 0.0070, -0.1300), (0.04, bore + 0.0110, -0.0660)))
    bolt = round_z("bolt", "bright", [(-0.1350, 0.0112), (-0.0640, 0.0112)], B, 26, bevel=0.0006)
    low = slab("lower", po, [(-0.1860, bore - 0.0190), (0.0560, bore - 0.0190), (0.0560, bore - 0.0400), (0.0300, bore - 0.0470), (-0.0660, bore - 0.0470), (-0.0780, bore - 0.0520), (-0.0790, bore - 0.0720), (-0.1760, bore - 0.0800), (-0.1860, bore - 0.0700)], -0.0145, 0.0145, 0.0024, 3)
    low = cut(low, box("mouth", "hole", (-0.0118, bore - 0.12, -0.1640), (0.0118, bore - 0.050, -0.0900)))
    grip = held_grip(po, (bore - 0.0450, 0.0020), 0.0980, 0.0300, 0.0225, 0.0130, True)
    guard = ring_guard(po, -0.0790, -0.0190, bore - 0.0460, bore - 0.0780, 0.0060, 0.0046)
    # The hand guard: a long ribbed shell with holes in.
    hg = loft("hand", po, [oval(z, w, t, l, bore - 0.0020, 0.5) for z, w, t, l in ((-0.1980, 0.0215, 0.0260, 0.0270), (-0.2060, 0.0240, 0.0280, 0.0310), (-0.3700, 0.0225, 0.0250, 0.0270), (-0.4000, 0.0200, 0.0220, 0.0230))], bevel=0.0014, limit=50)
    hg = slots_z(hg, bore + 0.0080, -0.3900, -0.2200, 6, 0.0100, 0.04, 0.0075)
    ribs = [box("rb", po, (-0.0120, bore - 0.0340 + 0.0042 * k / 11, -0.2200 - k * 0.0130 - 0.0036), (0.0120, bore - 0.0290 + 0.0042 * k / 11, -0.2200 - k * 0.0130), 0.0010) for k in range(12)]
    ba = round_z("barrel", st, [(-0.5400, 0.0080), (-0.3000, 0.0086)], B, 30, bevel=0.0004)
    gasb = slab("gas", st, [(-0.4260, bore - 0.0110), (-0.4020, bore - 0.0110), (-0.4020, bore + 0.0200), (-0.4260, bore + 0.0160)], -0.0100, 0.0100, 0.0022)
    hid = cage(-0.5820, -0.5340, bore, 0.0110, 0.0044, 6)
    # The handle, a rail along it, and a ring and a post on that.
    line = 0.1340
    legs = slab("carry", po, [(0.0640, bore + 0.0210), (0.0640, 0.1080), (0.0560, 0.1180), (-0.1900, 0.1180), (-0.1980, 0.1080), (-0.1960, bore + 0.0180), (-0.1700, bore + 0.0220), (-0.1620, 0.0960), (-0.1540, 0.1000), (0.0120, 0.1000), (0.0220, 0.0960), (0.0300, bore + 0.0230)], -0.0105, 0.0105, 0.0030, 3)
    top = rail("top", "anodised", -0.1800, 0.0540, 0.1235)
    # Charging handle: folds out either way, under the handle.
    handle = [box("c", st, (-0.0060, 0.0760, -0.1180), (0.0060, 0.0830, -0.1060), 0.0014), box("t", "polymer", (-0.0300, 0.0765, -0.1180), (0.0300, 0.0825, -0.1080), 0.0020)]
    chans = box("ch", st, (-0.0075, bore + 0.0230, -0.1500), (0.0075, bore + 0.0290, 0.0300), 0.0008)
    sel = [pin("sel", st, *sorted((s * 0.0142, s * 0.0172)), bore - 0.0300, -0.0080, 0.0058, 18, 0.0006) for s in (-1, 1)] + [box("lev", st, *sorted_box((s * 0.0166, bore - 0.0325, -0.0270), (s * 0.0186, bore - 0.0275, -0.0060)), 0.0010) for s in (-1, 1)]
    pins = [pin("pin", st, *sorted((s * 0.0142, s * 0.0158)), y, z, 0.0034, 16, 0.0005) for s in (-1, 1) for y, z in ((bore - 0.0280, 0.0440), (bore - 0.0300, -0.0420), (bore - 0.0290, -0.1770))]
    # The stock: a frame you can see through.
    hinge = [box("h", po, (-0.0150, bore - 0.0360, 0.0660), (0.0150, bore + 0.0200, 0.0820), 0.0030), pin("hp", st, -0.0165, -0.0110, bore - 0.0080, 0.0740, 0.0042, 16)]
    butt = slab("butt", po, [(0.0800, bore + 0.0180), (0.2560, bore + 0.0220), (0.2680, bore + 0.0140), (0.2700, bore - 0.0940), (0.2600, bore - 0.1000), (0.2320, bore - 0.0980), (0.0800, bore - 0.0360)], -0.0150, 0.0150, 0.0045, 3)
    butt = cut(butt, slab("hole", "hole", [(0.1000, bore + 0.0020), (0.2360, bore + 0.0020), (0.2420, bore - 0.0060), (0.2420, bore - 0.0760), (0.2340, bore - 0.0800), (0.1000, bore - 0.0260)], -0.03, 0.03))
    pad = slab("pad", "rubber", [(0.2670, bore + 0.0150), (0.2800, bore + 0.0110), (0.2820, bore - 0.0900), (0.2680, bore - 0.0960)], -0.0155, 0.0155, 0.0035, 3)
    prs = [box("r", "rubber", (-0.0140, bore - 0.0820 + k * 0.0092, 0.2802), (0.0140, bore - 0.0780 + k * 0.0092, 0.2832), 0.0008) for k in range(10)]
    words = [letters("KAL 5.56x45", -1, 0.0145, bore - 0.0360, -0.1500, 0.0036), letters("84-10 7731", -1, 0.0145, bore - 0.0430, -0.1500, 0.0030)]
    part("body", up, low, guard, legs, top, chans, *sel, *pins, *words)
    part("grip/g36", *grip)
    part("guard/g36", hg, *ribs)
    part("barrel", ba, gasb)
    part("muzzle/g36", hid)
    part("stock/g36", *hinge, butt, pad, *prs)
    part("trigger", trigger(bore - 0.0460, -0.0470))
    part("Shutter_g36", bolt)
    part("handle/g36", *handle)
    part("Magazine_g36", *mag_shape("mag", "green", (bore - 0.020, -0.1250), 0.170, 0.0232, 0.0640, 0.0330, 3, 0.004), rounds(bore - 0.0180, -0.1250))
    part("front/flip", *flip_sights(0.1235, line + 0.0140, 0.0400, -0.1660))


def ax():
    """A long-range bolt gun in an alloy chassis."""
    bore, t, bl, st = 0.0520, "green", "anodised", "phosphate"
    B = (0, bore)
    line = 0.0870
    act = round_z("action", st, [(-0.2300, 0.0175), (0.0500, 0.0175)], B, 40, bevel=0.0012)
    act = cut(act, box("port", "hole", (0.0010, bore - 0.0020, -0.1700), (0.04, bore + 0.0140, -0.0820)))
    foot = box("foot", st, (-0.0100, bore + 0.0140, -0.2200), (0.0100, bore + 0.0280, 0.0400), 0.0010)
    top = rail("top", bl, -0.2250, 0.0450, line)
    chassis = slab("chassis", t, [(-0.2500, bore - 0.0100), (0.0560, bore - 0.0100), (0.0560, bore - 0.0420), (0.0260, bore - 0.0500), (-0.0680, bore - 0.0500), (-0.0800, bore - 0.0540), (-0.0820, bore - 0.0700), (-0.1840, bore - 0.0700), (-0.1960, bore - 0.0420), (-0.2500, bore - 0.0380)], -0.0170, 0.0170, 0.0026, 3)
    chassis = cut(chassis, box("mouth", "hole", (-0.0120, bore - 0.12, -0.1760), (0.0120, bore - 0.045, -0.0900)))
    fore = loft("fore", t, [[(0.0205 * math.cos(math.radians(22.5 + 45 * i)) * 1.06, bore + 0.0225 * math.sin(math.radians(22.5 + 45 * i)) * 1.08, z) for i in range(8)] for z in (-0.2480, -0.5600)], bevel=0.0016)
    fore = cut(fore, round_z("in", "hole", [(-0.60, 0.0170), (-0.24, 0.0170)], B, 32))
    fore = slots_z(fore, bore, -0.5500, -0.2600, 7, 0.0120, 0.04, 0.0090)
    topf = rail("topf", bl, -0.5580, -0.2300, line)
    footf = box("footf", bl, (-0.0095, bore + 0.0215, -0.5560), (0.0095, bore + 0.0270, -0.2320), 0.0010)
    pod = [box("pm", bl, (-0.0130, bore - 0.0390, -0.5450), (0.0130, bore - 0.0230, -0.5150), 0.0020)]
    for s in (-1, 1):
        pod += [rod("leg", bl, [(s * 0.0150, bore - 0.0320, -0.5300), (s * 0.0170, bore - 0.0360, -0.3600)], 0.0058, 16), rod("leg2", "bright", [(s * 0.0170, bore - 0.0360, -0.3620), (s * 0.0176, bore - 0.0372, -0.3150)], 0.0040, 14), rod("shoe", "rubber", [(s * 0.0176, bore - 0.0372, -0.3180), (s * 0.0178, bore - 0.0376, -0.2960)], 0.0068, 16)]
    ba = round_z("barrel", st, [(-0.8000, 0.0112), (-0.5000, 0.0126), (-0.2200, 0.0155)], B, 36, bevel=0.0005)
    ba = cut(ba, *[turn(box("fl", "hole", (0.0108, bore - 0.0018, -0.7600), (0.03, bore + 0.0018, -0.5700)), (0, 0, 1), 60 * k + 30, (0, bore, 0)) for k in range(6)])
    br = round_z("brake", st, [(-0.8600, 0.0150), (-0.7980, 0.0150), (-0.7920, 0.0125)], B, 36, bevel=0.0012)
    br = cut(br, round_z("in", "hole", [(-0.87, 0.0056), (-0.80, 0.0056)], B, 24), *[box("v", "hole", (-0.03, bore - 0.0065, z - 0.0055), (0.03, bore + 0.0065, z + 0.0055)) for z in (-0.8440, -0.8240)])
    grip = held_grip("polymer", (bore - 0.0480, 0.0020), 0.0980, 0.0280, 0.0225, 0.0130)
    guard = ring_guard(t, -0.0820, -0.0190, bore - 0.0490, bore - 0.0810, 0.0055, 0.0044)
    # The stock: a spine, a cheek piece and pad that both adjust.
    hinge = [box("h", bl, (-0.0160, bore - 0.0420, 0.0540), (0.0160, bore + 0.0120, 0.0700), 0.0026), pin("hp", st, -0.0175, -0.0120, bore - 0.0150, 0.0620, 0.0045, 16)]
    butt = slab("butt", t, [(0.0700, bore + 0.0060), (0.2500, bore + 0.0060), (0.2580, bore - 0.0020), (0.2580, bore - 0.1000), (0.2480, bore - 0.1060), (0.2160, bore - 0.1040), (0.2000, bore - 0.0640), (0.0700, bore - 0.0400)], -0.0145, 0.0145, 0.0040, 3)
    butt = cut(butt, slab("hole", "hole", [(0.0920, bore - 0.0120), (0.1900, bore - 0.0120), (0.2000, bore - 0.0220), (0.2000, bore - 0.0460), (0.0920, bore - 0.0280)], -0.03, 0.03))
    cheek = loft("cheek", "polymer", [oval(z, 0.0175, 0.0110, 0.0100, bore + 0.0230, 0.55) for z in (0.2200, 0.0900)], bevel=0.0030, limit=50)
    posts = [rod("cp", "bright", [(0, bore + 0.0040, z), (0, bore + 0.0180, z)], 0.0036, 12) for z in (0.1200, 0.1900)]
    pad = slab("pad", "rubber", [(0.2620, bore + 0.0080), (0.2780, bore + 0.0040), (0.2800, bore - 0.0960), (0.2640, bore - 0.1020)], -0.0165, 0.0165, 0.0035, 3)
    ribs = [box("r", "rubber", (-0.0150, bore - 0.0880 + k * 0.0092, 0.2780), (0.0150, bore - 0.0840 + k * 0.0092, 0.2812), 0.0008) for k in range(10)]
    bolts = [screw(st, s * 0.0170, y, z, 0.0036, s) for s in (-1, 1) for y, z in ((bore - 0.0230, 0.0300), (bore - 0.0250, -0.2200), (bore - 0.0350, -0.0300), (bore - 0.0250, -0.2360))]
    safe = [pin("safe", st, 0.0170, 0.0195, bore - 0.0060, 0.0300, 0.0048, 16, 0.0006)]
    # The bolt: fluted, a long arm and a ball.
    b = round_z("bolt", "bright", [(-0.1720, 0.0108), (0.0720, 0.0108)], B, 32, bevel=0.0008)
    b = cut(b, *[turn(box("fl", "hole", (0.0092, bore - 0.0014, -0.1600), (0.02, bore + 0.0014, -0.0100)), (0, 0, 1), 60 * k, (0, bore, 0)) for k in range(6)])
    cap = round_z("cap", st, [(0.0480, 0.0140), (0.0860, 0.0130)], B, 30, bevel=0.0016)
    arm = rod("arm", "bright", bend([(0.0080, bore - 0.0020, 0.0420), (0.0220, bore - 0.0080, 0.0430), (0.0420, bore - 0.0220, 0.0480)], 5), 0.0046, 14)
    knob = rod("knob", "polymer", [(0.0400, bore - 0.0206, 0.0475), (0.0600, bore - 0.0346, 0.0525)], 0.0092, 20)
    words = [letters("7.62x51 MATCH", -1, 0.0170, bore - 0.0260, -0.1700, 0.0036), letters("M 12 0095", -1, 0.0170, bore - 0.0330, -0.1700, 0.0030)]
    part("body", act, foot, top, chassis, guard, *bolts, *safe, *words)
    part("grip/ax", *grip)
    part("fore", fore, topf, footf)
    part("bipod", *pod)
    part("barrel", ba)
    part("muzzle/ax", br)
    part("stock/ax", *hinge, butt, cheek, *posts, pad, *ribs)
    part("trigger", trigger(bore - 0.0490, -0.0470))
    part("Shutter_ax", b, cap, arm, knob)
    part("Magazine_ax", *mag_shape("mag", st, (bore - 0.014, -0.1330), 0.108, 0.0228, 0.0800, 0.0000, 0, 0.004), rounds(bore - 0.0120, -0.1330, 0.0060, 0.066, 0.003))
    part("front/flip", *flip_sights(line, 0.1200, 0.0350, -0.5450))


for make in (p17, scar, vector, g36, ax):
    if ONLY and make.__name__ not in ONLY:
        continue
    clear()
    make()
    bake(1024 if DRAFT else 2048, 2 if DRAFT else 6)
    save(os.path.join(OUT, make.__name__ + ".glb"))
