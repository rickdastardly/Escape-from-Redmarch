"""Inventory pictures of what goes with the guns in src/armoury.rs: their magazines, rounds and
parts (src/kit.rs). (The guns themselves are tools/gun_icons.py.)

    blender -b --python tools/kit_icons.py -- GUNS_DIR OUT_DIR [names...]

Magazines and parts come out of the gun files; rounds, and what goes inside a gun, are made here.
"""
import math
import os
import sys

import bpy
import numpy as np
from mathutils import Matrix, Vector
from PIL import Image

argv = sys.argv[sys.argv.index("--") + 1:]
SRC, OUT, ONLY = argv[0], argv[1], set(argv[2:])

MAGS = {
    "magtt": ("tt33", 1, 1), "magm9": ("m9", 1, 1), "magdeagle": ("deagle", 1, 1), "magskorpion": ("skorpion", 1, 1), "magmp40": ("mp40", 1, 2),
    "magppsh": ("ppsh", 2, 2), "magump": ("ump", 1, 2), "magmp7": ("mp7", 1, 2), "magthompson": ("thompson", 2, 2), "maguzi": ("uzi", 1, 2),
    "magmac": ("mac11", 1, 2), "magsv98": ("sv98", 1, 1), "magm14": ("m14", 1, 2), "magsvd": ("svd", 1, 1), "magaug": ("aug", 1, 2),
    "magfamas": ("famas", 1, 2), "ak101mag": ("ak101", 1, 2), "hk417mag": ("hk417", 1, 2), "thompsonmag": ("thompson_m1", 1, 2), "p17mag": ("p17", 1, 1), "scarmag": ("scar", 1, 2),
    "vectormag": ("vector", 1, 2), "g36mag": ("g36", 1, 2), "axmag": ("ax", 1, 1), "magm249": ("m249", 2, 2), "magmg3": ("mg3", 2, 2), "magm4": ("m4", 1, 2), "magm1911": ("m1911", 1, 1),
    "magmp5": ("mp5", 1, 2), "magsterling": ("sterling", 1, 2), "magno4": ("no4", 1, 1),
}
# Out of parts.glb, by its name there.
PARTS = {
    "BirdcageHider": (1, 1), "ProngHider": (1, 1), "TankBrake": (1, 1), "VentedBrake": (1, 1), "LongSuppressor": (3, 1), "WideSuppressor": (3, 1),
    "QuadHandguard": (3, 1), "SlimHandguard": (3, 1), "StubbyGrip": (1, 1), "TallGrip": (1, 1), "FoldingGrip": (1, 1), "MicroDot": (1, 1),
    "CompactScope": (2, 1), "HuntingScope": (3, 1), "ScopeRail": (2, 1), "CarbineStock": (2, 1), "HeavyStock": (2, 1), "CollapsingStock": (2, 1),
    "RailStock": (2, 1), "RubberisedGrip": (1, 1), "StippledGrip": (1, 1), "MouldedGrip": (1, 1), "ErgoGrip": (1, 1), "ScaledGrip": (1, 1), "PistolLight": (1, 1),
}
# Out of a gun: which, and the piece.
# The same, out of mods.glb (tools/build_mods.py).
MODS = {'ThreadCap': (1, 1), 'FlameBooster': (1, 1), 'RadialBrake': (1, 1), 'ToothBrake': (1, 1), 'TriHider': (1, 1), 'ConeHider': (1, 1), 'ChamberBrake': (1, 1), 'WedgeComp': (1, 1), 'StubSuppressor': (1, 1), 'FlowSuppressor': (2, 1), 'HexSuppressor': (3, 1), 'OffsetSuppressor': (2, 1), 'PistolStub': (1, 1), 'PistolComp': (1, 1), 'DuckChoke': (1, 1), 'BreachBrake': (1, 1), 'ShotSuppressor': (3, 1), 'AngledGrip': (1, 1), 'RidgeGrip': (1, 1), 'KnobGrip': (1, 1), 'SkeletonFore': (1, 1), 'PodGrip': (1, 1), 'PanelGrip': (1, 1), 'FlaredGrip': (1, 1), 'LightGuard': (3, 1), 'ShellGuard': (3, 1), 'HexGuard': (3, 1), 'TanGuard': (3, 1), 'AkRailGuard': (2, 1), 'AkSlotGuard': (2, 1), 'AkWoodGuard': (2, 1), 'SteepGrip': (1, 1), 'SlimGrip': (1, 1), 'FluteGrip': (1, 1), 'HoleGrip': (1, 1), 'WideGrip': (1, 1), 'TailGrip': (1, 1), 'WoodGrip': (1, 1), 'MiniStock': (2, 1), 'RifleStock': (2, 1), 'LightStock': (2, 1), 'PrecisionStock': (2, 1), 'WireStock': (2, 1), 'TubeStock': (2, 1), 'PlankStock': (2, 1), 'ThumbholeStock': (2, 1), 'MiniDot': (1, 1), 'OpenDot': (2, 1), 'BoxDot': (1, 1), 'ScoutScope': (2, 1), 'HoloMagnifier': (2, 1), 'PatrolScope': (3, 1), 'FarScope': (3, 1), 'SmallLight': (1, 1), 'BigLight': (2, 1), 'GreenLaser': (1, 1), 'ComboLight': (1, 1), 'PistolLaser': (1, 1), 'PistolCombo': (1, 1)}
# Longer and shorter magazines: which gun's, and how much they're stretched (src/mods.rs).
LONG = {'mag556x20': ('m4', 1, 1, (1.0, 0.72, 0.96)), 'mag556x40': ('m4', 1, 2, (1.0, 1.32, 1.12)), 'mag556x60': ('m4', 1, 2, (1.9, 1.24, 1.08)), 'mag545x60': ('ak74m', 1, 2, (1.75, 1.3, 1.1)), 'mag762x10': ('ak_kit', 1, 1, (1.0, 0.45, 0.9)), 'mp5mag20': ('mp5', 1, 1, (1.0, 0.7, 0.92)), 'mp5mag50': ('mp5', 1, 2, (1.0, 1.45, 1.24)), 'm9mag20': ('m9', 1, 1, (1.0, 1.28, 1.05)), 'm1911mag11': ('m1911', 1, 1, (1.0, 1.4, 1.05)), 'uzimag40': ('uzi', 1, 2, (1.0, 1.2, 1.0)), 'macmag50': ('mac11', 1, 2, (1.0, 1.48, 1.0)), 'skorpionmag30': ('skorpion', 1, 1, (1.0, 1.35, 1.16)), 'mp7mag20': ('mp7', 1, 1, (1.0, 0.66, 1.0)), 'augmag42': ('aug', 1, 2, (1.0, 1.32, 1.12)), 'saigamag12': ('saiga12', 1, 2, (1.0, 1.42, 1.12)), 'svdmag20': ('svd', 1, 2, (1.0, 1.7, 1.24)), 'm14mag10': ('m14', 1, 1, (1.0, 0.55, 0.94))}
PIECES = {"MatchTrigger": ("sv98", "trigger", 1, 1), "PolishedBolt": ("sv98", "Shutter_", 1, 1), "BigHandle": ("m16", "handle/", 1, 1), "LightHammer": ("m1911", "hammer", 1, 1),
    "LightBolt": ("m4", "Shutter_", 1, 1), "CoatedBolt": ("sv98", "Shutter_", 1, 1), "HairTrigger": ("aug", "trigger", 1, 1), "TwoStageTrigger": ("hk416", "trigger", 1, 1), "LatchHandle": ("hk416", "handle/", 1, 1), "HookHandle": ("mp5", "handle/", 1, 1), "BobbedHammer": ("m9", "hammer", 1, 1), "WoodPanels": ("m1911", "grip/", 1, 1)}
