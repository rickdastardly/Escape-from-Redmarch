"""Gun attachments, modelled from scratch: suppressors, a muzzle brake, a choke, a shell tube
extension, sight mounts, a 4x prism sight, a holographic sight, a 6x scope, a bipod, a hand stop, a
weapon light, a laser and a 20-round VSS magazine.
The frag and smoke grenades are here too: they stand upright, with their origin in the middle.

    blender -b --python tools/build_attachments.py -- OUT.glb [preview.png]

One node per part in assets/guns/attachments.glb, named "part/<ItemId>" (or
"part/<ItemId>@<gun>" where a gun needs its own version). Muzzle devices have their origin at the
thread, pointing down the barrel; lights and lasers at the middle of the barrel they clamp to;
sights at the middle of the rail's top face; side mounts and magazines sit in the gun's own grip
space (see src/arsenal.rs), so they need no offset.

There are no textures: each finish is a plain material, and worn edges and shading in the corners
are vertex colours, so everything stays smooth with no noise and no grain.

Working axes: +Y down the barrel, +Z up, +X right. glTF export turns that into the game's -Z, +Y, +X.
"""
import bpy, bmesh, math, os, random, sys
from mathutils import Matrix, Vector
from mathutils.bvhtree import BVHTree

args = sys.argv[sys.argv.index("--") + 1:]
OUT = os.path.abspath(args[0])
PREVIEW = os.path.abspath(args[1]) if len(args) > 1 else None

bpy.ops.wm.read_factory_settings(use_empty=True)
scene = bpy.context.scene

# name: (colour, roughness, metal, worn-edge colour, how strongly edges wear)
FINISH = {
    "anodised": ((0.022, 0.022, 0.024), 0.50, 0.35, (0.16, 0.16, 0.17), 0.55),
    "steel": ((0.035, 0.036, 0.038), 0.42, 0.75, (0.34, 0.34, 0.35), 0.8),
    "parkerised": ((0.045, 0.047, 0.046), 0.62, 0.55, (0.26, 0.26, 0.26), 0.6),
    "tan": ((0.23, 0.175, 0.11), 0.60, 0.15, (0.36, 0.33, 0.29), 0.5),
    "bright": ((0.42, 0.42, 0.44), 0.30, 1.0, (0.62, 0.62, 0.64), 0.5),
    "rubber": ((0.016, 0.016, 0.017), 0.85, 0.0, (0.03, 0.03, 0.03), 0.3),
    "polymer": ((0.024, 0.024, 0.025), 0.66, 0.0, (0.07, 0.07, 0.07), 0.5),
    "olive": ((0.060, 0.068, 0.034), 0.55, 0.10, (0.24, 0.25, 0.20), 0.7),
    "canister": ((0.17, 0.185, 0.175), 0.52, 0.20, (0.40, 0.41, 0.39), 0.7),
    "stencil": ((0.62, 0.60, 0.52), 0.6, 0.0, (0.62, 0.60, 0.52), 0.0),
    "bore": ((0.004, 0.004, 0.004), 0.9, 0.0, (0.004, 0.004, 0.004), 0.0),
    "mark": ((0.75, 0.74, 0.70), 0.7, 0.0, (0.75, 0.74, 0.70), 0.0),
}
# Finishes that stay as they are rather than going in the baked texture.
GLASS = {
    "lens": dict(color=(0.30, 0.42, 0.46, 0.30), rough=0.03, emit=None),
    # The red dot's front glass, which you look through: next to nothing.
    "clear": dict(color=(0.62, 0.70, 0.86, 0.05), rough=0.04, emit=None),
    "led": dict(color=(1.0, 0.97, 0.88, 1.0), rough=0.3, emit=(1.0, 0.95, 0.84)),
    "emitter": dict(color=(0.25, 0.0, 0.0, 1.0), rough=0.1, emit=(1.0, 0.03, 0.02)),
}


def material(name):
    m = bpy.data.materials.get(name)
    if m:
        return m
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    b = m.node_tree.nodes["Principled BSDF"]
    if name in GLASS:
        g = GLASS[name]
        b.inputs["Base Color"].default_value = (*g["color"][:3], 1)
        b.inputs["Alpha"].default_value = g["color"][3]
        b.inputs["Roughness"].default_value = g["rough"]
        if g["color"][3] < 1:
            m.blend_method = "BLEND"
        if g["emit"]:
            b.inputs["Emission Color"].default_value = (*g["emit"], 1)
            b.inputs["Emission Strength"].default_value = 1.0
    else:
        _, r, me, _, _ = FINISH[name]
        vc = m.node_tree.nodes.new("ShaderNodeVertexColor")
        vc.layer_name = "Col"
        m.node_tree.links.new(vc.outputs[0], b.inputs["Base Color"])
        b.inputs["Roughness"].default_value = r
        b.inputs["Metallic"].default_value = me
    return m


# ---- building blocks ---------------------------------------------------------------------
def finish(o, mat, bevel=0.0, seg=3):
    o.data.materials.clear()
    o.data.materials.append(material(mat))
    if bevel:
        md = o.modifiers.new("bevel", "BEVEL")
        md.width, md.segments, md.limit_method, md.angle_limit = bevel, seg, "ANGLE", math.radians(35)
        md.harden_normals = False
    for p in o.data.polygons:
        p.use_smooth = True
    o.data.use_auto_smooth = True
    o.data.auto_smooth_angle = math.radians(38)
    return o


def mesh(name, verts, faces):
    me = bpy.data.meshes.new(name)
    me.from_pydata(verts, [], faces)
    me.validate()
    o = bpy.data.objects.new(name, me)
    scene.collection.objects.link(o)
    bm = bmesh.new()
    bm.from_mesh(me)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    bm.to_mesh(me)
    bm.free()
    return o


def lathe(profile, mat, seg=56, at=(0, 0, 0), bevel=0.0, flats=None):
    """Turn (y, r) points round the barrel's axis. A radius of 0 closes the end."""
    vs, fs, rings = [], [], []
    for y, r in profile:
        if r <= 1e-6:
            rings.append([len(vs)])
            vs.append((at[0], at[1] + y, at[2]))
        else:
            rings.append(list(range(len(vs), len(vs) + seg)))
            for i in range(seg):
                a = math.tau * i / seg
                vs.append((at[0] + r * math.cos(a), at[1] + y, at[2] + r * math.sin(a)))
    for a, b in zip(rings, rings[1:]):
        for i in range(seg):
            j = (i + 1) % seg
            if len(a) == 1 and len(b) == 1:
                continue
            if len(a) == 1:
                fs.append((a[0], b[i], b[j]))
            elif len(b) == 1:
                fs.append((a[i], a[j], b[0]))
            else:
                fs.append((a[i], a[j], b[j], b[i]))
    return finish(mesh("lathe", vs, fs), mat, bevel, 2)


