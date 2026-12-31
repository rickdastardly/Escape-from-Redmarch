"""More parts for the guns, modelled from scratch the same way as tools/build_attachments.py (whose
building blocks these are): muzzles, foregrips, handguards, pistol grips, stocks, sights, lights.

    blender -b --python tools/build_mods.py -- assets/guns/mods.glb [preview.png] [only,these]

One node per part, "part/<ItemId>", with its origin where build_attachments.py puts that kind's.
Handguards for the AR family have theirs on the bore at the front of the receiver; the ones for the
late Russian guns, and all the pistol grips, sit in the gun's own grip space. Stocks have theirs on
the bore (AR), or a hand's width over the grip (Russian), at the back of the receiver.
"""
import os

SRC = open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "build_attachments.py")).read()
exec(compile(SRC[: SRC.index("# ---- the parts ---")], "blocks", "exec"))
ONLY = set(args[2].split(",")) if len(args) > 2 else None
if PREVIEW and PREVIEW.endswith("/-"):
    PREVIEW = None

FINISH.update({
    "wood": ((0.20, 0.085, 0.030), 0.46, 0.0, (0.30, 0.155, 0.070), 0.5),
    "sand": ((0.34, 0.27, 0.175), 0.62, 0.05, (0.44, 0.39, 0.31), 0.45),
    "green": ((0.085, 0.100, 0.058), 0.64, 0.0, (0.15, 0.17, 0.11), 0.45),
    "grey": ((0.115, 0.118, 0.122), 0.55, 0.15, (0.26, 0.26, 0.27), 0.5),
})


def ring(r, n, a0=0.0):
    return [(math.cos(math.tau * i / n + a0) * r, math.sin(math.tau * i / n + a0) * r) for i in range(n)]


def loft(rows, mat, seg=36, square=2.6):
    """A shape through oval sections: (y, z, half its depth along the gun, half its width, how far
    it leans back in radians)."""
    vs, fs = [], []
    for y, z, deep, wide, lean in rows:
        for i in range(seg):
            a = math.tau * i / seg
            c, s = math.cos(a), math.sin(a)
            u = math.copysign(abs(c) ** (2 / square), c) * deep
            x = math.copysign(abs(s) ** (2 / square), s) * wide
            vs.append((x, y + u * math.cos(lean), z + u * math.sin(lean)))
    n = len(rows)
    for r in range(n - 1):
        for i in range(seg):
            j = (i + 1) % seg
            fs.append((r * seg + i, r * seg + j, (r + 1) * seg + j, (r + 1) * seg + i))
    fs += [tuple(range(seg)), tuple(range((n - 1) * seg, n * seg))]
    return finish(mesh("loft", vs, fs), mat, 0.0012, 2)


def bore(y, r, back=0.012):
    return lathe([(y - back, 0), (y - back, r), (y + 0.0004, r * 0.92), (y + 0.0004, 0.0)], "bore", 32)


def tube(outer, r, y0, y1, mat, seg=56):
    """`outer` as (y, radius), open at both ends, `r` inside."""
    return lathe([(y0, r)] + outer + [(y1, r), (y0, r)], mat, seg, bevel=0.0004)


def knurl(r, y0, y1, n, mat="steel", z=0.0):
    out = []
    for i in range(n):
        a = math.tau * i / n
        out.append(box((0.0016, y1 - y0, 0.0012), (r * math.cos(a), (y0 + y1) / 2, z + r * math.sin(a)), mat, 0.0003, (0, -a, 0)))
    return out


# ---- muzzles ---------------------------------------------------------------------------------
def thread_cap():
    return [lathe([(-0.002, 0.0062), (-0.002, 0.0098), (0.016, 0.0098), (0.018, 0.0085), (0.018, 0.0052), (0.0, 0.0052)], "parkerised", 48, bevel=0.0004), bore(0.018, 0.0052)] + knurl(0.0098, 0.002, 0.012, 24, "parkerised")


def booster():
    """A fat cone, for barrels too short to work their own action."""
    o = lathe([(-0.004, 0.0095), (-0.004, 0.0135), (0.010, 0.0135), (0.012, 0.0165), (0.046, 0.0165), (0.050, 0.0150), (0.053, 0.0125), (0.078, 0.0172), (0.080, 0.0168), (0.056, 0.0080), (0.030, 0.0060), (0.0, 0.0060)], "steel", 60, bevel=0.0004)
    cut(o, *[rod(0.0026, (0.013 * c, 0.049, 0.013 * s), (0.022 * c, 0.049, 0.022 * s), "steel", 14, 0) for c, s in ring(1, 4, 0.785)])
    return [o, bore(0.056, 0.0066)] + knurl(0.0136, 0.0, 0.008, 28)


def radial_brake():
    o = lathe([(-0.004, 0.0065), (-0.004, 0.0112), (0.012, 0.0112), (0.014, 0.0138), (0.060, 0.0138), (0.062, 0.0125), (0.062, 0.0050), (0.0, 0.0050)], "steel", 60, bevel=0.0005)
    holes = []
    for k, y in enumerate((0.022, 0.032, 0.042, 0.052)):
        for c, s in ring(1, 8, 0.39 * (k % 2)):
            if s > -0.8:
                holes.append(rod(0.0026, (0.004 * c, y, 0.004 * s), (0.02 * c, y + 0.001, 0.02 * s), "steel", 14, 0))
    cut(o, *holes)
    return [o, bore(0.062, 0.0050)]


def chamber_brake():
    """Three deep chambers one behind the other, flat along the sides."""
    o = lathe([(-0.004, 0.0095), (-0.004, 0.0150), (0.016, 0.0150), (0.018, 0.0168), (0.086, 0.0168), (0.090, 0.0145), (0.090, 0.0058), (0.0, 0.0058)], "parkerised", 60, bevel=0.0006)
    cut(o, *[box((0.06, 0.0125, 0.0155), (0, y, 0.001), "steel", 0.0) for y in (0.031, 0.050, 0.069)], *[box((0.02, 0.2, 0.05), (sx * 0.0245, 0.05, 0), "steel", 0.0) for sx in (-1, 1)], *[rod(0.0017, (sx * 0.004, y, 0.005), (sx * 0.009, y, 0.022), "steel", 14, 0) for y in (0.0405, 0.0595) for sx in (-1, 1)])
    return [o, bore(0.090, 0.0058)]


def wedge_comp():
    """Cut off at a slant, with the gas thrown up and to one side."""
    o = lathe([(-0.004, 0.0095), (-0.004, 0.0132), (0.050, 0.0132), (0.052, 0.0122), (0.052, 0.0060), (0.0, 0.0060)], "steel", 56, bevel=0.0005)
    cut(o, box((0.05, 0.06, 0.03), (0, 0.060, 0.0165), "steel", 0.0, (-0.55, 0, 0)), box((0.05, 0.007, 0.012), (0.004, 0.020, 0.012), "steel", 0.0))
    return [o, bore(0.034, 0.0060)] + knurl(0.0133, 0.0, 0.006, 24)


def tooth_brake():
    o = lathe([(-0.004, 0.0062), (-0.004, 0.0112), (0.010, 0.0112), (0.012, 0.0130), (0.064, 0.0130), (0.064, 0.0090), (0.050, 0.0050), (0.0, 0.0050)], "steel", 56, bevel=0.0005)
    cut(o, *[box((0.05, 0.010, 0.0042), (0, y, 0.0), "steel", 0.0, (0, 0.0, 0)) for y in (0.021, 0.035)], *[box((0.0052, 0.013, 0.05), (0, 0.064, 0), "steel", 0.0, (0, a, 0)) for a in (0, math.pi / 3, -math.pi / 3)])
    return [o, bore(0.051, 0.0050)]