# Case radius, shoulder, neck radius, case length, whole length (mm), case, bullet, and its tip.
BRASS, STEEL, COPPER, BLACK, LEAD, RED = (0.62, 0.42, 0.16), (0.24, 0.25, 0.20), (0.50, 0.22, 0.11), (0.02, 0.02, 0.022), (0.30, 0.30, 0.31), (0.42, 0.02, 0.02)
GREEN = (0.03, 0.16, 0.06)
ROUNDS = {
    "ammo44": (6.5, 26, 5.6, 32.6, 40.9, BRASS, COPPER, LEAD), "ammo46": (4.0, 23, 2.5, 30.5, 38.5, BRASS, COPPER, BLACK), "ammo762x25": (4.95, 18, 4.0, 25.1, 34.9, BRASS, COPPER, COPPER),
    "ammo3006": (6.0, 49, 4.1, 63.3, 84.8, BRASS, COPPER, COPPER), "ammo792": (5.95, 46, 4.3, 57.0, 82.0, BRASS, LEAD, LEAD), "ammo54r": (6.2, 39, 4.1, 53.7, 77.2, STEEL, COPPER, COPPER),
    "ammo54rap": (6.2, 39, 4.1, 53.7, 77.2, STEEL, COPPER, BLACK), "ammo9ap": (4.95, 14, 4.6, 19.1, 29.6, BRASS, BLACK, BLACK), "ammo9hp": (4.95, 14, 4.6, 19.1, 27.6, BRASS, COPPER, LEAD),
    "ammo556ap": (4.8, 36.5, 2.9, 44.7, 57.4, BRASS, COPPER, BLACK), "ammo556hp": (4.8, 36.5, 2.9, 44.7, 55.4, BRASS, COPPER, LEAD), "ammo762x51ap": (5.95, 39, 4.0, 51.2, 71.0, BRASS, COPPER, BLACK),
    "ammo45ap": (6.05, 17, 5.8, 22.8, 32.0, BRASS, BLACK, BLACK),
}
MADE = {"HeavyBarrel": (4, 1), "LightBarrel": (4, 1), "GasRegulator": (1, 1), "RecoilPad": (1, 1), "CheekRest": (2, 1), "QuickSling": (2, 1), "StiffSpring": (1, 1), "Magwell": (1, 1), "GripTape": (1, 1), "NightSights": (1, 1),
    "MatchBarrel": (4, 1), "LinedBarrel": (4, 1), "LowBlock": (1, 1), "VentedTube": (2, 1), "HeavyBuffer": (1, 1), "CaptiveSpring": (1, 1), "QuickRelease": (1, 1), "CompetitionWell": (1, 1), "RubberPanels": (1, 1), "FibreSights": (1, 1), "TallSights": (1, 1), "GelPad": (1, 1), "LeatherCheek": (2, 1), "PaddedSling": (2, 1), "SnapSling": (2, 1)}