def box(size, at, mat, bevel=0.0012, rot=(0, 0, 0)):
    x, y, z = (s / 2 for s in size)
    vs = [(sx * x, sy * y, sz * z) for sx in (-1, 1) for sy in (-1, 1) for sz in (-1, 1)]
    fs = [(0, 1, 3, 2), (4, 6, 7, 5), (0, 4, 5, 1), (2, 3, 7, 6), (0, 2, 6, 4), (1, 5, 7, 3)]
    o = mesh("box", vs, fs)
    o.data.transform(Matrix.Translation(at) @ (Matrix.Rotation(rot[2], 4, "Z") @ Matrix.Rotation(rot[1], 4, "Y") @ Matrix.Rotation(rot[0], 4, "X")))
    return finish(o, mat, bevel)


def prism(poly, axis, lo, hi, mat, bevel=0.0012):
    """Extrude a 2D outline. axis "y": points are (x, z), run along the barrel. axis "x": points
    are (y, z), run across it."""
    n = len(poly)
    put = (lambda p, t: (p[0], t, p[1])) if axis == "y" else (lambda p, t: (t, p[0], p[1]))
    vs = [put(p, lo) for p in poly] + [put(p, hi) for p in poly]
    fs = [tuple(range(n)), tuple(range(n, 2 * n))] + [(i, (i + 1) % n, n + (i + 1) % n, n + i) for i in range(n)]
    return finish(mesh("prism", vs, fs), mat, bevel)


def rod(r, a, b, mat, seg=28, bevel=0.0006):
    a, b = Vector(a), Vector(b)
    d = b - a
    o = lathe([(0, 0), (0, r), (d.length, r), (d.length, 0)], mat, seg, bevel=bevel)
    o.data.transform(Matrix.Translation(a) @ d.to_track_quat("Y", "Z").to_matrix().to_4x4())
    return o


def cut(o, *tools):
    """Take `tools` out of `o`."""
    for t in tools:
        md = o.modifiers.new("cut", "BOOLEAN")
        md.operation, md.solver, md.object = "DIFFERENCE", "EXACT", t
        # The hole comes before any bevel, so its edges are softened too.
        while o.modifiers.find(md.name) > 0 and o.modifiers[o.modifiers.find(md.name) - 1].type == "BEVEL":
            bpy.context.view_layer.objects.active = o
            bpy.ops.object.modifier_move_up(modifier=md.name)
        t.hide_render = True
        DROP.append(t)
    return o


DROP = []


def rail(y0, y1, top, mat="anodised", x=0.0):
    """A Picatinny rail with its top face at height `top`."""
    w, n = 0.0212, 0.0155
    base = prism([(x - n / 2, top - 0.0098), (x + n / 2, top - 0.0098), (x + n / 2, top - 0.0062), (x + w / 2, top - 0.0046), (x + w / 2, top - 0.0028), (x - w / 2, top - 0.0028), (x - w / 2, top - 0.0046), (x - n / 2, top - 0.0062)], "y", y0, y1, mat, 0.0005)
    out = [base]
    pitch, tooth = 0.01, 0.0048
    count = int((y1 - y0 - tooth) / pitch) + 1
    start = (y0 + y1) / 2 - (count - 1) * pitch / 2
    for i in range(count):
        c = start + i * pitch
        out.append(prism([(x - w / 2, top - 0.0030), (x + w / 2, top - 0.0030), (x + w / 2, top - 0.0022), (x + w / 2 - 0.0022, top), (x - w / 2 + 0.0022, top), (x - w / 2, top - 0.0022)], "y", c - tooth / 2, c + tooth / 2, mat, 0.0004))
    return out


def hexbolt(at, axis, mat="steel", r=0.0036, h=0.0034):
    a = Vector(at)
    return rod(r, a, a + Vector(axis) * h, mat, 6, 0.0004)


# ---- the parts -----------------------------------------------------------------------------
def suppressor762():
    p = [(-0.004, 0.0095), (-0.004, 0.0128), (0.016, 0.0128), (0.019, 0.0165), (0.026, 0.0195)]
    y = 0.026
    for _ in range(5):
        p += [(y + 0.0245, 0.0195), (y + 0.026, 0.0182), (y + 0.029, 0.0182), (y + 0.0305, 0.0195)]
        y += 0.0305
    p += [(0.19, 0.0195), (0.196, 0.0172), (0.196, 0.0062), (0.186, 0.0062), (0.186, 0.0)]
    body = lathe(p, "parkerised", 64, bevel=0.0006)
    out = [body, lathe([(0.1855, 0), (0.1855, 0.0061), (0.1965, 0.0048), (0.1965, 0.0)], "bore", 40)]
    # A knurled locking collar and two wrench flats.
    for i in range(20):
        a = math.tau * i / 20
        out.append(box((0.0022, 0.012, 0.0016), (0.0131 * math.cos(a), 0.007, 0.0131 * math.sin(a)), "steel", 0.0004, (0, -a, 0)))
    return out


def suppressor545():
    p = [(-0.004, 0.0095), (-0.004, 0.0150), (0.020, 0.0150), (0.024, 0.0178), (0.060, 0.0178), (0.0615, 0.0168), (0.0645, 0.0168), (0.066, 0.0178), (0.162, 0.0178), (0.1635, 0.0168), (0.1665, 0.0168), (0.168, 0.0178), (0.176, 0.0178), (0.180, 0.0160), (0.180, 0.0056), (0.170, 0.0056), (0.170, 0.0)]
    body = lathe(p, "anodised", 64, bevel=0.0006)
    # Long flutes round the middle.
    flutes = []
    for i in range(8):
        a = math.tau * (i + 0.5) / 8
        flutes.append(rod(0.0042, (0.0205 * math.cos(a), 0.074, 0.0205 * math.sin(a)), (0.0205 * math.cos(a), 0.154, 0.0205 * math.sin(a)), "anodised", 20, 0))
    cut(body, *flutes)
    out = [body, lathe([(0.1695, 0), (0.1695, 0.0055), (0.1805, 0.0042), (0.1805, 0.0)], "bore", 40)]
    for z in (-1, 1):
        out.append(box((0.018, 0.010, 0.0016), (0, 0.009, z * 0.0148), "steel", 0.0004))
    return out


def suppressor_pistol():
    p = [(-0.003, 0.0060), (-0.003, 0.0105), (0.010, 0.0105), (0.0125, 0.0148)]
    y = 0.0125
    for _ in range(3):
        p += [(y + 0.030, 0.0148), (y + 0.0312, 0.0139), (y + 0.0338, 0.0139), (y + 0.035, 0.0148)]
        y += 0.035
    p += [(0.128, 0.0148), (0.132, 0.0130), (0.132, 0.0060), (0.124, 0.0060), (0.124, 0.0)]
    return [lathe(p, "anodised", 56, bevel=0.0005), lathe([(0.1235, 0), (0.1235, 0.0059), (0.1323, 0.0050), (0.1323, 0.0)], "bore", 36)]


def muzzle_brake():
    p = [(-0.004, 0.0095), (-0.004, 0.0120), (0.014, 0.0120), (0.0155, 0.0112), (0.0185, 0.0112), (0.020, 0.0124), (0.066, 0.0124), (0.069, 0.0108), (0.069, 0.0052), (0.0, 0.0052)]
    body = lathe(p, "steel", 56, bevel=0.0005)
    ports = [box((0.05, 0.0125, 0.0125), (0, y, 0.0005), "steel", 0.0) for y in (0.031, 0.051)]
    vents = [rod(0.0021, (sx * 0.004, y, 0.004), (sx * 0.010, y, 0.02), "steel", 16, 0) for y in (0.0245, 0.041, 0.061) for sx in (-1, 1)]
    cut(body, *ports, *vents)
    return [body]