def tri_hider():
    o = lathe([(-0.004, 0.0062), (-0.004, 0.0108), (0.016, 0.0108), (0.020, 0.0100), (0.068, 0.0112), (0.070, 0.0106), (0.070, 0.0072), (0.026, 0.0052), (0.0, 0.0052)], "steel", 54, bevel=0.0004)
    cut(o, *[box((0.0046, 0.060, 0.02), (0.011 * math.sin(a), 0.056, 0.011 * math.cos(a)), "steel", 0.0, (0, a, 0)) for a in (0.0, math.tau / 3, -math.tau / 3)])
    return [o, bore(0.026, 0.0052)]


def cone_hider():
    o = lathe([(-0.004, 0.0095), (-0.004, 0.0130), (0.018, 0.0130), (0.022, 0.0112), (0.074, 0.0170), (0.076, 0.0165), (0.074, 0.0150), (0.030, 0.0068), (0.0, 0.0060)], "parkerised", 60, bevel=0.0004)
    cut(o, *[box((0.0044, 0.030, 0.03), (0.018 * math.sin(a), 0.048, 0.018 * math.cos(a)), "steel", 0.0, (0, a, 0)) for a in [math.tau * i / 5 for i in range(5)]])
    return [o, bore(0.031, 0.0068)]


def stub_suppressor():
    o = lathe([(-0.004, 0.0095), (-0.004, 0.0165), (0.016, 0.0165), (0.018, 0.0205), (0.100, 0.0205), (0.104, 0.0190), (0.104, 0.0052), (0.0, 0.0052)], "sand", 64, bevel=0.0006)
    cut(o, *[rod(0.0030, (0.0225 * c, 0.028, 0.0225 * s), (0.0225 * c, 0.092, 0.0225 * s), "sand", 16, 0) for c, s in ring(1, 12)])
    return [o, bore(0.104, 0.0052)] + knurl(0.0166, 0.0, 0.012, 30)


def flow_suppressor():
    """The gas goes out of the front of this one: a ring of holes round the bore."""
    o = lathe([(-0.004, 0.0095), (-0.004, 0.0158), (0.022, 0.0158), (0.026, 0.0190), (0.150, 0.0190), (0.156, 0.0178), (0.156, 0.0054), (0.0, 0.0054)], "grey", 64, bevel=0.0006)
    cut(o, *[rod(0.0026, (0.0122 * c, 0.146, 0.0122 * s), (0.0122 * c, 0.170, 0.0122 * s), "grey", 14, 0) for c, s in ring(1, 9)])
    out = [o, bore(0.156, 0.0054)]
    for y in (0.034, 0.142):
        out.append(lathe([(y - 0.003, 0.0188), (y - 0.002, 0.0198), (y + 0.002, 0.0198), (y + 0.003, 0.0188)], "parkerised", 64))
    return out


def hex_suppressor():
    o = lathe([(0.016, 0.0225), (0.186, 0.0225), (0.192, 0.0200), (0.192, 0.0062), (0.016, 0.0062), (0.016, 0.0225)], "green", 6, bevel=0.0018)
    out = [o, lathe([(-0.004, 0.0095), (-0.004, 0.0142), (0.017, 0.0142), (0.017, 0.0)], "steel", 48, bevel=0.0005), bore(0.192, 0.0062)]
    cut(o, *[box((0.004, 0.012, 0.030), (0.0205 * math.cos(a), y, 0.0205 * math.sin(a)), "green", 0.0, (0, -a, 0)) for a in [math.tau * (i + 0.5) / 6 for i in range(6)] for y in (0.05, 0.078, 0.106, 0.134, 0.162)])
    return out + knurl(0.0143, 0.0, 0.011, 26)


def offset_suppressor():
    """Hung low, so the pistol's own sights still show over the top."""
    o = prism([(-0.0165, -0.034), (0.0165, -0.034), (0.0175, -0.030), (0.0175, 0.006), (0.0120, 0.0122), (-0.0120, 0.0122), (-0.0175, 0.006), (-0.0175, -0.030)], "y", 0.010, 0.176, "anodised", 0.0026)
    out = [o, lathe([(-0.003, 0.006), (-0.003, 0.0102), (0.011, 0.0102), (0.011, 0.0)], "steel", 40, bevel=0.0004), bore(0.176, 0.0062)]
    cut(o, *[box((0.05, 0.0022, 0.004), (0, y, -0.034), "anodised", 0.0) for y in (0.03, 0.05, 0.07, 0.09, 0.11, 0.13, 0.15)])
    return out + [hexbolt((s * 0.0170, y, -0.024), (s, 0, 0), r=0.0026, h=0.0010) for s in (-1, 1) for y in (0.020, 0.166)]


def pistol_stub():
    o = lathe([(-0.003, 0.0062), (-0.003, 0.0108), (0.008, 0.0108), (0.010, 0.0160), (0.080, 0.0160), (0.083, 0.0148), (0.083, 0.0062), (0.0, 0.0062)], "anodised", 56, bevel=0.0005)
    cut(o, *[box((0.05, 0.0030, 0.0030), (0, y, sz * 0.0165), "anodised", 0.0) for y in (0.024, 0.036, 0.048, 0.060, 0.070) for sz in (-1, 1)])
    return [o, bore(0.083, 0.0062)]


def pistol_comp():
    o = prism([(-0.0115, -0.0140), (0.0115, -0.0140), (0.0125, -0.0100), (0.0125, 0.0085), (0.0095, 0.0130), (-0.0095, 0.0130), (-0.0125, 0.0085), (-0.0125, -0.0100)], "y", 0.001, 0.040, "anodised", 0.0012)
    cut(o, *[box((0.012, 0.0070, 0.02), (0, y, 0.013), "anodised", 0.0) for y in (0.014, 0.027)], rod(0.0060, (0, -0.01, 0), (0, 0.06, 0), "anodised", 28, 0))
    return [o, lathe([(-0.002, 0.0060), (-0.002, 0.0074), (0.010, 0.0074), (0.010, 0.0060)], "steel", 32)] + [hexbolt((s * 0.0122, 0.033, -0.006), (s, 0, 0), r=0.0022, h=0.0008) for s in (-1, 1)]


def duck_choke():
    """Squeezed flat at the end, so the shot goes out wide and not high."""
    rows = [(0.0, 0.0148, 0.0148), (0.022, 0.0148, 0.0148), (0.048, 0.0200, 0.0120), (0.066, 0.0245, 0.0098)]
    vs, fs, n = [], [], 40
    for inner in (0, 1):
        for y, w, h in rows:
            for i in range(n):
                a = math.tau * i / n
                vs.append(((w - 0.003 * inner) * math.cos(a), y, (h - 0.003 * inner) * math.sin(a)))
    R = len(rows)
    for s in (0, 1):
        for r in range(R - 1):
            for i in range(n):
                j, b = (i + 1) % n, s * R * n + r * n
                fs.append((b + i, b + j, b + n + j, b + n + i))
    for r in (0, R - 1):
        for i in range(n):
            j = (i + 1) % n
            fs.append((r * n + i, r * n + j, R * n + r * n + j, R * n + r * n + i))
    return [finish(mesh("duck", vs, fs), "steel", 0.0005, 2), lathe([(-0.012, 0.0110), (-0.012, 0.0150), (0.004, 0.0150)], "steel", 48)] + knurl(0.0149, -0.008, 0.012, 30)