def mat(c, rough=0.45, metal=0.9, glow=None):
    m = bpy.data.materials.new("m")
    m.use_nodes = True
    b = m.node_tree.nodes["Principled BSDF"]
    b.inputs["Base Color"].default_value, b.inputs["Roughness"].default_value, b.inputs["Metallic"].default_value = (*c, 1), rough, metal
    if glow:
        b.inputs["Emission Color"].default_value, b.inputs["Emission Strength"].default_value = (*glow, 1), 1.0
    return m


def lathe(rows, at=Matrix.Identity(4), n=40):
    """Rows of (along, radius, colour), turned about Y."""
    out = []
    for a, b in zip(rows, rows[1:]):
        vs, fs = [], []
        for y, r, *_ in (a, b):
            vs += [(r * math.cos(t), y, r * math.sin(t)) for t in np.linspace(0, math.tau, n, False)]
        fs = [(i, (i + 1) % n, n + (i + 1) % n, n + i) for i in range(n)]
        me = bpy.data.meshes.new("l")
        me.from_pydata(vs, [], fs)
        me.polygons.foreach_set("use_smooth", [True] * len(fs))
        me.materials.append(b[2])
        o = bpy.data.objects.new("l", me)
        o.matrix_world = at
        bpy.context.collection.objects.link(o)
        out.append(o)
    return out


def box(size, at, m, turn=(0, 0, 0), bevel=0.0012):
    bpy.ops.mesh.primitive_cube_add(size=1, location=at, rotation=turn)
    o = bpy.context.object
    o.scale = size
    bpy.ops.object.transform_apply(location=False, rotation=False, scale=True)
    o.data.materials.append(m)
    b = o.modifiers.new("b", "BEVEL")
    b.width, b.segments = bevel, 3
    return o


def cartridge(name, at):
    r, sh, neck, case, whole, c, bul, tip = ROUNDS[name]
    c, bul, tip = mat(c, 0.32), mat(bul, 0.35), mat(tip, 0.5, 0.6)
    k = 0.001
    rim = [(0, 0.1, c), (0, r + (1.0 if "54r" in name else 0), c), (1.4, r + (1.0 if "54r" in name else 0), c), (1.6, r - 0.7, c), (2.6, r - 0.7, c), (3.4, r, c), (sh, r * 0.96, c), (sh + 2.6, neck, c), (case, neck, c)]
    b = neck - 0.25
    nose = []
    for i in range(1, 9):
        t = i / 8
        nose.append((case + 1 + (whole - case - 1) * t, max(b * math.sqrt(max(1 - t * t, 0)) * 0.7 + b * 0.3 * (1 - t), 0.1), tip if t > 0.62 else bul))
    if name.endswith("hp"):
        nose = nose[:6] + [(nose[5][0] - 0.1, nose[5][1] * 0.55, tip), (nose[5][0] - 3, 0.2, mat(BLACK))]
    return lathe([(y * k, q * k, m) for y, q, m in rim + [(case + 0.05, b, bul)] + nose], at)


