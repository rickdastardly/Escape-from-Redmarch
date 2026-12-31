"""More guns out of the ones that are in the game already: shorter and longer ones, folding stocks,
other magazines and furniture, with whatever's missing made on tools/gunsmith.py's bench.

    blender -b --python tools/more_guns.py -- assets/guns OUT_DIR [names...]

The sources are CC-BY-4.0 (see CREDITS.md). Pieces keep the names the game looks for and everything
stays in grip space. Pictures a gun shares with the one it came from aren't in its file: they're
once in OUT_DIR/tex, so ten Kalashnikovs don't cost ten sets of textures.
"""
import hashlib
import io
import json
import math
import os
import struct
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
HERE = os.path.dirname(os.path.abspath(__file__))
argv = sys.argv[sys.argv.index("--") + 1:]
SRC, OUT, ONLY = argv[0], argv[1], set(argv[2:])
import bmesh
import bpy
import numpy as np
from PIL import Image

import gunsmith as g
from make_wood import wood as drawn

west = open(os.path.join(HERE, "build_west.py")).read()
exec(compile(west[west.index("def rail("): west.index("def m4(")], "west", "exec"), {**vars(g), "bmesh": bmesh}, (W := {}))
globals().update({k: v for k, v in W.items()})
for f in W.values():
    f.__globals__.update(W)
box, slab, loft, round_z, pipe_z, pin, rod, bend, turn, cut, fuse = g.box, g.slab, g.loft, g.round_z, g.pipe_z, g.pin, g.rod, g.bend, g.turn, g.cut, g.fuse

SOURCE = {}


def pictures(name):
    """The pictures in a gun file, as they are."""
    d = open(os.path.join(SRC, name + ".glb"), "rb").read()
    n = struct.unpack("<I", d[12:16])[0]
    j = json.loads(d[20:20 + n])
    blob = d[28 + n:]
    out = {}
    for i, im in enumerate(j.get("images", [])):
        v = j["bufferViews"][im["bufferView"]]
        b = blob[v.get("byteOffset", 0): v.get("byteOffset", 0) + v["byteLength"]]
        out[hashlib.md5(b).hexdigest()] = (i, b)
    return out


def load(name, only=None):
    """Its pieces by name; with `only`, just those."""
    before, pics = set(bpy.data.objects), set(bpy.data.images)
    bpy.ops.import_scene.gltf(filepath=os.path.join(SRC, name + ".glb"))
    known = pictures(name)
    for im in set(bpy.data.images) - pics:
        if im.packed_file:
            i, b = known.get(hashlib.md5(im.packed_file.data).hexdigest(), (None, None))
            if i is not None:
                im.name = f"{name}_{i}"
                SOURCE[im.name] = b
    new = [o for o in bpy.data.objects if o not in before]
    parts = {}
    empties = [o for o in new if o.type != "MESH"]
    for o in [o for o in new if o.type == "MESH"]:
        # Pieces are named by their node; its mesh hangs under it in some of the files.
        o.data.transform(o.matrix_world)
        key = o.name.split("_low")[0].split(".0")[0]
        o.parent = None
        o.matrix_world.identity()
        if only and key not in only:
            bpy.data.objects.remove(o)
            continue
        parts[key] = o
    for o in empties:
        bpy.data.objects.remove(o)
    return parts


def points(o):
    co = np.empty(len(o.data.vertices) * 3)
    o.data.vertices.foreach_get("co", co)
    co = co.reshape(-1, 3)
    return co[:, 0].copy(), co[:, 2].copy(), -co[:, 1]


def shape(o, f):
    x, y, z = f(*points(o))
    o.data.vertices.foreach_set("co", np.stack([x, -z, y], 1).ravel())
    smooth(o)


def smooth(o, angle=38):
    o.data.update()
    if o.data.has_custom_normals:
        bpy.context.view_layer.objects.active = o
        bpy.ops.mesh.customdata_custom_splitnormals_clear()
    o.data.use_auto_smooth = True
    o.data.auto_smooth_angle = math.radians(angle)
    for p in o.data.polygons:
        p.use_smooth = True


def all_of(parts, f, *names):
    for n in names or list(parts):
        shape(parts[n], f)


def push(o, x=0, y=0, z=0):
    shape(o, lambda a, b, c: (a + x, b + y, c + z))


def along(*stops):
    """Slide things along the barrel: [(where it was, where it goes), ...] from the muzzle back."""
    was, now = [a for a, _ in stops], [b for _, b in stops]
    def f(x, y, z):
        t = np.interp(z, was, now)
        t = np.where(z < was[0], z + now[0] - was[0], t)
        return x, y, np.where(z > was[-1], z + now[-1] - was[-1], t)
    return f


def drop(parts, *names):
    for n in names:
        bpy.data.objects.remove(parts.pop(n))


def slice_off(o, at, way, fill=True):
    """Cut it across at a point (y, z), and throw away what's on the side `way` (y, z) points to."""
    bm = bmesh.new()
    bm.from_mesh(o.data)
    r = bmesh.ops.bisect_plane(bm, geom=bm.verts[:] + bm.edges[:] + bm.faces[:], dist=1e-6, plane_co=(0, -at[1], at[0]), plane_no=(0, -way[1], way[0]), clear_outer=True)
    if fill:
        edges = [e for e in r["geom_cut"] if isinstance(e, bmesh.types.BMEdge)]
        bmesh.ops.holes_fill(bm, edges=edges, sides=0)
    bm.to_mesh(o.data)
    bm.free()
    smooth(o)