def breach_brake():
    o = lathe([(-0.012, 0.0110), (-0.012, 0.0150), (0.012, 0.0150), (0.015, 0.0172), (0.080, 0.0172), (0.080, 0.0128), (0.0, 0.0098)], "parkerised", 60, bevel=0.0006)
    cut(o, *[box((0.06, 0.0100, 0.0120), (0, y, 0.002), "steel", 0.0) for y in (0.028, 0.046)], *[box((0.0070, 0.020, 0.06), (0, 0.082, 0), "steel", 0.0, (0, a, 0)) for a in (0, math.pi / 4, math.pi / 2, -math.pi / 4)])
    return [o, bore(0.050, 0.0100)]


def shot_suppressor():
    o = prism([(-0.0235, -0.046), (0.0235, -0.046), (0.0250, -0.041), (0.0250, 0.010), (0.0165, 0.0185), (-0.0165, 0.0185), (-0.0250, 0.010), (-0.0250, -0.041)], "y", 0.008, 0.248, "anodised", 0.0035)
    cut(o, *[box((0.0030, 0.028, 0.030), (s * 0.0258, y, -0.016), "anodised", 0.0) for s in (-1, 1) for y in (0.040, 0.084, 0.128, 0.172, 0.216)])
    return [o, lathe([(-0.012, 0.0110), (-0.012, 0.0155), (0.010, 0.0155), (0.010, 0.0)], "steel", 48, bevel=0.0005), bore(0.248, 0.0100)] + [hexbolt((s * 0.018, 0.2478, z), (0, 1, 0), r=0.0024, h=0.0012) for s in (-1, 1) for z in (-0.040, 0.008)]


# ---- under the handguard -------------------------------------------------------------------------
def shoe(y0=-0.022, y1=0.022, mat="polymer"):
    return [box((0.0235, y1 - y0, 0.0070), (0, (y0 + y1) / 2, 0.0002), mat, 0.0014), hexbolt((0.0114, (y0 + y1) / 2, 0.0002), (1, 0, 0), r=0.0030, h=0.0018)]


def angled_grip(mat="polymer"):
    """A long wedge, its back edge against the heel of the hand, with a hole behind it."""
    top = prism([(0.056, 0.0), (-0.050, 0.0), (-0.050, -0.0075), (0.056, -0.0060)], "x", -0.0120, 0.0120, mat, 0.0024)
    wedge = prism([(0.030, -0.0050), (0.006, -0.0050), (-0.030, -0.0290), (-0.038, -0.0400), (-0.030, -0.0435), (-0.020, -0.0405)], "x", -0.0115, 0.0115, mat, 0.0032)
    heel = prism([(-0.036, -0.0050), (-0.050, -0.0050), (-0.0405, -0.0390), (-0.0310, -0.0400)], "x", -0.0115, 0.0115, mat, 0.0028)
    return [top, wedge, heel] + shoe(-0.050, 0.052, mat) + [box((0.0212, 0.0018, 0.0022), (0, -0.0105 + i * 0.0072, -0.0345 + i * 0.0051), "rubber", 0.0005, (0.62, 0, 0)) for i in range(4)]


def upright(rows, mat, grooves=(), square=2.4):
    return [loft(rows, mat, 40, square)] + shoe(mat=mat) + [lathe([(-0.0011, r - 0.0004), (-0.0008, r + 0.0007), (0.0008, r + 0.0007), (0.0011, r - 0.0004)], "rubber", 36) for r in ()]


def turned(z, o):
    """Something turned about the barrel, stood on end."""
    o.data.transform(Matrix.Translation((0, 0, z)) @ Matrix.Rotation(-math.pi / 2, 4, "X"))
    return o


def ridge_grip():
    p = [(0.0, 0.0), (0.0, 0.0150), (0.004, 0.0158)]
    for i in range(9):
        z = 0.008 + i * 0.0088
        p += [(z, 0.0140), (z + 0.0032, 0.0140), (z + 0.0044, 0.0156), (z + 0.0072, 0.0156)]
    p += [(0.090, 0.0150), (0.093, 0.0130), (0.093, 0.0)]
    return [turned(0.0, lathe(p, "polymer", 44, bevel=0.0004))] + shoe()


def knob_grip():
    return [turned(0.0, lathe([(0.0, 0.0), (0.0, 0.0125), (0.010, 0.0110), (0.020, 0.0125), (0.032, 0.0185), (0.043, 0.0200), (0.053, 0.0180), (0.060, 0.0120), (0.062, 0.0)], "polymer", 48, bevel=0.0004))] + shoe(-0.018, 0.018) + [turned(0.0, lathe([(z, 0.0180), (z + 0.0012, 0.0208), (z + 0.0024, 0.0180)], "rubber", 48)) for z in (0.0365, 0.0425, 0.0485)]


def skeleton_fore():
    o = prism([(0.020, 0.0), (-0.020, 0.0), (-0.0165, -0.010), (-0.0150, -0.072), (-0.0110, -0.078), (0.0080, -0.078), (0.0125, -0.072), (0.0150, -0.012)], "x", -0.0125, 0.0125, "grey", 0.0036)
    cut(o, *[box((0.05, 0.0150, 0.0120), (0, -0.0015, z), "grey", 0.0) for z in (-0.021, -0.038, -0.055)])
    return [o] + shoe(mat="grey")


def pod_grip(open_=False):
    p = [(0.0, 0.0), (0.0, 0.0155), (0.070, 0.0148), (0.072, 0.0165), (0.092, 0.0165), (0.095, 0.0145), (0.095, 0.0)]
    out = [turned(0.0, lathe(p, "polymer", 44, bevel=0.0005))] + shoe()
    for s in (-1, 1):
        out.append(box((0.0052, 0.0085, 0.060), (s * 0.0150, 0.0, -0.040), "anodised", 0.0012))
        out.append(box((0.0060, 0.0140, 0.0080), (s * 0.0155, 0.0, -0.092), "rubber", 0.0016))
    return out + [rod(0.0040, (0, 0.0145, -0.078), (0, 0.0185, -0.078), "steel", 24)]


def panel_grip():
    o = prism([(0.030, 0.0), (-0.034, 0.0), (-0.034, -0.0080), (-0.012, -0.0120), (-0.006, -0.0230), (0.004, -0.0230), (0.008, -0.0120), (0.030, -0.0070)], "x", -0.0125, 0.0125, "sand", 0.0030)
    return [o] + shoe(-0.030, 0.028, "sand")


def flared_grip():
    return upright([(0.0, 0.0, 0.0195, 0.0150, 0), (0.0, -0.010, 0.0160, 0.0140, 0), (0.0015, -0.028, 0.0150, 0.0135, 0), (0.0015, -0.046, 0.0165, 0.0145, 0), (0.0, -0.064, 0.0155, 0.0138, 0), (-0.0015, -0.080, 0.0185, 0.0155, 0), (-0.002, -0.088, 0.0180, 0.0150, 0)], "green")