def steel(c=0.045, rough=0.42):
    return mat((c, c, c * 1.03), rough, 0.85)


def made(name):
    dark, bright, rubber = steel(), steel(0.35, 0.28), mat((0.018, 0.018, 0.019), 0.75, 0)
    if name == "HeavyBarrel":
        return lathe([(0, 0.004, dark), (0, 0.0125, dark), (0.05, 0.0125, dark), (0.052, 0.0108, dark), (0.36, 0.0100, dark), (0.362, 0.0078, bright), (0.38, 0.0078, bright), (0.38, 0.004, dark), (0.36, 0.004, dark)])
    if name == "LightBarrel":
        o = lathe([(0, 0.004, dark), (0, 0.0115, dark), (0.04, 0.0115, dark), (0.042, 0.0088, dark), (0.36, 0.0080, dark), (0.362, 0.0066, bright), (0.38, 0.0066, bright), (0.38, 0.004, dark), (0.36, 0.004, dark)])
        for t in range(6):
            a = t * math.tau / 6
            o.append(box((0.0022, 0.24, 0.0022), (0.0083 * math.cos(a), 0.19, 0.0083 * math.sin(a)), mat((0.006, 0.006, 0.006), 0.9, 0), (0, -a, 0)))
        return o
    if name == "GasRegulator":
        o = lathe([(0, 0.003, bright), (0, 0.009, bright), (0.006, 0.009, bright), (0.0065, 0.007, dark), (0.022, 0.007, dark), (0.0225, 0.0048, bright), (0.040, 0.0045, bright), (0.040, 0.001, dark)])
        for t in range(10):
            a = t * math.tau / 10
            o.append(box((0.0022, 0.0055, 0.0022), (0.0090 * math.cos(a), 0.003, 0.0090 * math.sin(a)), bright, (0, -a, 0), 0.0004))
        return o
    if name == "RecoilPad":
        o = [box((0.036, 0.022, 0.125), (0, 0, 0), rubber, bevel=0.008), box((0.038, 0.006, 0.127), (0, 0.013, 0), steel(0.03, 0.6), bevel=0.003)]
        return o + [box((0.040, 0.006, 0.009), (0, -0.002, z), mat((0.004, 0.004, 0.004), 1, 0), bevel=0.002) for z in (-0.045, -0.03, -0.015, 0, 0.015, 0.03, 0.045)]
    if name == "CheekRest":
        cloth, web = mat((0.105, 0.095, 0.062), 0.95, 0), mat((0.05, 0.047, 0.034), 0.95, 0)
        o = [box((0.046, 0.19, 0.050), (0, 0, 0.012), cloth, bevel=0.020), box((0.048, 0.014, 0.074), (0, 0.062, 0), web, bevel=0.012), box((0.048, 0.014, 0.074), (0, -0.062, 0), web, bevel=0.012)]
        for i in range(5):
            o.append(box((0.006, 0.0135, 0.030), (0.025, -0.036 + i * 0.018, 0.006), web, bevel=0.003))
            o += lathe([(-0.022, 0.0001, mat(BRASS, 0.3)), (-0.022, 0.0055, mat(BRASS, 0.3)), (0.020, 0.0055, mat(BRASS, 0.3))], Matrix.Translation((0.029, -0.036 + i * 0.018, 0.008)) @ Matrix.Rotation(math.pi / 2, 4, "X"))
        return o
    if name == "QuickSling":
        web = mat((0.065, 0.058, 0.040), 0.95, 0)
        o, last = [], None
        pts = [(math.cos(t) * 0.12 * (1 + 0.1 * math.sin(3 * t)), math.sin(t) * 0.045) for t in np.linspace(0.25, math.tau - 0.25, 60)]
        vs = [(x, y, z) for y, z in pts for x in (-0.014, 0.014)]
        me = bpy.data.meshes.new("s")
        me.from_pydata(vs, [], [(2 * i, 2 * i + 1, 2 * i + 3, 2 * i + 2) for i in range(len(pts) - 1)])
        me.materials.append(web)
        me.polygons.foreach_set("use_smooth", [True] * len(me.polygons))
        s = bpy.data.objects.new("s", me)
        bpy.context.collection.objects.link(s)
        s.modifiers.new("t", "SOLIDIFY").thickness = 0.0022
        for y, z in (pts[0], pts[-1]):
            o.append(box((0.034, 0.012, 0.010), (0, y, z), dark, bevel=0.003))
        return o + [s, box((0.036, 0.022, 0.007), (0, pts[14][0], pts[14][1]), mat((0.02, 0.02, 0.02), 0.6, 0), bevel=0.002)]
    if name == "StiffSpring":
        cu = bpy.data.curves.new("c", "CURVE")
        cu.dimensions, cu.bevel_depth, cu.bevel_resolution = "3D", 0.0011, 4
        sp = cu.splines.new("POLY")
        n = 520
        sp.points.add(n - 1)
        for i in range(n):
            a = i / n * math.tau * 15
            sp.points[i].co = (0.0075 * math.cos(a), -0.045 + 0.09 * i / n, 0.0075 * math.sin(a), 1)
        o = bpy.data.objects.new("c", cu)
        cu.materials.append(bright)
        bpy.context.collection.objects.link(o)
        bpy.context.view_layer.objects.active = o
        o.select_set(True)
        bpy.ops.object.convert(target="MESH")
        return [bpy.context.object]
    if name == "Magwell":
        # A funnel, wider at the bottom, open through the middle.
        ring = lambda w, l, z: [(-w, -l, z), (w, -l, z), (w, l, z), (-w, l, z)]
        vs = ring(0.017, 0.036, 0.022) + ring(0.018, 0.037, 0.004) + ring(0.025, 0.046, -0.018) + ring(0.022, 0.043, -0.018) + ring(0.0145, 0.033, 0.004) + ring(0.0145, 0.033, 0.022)
        fs = [(4 * r + i, 4 * r + (i + 1) % 4, 4 * r + 4 + (i + 1) % 4, 4 * r + 4 + i) for r in range(5) for i in range(4)] + [(20 + i, 20 + (i + 1) % 4, (i + 1) % 4, i) for i in range(4)]
        me = bpy.data.meshes.new("w")
        me.from_pydata(vs, [], fs)
        me.materials.append(dark)
        o = bpy.data.objects.new("w", me)
        bpy.context.collection.objects.link(o)
        b = o.modifiers.new("b", "BEVEL")
        b.width, b.segments = 0.002, 3
        return [o] + lathe([(-0.0195, 0.0001, bright), (-0.0195, 0.0032, bright), (-0.017, 0.0032, bright)], Matrix.Translation((0, 0.018, 0.013)) @ Matrix.Rotation(-math.pi / 2, 4, "Z"))
    if name == "GripTape":
        grit = mat((0.022, 0.022, 0.023), 1.0, 0)
        return [box((0.0015, 0.045, 0.075), (0.004, -0.018, 0), grit, (0, 0, 0.1), 0.0005), box((0.0015, 0.045, 0.075), (-0.004, 0.024, -0.004), grit, (0.12, 0, -0.1), 0.0005)]
    if name == "NightSights":
        lit = mat((0.02, 0.3, 0.05), 0.4, 0, (0.10, 0.9, 0.22))
        o = [box((0.026, 0.012, 0.005), (0, 0, 0), dark), box((0.009, 0.012, 0.010), (-0.0085, 0, 0.005), dark), box((0.009, 0.012, 0.010), (0.0085, 0, 0.005), dark), box((0.007, 0.014, 0.014), (0.004, 0.042, 0.004), dark)]
        for x, y, z in ((-0.0085, -0.0061, 0.006), (0.0085, -0.0061, 0.006), (0.004, 0.0349, 0.0075)):
            o += lathe([(-0.0004, 0.0001, lit), (-0.0004, 0.0017, lit), (0.001, 0.0017, lit)], Matrix.Translation((x, y, z)))
        return o
    if name in ("MatchBarrel", "LinedBarrel"):
        c = dark if name == "MatchBarrel" else steel(0.42, 0.18)
        r = 0.0112 if name == "MatchBarrel" else 0.0088
        o = lathe([(0, 0.004, c), (0, 0.0125, c), (0.045, 0.0125, c), (0.048, r, c), (0.16, r, c), (0.165, r - 0.0012, c), (0.36, r - 0.0014, c), (0.362, 0.0070, bright), (0.38, 0.0070, bright), (0.38, 0.004, dark), (0.36, 0.004, dark)])
        if name == "MatchBarrel":
            o += lathe([(0.20, r, bright), (0.20, r + 0.0012, bright), (0.206, r + 0.0012, bright), (0.206, r, bright)])
        return o
    if name == "LowBlock":
        o = [box((0.016, 0.022, 0.026), (0, 0, 0), dark, bevel=0.003), box((0.0085, 0.022, 0.010), (0, 0, 0.016), dark, bevel=0.003)]
        o += lathe([(-0.0118, 0.0001, mat((0.002, 0.002, 0.002), 1, 0)), (-0.0118, 0.0062, mat((0.002, 0.002, 0.002), 1, 0)), (0.0118, 0.0062, dark)], Matrix.Translation((0, 0, -0.003)))
        for y in (-0.006, 0.006):
            o += lathe([(0, 0.0001, bright), (0, 0.0020, bright), (0.0012, 0.0018, bright)], Matrix.Translation((0.0076, y, -0.003)) @ Matrix.Rotation(-math.pi / 2, 4, "Z"))
        return o
    if name == "VentedTube":
        o = lathe([(0, 0.004, dark), (0, 0.0095, dark), (0.012, 0.0095, dark), (0.013, 0.0075, dark), (0.170, 0.0075, dark), (0.171, 0.0088, bright), (0.182, 0.0088, bright), (0.182, 0.004, dark)])
        hole = mat((0.002, 0.002, 0.002), 1, 0)
        for i in range(7):
            o += lathe([(0, 0.0001, hole), (0, 0.0024, hole), (0.0004, 0.0024, hole)], Matrix.Translation((0.0074, 0.035 + i * 0.018, 0.001)) @ Matrix.Rotation(-math.pi / 2, 4, "Z"))
        return o
    if name == "HeavyBuffer":
        o = lathe([(0, 0.004, bright), (0, 0.0125, bright), (0.004, 0.0125, bright), (0.0045, 0.0095, dark), (0.056, 0.0095, dark), (0.0565, 0.0115, bright), (0.062, 0.0115, bright)])
        return o + lathe([(0.0621, 0.0113, mat((0.02, 0.02, 0.02), 0.8, 0)), (0.070, 0.0095, mat((0.02, 0.02, 0.02), 0.8, 0)), (0.072, 0.0001, mat((0.02, 0.02, 0.02), 0.8, 0))])
    if name == "CaptiveSpring":
        o = lathe([(-0.052, 0.0001, bright), (-0.052, 0.0030, bright), (0.050, 0.0030, bright), (0.050, 0.0001, bright)])
        for y in (-0.050, 0.040):
            o += lathe([(y, 0.003, dark), (y, 0.0105, dark), (y + 0.010, 0.0105, dark), (y + 0.010, 0.003, dark)])
        return o + made("StiffSpring")
    if name == "QuickRelease":
        o = [box((0.008, 0.034, 0.012), (0, 0, 0), dark, bevel=0.003), box((0.010, 0.018, 0.018), (0.002, 0.018, -0.002), dark, bevel=0.004)]
        return o + [box((0.0112, 0.0018, 0.016), (0.002, 0.012 + i * 0.004, -0.002), bright, bevel=0.0005) for i in range(4)]
    if name == "CompetitionWell":
        o = made("Magwell")
        blue = mat((0.015, 0.09, 0.30), 0.35, 0.7)
        for x in o[:1]:
            x.data.materials[0] = blue
            x.scale = (1.12, 1.05, 1.15)
        return o
    if name == "RubberPanels":
        o = [box((0.030, 0.046, 0.082), (0, 0, 0), rubber, (0.16, 0, 0), bevel=0.012)]
        return o + [box((0.0315, 0.014, 0.0035), (0, 0.018 + z * 0.16, z), mat((0.004, 0.004, 0.004), 1, 0), (0.16, 0, 0), 0.0015) for z in (-0.022, -0.004, 0.014)]
    if name in ("FibreSights", "TallSights"):
        red, green = mat((0.4, 0.01, 0.01), 0.4, 0, (1.0, 0.04, 0.03)), mat((0.02, 0.4, 0.05), 0.4, 0, (0.12, 1.0, 0.2))
        up = 0.012 if name == "TallSights" else 0.0
        o = [box((0.026, 0.012, 0.005 + up), (0, 0, up / 2), dark), box((0.009, 0.012, 0.010), (-0.0085, 0, 0.005 + up), dark), box((0.009, 0.012, 0.010), (0.0085, 0, 0.005 + up), dark), box((0.007, 0.016, 0.014 + up), (0.004, 0.042, 0.004 + up / 2), dark)]
        for x, y, z, c in ((-0.0085, -0.0061, 0.006, green), (0.0085, -0.0061, 0.006, green), (0.004, 0.0339, 0.0075, red)):
            o += lathe([(-0.0004, 0.0001, c if not up else bright), (-0.0004, 0.0017, c if not up else bright), (0.001, 0.0017, c if not up else bright)], Matrix.Translation((x, y, z + up)))
        return o
    if name == "GelPad":
        o = made("RecoilPad")
        o[0].data.materials[0] = mat((0.03, 0.16, 0.34), 0.35, 0)
        return o
    if name == "LeatherCheek":
        o = made("CheekRest")[:1]
        o[0].data.materials[0] = mat((0.17, 0.065, 0.022), 0.6, 0)
        cord = mat((0.30, 0.24, 0.15), 0.9, 0)
        for i in range(7):
            o.append(box((0.004, 0.0032, 0.016), (0.0232, -0.066 + i * 0.022, -0.006), cord, (0.6, 0, 0), 0.0012))
            o.append(box((0.004, 0.0032, 0.016), (0.0236, -0.066 + i * 0.022, -0.006), cord, (-0.6, 0, 0), 0.0012))
        return o
    if name in ("PaddedSling", "SnapSling"):
        o = made("QuickSling")
        if name == "PaddedSling":
            o.append(box((0.046, 0.125, 0.010), (0, 0, 0.0445), mat((0.03, 0.032, 0.026), 0.95, 0), bevel=0.004))
        else:
            o += lathe([(0, 0.0001, bright), (0, 0.006, bright), (0.014, 0.006, bright), (0.016, 0.0035, bright), (0.026, 0.0035, bright)], Matrix.Translation((0.004, 0.126, 0.012)))
            o.append(box((0.006, 0.030, 0.005), (0.004, 0.165, 0.012), bright, bevel=0.002))
        return o