def choke():
    p = [(-0.012, 0.0110), (-0.012, 0.0142), (0.020, 0.0142), (0.0215, 0.0134), (0.0235, 0.0134), (0.025, 0.0142), (0.046, 0.0142), (0.050, 0.0128), (0.050, 0.0086), (0.034, 0.0082), (0.034, 0.0)]
    out = [lathe(p, "steel", 56, bevel=0.0005), lathe([(0.0335, 0), (0.0335, 0.0081), (0.0502, 0.0086), (0.0502, 0.0084), (0.036, 0.0079), (0.036, 0)], "bore", 40)]
    for i in range(16):
        a = math.tau * i / 16
        out.append(box((0.0016, 0.017, 0.0014), (0.0143 * math.cos(a), 0.036, 0.0143 * math.sin(a)), "steel", 0.0003, (0, -a, 0)))
    return out


def shell_tube():
    # Origin on the magazine tube's axis at its front end; the barrel is 3 cm above.
    p = [(-0.030, 0.0135), (-0.030, 0.0150), (-0.012, 0.0150), (-0.0105, 0.0128), (0.128, 0.0128), (0.130, 0.0138), (0.146, 0.0138), (0.150, 0.0118), (0.150, 0.0)]
    out = [lathe(p, "parkerised", 56, bevel=0.0005)]
    up = 0.030
    # The clamp to the barrel.
    for r, z in ((0.0162, 0.0), (0.0150, up)):
        ring = lathe([(0.088, r - 0.0035), (0.088, r), (0.106, r), (0.106, r - 0.0035), (0.088, r - 0.0035)], "anodised", 48, (0, 0, z), bevel=0.0005)
        out.append(ring)
    out.append(box((0.011, 0.018, 0.010), (0, 0.097, up / 2), "anodised", 0.0008))
    out += [hexbolt((s * 0.0054, 0.097, up / 2), (s, 0, 0)) for s in (-1, 1)]
    return out


def side_mount(rail_lo, rail_hi, x_rail, y0, y1, top, plate=0.0085, x=0.0):
    """Clamps to the dovetail on the receiver's left side and carries a rail over the top cover.
    `rail_lo..hi` is the dovetail's height, `x_rail` its outer face, `top` the new rail's top."""
    mid, h = (y0 + y1) / 2, rail_hi - rail_lo
    xo = x_rail - plate
    out = [
        # The clamp block, with its jaws round the dovetail.
        prism([(xo, rail_lo - 0.005), (x_rail + 0.0012, rail_lo - 0.005), (x_rail + 0.0012, rail_lo), (x_rail - 0.0012, rail_lo + 0.003), (x_rail - 0.0012, rail_hi - 0.003), (x_rail + 0.0012, rail_hi), (x_rail + 0.0012, rail_hi + 0.004), (xo, rail_hi + 0.004)], "y", y0 + 0.008, y1 - 0.008, "anodised", 0.0011),
    ]
    # The arm up and over, with two windows cut in it to save weight.
    wall = 0.0052
    shoulder = top - 0.0125
    arm = prism([(xo + 0.0005, rail_hi - 0.002), (xo + 0.0005 + wall, rail_hi - 0.002), (xo + 0.0005 + wall, shoulder - 0.012), (x - 0.008, shoulder - 0.0005), (x + 0.0085, shoulder), (x + 0.0085, top - 0.0088), (x - 0.0095, top - 0.0088), (xo + 0.0005, shoulder - 0.006)], "y", mid - 0.036, mid + 0.036, "anodised", 0.0011)
    zc = (rail_hi + shoulder) / 2 - 0.004
    cut(arm, *[box((0.05, 0.022, max(shoulder - rail_hi - 0.022, 0.008)), (xo, mid + d, zc), "anodised", 0.0) for d in (-0.0165, 0.0165)])
    out.append(arm)
    out += rail(y0 + 0.002, y1 - 0.002, top, x=x)
    # The locking lever and two screws.
    out.append(rod(0.0062, (xo + 0.001, mid - 0.004, rail_lo + h / 2), (xo - 0.0052, mid - 0.004, rail_lo + h / 2), "steel", 32))
    out.append(box((0.0036, 0.034, 0.0075), (xo - 0.0035, mid + 0.013, rail_lo + h / 2 - 0.0015), "steel", 0.0012, (0.10, 0, 0)))
    out += [hexbolt((xo + 0.0005, mid + d, rail_lo + h / 2), (-1, 0, 0)) for d in (-0.037, 0.043)]
    return out


def prism_sight():
    ax = 0.036
    out = []
    # Housing: a chunky body with a wedge-shaped hump over the prism.
    out.append(prism([(-0.034, 0.010), (0.030, 0.010), (0.036, 0.020), (0.036, 0.050), (0.026, 0.0545), (-0.020, 0.0545), (-0.036, 0.050), (-0.036, 0.018)], "x", -0.0165, 0.0165, "anodised", 0.0035))
    out.append(prism([(-0.024, 0.052), (0.020, 0.052), (0.012, 0.0585), (-0.014, 0.0585)], "x", -0.0115, 0.0115, "anodised", 0.0016))
    # Objective and eyepiece (the bells are hollow, so the glass sits back inside).
    out.append(lathe([(0.034, 0.0), (0.034, 0.0165), (0.050, 0.0185), (0.069, 0.0185), (0.071, 0.0175), (0.071, 0.0160), (0.052, 0.0155), (0.052, 0.0)], "anodised", 64, (0, 0, ax), bevel=0.0005))
    out.append(lathe([(-0.034, 0.0), (-0.034, 0.0170), (-0.046, 0.0170), (-0.047, 0.0185), (-0.068, 0.0200), (-0.072, 0.0192), (-0.072, 0.0165), (-0.056, 0.0150), (-0.056, 0.0)], "rubber", 64, (0, 0, ax), bevel=0.0005))
    for y in (-0.050, -0.0545, -0.059, -0.0635):
        out.append(lathe([(y - 0.0011, 0.0185), (y - 0.0008, 0.0203), (y + 0.0008, 0.0203), (y + 0.0011, 0.0185)], "rubber", 64, (0, 0, ax)))
    out.append(lathe([(0.0545, 0.0), (0.0545, 0.0156)], "lens", 48, (0, 0, ax)))
    out.append(lathe([(-0.0585, 0.0152), (-0.0585, 0.0)], "lens", 48, (0, 0, ax)))
    # Turrets with knurled caps, elevation on top and windage on the right.
    for base, d in (((0, 0.004, 0.0575), Vector((0, 0, 1))), ((0.0160, 0.004, ax + 0.004), Vector((1, 0, 0)))):
        b = Vector(base)
        out.append(rod(0.0098, b, b + d * 0.0045, "anodised", 48))
        out.append(rod(0.0088, b + d * 0.0045, b + d * 0.0125, "anodised", 48, 0.0008))
        side = Vector((0, 1, 0))
        other = d.cross(side)
        for i in range(24):
            a = math.tau * i / 24
            c = b + d * 0.0087 + (side * math.cos(a) + other * math.sin(a)) * 0.0088
            out.append(rod(0.00055, c - d * 0.0032, c + d * 0.0032, "anodised", 8, 0))
        out.append(rod(0.0011, b + d * 0.0126 + side * 0.0055, b + d * 0.0128 + side * 0.0055, "mark", 12, 0))
    # Illumination dial, left.
    out.append(rod(0.0105, (-0.0160, -0.012, ax + 0.002), (-0.0245, -0.012, ax + 0.002), "polymer", 48, 0.0009))
    out.append(box((0.0016, 0.0024, 0.013), (-0.0248, -0.012, ax + 0.002), "polymer", 0.0005))
    # Mount: base, clamp bar and two throw levers.
    out.append(prism([(-0.0125, 0.0), (0.0125, 0.0), (0.0150, 0.013), (-0.0150, 0.013)], "y", -0.030, 0.028, "anodised", 0.0012))
    out.append(box((0.0050, 0.056, 0.0105), (-0.0128, -0.001, -0.0012), "anodised", 0.0012))
    out.append(box((0.0050, 0.050, 0.0105), (0.0128, -0.001, -0.0012), "anodised", 0.0012))
    for y in (-0.018, 0.016):
        out.append(hexbolt((0.0150, y, 0.0), (1, 0, 0), r=0.0042, h=0.0038))
    return out