# ---- handguards ----------------------------------------------------------------------------------
def slotted(y0, y1, r, sides, mat, slot_, pitch, rows, wall=0.0028, top=True, squash=1.0):
    """A long tube with rows of slots at the given angles (from straight up), and a rail along the top."""
    a0 = math.pi / 2 - math.pi / sides
    o = lathe([(y0, r - wall), (y0, r), (y1, r), (y1, r - wall), (y0, r - wall)], mat, sides, bevel=0.0010 if sides < 20 else 0.0005)
    o.data.transform(Matrix.Scale(squash, 4, (1, 0, 0)) @ Matrix.Rotation(a0, 4, "Y"))
    n = int((y1 - y0 - 0.020) / pitch)
    at = [(y0 + y1) / 2 + (i - (n - 1) / 2) * pitch for i in range(n)]
    tools = []
    for a in rows:
        for y in at:
            b = box((slot_[1], slot_[0], 0.02), (0, 0, 0), mat, 0.0)
            b.data.transform(Matrix.Rotation(a, 4, "Y") @ Matrix.Translation((0, y, r)))
            tools.append(b)
    cut(o, *tools)
    return [o] + (rail(y0 + 0.001, y1 - 0.001, r + 0.0052, mat) if top else [])


def nut(y=0.004, r=0.0195):
    return [lathe([(y, 0.012), (y, r), (y + 0.012, r), (y + 0.012, 0.012)], "steel", 48, bevel=0.0005)]


def ring_mount(y0, y1):
    return lathe([(y0, 0.0105), (y0, 0.0215), (y1, 0.0215), (y1, 0.0105)], "bore", 40)


def light_guard():
    d = math.radians
    return slotted(0.004, 0.258, 0.0225, 8, "anodised", (0.030, 0.0070), 0.038, [d(a) for a in (45, 90, 135, 180, 225, 270, 315)]) + [ring_mount(0.010, 0.014)]


def shell_guard():
    """Two halves of ribbed plastic."""
    rows = [(0.004, 0.0265), (0.020, 0.0262), (0.150, 0.0230), (0.212, 0.0218), (0.216, 0.0205)]
    o = lathe([(0.004, 0.0140)] + rows + [(0.216, 0.0120)], "polymer", 48, bevel=0.0008)
    cut(o, *[box((0.012, 0.0100, 0.004), (0, y, 0.0255 - (y - 0.02) * 0.024), "polymer", 0.0) for y in [0.045 + i * 0.020 for i in range(8)]])
    ribs = [lathe([(y - 0.0022, 0.0205), (y - 0.0012, 0.0273 - (y - 0.004) * 0.0265), (y + 0.0012, 0.0273 - (y - 0.004) * 0.0265), (y + 0.0022, 0.0205)], "polymer", 48) for y in [0.030 + i * 0.0145 for i in range(12)]]
    return [o] + ribs + [lathe([(0.213, 0.011), (0.213, 0.0232), (0.219, 0.0232), (0.219, 0.011)], "steel", 48, bevel=0.0006)]


def hex_guard():
    d = math.radians
    return slotted(0.004, 0.240, 0.0240, 6, "green", (0.0135, 0.0115), 0.0190, [d(a) for a in (60, 120, 180, 240, 300)]) + [ring_mount(0.010, 0.014)]


def tan_guard():
    d = math.radians
    o = slotted(0.004, 0.226, 0.0215, 40, "sand", (0.016, 0.0070), 0.0240, [d(a) for a in (45, 135, 225, 315)])
    for a in (90, 180, 270):
        for t in rail(0.012, 0.218, 0.0262, "sand"):
            t.data.transform(Matrix.Rotation(d(a), 4, "Y"))
            o.append(t)
    return o + [ring_mount(0.010, 0.014)]


# For the late Russian guns, in grip space: it runs from 0.214 to 0.383 ahead of the grip, about the
# barrel at 0.035 up, and the gas tube stays as it is over the top.
def ak_shell(mat, y0=0.2135, y1=0.3845):
    """The lower half of one, hollow, flat along the top where it meets the gas tube."""
    out = [(-0.0205, 0.0480), (-0.0215, 0.0300), (-0.0205, 0.0100), (-0.0150, 0.0010), (-0.0080, -0.0020), (0.0080, -0.0020), (0.0150, 0.0010), (0.0205, 0.0100), (0.0215, 0.0300), (0.0205, 0.0480)]
    inn = [(x * 0.80, z if z > 0.04 else 0.0048 + (z + 0.002) * 0.92) for x, z in out]
    return prism(out + inn[::-1], "y", y0, y1, mat, 0.0010)


def ak_rail_guard():
    o = ak_shell("anodised")
    cut(o, *[box((0.06, 0.020, 0.0080), (0, y, 0.036), "anodised", 0.0) for y in (0.245, 0.273, 0.327, 0.355)])
    out = [o]
    out += [t for t in rail(0.222, 0.378, 0.0)]
    for t in out[1:]:
        t.data.transform(Matrix.Translation((0, 0, -0.0040)) @ Matrix.Rotation(math.pi, 4, "Y"))
    for s in (-1, 1):
        for t in rail(0.236, 0.366, 0.0252, x=0.0):
            t.data.transform(Matrix.Translation((0, 0, 0.0190)) @ Matrix.Rotation(s * math.pi / 2, 4, "Y"))
            out.append(t)
    return out


def ak_slot_guard():
    o = ak_shell("sand")
    cut(o, *[box((0.06, 0.028, 0.0075), (0, y, z), "sand", 0.0) for z in (0.0140, 0.0300) for y in (0.2400, 0.2800, 0.3200, 0.3600)], *[box((0.0070, 0.028, 0.03), (0, y, 0.0), "sand", 0.0) for y in (0.2400, 0.2800, 0.3200, 0.3600)])
    return [o]


def ak_wood_guard():
    rows = [(0.2140, 0.0190, 0.0205), (0.224, 0.0215, 0.0235), (0.262, 0.0232, 0.0252), (0.320, 0.0232, 0.0252), (0.372, 0.0212, 0.0232), (0.3840, 0.0195, 0.0212)]
    vs, fs, n = [], [], 30
    for y, w, h in rows:
        for i in range(n + 1):
            a = math.pi * i / n
            c = math.cos(a)
            vs.append((math.copysign(abs(c) ** 0.72, c) * w, y, 0.0250 - math.sin(a) ** 0.80 * h + (0.0 if 0 < i < n else 0.0)))
        vs += [(-w * 0.94, y, 0.0470), (w * 0.94, y, 0.0470)]
    m = n + 3
    for r in range(len(rows) - 1):
        for i in range(m):
            j = (i + 1) % m
            fs.append((r * m + i, r * m + j, (r + 1) * m + j, (r + 1) * m + i))
    fs += [tuple(range(m)), tuple(range((len(rows) - 1) * m, len(rows) * m))]
    o = finish(mesh("wood", vs, fs), "wood", 0.0012, 3)
    cut(o, *[box((0.08, 0.090, 0.0036), (s * 0.0590, 0.298, 0.0215), "wood", 0.0) for s in (-1, 1)])
    return [o]


# ---- pistol grips -------------------------------------------------------------------------------
def grip(rows, mat, square=2.8):
    return loft(rows, mat, 44, square)


def panel(rows, wide, mat="rubber", n=7):
    """Ribs across both sides of a grip, between two heights."""
    out = []
    for i in range(n):
        t = i / (n - 1)
        y, z = rows[0][0] + (rows[1][0] - rows[0][0]) * t, rows[0][1] + (rows[1][1] - rows[0][1]) * t
        out.append(box((wide * 2, 0.026, 0.0030), (0, y, z), mat, 0.0008, (-0.32, 0, 0)))
    return out


def bolt_up(y, z):
    return [rod(0.0050, (0, y, z), (0, y - 0.002, z - 0.003), "steel", 6, 0.0004)]