def lamp(at, energy, size, mid, k):
    o = bpy.data.objects.new("l", bpy.data.lights.new("l", "AREA"))
    o.data.energy, o.data.size = energy * k * k, size * k
    o.location = mid + Vector(at) * k
    o.rotation_euler = (-Vector(at)).to_track_quat("-Z", "Y").to_euler()
    bpy.context.collection.objects.link(o)


def draw(name, w, h, view, roll=0.0):
    """Everything there is, seen from `view`, filling the picture."""
    bpy.context.view_layer.update()
    for i in bpy.data.images:
        i.alpha_mode = "CHANNEL_PACKED"
    for m in bpy.data.materials:
        b = next((n for n in m.node_tree.nodes if n.type == "BSDF_PRINCIPLED"), None) if m.use_nodes else None
        if b and b.inputs["Base Color"].links:
            nt = m.node_tree
            add = nt.nodes.new("ShaderNodeMixRGB")
            add.blend_type, add.inputs[0].default_value, add.inputs[2].default_value = "ADD", 1.0, (0.014, 0.014, 0.0145, 1)
            nt.links.new(b.inputs["Base Color"].links[0].from_socket, add.inputs[1])
            nt.links.new(add.outputs[0], b.inputs["Base Color"])
    turn = (-Vector(view)).to_track_quat("-Z", "Y").to_matrix() @ Matrix.Rotation(roll, 3, "Z")
    co = []
    dg = bpy.context.evaluated_depsgraph_get()
    for o in bpy.data.objects:
        if o.type == "MESH":
            e = o.evaluated_get(dg)
            a = np.empty(len(e.data.vertices) * 3, np.float32)
            e.data.vertices.foreach_get("co", a)
            mw = np.array(o.matrix_world)
            co.append(a.reshape(-1, 3) @ mw[:3, :3].T + mw[:3, 3])
    q = np.concatenate(co) @ np.array(turn)
    lo, hi = q.min(0), q.max(0)
    mid = Vector(np.array(turn) @ ((lo + hi) / 2))
    W, H = w * 96, h * 96
    across = max((hi[0] - lo[0]) / 0.88, (hi[1] - lo[1]) / 0.90 * W / H)
    if W < H:
        cam_scale = across * H / W
    else:
        cam_scale = across
    s = bpy.context.scene
    s.render.engine = "CYCLES"
    s.cycles.device, s.cycles.samples, s.cycles.use_denoising, s.cycles.max_bounces = "CPU", 48, False, 4
    s.render.film_transparent = True
    s.render.resolution_x, s.render.resolution_y = W * 3, H * 3
    s.render.image_settings.file_format, s.render.image_settings.color_mode = "PNG", "RGBA"
    s.view_settings.view_transform, s.view_settings.look, s.view_settings.exposure = "Standard", "None", 0.75
    cam = bpy.data.objects.new("cam", bpy.data.cameras.new("cam"))
    bpy.context.collection.objects.link(cam)
    cam.data.type, cam.data.ortho_scale, cam.data.clip_start = "ORTHO", cam_scale, 0.001
    cam.matrix_world = Matrix.Translation(mid + Vector(view).normalized() * 2) @ turn.to_4x4()
    s.camera = cam
    s.world = bpy.data.worlds.new("w")
    s.world.use_nodes = True
    s.world.node_tree.nodes["Background"].inputs[0].default_value = (0.42, 0.45, 0.50, 1)
    s.world.node_tree.nodes["Background"].inputs[1].default_value = 0.8
    lamp((1.3, -0.4, 1.4), 24, 1.0, mid, 1)
    lamp((1.2, 0.9, -0.5), 7, 0.9, mid, 1)
    lamp((-0.7, 0.2, 1.5), 22, 0.35, mid, 1)
    big = os.path.join(OUT, name + "_big.png")
    s.render.filepath = big
    bpy.ops.render.render(write_still=True)
    p = np.asarray(Image.open(big).convert("RGBA"), np.float32) / 255
    p = np.dstack([p[..., :3] * p[..., 3:], p[..., 3:]]).reshape(H, 3, W, 3, 4).mean((1, 3))
    a = np.maximum(p[..., 3:], 1e-4)
    Image.fromarray(np.uint8(np.clip(np.dstack([p[..., :3] / a, p[..., 3:]]), 0, 1) * 255 + 0.5)).save(os.path.join(OUT, name + ".png"))
    os.remove(big)
    print("drawn", name, flush=True)