def rings(o, stops):
    """More points along it (at these z), so that a long plain piece bends smoothly."""
    bm = bmesh.new()
    bm.from_mesh(o.data)
    for z in stops:
        bmesh.ops.bisect_plane(bm, geom=bm.verts[:] + bm.edges[:] + bm.faces[:], dist=1e-6, plane_co=(0, -z, 0), plane_no=(0, 1, 0))
    bm.to_mesh(o.data)
    bm.free()
    smooth(o)


def prune(o, gone):
    """Take away every face whose middle `gone(x, y, z)` says to."""
    bm = bmesh.new()
    bm.from_mesh(o.data)
    dead = [f for f in bm.faces if gone(*(lambda c: (c.x, c.z, -c.y))(f.calc_center_median()))]
    bmesh.ops.delete(bm, geom=dead, context="FACES")
    bm.to_mesh(o.data)
    bm.free()
    smooth(o)


def picture_of(mat):
    """The colour picture of a material."""
    n = mat.node_tree.nodes["Principled BSDF"].inputs["Base Color"]
    while n.links:
        node = n.links[0].from_node
        if node.type == "TEX_IMAGE":
            return node
        n = next(i for i in node.inputs if i.links)


def tint(objs, colour, deep=0.75, name="tint", only=None):
    """Paint some pieces: the picture's own light and dark, in another colour (linear)."""
    done = {}
    for o in objs:
        for s in o.material_slots:
            if only and not only(s.material):
                continue
            if s.material not in done:
                m = s.material.copy()
                node = picture_of(m)
                im = node.image
                w, h = im.size
                px = np.empty(w * h * 4, np.float32)
                im.pixels.foreach_get(px)
                px = px.reshape(-1, 4)
                lum = px[:, :3] @ np.array([0.3, 0.59, 0.11], np.float32)
                mid = np.median(lum[lum > 0.02]) if (lum > 0.02).any() else 0.1
                k = np.clip(1 + (lum / mid - 1) * deep, 0.25, 2.2)[:, None]
                srgb = lambda c: np.where(c < 0.0031, c * 12.92, 1.055 * np.maximum(c, 1e-6) ** (1 / 2.4) - 0.055)
                px[:, :3] = np.clip(srgb(np.array(colour, np.float32))[None] * k, 0, 1)
                new = bpy.data.images.new(f"{name}_{im.name}", w, h, alpha=True)
                new.colorspace_settings.name = "sRGB"
                new.alpha_mode = "CHANNEL_PACKED"
                new.pixels.foreach_set(px.ravel())
                if max(w, h) > 1024:
                    new.scale(w * 1024 // max(w, h), h * 1024 // max(w, h))
                new.file_format = "PNG"
                new.pack()
                node.image = new
                done[s.material] = m
            s.material = done[s.material]


def made(name, rgb, rough, metal=0.0):
    h, w = rough.shape

    def image(n, px, srgb):
        im = bpy.data.images.new(n, w, h, alpha=False)
        im.colorspace_settings.name = "sRGB" if srgb else "Non-Color"
        im.pixels.foreach_set(np.dstack([px, np.ones((h, w, 1))]).astype(np.float32).ravel())
        im.pack()
        im.file_format = "JPEG"
        return im

    m = bpy.data.materials.new(name)
    m.use_nodes = True
    nt = m.node_tree
    b = nt.nodes["Principled BSDF"]
    base, orm = nt.nodes.new("ShaderNodeTexImage"), nt.nodes.new("ShaderNodeTexImage")
    base.image, orm.image = image(name + "_base", rgb, True), image(name + "_orm", np.dstack([np.ones((h, w)), rough, np.full((h, w), metal)]), False)
    split = nt.nodes.new("ShaderNodeSeparateColor")
    nt.links.new(base.outputs[0], b.inputs["Base Color"])
    nt.links.new(orm.outputs[0], split.inputs[0])
    nt.links.new(split.outputs[1], b.inputs["Roughness"])
    nt.links.new(split.outputs[2], b.inputs["Metallic"])
    return m


def wood(name, dark, light, plies):
    return made(name, *drawn(dark, light, plies))


def plastic(name, colour):
    """Moulded plastic: next to flat, with a fine grit and the odd scuff. (sRGB.)"""
    r = np.random.default_rng(7)
    n = 512
    grit = r.normal(0, 1, (n, n))
    big = np.kron(r.normal(0, 1, (16, 16)), np.ones((32, 32)))
    for _ in range(24):
        big = (np.roll(big, 5, 0) + np.roll(big, -5, 0) + np.roll(big, 5, 1) + np.roll(big, -5, 1)) / 4
    k = 1 + grit * 0.045 + big / (abs(big).max() + 1e-6) * 0.12
    return made(name, np.clip(np.array(colour)[None, None] * k[..., None], 0, 1), np.clip(0.62 + grit * 0.05 - big / (abs(big).max() + 1e-6) * 0.1, 0, 1))


def panel(o, mat, where=None, faces=None):
    """Give it (or the faces `where` says) this finish, wrapped round it from the sides, top and bottom."""
    if where is None and faces is None:
        o.data.materials.clear()
    o.data.materials.append(mat)
    k = len(o.data.materials) - 1
    uv = o.data.uv_layers[0].data
    for p in o.data.polygons:
        c = p.center
        if faces is not None and p.index not in faces or where and not where(c.x, c.z, -c.y):
            continue
        p.material_index = k
        flat = abs(p.normal.x) >= abs(p.normal.z)
        for i in p.loop_indices:
            c = o.data.vertices[o.data.loops[i].vertex_index].co
            uv[i].uv = (c.y / 0.30, (c.z if flat else c.x + 0.07) / 0.15)


BIRCH = lambda: wood("ply_red", (0.19, 0.088, 0.045), (0.47, 0.27, 0.145), 84)
BAKELITE = lambda: plastic("bakelite", (0.40, 0.165, 0.085))


# --- things that go on more than one of them ------------------------------------------------------
def pipe_stock(y, z, long=0.235, drop_to=-0.075, name="stock/tube", wide=0.011):
    """A folding stock: two tubes, a strut, and a plate for your shoulder."""
    top = rod("t", "blued", bend([(0, y, z - 0.004), (0, y + 0.001, z + 0.06), (0, y + 0.002, z + long - 0.012), (0, y - 0.010, z + long)], 6), 0.0062, 18)
    low = rod("l", "blued", bend([(0, y - 0.012, z + 0.030), (0, y - 0.022, z + 0.060), (0, drop_to + 0.030, z + long - 0.012), (0, drop_to + 0.018, z + long)], 6), 0.0050, 16)
    hinge = [box("h", "phosphate", (-0.0135, y - 0.020, z - 0.006), (0.0135, y + 0.0110, z + 0.013), 0.0020), box("h2", "phosphate", (-0.0105, y - 0.017, z + 0.013), (0.0105, y + 0.0085, z + 0.034), 0.0022), pin("p", "bright", -0.0150, 0.0150, y - 0.004, z + 0.014, 0.0032, 14)]
    plate = slab("b", "polymer", [(z + long - 0.004, y + 0.012), (z + long + 0.008, y + 0.013), (z + long + 0.012, y - 0.03), (z + long + 0.008, drop_to), (z + long - 0.003, drop_to + 0.004)], -0.0145, 0.0145, 0.0035, 3)
    ribs = [box("r", "rubber", (-0.0125, yy - 0.0016, z + long + 0.006), (0.0125, yy + 0.0016, z + long + 0.0128), 0.0008) for yy in np.linspace(drop_to + 0.012, y - 0.004, 10)]
    return g.part(name, top, low, plate, *hinge, *ribs)


def flip_front(y, z, line, name="front/flip"):
    """A folding front sight on a rail whose top is at `y`, with its tip on the sight line."""
    foot = slab("f", "anodised", [(z - 0.013, y - 0.0045), (z + 0.013, y - 0.0045), (z + 0.012, y + 0.0045), (z + 0.006, y + 0.0085), (z - 0.006, y + 0.0085), (z - 0.012, y + 0.0045)], -0.0125, 0.0125, 0.0010)
    ears = [slab("e", "anodised", [(z - 0.0050, y + 0.004), (z + 0.0050, y + 0.004), (z + 0.0035, line + 0.0045), (z, line + 0.0085), (z - 0.0035, line + 0.0045)], s * 0.0072 - 0.0013, s * 0.0072 + 0.0013, 0.0006) for s in (-1, 1)]
    stem = box("s", "anodised", (-0.0040, y + 0.004, z - 0.0030), (0.0040, line - 0.0110, z + 0.0030), 0.0008)
    post = box("p", "phosphate", (-0.0009, line - 0.012, z - 0.0009), (0.0009, line, z + 0.0009), 0.0002)
    return g.part(name, foot, *ears, stem, post, pin("k", "phosphate", -0.0140, 0.0140, y, z, 0.0026, 12))


def cage(z0, z1, y, r=0.0108):
    """A birdcage flash hider."""
    o = pipe_z("c", "phosphate", z0, z1, r, 0.0046, (0, y), 32, 0.0008)
    for k in range(6):
        c = box("s", "hole", (0.003, y - 0.0019, z0 + 0.009), (0.02, y + 0.0019, z1 - 0.017))
        cut(o, turn(c, (0, 0, 1), 60 * k + 90, (0, y, 0)))
    return o


# --- Kalashnikovs ---------------------------------------------------------------------------------
def ak_mag(p, stretch=1.0, lean=0.0):
    drop(p, "Magazine")
    m = load("ak105", {"Magazine_ak105"})["Magazine_ak105"]
    if stretch != 1.0:
        shape(m, lambda x, y, z: (x, np.where(y < 0, y * stretch, y), z - lean * np.clip(-y, 0, None) ** 2))
    p["Magazine"] = m
    return m


def ak74():
    p = load("ak74m")
    drop(p, "DovetailSupport", "DovetailSupport1")
    birch, bake = BIRCH(), BAKELITE()
    for n in ("Stock", "Forend", "Forend1"):
        panel(p[n], birch)
    panel(p["GasOutletPipe"], birch, lambda x, y, z: -0.376 < z < -0.262 and y > 0.050)
    for n in ("Magazine", "Handle"):
        panel(p[n], bake)
    return p


def ak101():
    p = load("ak74m")
    shape(p["Magazine"], lambda x, y, z: (x, np.where(y < 0, y * 0.93, y), z + 1.55 * np.clip(-y, 0, None) ** 2))
    drop(p, "Barrel1")
    p["m"] = g.part("Barrel1_cage", cage(-0.6525, -0.566, 0.035, 0.0125))
    return p


def ak103():
    p = load("ak74m")
    ak_mag(p)
    return p


def ak105():
    p = load("ak74m")
    drop(p, "Ramrod")
    shape(p["Barrel"], along((-0.621, -0.511), (-0.490, -0.470), (-0.385, -0.385)))
    for n in ("Barrel1", "IronsightFront"):
        push(p[n], z=0.110)
    return p


def ak12():
    p = load("ak12")
    drop(p, "foregrip/ak12", "Magazine_ak12")
    prune(p["body"], lambda x, y, z: (y < -0.0035 and -0.30 < z < -0.098) or (y < 0.013 and -0.345 < z < -0.27))
    m = load("ak74m", {"Magazine"})["Magazine"]
    shape(m, lambda x, y, z: (x, y - 0.002, z - 0.004))
    p["mag"] = m
    return p


def rpk():
    p = load("rpk74")
    ak_mag(p, 1.30, 1.1)
    walnut = wood("ply_dark", (0.12, 0.052, 0.026), (0.33, 0.175, 0.090), 84)
    for n in ("Stock", "Forend", "Forend1"):
        panel(p[n], walnut)
    panel(p["GasOutletPipe"], walnut, lambda x, y, z: -0.376 < z < -0.262 and y > 0.050)
    return p


def saiga12k():
    p = load("saiga12")
    black = plastic("black", (0.135, 0.135, 0.14))
    for n in ("Stock", "Forend", "Forend1"):
        panel(p[n], black)
    shape(p["Barrel"], along((-0.60, -0.475), (-0.49, -0.455), (-0.385, -0.385)))
    for n in ("Barrel1", "IronsightFront"):
        push(p[n], z=0.125)
    drop(p, "Ramrod")
    # A cage on the end of it to break doors with.
    drop(p, "Barrel1")
    o = pipe_z("c", "phosphate", -0.545, -0.462, 0.0168, 0.0100, (0, 0.035), 40, 0.0010)
    for k in range(6):
        cut(o, turn(box("s", "hole", (0.006, 0.035 - 0.0035, -0.532), (0.03, 0.035 + 0.0035, -0.492)), (0, 0, 1), 60 * k + 30, (0, 0.035, 0)))
        cut(o, turn(box("s", "hole", (0.012, 0.035 - 0.0030, -0.550), (0.03, 0.035 + 0.0030, -0.541)), (0, 0, 1), 60 * k, (0, 0.035, 0)))
    p["m"] = g.part("Barrel1_cage", o)
    # Its butt gone for a folding one.
    drop(p, *[n for n in p if n.startswith("Stock")])
    p["s"] = pipe_stock(0.030, 0.049)
    return p


# --- the American ones ----------------------------------------------------------------------------
SAND = (0.185, 0.141, 0.089)


def m4cqb():
    p = load("m4")
    drop(p, "front/m4")
    shape(p["body"], along((-0.445, -0.352), (-0.340, -0.340)))
    tint([p[n] for n in ("guard/m4", "grip/m4", "stock/m4")], SAND)
    p["f"] = flip_front(0.072, -0.322, 0.1035)
    p["gas"] = g.part("gasblock", g.round_z("b", "phosphate", [(-0.372, 0.0118), (-0.343, 0.0118)], (0, 0.0444), 28, bevel=0.0012))
    return p


def m16a2():
    p = load("m16")
    drop(p, "guard/m16")
    more = 0.115
    f = lambda x, y, z: (x, y, np.where(z < -0.413, z - more, z))
    shape(p["body"], f)
    shape(p["front/m16"], f)
    # Round, ribbed handguards.
    y0 = 0.0522
    prof = [(-0.196, 0.0205), (-0.197, 0.0290), (-0.214, 0.0325)]
    z = -0.220
    while z > -0.508:
        t = (z + 0.220) / -0.29
        r = 0.0325 - 0.0055 * t
        prof += [(z, r), (z - 0.0012, r - 0.0016), (z - 0.0040, r - 0.0016), (z - 0.0052, r)]
        z -= 0.0108
    prof += [(-0.516, 0.0262), (-0.519, 0.0240), (-0.520, 0.0120)]
    hg = round_z("hg", "polymer", prof[::-1], (0, y0), 40, squash=(0.94, 1.0), limit=50)
    slots = []
    for i in range(12):
        zz = -0.234 - i * 0.0236
        for s in (-1, 1):
            slots.append(turn(box("v", "hole", (-0.0030, y0 + 0.015, zz - 0.0080), (0.0030, y0 + 0.045, zz + 0.0080), 0), (0, 0, 1), s * 17, (0, y0, 0)))
    for s in slots:
        cut(hg, s)
    collar = round_z("ring", "anodised", [(-0.203, 0.0275), (-0.188, 0.0215)], (0, y0), 40, bevel=0.0008)
    cap = round_z("cap", "phosphate", [(-0.5235, 0.0225), (-0.5195, 0.0245)], (0, y0), 40, bevel=0.0006)
    tube = rod("gas", "bright", [(0, y0 + 0.020, -0.515), (0, y0 + 0.020, -0.545)], 0.0032, 12)
    p["g"] = g.part("guard/m16a2", hg, collar, cap, tube)
    return p


def hk417():
    p = load("hk416")
    # A bigger round: a wider, deeper and straighter magazine, and a well to take it.
    shape(p["Magazine_hk416"], lambda x, y, z: (x * 1.62, np.where(y < 0, y * 0.93, y), -0.1275 + (z + 0.1275 + 1.25 * np.clip(-y, 0, None) ** 2) * 1.10))
    shape(p["body"], lambda x, y, z: (x * np.where((z < -0.074) & (z > -0.180) & (y < 0.028), 1.42, np.where(z < -0.42, 1.25, 1.0)), np.where(z < -0.42, 0.0498 + (y - 0.0498) * 1.25, y), np.where(z < -0.47, z - 0.095, z)))
    shape(p["muzzle/hk416"], lambda x, y, z: (x * 1.22, 0.0498 + (y - 0.0498) * 1.22, -0.517 - 0.095 + (z + 0.517) * 1.05))
    shape(p["guard/hk416"], lambda x, y, z: (x * 1.06, y, np.where(z < -0.24, z - 0.045, z)))
    push(p["front/hk416"], z=-0.045)
    tint([p[n] for n in p if n not in ("trigger", "Shutter_hk416", "muzzle/hk416")], (0.165, 0.130, 0.088), 0.7)
    return p


def thompson_m1():
    p = load("thompson")
    drop(p, "guard/thompson", "Magazine_thompson")
    w = wood("walnut", (0.13, 0.060, 0.030), (0.34, 0.185, 0.095), 0)
    fore = loft("fore", "walnut", [[(hw * math.copysign(abs(math.cos(a)) ** 0.7, math.cos(a)), 0.0225 + h * math.copysign(abs(math.sin(a)) ** 0.7, math.sin(a)) - 0.002, z) for a in np.linspace(0, math.tau, 28, endpoint=False)] for z, hw, h in ((-0.200, 0.0185, 0.0195), (-0.206, 0.0200, 0.0210), (-0.290, 0.0205, 0.0205), (-0.360, 0.0190, 0.0185), (-0.368, 0.0165, 0.0160))], bevel=0.0015, limit=50)
    grooves = [box("g", "hole", (s * 0.0225 - 0.0035, 0.0225, -0.350), (s * 0.0225 + 0.0035, 0.0265, -0.225), 0.0008) for s in (-1, 1)]
    for c in grooves:
        cut(fore, c)
    p["g"] = g.part("guard/thompson_m1", fore, rod("sw", "phosphate", bend([(-0.012, 0.003, -0.335), (-0.012, -0.010, -0.335), (0.012, -0.010, -0.335), (0.012, 0.003, -0.335)], 5), 0.0014, 8))
    # Thirty in a straight box.
    b = [box("m", "blued", (-0.0095, -0.178, -0.1335), (0.0095, 0.030, -0.0905), 0.0022), box("t", "blued", (-0.0036, -0.170, -0.0912), (0.0036, 0.020, -0.0862), 0.0010), box("f", "blued", (-0.0108, -0.1815, -0.1350), (0.0108, -0.1765, -0.0885), 0.0012)]
    for i in range(5):
        for s in (-1, 1):
            b.append(pin("w", "hole", *sorted((s * 0.0092, s * 0.0098)), -0.150 + 0.030 * i, -0.105, 0.0016, 12, 0))
    p["m"] = g.part("Magazine_thompson_m1", *b)
    return p


def m21():
    p = load("m14")
    green = plastic("fibreglass", (0.215, 0.235, 0.165))
    for o in p.values():
        # Whatever's brown in the picture is wood.
        im = picture_of(o.material_slots[0].material).image
        w, h = im.size
        px = np.empty(w * h * 4, np.float32)
        im.pixels.foreach_get(px)
        px = px.reshape(h, w, 4)
        uv = o.data.uv_layers[0].data
        brown = set()
        for q in o.data.polygons:
            c = np.mean([uv[i].uv for i in q.loop_indices], 0)
            c = [px[int((v % 1) * (h - 1)), int((u % 1) * (w - 1)), :3] for u, v in [c] + [(np.array(uv[i].uv) + c) / 2 for i in q.loop_indices]]
            r, _, b = np.mean(c, 0)
            if r > b * 1.45 and r > 0.1:
                brown.add(q.index)
        print("M21", o.name, len(brown), len(o.data.polygons))
        panel(o, green, faces=brown)
    # A rail over the receiver, on a mount down the left side.
    r = rail("rail", "anodised", -0.225, -0.060, 0.1165)
    arm = [slab("arm", "anodised", [(-0.170, 0.045), (-0.115, 0.045), (-0.108, 0.075), (-0.108, 0.1095), (-0.176, 0.1095), (-0.176, 0.075)], -0.0335, -0.0285, 0.0010), box("shelf", "anodised", (-0.0335, 0.1045, -0.176), (0.008, 0.1095, -0.108), 0.0010), pin("knob", "phosphate", -0.0420, -0.0330, 0.062, -0.1425, 0.0105, 24, 0.0010)]
    p["rail"] = g.part("mount21", r, *arm)
    return p


def m45():
    p = load("m1911")
    tint([p["body"], p["Slider1_m1911"]], (0.215, 0.165, 0.105), 0.55)
    p["r"] = g.part("rail45", rail("r", "anodised", -0.142, -0.075, 0.0010, 0.0190), box("j", "anodised", (-0.0085, -0.004, -0.144), (0.0085, 0.0075, -0.072), 0.0010))
    # (It hangs under the frame, so it's the other way up.)
    push(p["r"], y=-0.001)
    shape(p["r"], lambda x, y, z: (x, 0.0005 - y, z))
    p["r"].data.flip_normals()
    return p


# --- the German ones ------------------------------------------------------------------------------
def mp5sd():
    p = load("mp5")
    drop(p, "guard/mp5", "muzzle/mp5")
    y0 = 0.0741
    prof = [(-0.366, 0.0195), (-0.364, 0.0240)]
    z = -0.356
    while z < -0.216:
        prof += [(z, 0.0262), (z + 0.0045, 0.0262), (z + 0.0062, 0.0242), (z + 0.0085, 0.0242)]
        z += 0.0100
    prof += [(-0.209, 0.0245), (-0.205, 0.0225)]
    hg = round_z("hg", "polymer", prof, (0, y0 - 0.002), 40, squash=(0.95, 1.0), limit=50)
    p["g"] = g.part("guard/mp5sd", hg)
    can = pipe_z("can", "anodised", -0.565, -0.350, 0.0200, 0.0058, (0, y0), 48, 0.0014)
    bands = [round_z("b", "anodised", [(z, 0.0206), (z + 0.004, 0.0206)], (0, y0), 48, bevel=0.0006) for z in (-0.545, -0.395)]
    p["m"] = g.part("can", can, *bands, round_z("face", "hole", [(-0.5647, 0.0057), (-0.40, 0.0057)], (0, y0), 24))
    return p


def mp5k():
    p = load("mp5")
    drop(p, "stock/mp5", "guard/mp5")
    shape(p["body"], along((-0.372, -0.262), (-0.205, -0.205)))
    push(p["handle/mp5"], z=0.062)
    push(p["front/mp5"], z=0.110)
    shape(p["muzzle/mp5"], lambda x, y, z: (x, y, -0.279 + (z + 0.389) * 0.75))
    body = [box("fg", "polymer", (-0.0235, 0.052, -0.268), (0.0235, 0.098, -0.206), 0.0075, 3)]
    grip = loft("g", "polymer", [[(hw * math.copysign(abs(math.cos(a)) ** 0.75, math.cos(a)), y, z + d * math.copysign(abs(math.sin(a)) ** 0.75, math.sin(a))) for a in np.linspace(0, math.tau, 28, endpoint=False)] for y, z, hw, d in ((0.060, -0.244, 0.0165, 0.0200), (0.040, -0.247, 0.0150, 0.0175), (0.010, -0.252, 0.0150, 0.0165), (-0.020, -0.256, 0.0155, 0.0170), (-0.034, -0.258, 0.0165, 0.0185), (-0.038, -0.2585, 0.0150, 0.0170))], bevel=0.0014, limit=50)
    lip = slab("lip", "polymer", [(-0.262, 0.056), (-0.275, 0.050), (-0.281, 0.030), (-0.277, 0.027), (-0.268, 0.040), (-0.258, 0.046)], -0.0130, 0.0130, 0.0020)
    ribs = [box("r", "polymer", (-0.0158, y - 0.0011, -0.2700), (0.0158, y + 0.0011, -0.2360), 0.0006) for y in np.linspace(-0.024, 0.030, 9)]
    p["g"] = g.part("guard/mp5k", *body, grip, lip, *ribs)
    back = [box("cap", "phosphate", (-0.0175, 0.028, 0.100), (0.0175, 0.112, 0.116), 0.0045, 3), rod("loop", "phosphate", bend([(0, 0.050, 0.114), (0, 0.048, 0.128), (0, 0.034, 0.128), (0, 0.032, 0.114)], 5), 0.0021, 10)]
    p["b"] = g.part("backcap", *back)
    return p


# --- quiet, short and long ------------------------------------------------------------------------
def asval():
    p = load("vss")
    for o in p.values():
        prune(o, lambda x, y, z: z > 0.0145 or (y < -0.0105 and z > -0.034))
    p["grip"] = load("ak74m", {"Handle"})["Handle"]
    p["s"] = pipe_stock(0.030, 0.016, 0.240, -0.070)
    p["mag"] = load("attachments", {"part/VssMag20"})["part/VssMag20"]
    p["mag"].name = "Magazine_val"
    p["b"] = g.part("backcap", box("c", "phosphate", (-0.0165, -0.004, 0.006), (0.0165, 0.0460, 0.0165), 0.0025, 3), box("u", "phosphate", (-0.0140, -0.0085, -0.046), (0.0140, 0.0030, 0.016), 0.0015))
    return p


def svds():
    p = load("svd")
    drop(p, "pad/svd")
    prune(p["body"], lambda x, y, z: z > 0.020 or (y < 0.0010 and z > -0.043))
    shape(p["body"], along((-0.760, -0.690), (-0.700, -0.660), (-0.560, -0.560)))
    black = plastic("black", (0.13, 0.13, 0.135))
    panel(p["body"], black, lambda x, y, z: -0.492 < z < -0.250 or (z > -0.046 and y < 0.0135))
    p["grip"] = load("ak74m", {"Handle"})["Handle"]
    s = pipe_stock(0.030, 0.020, 0.250, -0.075)
    pad = loft("pad", "polymer", [[(hw * math.copysign(abs(math.cos(a)) ** 0.8, math.cos(a)), 0.040 + h * math.copysign(abs(math.sin(a)) ** 0.8, math.sin(a)), z) for a in np.linspace(0, math.tau, 24, endpoint=False)] for z, hw, h in ((0.085, 0.0110, 0.0100), (0.090, 0.0135, 0.0130), (0.180, 0.0135, 0.0130), (0.185, 0.0110, 0.0100))], bevel=0.0012, limit=50)
    p["s"], p["c"] = s, g.part("cheek", pad)
    p["b"] = g.part("backcap", box("c", "phosphate", (-0.0165, -0.004, 0.008), (0.0165, 0.0500, 0.0215), 0.0025, 3), box("u", "phosphate", (-0.0140, -0.0060, -0.046), (0.0140, 0.0040, 0.020), 0.0015))
    return p


def sawnoff():
    p = load("coach")
    shape(p["break/coach"], along((-0.726, -0.405), (-0.449, -0.310), (-0.186, -0.186)))
    rings(p["body"], np.arange(0.012, 0.165, 0.008))
    shape(p["body"], lambda x, y, z: (x, y - 0.95 * np.clip(z - 0.020, 0, None) ** 1.45, z - 0.25 * np.clip(z - 0.055, 0, None)))
    slice_off(p["body"], (-0.085, 0.100), (-0.55, 0.83))
    return p


def obrez():
    p = load("mosin")
    slice_off(p["body"], (0.04, -0.372), (0.0, -1.0))
    rings(p["body"], np.arange(0.020, 0.110, 0.008))
    shape(p["body"], lambda x, y, z: (x, y - 0.8 * np.clip(z - 0.030, 0, None) ** 1.5, z))
    slice_off(p["body"], (-0.04, 0.084), (-0.30, 1.0))
    b = pipe_z("barrel", "blued", -0.462, -0.360, 0.0078, 0.0040, (0, 0.0445), 32, 0.0004)
    foot = slab("foot", "blued", [(-0.456, 0.050), (-0.440, 0.050), (-0.442, 0.0560), (-0.454, 0.0560)], -0.0040, 0.0040, 0.0008)
    post = box("post", "blued", (-0.0010, 0.054, -0.4495), (0.0010, 0.0737, -0.4465), 0.0003)
    band = round_z("band", "phosphate", [(-0.378, 0.0215), (-0.364, 0.0215)], (0, 0.0360), 36, squash=(0.88, 1.12), bevel=0.0012)
    p["b"] = g.part("barrel", b, foot, post, band)
    return p


def m9130():
    p = load("mosin")
    shape(p["body"], along((-0.560, -0.775), (-0.400, -0.400)))
    return p


def m590():
    p = load("m870")
    drop(p, "saddle/m870", "rail/m870")
    y0 = 0.0492
    # A slotted cover over the barrel, and a ring to look through.
    sh = pipe_z("sh", "phosphate", -0.565, -0.225, 0.0162, 0.0146, (0, y0), 48, 0.0003)
    cut(sh, box("low", "hole", (-0.03, y0 - 0.03, -0.60), (0.03, y0 - 0.0035, -0.20), 0))
    for i in range(12):
        z = -0.246 - i * 0.0268
        cut(sh, box("v", "hole", (-0.0035, y0 + 0.008, z - 0.0080), (0.0035, y0 + 0.03, z + 0.0080), 0.0))
        for s in (-1, 1):
            cut(sh, turn(box("v", "hole", (-0.0028, y0 + 0.008, z - 0.0080), (0.0028, y0 + 0.03, z + 0.0080), 0.0), (0, 0, 1), s * 52, (0, y0, 0)))
    clamps = [round_z("cl", "phosphate", [(z - 0.005, 0.0174), (z + 0.005, 0.0174)], (0, y0), 40, bevel=0.0008) for z in (-0.232, -0.557)]
    for c in clamps:
        cut(c, round_z("i", "hole", [(-0.7, 0.0145), (-0.1, 0.0145)], (0, y0), 40))
    p["sh"] = g.part("shield", sh, *clamps)
    ring = round_z("ring", "phosphate", [(-0.086, 0.0072), (-0.078, 0.0072)], (0, 0.0830), 28, bevel=0.0008)
    cut(ring, round_z("i", "hole", [(-0.1, 0.0050), (-0.06, 0.0050)], (0, 0.0830), 28))
    foot = slab("foot", "phosphate", [(-0.108, 0.0665), (-0.066, 0.0665), (-0.074, 0.0775), (-0.090, 0.0775)], -0.0095, 0.0095, 0.0012)
    wings = [slab("w", "phosphate", [(-0.092, 0.074), (-0.072, 0.074), (-0.077, 0.0935), (-0.087, 0.0935)], s * 0.0098 - 0.0011, s * 0.0098 + 0.0011, 0.0007) for s in (-1, 1)]
    ramp = slab("ramp", "phosphate", [(-0.712, 0.0590), (-0.660, 0.0590), (-0.692, 0.0740), (-0.700, 0.0740)], -0.0045, 0.0045, 0.0008)
    post = box("post", "phosphate", (-0.0011, 0.072, -0.698), (0.0011, 0.0830, -0.694), 0.0003)
    p["i"] = g.part("ghostring", ring, foot, *wings, ramp, post)
    return p


def m870short():
    p = load("m870")
    drop(p, "saddle/m870", "stock/m870", "rail/m870")
    prune(p["body"], lambda x, y, z: z > 0.044)
    shape(p["body"], along((-0.700, -0.485), (-0.655, -0.462), (-0.505, -0.415), (-0.220, -0.220)))
    shape(p["Object129_m870"], along((-0.506, -0.415), (-0.220, -0.220)))
    p["c"] = g.part("backcap", box("c", "phosphate", (-0.0125, 0.000, 0.026), (0.0125, 0.0470, 0.0420), 0.0045, 3), rod("loop", "phosphate", bend([(0, 0.032, 0.041), (0, 0.030, 0.054), (0, 0.016, 0.054), (0, 0.014, 0.041)], 5), 0.0021, 10))
    p["b"] = g.part("bead", box("b", "brass", (-0.0011, 0.0600, -0.500), (0.0011, 0.0660, -0.4965), 0.0004))
    return p


def pb():
    p = load("makarov")
    y0 = 0.0165
    can = pipe_z("can", "blued", -0.262, -0.1222, 0.0158, 0.0052, (0, y0), 44, 0.0012)
    knurls = [round_z("k", "blued", [(z, 0.0161), (z + 0.0022, 0.0161)], (0, y0), 44, bevel=0.0004) for z in np.linspace(-0.1500, -0.1270, 6)]
    sight = box("s", "blued", (-0.0012, y0 + 0.0140, -0.2565), (0.0012, 0.0320, -0.2520), 0.0005)
    p["can"] = g.part("can", can, *knurls, sight, round_z("face", "hole", [(-0.2617, 0.0051), (-0.15, 0.0051)], (0, y0), 24))
    return p


ALL = (ak74, ak101, ak103, ak105, ak12, rpk, saiga12k, m4cqb, m16a2, hk417, thompson_m1, m21, m45, mp5sd, mp5k, asval, svds, sawnoff, obrez, m9130, m590, m870short, pb)


def share(path):
    """Put the pictures it has in common with where it came from in one place for all of them."""
    d = open(path, "rb").read()
    n = struct.unpack("<I", d[12:16])[0]
    j = json.loads(d[20:20 + n])
    blob = d[28 + n:]
    gone = {}
    small = {}
    for im in j.get("images", []):
        if im.get("name", "") not in SOURCE and im.get("mimeType") == "image/png":
            v = j["bufferViews"][im["bufferView"]]
            b = blob[v.get("byteOffset", 0): v.get("byteOffset", 0) + v["byteLength"]]
            pic = Image.open(io.BytesIO(b))
            # (Where there's an alpha it says how worn it is, and has to stay.)
            if pic.mode != "RGBA" or np.asarray(pic)[..., 3].min() > 250:
                f = io.BytesIO()
                pic.convert("RGB").save(f, "JPEG", quality=90, subsampling=0)
                small[im["bufferView"]] = f.getvalue()
                im["mimeType"] = "image/jpeg"
    for im in j.get("images", []):
        b = SOURCE.get(im.get("name", ""))
        if b is None:
            continue
        ext = "png" if b[:4] == b"\x89PNG" else "jpg"
        file = f"tex/{im['name']}.{ext}"
        os.makedirs(os.path.join(OUT, "tex"), exist_ok=True)
        open(os.path.join(OUT, file), "wb").write(b)
        gone[im.pop("bufferView")] = True
        im.pop("mimeType", None)
        im["uri"] = file
    views, data, to = [], b"", {}
    for i, v in enumerate(j["bufferViews"]):
        if i in gone:
            continue
        to[i] = len(views)
        o = v.get("byteOffset", 0)
        while len(data) % 4:
            data += b"\0"
        b = small.get(i, blob[o:o + v["byteLength"]])
        views.append({**v, "byteOffset": len(data), "byteLength": len(b)})
        data += b
    while len(data) % 4:
        data += b"\0"
    for a in j["accessors"]:
        if "bufferView" in a:
            a["bufferView"] = to[a["bufferView"]]
    for im in j.get("images", []):
        if "bufferView" in im:
            im["bufferView"] = to[im["bufferView"]]
    j["bufferViews"], j["buffers"] = views, [{"byteLength": len(data)}]
    t = json.dumps(j, separators=(",", ":")).encode()
    t += b" " * (-len(t) % 4)
    open(path, "wb").write(struct.pack("<4sII", b"glTF", 2, 28 + len(t) + len(data)) + struct.pack("<I4s", len(t), b"JSON") + t + struct.pack("<I4s", len(data), b"BIN\0") + data)


for make in ALL:
    if ONLY and make.__name__ not in ONLY:
        continue
    bpy.ops.wm.read_factory_settings(use_empty=True)
    SOURCE.clear()
    make()
    fresh = [o for o in bpy.data.objects if o.type == "MESH" and any(a.name == "finish" for a in o.data.attributes)]
    if fresh:
        g.bake(1024, 6, fresh)
        for im in bpy.data.images:
            if im.name.startswith("gun_"):
                im.file_format = "JPEG"
    # Pieces that come off for another part, named the way src/guns.rs looks for them.
    for o in list(bpy.data.objects):
        for was, now in (("Stock", "stock/ak"), ("Handle", "grip/ak"), ("Forend", "guard/ak"), ("Barrel1_", "muzzle/ak")):
            if o.name.startswith(was) and make is not pb:
                o.name = now
    path = os.path.join(OUT, {"ak105": "ak105s", "ak12": "ak12b"}.get(make.__name__, make.__name__) + ".glb")
    bpy.ops.export_scene.gltf(filepath=path, export_format="GLB", export_yup=True, export_image_format="AUTO", export_jpeg_quality=90, export_apply=True, export_tangents=False)
    share(path)
    lo, hi = [np.array(f([f(points(o), 1) for o in bpy.data.objects if o.type == "MESH"], 0)) for f in (np.min, np.max)]
    print("BUILT", make.__name__, os.path.getsize(path) // 1024, "KB", lo.round(4), hi.round(4), sorted(o.name for o in bpy.data.objects))