def red_dot():
    # A micro tube sight. The lit dot itself is added in the game (src/guns.rs), 2.85 cm above
    # the rail.
    ax = 0.0285
    out = [
        prism([(-0.0118, 0.0), (0.0118, 0.0), (0.0128, 0.004), (0.0085, 0.0095), (0.0085, 0.0165), (-0.0085, 0.0165), (-0.0085, 0.0095), (-0.0128, 0.004)], "y", -0.0185, 0.0185, "anodised", 0.0010),
        box((0.0048, 0.030, 0.0140), (0.0128, 0, -0.0030), "anodised", 0.0011),
        box((0.0040, 0.030, 0.0090), (-0.0124, 0, -0.0012), "anodised", 0.0009),
        rod(0.0052, (0.0148, 0, -0.0020), (0.0205, 0, -0.0020), "steel", 32, 0.0007),
        box((0.0010, 0.0014, 0.0080), (0.0206, 0, -0.0020), "bore", 0.0),
        # The tube, open right through, with a hood at each end.
        lathe([(-0.0320, 0.0126), (-0.0320, 0.0149), (-0.0245, 0.0152), (-0.0235, 0.0143), (0.0225, 0.0143), (0.0235, 0.0153), (0.0350, 0.0156), (0.0355, 0.0150), (0.0355, 0.0127), (-0.0320, 0.0126)], "anodised", 64, (0, 0, ax), bevel=0.0004),
        lathe([(0.0240, 0.0), (0.0240, 0.0127)], "clear", 48, (0, 0, ax)),
        # Brightness dial on the left.
        rod(0.0085, (-0.0128, -0.006, ax), (-0.0212, -0.006, ax), "polymer", 40, 0.0009),
        box((0.0008, 0.0018, 0.0095), (-0.0214, -0.006, ax), "mark", 0.0),
    ]
    # Capped turrets, elevation on top and windage on the right.
    for b, d in ((Vector((0, 0.002, ax + 0.0130)), Vector((0, 0, 1))), (Vector((0.0130, 0.002, ax)), Vector((1, 0, 0)))):
        out.append(rod(0.0078, b, b + d * 0.0045, "anodised", 40))
        out.append(rod(0.0071, b + d * 0.0045, b + d * 0.0098, "anodised", 40, 0.0008))
        side = Vector((0, 1, 0))
        other = d.cross(side)
        for i in range(18):
            a = math.tau * i / 18
            c = b + d * 0.0071 + (side * math.cos(a) + other * math.sin(a)) * 0.0071
            out.append(rod(0.0005, c - d * 0.0021, c + d * 0.0021, "anodised", 8, 0))
    return out


def clamp(r, mat="anodised", y0=-0.010, y1=0.010):
    ring = lathe([(y0, r), (y0, r + 0.0034), (y1, r + 0.0034), (y1, r), (y0, r)], mat, 48, bevel=0.0005)
    return [ring, box((0.010, y1 - y0, 0.0055), (0.0, 0, -(r + 0.0040)), mat, 0.0008), hexbolt((0.0048, 0, -(r + 0.0040)), (1, 0, 0), r=0.0026, h=0.0024)]


def weapon_light():
    # Clamped under and to the left of the barrel.
    out = clamp(0.0098)
    x, z = -0.0235, -0.0095
    out.append(box((0.0125, 0.017, 0.010), (-0.0145, 0, -0.0055), "anodised", 0.0012, (0, 0.35, 0)))
    out.append(lathe([(-0.050, 0.0), (-0.050, 0.0085), (-0.048, 0.0100), (-0.034, 0.0100), (-0.0325, 0.0092), (-0.0305, 0.0092), (-0.029, 0.0104), (0.018, 0.0104), (0.026, 0.0140), (0.046, 0.0140), (0.048, 0.0132), (0.048, 0.0118), (0.040, 0.0112), (0.030, 0.0040), (0.030, 0.0)], "anodised", 56, (x, 0, z), bevel=0.0005))
    # The reflector shows bright, with the lamp in the middle and the glass over it.
    out.append(lathe([(0.0405, 0.0111), (0.0312, 0.0042), (0.0312, 0.0)], "bright", 48, (x, 0, z)))
    out.append(lathe([(0.0318, 0.0), (0.0335, 0.0026), (0.0318, 0.0040)], "led", 32, (x, 0, z)))
    out.append(lathe([(0.0440, 0.0), (0.0440, 0.0117)], "lens", 48, (x, 0, z)))
    for i in range(16):
        a = math.tau * i / 16
        c = Vector((x + 0.0140 * math.cos(a), 0.0, z + 0.0140 * math.sin(a)))
        out.append(rod(0.0008, c + Vector((0, 0.030, 0)), c + Vector((0, 0.043, 0)), "anodised", 8, 0))
    out.append(rod(0.0062, (x, -0.050, z), (x, -0.0535, z), "rubber", 32, 0.0012))
    return out