def steep_grip():
    return [grip([(0.002, 0.004, 0.022, 0.0110, -0.10), (-0.003, -0.014, 0.0205, 0.0118, -0.12), (-0.009, -0.040, 0.0200, 0.0128, -0.12), (-0.013, -0.066, 0.0205, 0.0132, -0.12), (-0.017, -0.090, 0.0215, 0.0132, -0.12), (-0.018, -0.098, 0.0205, 0.0122, -0.12)], "sand")] + panel([(-0.007, -0.034), (-0.014, -0.078)], 0.0136, "sand", 8)


def slim_grip():
    return [grip([(0.0, 0.004, 0.021, 0.0100, -0.28), (-0.006, -0.014, 0.0190, 0.0104, -0.30), (-0.014, -0.040, 0.0178, 0.0108, -0.32), (-0.022, -0.066, 0.0180, 0.0110, -0.32), (-0.030, -0.092, 0.0195, 0.0112, -0.32), (-0.032, -0.099, 0.0185, 0.0102, -0.32)], "polymer")] + [box((0.0240, 0.0022, 0.050), (0, -0.024 + d, -0.054), "rubber", 0.0008, (-0.31, 0, 0)) for d in (-0.008, 0.0, 0.008)]


def flute_grip():
    o = grip([(0.002, 0.004, 0.022, 0.0108, -0.22), (-0.005, -0.016, 0.0190, 0.0120, -0.24), (-0.010, -0.034, 0.0215, 0.0135, -0.26), (-0.017, -0.052, 0.0195, 0.0132, -0.26), (-0.022, -0.070, 0.0218, 0.0138, -0.26), (-0.028, -0.090, 0.0212, 0.0134, -0.26), (-0.031, -0.100, 0.0225, 0.0130, -0.26)], "green")
    return [o] + [box((0.0282, 0.0100, 0.0026), (0, -0.020 - 0.0042 * i, -0.034 - 0.0105 * i), "green", 0.0008, (-0.26, 0, 0)) for i in range(6)]


def hole_grip():
    """Bare alloy, drilled out."""
    o = grip([(0.002, 0.004, 0.022, 0.0090, -0.24), (-0.005, -0.016, 0.0190, 0.0100, -0.26), (-0.018, -0.052, 0.0185, 0.0108, -0.28), (-0.029, -0.090, 0.0205, 0.0108, -0.28), (-0.031, -0.098, 0.0200, 0.0100, -0.28)], "anodised")
    cut(o, *[rod(r, (-0.03, y, z), (0.03, y, z), "anodised", 26, 0) for y, z, r in ((-0.0075, -0.024, 0.0078), (-0.0145, -0.043, 0.0078), (-0.0205, -0.062, 0.0078), (-0.0265, -0.081, 0.0078))])
    return [o]


def wide_grip():
    return [grip([(0.004, -0.004, 0.020, 0.0125, -0.20), (0.000, -0.020, 0.0205, 0.0140, -0.22), (-0.007, -0.044, 0.0215, 0.0152, -0.24), (-0.014, -0.068, 0.0215, 0.0152, -0.24), (-0.021, -0.092, 0.0225, 0.0150, -0.24), (-0.023, -0.102, 0.0215, 0.0138, -0.24)], "polymer")] + panel([(-0.004, -0.034), (-0.018, -0.084)], 0.0158, "rubber", 9)


def tail_grip():
    """With a tongue that comes back over the hand."""
    o = grip([(0.004, -0.004, 0.021, 0.0118, -0.24), (-0.001, -0.020, 0.0195, 0.0128, -0.26), (-0.010, -0.044, 0.0190, 0.0135, -0.28), (-0.018, -0.068, 0.0195, 0.0135, -0.28), (-0.026, -0.092, 0.0210, 0.0132, -0.28), (-0.028, -0.101, 0.0200, 0.0122, -0.28)], "sand")
    return [o, prism([(-0.008, -0.0045), (-0.036, -0.0060), (-0.045, -0.0100), (-0.038, -0.0125), (-0.018, -0.0200)], "x", -0.0100, 0.0100, "sand", 0.0032)] + panel([(-0.007, -0.038), (-0.022, -0.082)], 0.0141, "sand", 7)


def wood_grip():
    o = grip([(0.004, -0.004, 0.020, 0.0115, -0.26), (-0.001, -0.022, 0.0190, 0.0125, -0.30), (-0.011, -0.050, 0.0185, 0.0132, -0.32), (-0.021, -0.078, 0.0200, 0.0134, -0.32), (-0.028, -0.098, 0.0215, 0.0130, -0.32), (-0.030, -0.104, 0.0205, 0.0118, -0.32)], "wood", 2.4)
    return [o] + [rod(0.0042, (s * 0.0122, -0.011, -0.050), (s * 0.0138, -0.011, -0.050), "steel", 24) for s in (-1, 1)]


# ---- stocks -------------------------------------------------------------------------------------
def buffer(y1=-0.150, r=0.0148):
    return [lathe([(y1, 0.0), (y1, r), (0.0, r), (0.0, 0.0)], "anodised", 40, bevel=0.0008), lathe([(-0.010, 0.012), (-0.010, 0.0185), (-0.002, 0.0185), (-0.002, 0.012)], "anodised", 40, bevel=0.0006)] + [box((0.0050, 0.0040, 0.0040), (0, y, -r - 0.0012), "anodised", 0.0004) for y in (-0.045, -0.065, -0.085, -0.105)]


def butt(y, z0, z1, half=0.0155, mat="rubber", thick=0.014):
    o = box((half * 2, thick, z1 - z0), (0, y - thick / 2, (z0 + z1) / 2), mat, 0.0045)
    return [o] + [box((half * 2 + 0.0006, thick * 0.55, 0.0024), (0, y - thick * 0.72, z0 + (z1 - z0) * k / 8), mat, 0.0006) for k in range(1, 8)]


def mini_stock():
    """Two rods and a hook."""
    out = [prism([(-0.0165, -0.016), (0.0165, -0.016), (0.0185, 0.010), (0.0100, 0.0185), (-0.0100, 0.0185), (-0.0185, 0.010)], "y", -0.040, 0.0, "anodised", 0.0020)]
    for s in (-1, 1):
        out.append(rod(0.0040, (s * 0.0140, -0.030, 0.0), (s * 0.0140, -0.182, 0.0), "steel", 24))
    return out + [prism([(-0.180, 0.0150), (-0.192, 0.0150), (-0.196, 0.0), (-0.196, -0.075), (-0.186, -0.080), (-0.182, -0.070), (-0.184, -0.018)], "x", -0.0175, 0.0175, "polymer", 0.0030)]


def rifle_stock():
    o = prism([(0.0, 0.0175), (-0.030, 0.0195), (-0.236, 0.0190), (-0.240, 0.0100), (-0.240, -0.098), (-0.234, -0.106), (-0.224, -0.104), (-0.100, -0.046), (-0.020, -0.0215), (0.0, -0.0185)], "x", -0.0175, 0.0175, "polymer", 0.0058)
    return [o, box((0.0370, 0.0050, 0.120), (0, -0.2415, -0.043), "steel", 0.0016), box((0.012, 0.030, 0.0050), (0, -0.196, -0.0915), "steel", 0.0012, (0.45, 0, 0))]