def keep(path, want):
    bpy.ops.import_scene.gltf(filepath=os.path.join(SRC, path + ".glb"))
    for o in [o for o in bpy.data.objects if o.type == "MESH"]:
        up, on = o, False
        while up:
            on, up = on or want(up.name), up.parent
        if not on:
            bpy.data.objects.remove(o, do_unlink=True)


jobs = [*LONG, *(p.lower() for p in MODS), *MAGS, *(p.lower() for p in PARTS), *(p.lower() for p in PIECES), *ROUNDS, "ammo12gflechette", *(p.lower() for p in MADE)]
for name in jobs:
    if ONLY and name not in ONLY:
        continue
    bpy.ops.wm.read_factory_settings(use_empty=True)
    if name in LONG:
        gun, w, h, by = LONG[name]
        keep(gun, lambda n: n.startswith(("Magazine_", "mag/steel")))
        for o in bpy.data.objects:
            if not o.parent:
                # (The game's up is Blender's, and its along is turned.)
                o.matrix_world = Matrix.Diagonal((by[0], by[2], by[1], 1)) @ o.matrix_world
        draw(name, w, h, (1.6, 0.9, 0.7))
    elif name in MAGS:
        gun, w, h = MAGS[name]
        keep(gun, lambda n: n.startswith("Magazine_"))
        if name == "magsterling":
            for o in bpy.data.objects:
                if not o.parent:
                    o.matrix_world = Matrix.Rotation(-math.pi / 2, 4, "Y") @ o.matrix_world
        draw(name, w, h, (1.6, 0.9, 0.7))
    elif name in ROUNDS or name == "ammo12gflechette":
        n = 5
        for i in range(n if name in ROUNDS else 3):
            if name in ROUNDS:
                cartridge(name, Matrix.Translation((0, -0.004 * i, -i * ROUNDS[name][0] * 0.00235)))
            else:
                b, g = mat(BRASS, 0.32), mat(GREEN, 0.45, 0)
                lathe([(y * 0.001, r * 0.001, m) for y, r, m in [(0, 0.1, b), (0, 11.2, b), (1.6, 11.2, b), (1.7, 10.4, b), (16, 10.4, b), (16.1, 10.2, g), (62, 10.2, g), (65, 9.0, g), (64.6, 0.2, g)]], Matrix.Translation((0, -0.006 * i, -0.024 * i)))
        draw(name, 1, 1, (1.7, 0.9, 0.9))
    else:
        part = next(p for p in [*PARTS, *MODS, *PIECES, *MADE] if p.lower() == name)
        if part in PARTS:
            keep("parts", lambda n: n.split(".")[0] == "part/" + part)
            w, h = PARTS[part]
        elif part in MODS:
            keep("mods", lambda n: n.split(".")[0] == "part/" + part)
            w, h = MODS[part]
        elif part in PIECES:
            gun, piece, w, h = PIECES[part]
            keep(gun, lambda n: n.startswith(piece))
        else:
            (w, h) = MADE[part]
            made(part)
        draw(name, w, h, (2.0, -1.5, 0.7) if part in ("NightSights", "FibreSights", "TallSights") else (2.0, 0.9, 0.55) if w == 1 else (2.0, 0.45, 0.55))