def laser():
    out = clamp(0.0098)
    x, z = -0.0235, -0.0060
    out.append(box((0.011, 0.016, 0.010), (-0.0140, 0, -0.0040), "tan", 0.0012, (0, 0.25, 0)))
    out.append(prism([(x - 0.0095, z - 0.0115), (x + 0.0095, z - 0.0115), (x + 0.0110, z - 0.0080), (x + 0.0110, z + 0.0090), (x + 0.0080, z + 0.0125), (x - 0.0080, z + 0.0125), (x - 0.0110, z + 0.0090), (x - 0.0110, z - 0.0080)], "y", -0.028, 0.030, "tan", 0.0014))
    out.append(lathe([(0.029, 0.0), (0.029, 0.0064), (0.0335, 0.0064), (0.0345, 0.0056), (0.0345, 0.0042), (0.031, 0.0038), (0.031, 0.0)], "steel", 40, (x, 0, z + 0.0035), bevel=0.0003))
    out.append(lathe([(0.0316, 0.0), (0.0316, 0.0037)], "emitter", 32, (x, 0, z + 0.0035)))
    out.append(rod(0.0030, (x - 0.0035, 0.029, z - 0.0070), (x - 0.0035, 0.0318, z - 0.0070), "bore", 24, 0.0003))
    out.append(rod(0.0044, (x + 0.002, -0.014, z + 0.0120), (x + 0.002, -0.014, z + 0.0142), "rubber", 28, 0.0008))
    out.append(rod(0.0030, (x - 0.0110, 0.012, z + 0.002), (x - 0.0126, 0.012, z + 0.002), "steel", 24, 0.0004))
    out.append(box((0.0006, 0.020, 0.0022), (x - 0.0111, -0.010, z + 0.004), "mark", 0.0))
    return out


def vss_mag():
    # The 10-round magazine leans forward 11 degrees; this carries on where it stops, in the
    # gun's own space (the old floor plate disappears inside it).
    a = math.radians(11.5)
    out = []
    lean = Matrix.Translation((0, 0.1545, -0.0850)) @ Matrix.Rotation(a, 4, "X")
    parts = [
        prism([(-0.0330, 0.0), (0.0330, 0.0), (0.0340, -0.052), (-0.0320, -0.052)], "x", -0.0132, 0.0132, "polymer", 0.0022),
        prism([(-0.0350, -0.051), (0.0370, -0.051), (0.0370, -0.059), (-0.0350, -0.059)], "x", -0.0148, 0.0148, "polymer", 0.0018),
        prism([(-0.0362, 0.0085), (0.0362, 0.0085), (0.0362, -0.004), (-0.0362, -0.004)], "x", -0.0156, 0.0156, "polymer", 0.0014),
    ]
    for z in (-0.013, -0.023, -0.033, -0.043):
        parts.append(box((0.0276, 0.048, 0.0028), (0, 0.0, z), "polymer", 0.0009))
    for o in parts:
        o.data.transform(lean)
        out.append(o)
    return out


def rail_cover():
    """A top cover for the L1A1 with a rail along it, in the gun's own space. It goes over the
    pressed one (whose profile this follows a millimetre out), open where the cases come out."""
    side = [(0.0146, 0.0405), (0.0143, 0.0428), (0.0135, 0.0470), (0.0118, 0.0514), (0.0092, 0.0556), (0.0082, 0.0630)]
    x = 0.0004
    body = prism([(x + a, b) for a, b in side] + [(x - a, b) for a, b in reversed(side)], "y", -0.0235, 0.1930, "anodised", 0.0007)
    cut(body, box((0.03, 0.088, 0.03), (x + 0.0195, 0.157, 0.0410), "anodised", 0.0))
    out = [body] + rail(-0.0200, 0.1890, 0.0722, x=x)
    out += [hexbolt((x - 0.0128, y, 0.0470), (-1, 0, 0.35), h=0.0026) for y in (-0.008, 0.085, 0.178)]
    return out


def holo_sight():
    """A holographic sight: a hooded square window on a flat battery box. The ring and dot are added
    in the game, `HOLO_AXIS` above the rail."""
    ax = 0.0340
    out = [
        # The box, sloped at the front, and the hood round the window.
        prism([(-0.047, 0.001), (0.047, 0.001), (0.049, 0.006), (0.044, 0.0165), (0.006, 0.0190), (-0.043, 0.0190), (-0.047, 0.015)], "x", -0.0155, 0.0155, "anodised", 0.0016),
    ]
    hood = prism([(-0.0200, 0.0165), (0.0200, 0.0165), (0.0215, 0.0190), (0.0215, 0.0480), (0.0165, 0.0530), (-0.0165, 0.0530), (-0.0215, 0.0480), (-0.0215, 0.0190)], "y", -0.004, 0.034, "anodised", 0.0014)
    cut(hood, prism([(-0.0160, 0.0205), (0.0160, 0.0205), (0.0178, 0.0225), (0.0178, 0.0458), (0.0140, 0.0494), (-0.0140, 0.0494), (-0.0178, 0.0458), (-0.0178, 0.0225)], "y", -0.02, 0.05, "anodised", 0.0))
    out.append(hood)
    # The pane, at the front.
    out.append(box((0.0350, 0.0009, 0.0285), (0, 0.0275, 0.0350), "clear", 0.0))
    # Slots in the hood's cheeks, brightness keys at the back, a battery cap and the clamp.
    for sx in (-1, 1):
        for y in (0.006, 0.015, 0.024):
            out.append(box((0.0012, 0.0045, 0.0150), (sx * 0.0214, y, 0.0340), "bore", 0.0004))
    for x in (-0.0072, 0.0, 0.0072):
        out.append(box((0.0056, 0.0022, 0.0048), (x, -0.0470, 0.0100), "rubber", 0.0007))
    out.append(rod(0.0074, (0.0150, 0.028, 0.0095), (0.0192, 0.028, 0.0095), "polymer", 36, 0.0008))
    out.append(box((0.0008, 0.0090, 0.0014), (0.0193, 0.028, 0.0095), "mark", 0.0))
    for sx in (-1, 1):
        out.append(box((0.0042, 0.062, 0.0100), (sx * 0.0126, -0.004, -0.0010), "anodised", 0.0010))
    out.append(rod(0.0060, (0.0140, -0.022, -0.0010), (0.0190, -0.022, -0.0010), "steel", 32, 0.0008))
    out.append(box((0.0034, 0.030, 0.0068), (0.0192, -0.010, -0.0010), "steel", 0.0012))
    out += [hexbolt((0.0155, y, 0.0125), (1, 0, 0), r=0.0024, h=0.0016) for y in (-0.030, 0.004)]
    return out