def light_stock():
    o = prism([(-0.040, 0.0190), (-0.170, 0.0190), (-0.176, 0.0100), (-0.176, -0.100), (-0.160, -0.100), (-0.142, -0.060), (-0.095, -0.0230), (-0.040, -0.0230)], "x", -0.0150, 0.0150, "grey", 0.0036)
    cut(o, prism([(-0.112, -0.0215), (-0.158, -0.0215), (-0.160, -0.075), (-0.150, -0.055)], "x", -0.04, 0.04, "grey", 0.0), rod(0.0154, (0, -0.2, 0), (0, 0.0, 0), "grey", 36, 0))
    return buffer(-0.165) + [o] + butt(-0.176, -0.102, 0.018)


def precision_stock(ak=False):
    m = "sand"
    o = prism([(-0.040, 0.0160), (-0.196, 0.0160), (-0.200, 0.0100), (-0.200, -0.112), (-0.168, -0.112), (-0.150, -0.066), (-0.090, -0.0260), (-0.040, -0.0260)], "x", -0.0172, 0.0172, m, 0.0040)
    cut(o, prism([(-0.108, -0.0310), (-0.160, -0.0310), (-0.166, -0.080), (-0.156, -0.060)], "x", -0.04, 0.04, m, 0.0), rod(0.0154, (0, -0.2, 0), (0, 0.0, 0), m, 36, 0))
    cheek = prism([(-0.0165, 0.0230), (-0.0185, 0.0310), (-0.0120, 0.0365), (0.0120, 0.0365), (0.0185, 0.0310), (0.0165, 0.0230)], "y", -0.168, -0.058, m, 0.0030)
    out = buffer(-0.180) + [o, cheek]
    for y in (-0.075, -0.150):
        out.append(rod(0.0036, (0, y, 0.012), (0, y, 0.026), "steel", 20))
    # Its two wheels, and the butt they move.
    out.append(lathe([(-0.207, 0.0), (-0.207, 0.0120), (-0.201, 0.0120), (-0.201, 0.0)], "steel", 36, (0, 0, -0.045), bevel=0.0005))
    out.append(rod(0.0100, (-0.0195, -0.112, 0.004), (0.0195, -0.112, 0.004), "steel", 32))
    return out + butt(-0.208, -0.118, 0.020, 0.0165, thick=0.018)


def ak_back(mat="anodised"):
    """What fills the back of the receiver."""
    return [box((0.0240, 0.012, 0.034), (0, -0.004, -0.0120), mat, 0.0020)]


def wire_stock():
    """Bent rod, folded round the side."""
    out = ak_back("steel")
    for s in (-1, 1):
        out.append(rod(0.0034, (s * 0.0125, -0.006, -0.002), (s * 0.0140, -0.205, 0.004), "steel", 20))
        out.append(rod(0.0034, (s * 0.0125, -0.020, -0.018), (s * 0.0140, -0.200, -0.092), "steel", 20))
        out.append(rod(0.0036, (s * 0.0140, -0.205, 0.006), (s * 0.0140, -0.200, -0.094), "steel", 20))
    out += [rod(0.0034, (-0.0140, y, z), (0.0140, y, z), "steel", 20) for y, z in ((-0.205, 0.004), (-0.200, -0.092), (-0.110, -0.0530))]
    return out + [box((0.0340, 0.008, 0.096), (0, -0.207, -0.044), "steel", 0.0024)]


def tube_stock():
    out = ak_back() + [box((0.0230, 0.018, 0.0300), (0, -0.016, -0.004), "anodised", 0.0022)]
    for o in light_stock():
        o.data.transform(Matrix.Translation((0, -0.022, 0.0)))
        out.append(o)
    return out


def plank_stock():
    o = prism([(0.004, 0.0040), (-0.030, 0.0070), (-0.100, 0.0000), (-0.232, -0.0120), (-0.236, -0.0200), (-0.236, -0.1220), (-0.230, -0.1290), (-0.215, -0.1270), (-0.080, -0.0520), (-0.020, -0.0330), (0.004, -0.0300)], "x", -0.0170, 0.0170, "wood", 0.0072)
    return [o, box((0.0330, 0.0040, 0.110), (0, -0.2375, -0.0705), "steel", 0.0014), rod(0.0045, (-0.0175, -0.195, -0.070), (0.0175, -0.195, -0.070), "steel", 24)]


def marksman_ak():
    """A long wooden one with a hole for the thumb and a cheek piece."""
    o = prism([(0.004, 0.0040), (-0.040, 0.0085), (-0.240, 0.0020), (-0.246, -0.0060), (-0.246, -0.1160), (-0.238, -0.1230), (-0.222, -0.1210), (-0.100, -0.0560), (-0.020, -0.0330), (0.004, -0.0300)], "x", -0.0165, 0.0165, "wood", 0.0066)
    cut(o, prism([(-0.085, -0.0170), (-0.190, -0.0230), (-0.205, -0.0330), (-0.205, -0.0830), (-0.190, -0.0800), (-0.100, -0.0350)], "x", -0.05, 0.05, "wood", 0.0))
    return [o, prism([(-0.0185, 0.0), (-0.0190, 0.0130), (-0.0110, 0.0215), (0.0110, 0.0215), (0.0190, 0.0130), (0.0185, 0.0)], "y", -0.190, -0.080, "polymer", 0.0040)] + butt(-0.246, -0.122, 0.001, 0.0165)


# ---- sights -------------------------------------------------------------------------------------
def base(y0, y1, h=0.0085, mat="anodised"):
    return [prism([(-0.0125, 0.0), (0.0125, 0.0), (0.0135, h * 0.6), (0.0120, h), (-0.0120, h), (-0.0135, h * 0.6)], "y", y0, y1, mat, 0.0008), box((0.0046, y1 - y0 - 0.004, 0.0095), (-0.0126, (y0 + y1) / 2, -0.0010), mat, 0.0010), box((0.0046, y1 - y0 - 0.004, 0.0095), (0.0126, (y0 + y1) / 2, -0.0010), mat, 0.0010), rod(0.0042, (0.0145, (y0 + y1) / 2, 0.0), (0.0195, (y0 + y1) / 2, 0.0), "steel", 28)]


def frame(w0, w1, z0, z1, y0, y1, t, mat="anodised", crop=0.004):
    """A window frame: `w0` half-width inside at the bottom, `w1` at the top."""
    c = crop
    inn = [(-w0, z0), (w0, z0), (w1, z1 - c), (w1 - c, z1), (-w1 + c, z1), (-w1, z1 - c)]
    o = prism([(-w0 - t, z0 - t), (w0 + t, z0 - t), (w1 + t, z1 - c + t * 0.4), (w1 - c + t * 0.4, z1 + t), (-w1 + c - t * 0.4, z1 + t), (-w1 - t, z1 - c + t * 0.4)], "y", y0, y1, mat, 0.0008)
    cut(o, prism(inn, "y", y0 - 0.01, y1 + 0.01, mat, 0.0))
    return o, inn


def pane(poly, y, mat="clear"):
    return prism(poly, "y", y - 0.0004, y + 0.0004, mat, 0.0)


def mini_dot():
    """The size of a matchbox, open at the back."""
    o, inn = frame(0.0118, 0.0118, 0.0175, 0.0375, 0.012, 0.0185, 0.0020, crop=0.0050)
    return base(-0.018, 0.022, 0.0070) + [prism([(-0.022, 0.0070), (0.022, 0.0070), (0.022, 0.0170), (0.012, 0.0165), (0.0, 0.0125), (-0.022, 0.0120)], "x", -0.0128, 0.0128, "anodised", 0.0012), o, pane(inn, 0.0155)] + [rod(0.0024, (s * 0.0126, -0.008, 0.0095), (s * 0.0140, -0.008, 0.0095), "steel", 18) for s in (-1, 1)] + [box((0.0100, 0.0020, 0.0024), (0, -0.0195, 0.0132), "steel", 0.0004)]


def open_dot():
    """The Russian way: a long body, a big hood and three buttons."""
    o, inn = frame(0.0155, 0.0150, 0.0175, 0.0445, 0.022, 0.044, 0.0024, crop=0.0070)
    out = base(-0.044, 0.046, 0.0085) + [prism([(-0.052, 0.0085), (0.048, 0.0085), (0.048, 0.0165), (0.020, 0.0165), (0.012, 0.0150), (-0.052, 0.0165)], "x", -0.0150, 0.0150, "parkerised", 0.0022), o, pane(inn, 0.036)]
    out += [rod(0.0034, (-0.0150, y, 0.0125), (-0.0168, y, 0.0125), "rubber", 24) for y in (-0.036, -0.026, -0.016)]
    return out + [box((0.0085, 0.0100, 0.0040), (0, -0.041, 0.0172), "parkerised", 0.0012), hexbolt((0, -0.0505, 0.0125), (0, -1, 0), r=0.0045, h=0.0020)]


def box_dot():
    """Closed at both ends, and square."""
    o, inn = frame(0.0128, 0.0128, 0.0200, 0.0440, -0.026, 0.026, 0.0030, crop=0.0036)
    out = base(-0.022, 0.022, 0.0100) + [prism([(-0.0150, 0.0095), (0.0150, 0.0095), (0.0156, 0.0180), (-0.0156, 0.0180)], "y", -0.026, 0.026, "anodised", 0.0012), o, pane(inn, 0.0225), pane(inn, -0.0225)]
    out += [rod(0.0050, (0.0155, 0.004, 0.0310), (0.0200, 0.004, 0.0310), "anodised", 30), rod(0.0050, (0, 0.004, 0.0465), (0, 0.004, 0.0500), "anodised", 30)]
    return out + [box((0.0030, 0.0085, 0.0052), (-0.0162, y, 0.0300), "rubber", 0.0008) for y in (-0.010, 0.008)]


def scope(ax, tube_r, front, back, bells, mat="anodised", rings=(-0.036, 0.036), caps=0.0110, turrets=0.0):
    """A telescope on two rings. `front` and `back` are where it ends, `bells` their radii."""
    f, b = bells
    out = [
        lathe([(back + 0.045, 0.0), (back + 0.045, tube_r), (front - 0.055, tube_r), (front - 0.030, f), (front - 0.001, f), (front, f - 0.001), (front, f - 0.0028), (front - 0.016, f - 0.0034), (front - 0.016, 0.0)], mat, 60, (0, 0, ax), bevel=0.0005),
        lathe([(back + 0.050, 0.0), (back + 0.050, b - 0.001), (back + 0.030, b - 0.001), (back + 0.028, b), (back + 0.001, b), (back, b - 0.001), (back, b - 0.0026), (back + 0.010, b - 0.0040), (back + 0.010, 0.0)], mat, 60, (0, 0, ax), bevel=0.0005),
        lathe([(front - 0.015, 0.0), (front - 0.015, f - 0.0032)], "lens", 48, (0, 0, ax)),
        lathe([(back + 0.009, b - 0.0038), (back + 0.009, 0.0)], "lens", 48, (0, 0, ax)),
        lathe([(back + 0.031, b - 0.0012), (back + 0.033, b + 0.0012), (back + 0.043, b + 0.0012), (back + 0.045, b - 0.0012)], "rubber", 48, (0, 0, ax)),
        # A lever to turn the power with.
        box((0.0045, 0.0060, 0.0110), (-b * 0.70, back + 0.038, ax + b * 0.78), "anodised", 0.0012, (0, 0.72, 0)),
        lathe([(turrets - 0.018, tube_r), (turrets - 0.016, tube_r + 0.0024), (turrets + 0.016, tube_r + 0.0024), (turrets + 0.018, tube_r)], mat, 48, (0, 0, ax)),
    ]
    for d in (Vector((0, 0, 1)), Vector((1, 0, 0)), Vector((-1, 0, 0))):
        c = Vector((0, turrets, ax)) + d * (tube_r + 0.001)
        out += [rod(caps * 0.86, c, c + d * 0.0050, mat, 36), rod(caps, c + d * 0.0055, c + d * 0.0165, mat, 40, 0.0008)]
    for y in rings:
        out.append(lathe([(y - 0.0085, tube_r - 0.001), (y - 0.0085, tube_r + 0.0032), (y + 0.0085, tube_r + 0.0032), (y + 0.0085, tube_r - 0.001)], "anodised", 48, (0, 0, ax), bevel=0.0006))
        out.append(prism([(-0.0130, 0.0), (0.0130, 0.0), (0.0090, ax - tube_r - 0.001), (0.0120, ax - 0.004), (-0.0120, ax - 0.004), (-0.0090, ax - tube_r - 0.001)], "y", y - 0.0085, y + 0.0085, "anodised", 0.0010))
        out += [hexbolt((s * (tube_r + 0.0022), y, ax), (s, 0, 0), r=0.0026, h=0.0018) for s in (-1, 1)]
    return out + base(rings[0] - 0.012, rings[1] + 0.012, 0.0070)


def patrol_scope():
    return scope(0.0390, 0.0150, 0.118, -0.128, (0.0165, 0.0200), "sand", caps=0.0100)


def scout_scope():
    return scope(0.0360, 0.0128, 0.086, -0.082, (0.0155, 0.0160), "green", rings=(-0.022, 0.026), caps=0.0085)


def far_scope():
    return scope(0.0470, 0.0172, 0.205, -0.145, (0.0300, 0.0215), "anodised", rings=(-0.046, 0.050), caps=0.0140)


def magnified_holo():
    """A window in front and a flip-up magnifier behind it."""
    ax = 0.0340
    o, inn = frame(0.0160, 0.0168, 0.0205, 0.0480, 0.034, 0.066, 0.0026, "sand", crop=0.0050)
    out = base(0.018, 0.072, 0.0090, "sand") + [prism([(0.014, 0.0090), (0.074, 0.0090), (0.074, 0.0180), (0.014, 0.0180)], "x", -0.0165, 0.0165, "sand", 0.0022), o, pane(inn, 0.060)]
    out += [lathe([(-0.058, 0.0), (-0.058, 0.0170), (-0.040, 0.0170), (-0.036, 0.0150), (-0.006, 0.0150), (-0.004, 0.0170), (0.010, 0.0170), (0.010, 0.0145), (0.002, 0.0140), (0.002, 0.0)], "anodised", 56, (0, 0, ax), bevel=0.0005), lathe([(-0.0585, 0.0145), (-0.0585, 0.0)], "lens", 40, (0, 0, ax)), lathe([(0.0030, 0.0), (0.0030, 0.0140)], "lens", 40, (0, 0, ax))]
    out += [prism([(-0.0130, 0.0070), (0.0130, 0.0070), (0.0110, 0.0190), (-0.0110, 0.0190)], "y", -0.034, -0.010, "anodised", 0.0012), rod(0.0045, (0.0160, -0.036, 0.0120), (0.0160, -0.008, 0.0120), "steel", 24)]
    return out + base(-0.038, -0.006, 0.0075)


# ---- lights and lasers ---------------------------------------------------------------------------
exec(compile(SRC[SRC.index("def clamp("): SRC.index("def weapon_light(")], "clamp", "exec"))