def long_scope():
    """A six-power rifle scope on two rings: a slim tube, a wide front bell and capped turrets."""
    ax = 0.036
    out = [
        lathe([(-0.112, 0.0166), (-0.112, 0.0198), (-0.108, 0.0204), (-0.078, 0.0198), (-0.068, 0.0186), (-0.056, 0.0132), (-0.050, 0.0127), (0.078, 0.0127), (0.092, 0.0142), (0.128, 0.0222), (0.140, 0.0232), (0.176, 0.0232), (0.180, 0.0224), (0.180, 0.0206), (0.150, 0.0198), (0.150, 0.0)], "anodised", 72, (0, 0, ax), bevel=0.0006),
        lathe([(-0.112, 0.0168), (-0.092, 0.0158), (-0.092, 0.0)], "bore", 48, (0, 0, ax)),
        lathe([(0.1535, 0.0), (0.1520, 0.0196)], "lens", 56, (0, 0, ax)),
        lathe([(-0.0960, 0.0158), (-0.0975, 0.0)], "lens", 56, (0, 0, ax)),
        # The saddle the turrets stand on.
        lathe([(-0.018, 0.0124), (-0.016, 0.0152), (0.016, 0.0152), (0.018, 0.0124)], "anodised", 64, (0, 0, ax), bevel=0.0006),
    ]
    # A ribbed focus ring on the eyepiece.
    for i in range(30):
        a = math.tau * i / 30
        c = Vector((0.0200 * math.cos(a), 0, ax + 0.0200 * math.sin(a)))
        out.append(rod(0.0009, c + Vector((0, -0.101, 0)), c + Vector((0, -0.086, 0)), "rubber", 8, 0))
    for d in (Vector((0, 0, 1)), Vector((1, 0, 0))):
        b = Vector((0, 0, ax)) + d * 0.0140
        out.append(rod(0.0112, b, b + d * 0.0052, "anodised", 48, 0.0006))
        out.append(rod(0.0100, b + d * 0.0052, b + d * 0.0180, "anodised", 48, 0.0010))
        side, other = Vector((0, 1, 0)), d.cross(Vector((0, 1, 0)))
        for i in range(28):
            a = math.tau * i / 28
            c = b + d * 0.0122 + (side * math.cos(a) + other * math.sin(a)) * 0.0100
            out.append(rod(0.0006, c - d * 0.0042, c + d * 0.0042, "anodised", 8, 0))
        for i in range(0, 12):
            a = math.tau * i / 12
            c = b + d * 0.0030 + (side * math.cos(a) + other * math.sin(a)) * 0.0113
            out.append(rod(0.00045, c - d * 0.0012, c + d * 0.0012, "mark", 6, 0))
    # Two rings, split across the middle, on a one-piece base.
    out.append(prism([(-0.0125, 0.0), (0.0125, 0.0), (0.0110, 0.0085), (-0.0110, 0.0085)], "y", -0.046, 0.058, "anodised", 0.0011))
    for y in (-0.036, 0.048):
        out.append(lathe([(y - 0.0095, 0.0124), (y - 0.0095, 0.0162), (y + 0.0095, 0.0162), (y + 0.0095, 0.0124)], "anodised", 56, (0, 0, ax), bevel=0.0007))
        out.append(prism([(-0.0095, 0.006), (0.0095, 0.006), (0.0085, ax - 0.012), (-0.0085, ax - 0.012)], "y", y - 0.0095, y + 0.0095, "anodised", 0.0010))
        for sx in (-1, 1):
            out.append(box((0.0070, 0.0186, 0.0085), (sx * 0.0178, y, ax), "anodised", 0.0011))
            out += [hexbolt((sx * 0.0178, y + e, ax + 0.0040), (0, 0, 1), r=0.0023, h=0.0018) for e in (-0.0048, 0.0048)]
        out.append(box((0.0046, 0.018, 0.0100), (0.0128, y, -0.0012), "anodised", 0.0010))
        out.append(box((0.0046, 0.018, 0.0100), (-0.0128, y, -0.0012), "anodised", 0.0010))
        out.append(hexbolt((0.0150, y, -0.0010), (1, 0, 0), r=0.0044, h=0.0042))
    return out


def brake556():
    """A three-chamber brake for the 5.56 rifles, slanted ports each side. Slides over the thread."""
    p = [(-0.004, 0.0088), (-0.004, 0.0112), (0.010, 0.0112), (0.0115, 0.0104), (0.0145, 0.0104), (0.016, 0.0122), (0.060, 0.0122), (0.064, 0.0106), (0.064, 0.0040), (0.0, 0.0040)]
    body = lathe(p, "parkerised", 56, bevel=0.0005)
    ports = [box((0.05, 0.0072, 0.0140), (0, y, 0.0004), "steel", 0.0, (0.30, 0, 0)) for y in (0.0245, 0.0375, 0.0505)]
    vents = [rod(0.0017, (0, y, 0.004), (0, y, 0.02), "steel", 16, 0) for y in (0.0310, 0.0440)]
    cut(body, *ports, *vents)
    out = [body]
    # Two flats for a spanner.
    out += [box((0.0150, 0.0085, 0.0012), (0, 0.004, z * 0.0109), "parkerised", 0.0003) for z in (-1, 1)]
    return out


def bipod():
    """Clamps under the barrel, legs folded forward along it."""
    out = [
        lathe([(-0.012, 0.0098), (-0.012, 0.0134), (0.012, 0.0134), (0.012, 0.0098), (-0.012, 0.0098)], "anodised", 48, bevel=0.0006),
        box((0.026, 0.026, 0.0110), (0, 0, -0.0175), "anodised", 0.0014),
        rod(0.0050, (-0.0215, 0.002, -0.0225), (0.0215, 0.002, -0.0225), "steel", 28, 0.0006),
        hexbolt((0.0128, -0.006, -0.0165), (1, 0, 0), r=0.0030, h=0.0028),
    ]
    for sx in (-1, 1):
        x, z = sx * 0.0165, -0.0250
        out += [
            box((0.0085, 0.022, 0.0130), (x, 0.006, z + 0.0015), "anodised", 0.0016),
            rod(0.0056, (x, 0.012, z), (x, 0.098, z - 0.0035), "anodised", 32, 0.0006),
            lathe([(0.090, 0.0060), (0.090, 0.0074), (0.102, 0.0074), (0.102, 0.0060)], "steel", 32, (x, 0, z - 0.0034), bevel=0.0005),
            rod(0.0040, (x, 0.098, z - 0.0035), (x, 0.148, z - 0.0055), "bright", 28, 0.0004),
            rod(0.0066, (x, 0.146, z - 0.0055), (x, 0.162, z - 0.0060), "rubber", 28, 0.0016),
        ]
        # Notches the leg locks in, and the coil that throws it down.
        out += [rod(0.0043, (x, y, z - 0.0036 - (y - 0.098) * 0.04), (x, y + 0.0016, z - 0.0036 - (y - 0.098) * 0.04), "steel", 24, 0) for y in (0.110, 0.120, 0.130, 0.140)]
        out += [rod(0.0009, (x + sx * 0.0050, y, z + 0.0050), (x - sx * 0.0050, y + 0.0014, z + 0.0050), "steel", 8, 0) for y in (0.014, 0.017, 0.020, 0.023)]
    return out


def hand_stop():
    """A short raked stop for the front hand, its flat top against the underside of the handguard."""
    out = [
        prism([(-0.030, 0.0005), (0.022, 0.0005), (0.022, -0.0060), (0.017, -0.0120), (0.013, -0.0330), (0.007, -0.0365), (0.001, -0.0345), (-0.004, -0.0180), (-0.013, -0.0095), (-0.030, -0.0060)], "x", -0.0105, 0.0105, "polymer", 0.0030),
        box((0.0225, 0.040, 0.0052), (0, -0.004, 0.0010), "anodised", 0.0010),
    ]
    for i in range(5):
        z = -0.0145 - i * 0.0040
        out.append(box((0.0175, 0.0014, 0.0016), (0, -0.0035 + i * 0.0009, z), "rubber", 0.0004))
    out += [hexbolt((0.0108, y, 0.0004), (1, 0, 0), r=0.0024, h=0.0016) for y in (-0.018, 0.010)]
    return out


def top_mount(top, y0, y1, under, half, x=0.0):
    """A rail on two saddles, for a gun with no dovetail: `under` is the top of what it sits on and
    `half` how wide that is, either side."""
    out = rail(y0, y1, top, x=x)
    for y in (y0 + 0.011, y1 - 0.011):
        out.append(prism([(x - half - 0.0035, under - 0.0120), (x - half - 0.0002, under - 0.0120), (x - half - 0.0002, under + 0.0002), (x + half + 0.0002, under + 0.0002), (x + half + 0.0002, under - 0.0120), (x + half + 0.0035, under - 0.0120), (x + half + 0.0035, under + 0.0010), (x + 0.0085, top - 0.0088), (x - 0.0085, top - 0.0088), (x - half - 0.0035, under + 0.0010)], "y", y - 0.009, y + 0.009, "anodised", 0.0006))
        out += [hexbolt((x + s * (half + 0.0034), y, under - 0.0066), (s, 0, 0), r=0.0032, h=0.0028) for s in (-1, 1)]
    return out


def no4_mount():
    """The scoped rifle's bracket: a plate on the left of the receiver, two thumbscrews, a rail."""
    top = 0.078
    out = rail(0.004, 0.128, top)
    plate = prism([(-0.0235, 0.016), (-0.0185, 0.016), (-0.0185, 0.056), (-0.0085, 0.0665), (0.0075, 0.0665), (0.0075, top - 0.0088), (-0.0090, top - 0.0088), (-0.0235, 0.060)], "y", 0.010, 0.122, "parkerised", 0.0010)
    cut(plate, *[box((0.02, 0.026, 0.020), (-0.021, y, 0.0420), "steel", 0.0) for y in (0.046, 0.086)])
    out.append(plate)
    for y in (0.022, 0.110):
        out.append(rod(0.0088, (-0.0232, y, 0.027), (-0.0310, y, 0.027), "steel", 36, 0.0009))
        out.append(rod(0.0040, (-0.0310, y, 0.027), (-0.0330, y, 0.027), "bright", 24, 0.0006))
        for i in range(18):
            a = math.tau * i / 18
            out.append(rod(0.0006, (-0.0240, y + 0.0088 * math.cos(a), 0.027 + 0.0088 * math.sin(a)), (-0.0302, y + 0.0088 * math.cos(a), 0.027 + 0.0088 * math.sin(a)), "steel", 6, 0))
    return out


def stand(*objs):
    """Things turned along the barrel, stood on end."""
    for o in objs:
        o.data.transform(Matrix.Rotation(math.radians(90), 4, "X"))
    return list(objs)


def fuze(top, lever):
    """Screwed into the top of a grenade: a collar, the striker housing, the safety lever down the
    side (its outline in (y, z)) and the pin with its ring."""
    parts = stand(
        lathe([(top - 0.004, 0), (top - 0.004, 0.0125), (top + 0.003, 0.0125), (top + 0.003, 0)], "steel", bevel=0.0008),
        lathe([(top + 0.002, 0), (top + 0.002, 0.0088), (top + 0.017, 0.0088), (top + 0.019, 0.0066), (top + 0.019, 0)], "parkerised", bevel=0.0006),
    )
    thick = 0.0013
    outer = [(y + thick * 0.4, z + thick) for y, z in lever]
    parts.append(prism(lever + outer[::-1], "x", -0.0068, 0.0068, "parkerised", 0.0004))
    parts.append(rod(0.0011, (-0.0125, 0.0015, top + 0.0125), (0.0125, 0.0015, top + 0.0125), "bright", 12, 0))
    loop = [(0.0010 * math.sin(a), 0.0108 + 0.0010 * math.cos(a)) for a in (math.tau * i / 12 for i in range(13))]
    ring = lathe(loop, "bright", 40)
    ring.data.transform(Matrix.Translation((-0.0135, 0.0, top + 0.0025)) @ Matrix.Rotation(math.radians(82), 4, "Z"))
    parts.append(ring)
    return parts


def frag():
    # A smooth egg, flattened a little top and bottom, with the seam round its middle.
    egg = []
    for i in range(25):
        a = math.pi * i / 24
        egg.append((-0.0305 * math.cos(a) * (1.0 if a < math.pi / 2 else 1.04), 0.0272 * math.sin(a) ** 0.86))
    egg[0], egg[-1] = (egg[0][0], 0.0), (egg[-1][0], 0.0)
    seam = lathe([(-0.0012, 0.0262), (-0.0012, 0.0279), (0.0012, 0.0279), (0.0012, 0.0262)], "olive", bevel=0.0005)
    band = lathe([(0.0125, 0.0240), (0.0125, 0.02495), (0.0150, 0.02405), (0.0150, 0.0230)], "stencil")
    lever = [(-0.004, 0.0495), (0.0105, 0.0500), (0.0205, 0.0430), (0.0285, 0.0240), (0.0305, 0.0060), (0.0295, -0.0120), (0.0265, -0.0180)]
    return stand(lathe(egg, "olive"), seam, band) + fuze(0.0305, lever)


def smoke_can():
    h, r = 0.052, 0.0290
    can = lathe([(-h, 0), (-h, r - 0.003), (-h - 0.002, r - 0.002), (-h - 0.002, r + 0.0008), (-h + 0.002, r + 0.0008), (-h + 0.003, r), (h - 0.003, r), (h - 0.002, r + 0.0008), (h + 0.002, r + 0.0008), (h + 0.002, r - 0.002), (h, r - 0.003), (h, 0)], "canister", bevel=0.0005)
    band = lathe([(0.012, r - 0.001), (0.012, r + 0.00025), (0.026, r + 0.00025), (0.026, r - 0.001)], "stencil")
    # The holes the smoke comes out of, round the top.
    holes = stand(*[lathe([(h - 0.0005, 0), (h - 0.0005, 0.0024), (h + 0.0003, 0.0024), (h + 0.0003, 0)], "bore", 16, at=(0.019 * math.cos(a), 0, 0.019 * math.sin(a))) for a in (math.tau * (i + 0.5) / 4 for i in range(4))])
    lever = [(-0.004, h + 0.0195), (0.0110, h + 0.0200), (0.0230, h + 0.0130), (0.0312, h - 0.0020), (0.0325, h - 0.0250), (0.0322, h - 0.0560), (0.0305, h - 0.0620)]
    return stand(can, band) + holes + fuze(h, lever)