def torch(at, y0, y1, r, head, mat="anodised", led="led"):
    x, z = at
    return [
        lathe([(y0, 0.0), (y0, r * 0.92), (y0 + 0.002, r), (y1 - 0.024, r), (y1 - 0.016, head), (y1 - 0.001, head), (y1, head - 0.001), (y1, head - 0.0022), (y1 - 0.007, head * 0.55), (y1 - 0.007, 0.0)], mat, 48, (x, 0, z), bevel=0.0005),
        lathe([(y1 - 0.0062, 0.0), (y1 - 0.0062, head * 0.30)], led, 28, (x, 0, z)),
        lathe([(y1 - 0.0022, 0.0), (y1 - 0.0022, head - 0.0020)], "lens", 40, (x, 0, z)),
        lathe([(y0 - 0.0040, 0.0), (y0 - 0.0040, r * 0.60), (y0, r * 0.66)], "rubber", 32, (x, 0, z)),
    ] + [lathe([(y - 0.0010, r - 0.0004), (y, r + 0.0007), (y + 0.0010, r - 0.0004)], mat, 40, (x, 0, z)) for y in [y0 + 0.010 + i * 0.0042 for i in range(5)]]


def small_light():
    return clamp(0.0095) + torch((-0.0205, -0.0040), -0.024, 0.030, 0.0072, 0.0090)


def big_light():
    return clamp(0.0095, y0=-0.014, y1=0.014) + torch((-0.0275, -0.0080), -0.074, 0.058, 0.0115, 0.0172) + [box((0.0120, 0.018, 0.0080), (-0.0160, 0.0, -0.0040), "anodised", 0.0012)]


def beam_box(mat, colour, light):
    out = clamp(0.0095, y0=-0.016, y1=0.016)
    out.append(prism([(-0.0400, -0.0150), (-0.0130, -0.0150), (-0.0120, -0.0110), (-0.0120, 0.0090), (-0.0150, 0.0120), (-0.0380, 0.0120), (-0.0410, 0.0090), (-0.0410, -0.0120)], "y", -0.040, 0.036, mat, 0.0020))
    out.append(lathe([(0.030, 0.0), (0.030, 0.0052), (0.0400, 0.0052), (0.0400, 0.0038), (0.0370, 0.0034), (0.0370, 0.0)], "anodised", 32, (-0.0185, 0, 0.0040), bevel=0.0004))
    out.append(lathe([(0.0376, 0.0), (0.0376, 0.0030)], colour, 20, (-0.0185, 0, 0.0040)))
    if light:
        out += torch((-0.0310, -0.0045), 0.0, 0.052, 0.0085, 0.0098, "anodised")
    out += [box((0.0100, 0.0100, 0.0022), (-0.0260, y, 0.0125), "rubber", 0.0008) for y in (-0.024, -0.006)]
    return out + [rod(0.0040, (-0.0265, -0.040, -0.002), (-0.0265, -0.0430, -0.002), "steel", 24)]


GLASS["go"] = dict(color=(0.0, 0.22, 0.03, 1.0), rough=0.1, emit=(0.05, 1.0, 0.12))


def green_laser():
    return beam_box("anodised", "go", False)


def combo_light():
    return beam_box("sand", "emitter", True)


def pistol_body(mat):
    return [prism([(-0.0115, -0.0030), (0.0115, -0.0030), (0.0125, -0.0060), (0.0125, -0.0200), (0.0095, -0.0235), (-0.0095, -0.0235), (-0.0125, -0.0200), (-0.0125, -0.0060)], "y", -0.020, 0.026, mat, 0.0016), prism([(-0.0118, 0.0015), (0.0118, 0.0015), (0.0118, -0.0035), (-0.0118, -0.0035)], "y", -0.014, 0.020, mat, 0.0008)] + [box((0.0040, 0.0080, 0.0060), (s * 0.0120, -0.018, -0.0110), "rubber", 0.0010) for s in (-1, 1)]


def pistol_laser():
    return pistol_body("polymer") + [lathe([(0.024, 0.0), (0.024, 0.0050), (0.0290, 0.0050), (0.0290, 0.0036), (0.0270, 0.0032), (0.0270, 0.0)], "steel", 30, (0, 0, -0.0130)), lathe([(0.0274, 0.0), (0.0274, 0.0030)], "emitter", 20, (0, 0, -0.0130))]


def pistol_combo():
    return pistol_body("sand") + torch((0, -0.0135), 0.0, 0.040, 0.0095, 0.0105, "anodised") + [lathe([(0.022, 0.0), (0.022, 0.0034), (0.0300, 0.0034), (0.0300, 0.0)], "steel", 24, (0, 0, -0.0262)), lathe([(0.0304, 0.0), (0.0304, 0.0022)], "emitter", 16, (0, 0, -0.0262))]


PARTS = {
    "ThreadCap": thread_cap, "FlameBooster": booster, "RadialBrake": radial_brake, "ChamberBrake": chamber_brake, "WedgeComp": wedge_comp, "ToothBrake": tooth_brake, "TriHider": tri_hider, "ConeHider": cone_hider,
    "StubSuppressor": stub_suppressor, "FlowSuppressor": flow_suppressor, "HexSuppressor": hex_suppressor, "OffsetSuppressor": offset_suppressor, "PistolStub": pistol_stub, "PistolComp": pistol_comp,
    "DuckChoke": duck_choke, "BreachBrake": breach_brake, "ShotSuppressor": shot_suppressor,
    "AngledGrip": angled_grip, "RidgeGrip": ridge_grip, "KnobGrip": knob_grip, "SkeletonFore": skeleton_fore, "PodGrip": pod_grip, "PanelGrip": panel_grip, "FlaredGrip": flared_grip,
    "LightGuard": light_guard, "ShellGuard": shell_guard, "HexGuard": hex_guard, "TanGuard": tan_guard, "AkRailGuard": ak_rail_guard, "AkSlotGuard": ak_slot_guard, "AkWoodGuard": ak_wood_guard,
    "SteepGrip": steep_grip, "SlimGrip": slim_grip, "FluteGrip": flute_grip, "HoleGrip": hole_grip, "WideGrip": wide_grip, "TailGrip": tail_grip, "WoodGrip": wood_grip,
    "MiniStock": mini_stock, "RifleStock": rifle_stock, "LightStock": light_stock, "PrecisionStock": precision_stock, "WireStock": wire_stock, "TubeStock": tube_stock, "PlankStock": plank_stock, "ThumbholeStock": marksman_ak,
    "MiniDot": mini_dot, "OpenDot": open_dot, "BoxDot": box_dot, "PatrolScope": patrol_scope, "ScoutScope": scout_scope, "FarScope": far_scope, "HoloMagnifier": magnified_holo,
    "SmallLight": small_light, "BigLight": big_light, "GreenLaser": green_laser, "ComboLight": combo_light, "PistolLaser": pistol_laser, "PistolCombo": pistol_combo,
}
if ONLY:
    PARTS = {k: v for k, v in PARTS.items() if k in ONLY}

TAIL = SRC[SRC.index("def build(name, make):"):]
# (The preview's four across; there are a lot more of these.)
TAIL = TAIL.replace("Vector((0, (i % 4) * 0.24, -(i // 4) * 0.14))", "Vector((0, (i % 8) * 0.27, -(i // 8) * 0.17))").replace("cd.ortho_scale = 1.25", "cd.ortho_scale = 2.25").replace("Vector((0, 0.36, -0.42))", "Vector((0, 0.95, -0.60))").replace("1600, 1500", "2400, 1700")
exec(compile(TAIL, "rest", "exec"))