PARTS = {
    "Suppressor762": suppressor762,
    "Suppressor545": suppressor545,
    "SuppressorPistol": suppressor_pistol,
    "MuzzleBrake": muzzle_brake,
    "Choke": choke,
    "ShellTube": shell_tube,
    # The dovetail runs y 0.002..0.028 on the AK-74M's receiver; its top cover peaks at 0.072.
    "SideRail@Ak74m": lambda: side_mount(0.002, 0.028, -0.0205, -0.010, 0.118, 0.0905),
    "SideRail@Vss": lambda: side_mount(0.004, 0.026, -0.0195, -0.004, 0.112, 0.0710),
    "RedDot": red_dot,
    "PrismSight": prism_sight,
    "WeaponLight": weapon_light,
    "LaserSight": laser,
    "VssMag20": vss_mag,
    "RailCover": rail_cover,
    "HoloSight": holo_sight,
    "LongScope": long_scope,
    "Brake556": brake556,
    "Bipod": bipod,
    "HandStop": hand_stop,
    # Over the carrying handle of the L85, on the MP5's receiver, and on the Sterling's tube.
    "SideRail@L85": lambda: top_mount(0.1120, 0.004, 0.098, 0.1005, 0.0092),
    "SideRail@Mp5": lambda: top_mount(0.0640, 0.020, 0.150, 0.0480, 0.0165),
    "SideRail@Sterling": lambda: top_mount(0.0640, 0.030, 0.140, 0.0505, 0.0180),
    "SideRail@No4": no4_mount,
    "FragGrenade": frag,
    "SmokeGrenade": smoke_can,
}


def build(name, make):
    objs = make()
    for o in DROP:
        o.name = "tool"
    bpy.ops.object.select_all(action="DESELECT")
    dg = bpy.context.evaluated_depsgraph_get()
    done = []
    for o in objs:
        me = bpy.data.meshes.new_from_object(o.evaluated_get(dg), depsgraph=dg)
        n = bpy.data.objects.new("bit", me)
        scene.collection.objects.link(n)
        done.append(n)
    for o in list(objs) + DROP:
        bpy.data.objects.remove(o, do_unlink=True)
    DROP.clear()
    for o in done:
        o.select_set(True)
    bpy.context.view_layer.objects.active = done[0]
    bpy.ops.object.join()
    o = bpy.context.object
    o.name = "part/" + name
    o.data.name = name
    # Any corner sharper than this stays crisp; everything else is smooth.
    o.data.use_auto_smooth = True
    o.data.auto_smooth_angle = math.radians(40)
    md = o.modifiers.new("wn", "WEIGHTED_NORMAL")
    md.keep_sharp = True
    bpy.ops.object.modifier_apply(modifier="wn")
    print("PART", o.name, len(o.data.polygons), "faces")
    return o


objs = [build(n, f) for n, f in PARTS.items()]

# ---- wear and shading, as vertex colours --------------------------------------------------------
random.seed(7)
RAYS = []
while len(RAYS) < 56:
    v = Vector((random.gauss(0, 1), random.gauss(0, 1), random.gauss(0, 1))).normalized()
    RAYS.append(v)


def shade(o):
    me = o.data
    tree = BVHTree.FromPolygons([v.co[:] for v in me.vertices], [p.vertices[:] for p in me.polygons])
    near = [[] for _ in me.vertices]
    for e in me.edges:
        a, b = e.vertices
        near[a].append(b)
        near[b].append(a)
    # Verts along hard edges are split for shading, so weld by position to see the real shape.
    normal = {}
    for v in me.vertices:
        k = tuple(round(c, 6) for c in v.co)
        normal[k] = normal.get(k, Vector()) + v.normal
    sharp, dark = [], []
    for v in me.vertices:
        n = normal[tuple(round(c, 6) for c in v.co)]
        n = n.normalized() if n.length > 1e-6 else v.normal
        # Convexity: how far the neighbours fall away below this point.
        d = [(v.co - me.vertices[j].co).normalized().dot(n) for j in near[v.index]]
        sharp.append(max(0.0, sum(d) / len(d)) if d else 0.0)
        open_, total = 0.0, 0.0
        for r in RAYS:
            c = r.dot(n)
            if c <= 0.05:
                continue
            total += c
            hit = tree.ray_cast(v.co + n * 0.0002, r, 0.014)
            open_ += c * (1.0 if hit[0] is None else min(1.0, hit[3] / 0.014) ** 0.8)
        dark.append(open_ / total)
    # One gentle pass so neighbouring points agree.
    dark = [0.5 * dark[i] + 0.5 * (sum(dark[j] for j in near[i]) / len(near[i]) if near[i] else dark[i]) for i in range(len(dark))]
    layer = me.color_attributes.new(name="Col", type="FLOAT_COLOR", domain="CORNER")
    names = [m.name if m else "" for m in me.materials]
    for p in me.polygons:
        f = FINISH.get(names[p.material_index])
        for li in p.loop_indices:
            vi = me.loops[li].vertex_index
            if not f:
                layer.data[li].color = (1, 1, 1, 1)
                continue
            col, _, _, edge, wear = f
            w = min(1.0, max(0.0, (sharp[vi] - 0.16) / 0.30)) * wear
            ao = 0.30 + 0.70 * dark[vi]
            layer.data[li].color = (*[(c + (e - c) * w) * ao for c, e in zip(col, edge)], 1)


for o in objs:
    shade(o)
    bpy.context.view_layer.objects.active = o
    bpy.ops.object.select_all(action="DESELECT")
    o.select_set(True)
    bpy.ops.object.material_slot_remove_unused()

bpy.ops.object.select_all(action="SELECT")
bpy.ops.export_scene.gltf(filepath=OUT, export_format="GLB", use_selection=True, export_apply=True, export_yup=True, export_tangents=False, export_colors=True)
print("WROTE", OUT, os.path.getsize(OUT) // 1024, "KB")

if PREVIEW:
    scene.render.engine = "BLENDER_EEVEE"
    scene.eevee.taa_render_samples = 32
    scene.view_settings.view_transform = "Standard"
    w = bpy.data.worlds.new("w")
    scene.world = w
    w.use_nodes = True
    w.node_tree.nodes["Background"].inputs[0].default_value = (0.42, 0.44, 0.47, 1)
    w.node_tree.nodes["Background"].inputs[1].default_value = 1.4
    x = z = 0.0
    for i, o in enumerate(objs):
        lo = Vector((min(v.co[k] for v in o.data.vertices) for k in range(3)))
        hi = Vector((max(v.co[k] for v in o.data.vertices) for k in range(3)))
        c = (lo + hi) / 2
        o.location = Vector(((i // 4) * 0.0, 0, 0)) - c + Vector((0, (i % 4) * 0.24, -(i // 4) * 0.14))
    cd = bpy.data.cameras.new("c")
    cd.type = "ORTHO"
    cd.ortho_scale = 1.25
    co = bpy.data.objects.new("c", cd)
    scene.collection.objects.link(co)
    d = Vector((-1, 0.35, 0.45)).normalized()
    co.location = Vector((0, 0.36, -0.42)) + d * 3
    co.rotation_euler = d.to_track_quat("Z", "Y").to_euler()
    scene.camera = co
    ld = bpy.data.lights.new("l", "SUN")
    ld.energy = 4
    ld.angle = 0.2
    lo_ = bpy.data.objects.new("l", ld)
    lo_.rotation_euler = Vector((-0.6, -0.3, 1)).to_track_quat("Z", "Y").to_euler()
    scene.collection.objects.link(lo_)
    scene.render.resolution_x, scene.render.resolution_y = 1600, 1500
    scene.render.filepath = PREVIEW
    bpy.ops.render.render(write_still=True)
