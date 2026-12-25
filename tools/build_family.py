"""Four more guns out of two that are in the game already: an RPK-74, a Saiga-12 and a PP-19-01 from
the pieces of the AK-74M, which they share a receiver with in life too, and a Stechkin from the
Makarov.

    blender -b --python tools/build_family.py -- assets/guns OUT_DIR [names...]

Both sources are CC-BY-4.0 (see CREDITS.md). Pieces keep their names, so the game finds the bolts,
magazines and brakes by them as it does in the originals, and everything stays in grip space. The
wood is drawn here.
"""
import math
import os
import sys

import bpy
import numpy as np

argv = sys.argv[sys.argv.index("--") + 1:]
SRC, OUT, ONLY = argv[0], argv[1], set(argv[2:])


def load(name):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=os.path.join(SRC, name + ".glb"))
    parts = {}
    for o in [o for o in bpy.data.objects if o.type == "MESH"]:
        o.data.transform(o.matrix_world)
        o.parent = None
        o.matrix_world.identity()
        parts[o.name.split("_low")[0]] = o
    for o in [o for o in bpy.data.objects if o.type != "MESH"]:
        bpy.data.objects.remove(o)
    return parts


def shape(o, f):
    """Move every point: `f` takes and gives x (right), y (up) and z (back), as the game has them."""
    n = len(o.data.vertices)
    co = np.empty(n * 3)
    o.data.vertices.foreach_get("co", co)
    co = co.reshape(-1, 3)
    x, y, z = f(co[:, 0].copy(), co[:, 2].copy(), -co[:, 1])
    o.data.vertices.foreach_set("co", np.stack([x, -z, y], 1).ravel())
    o.data.update()
    # (The file's own normals were for the old shape.)
    if o.data.has_custom_normals:
        bpy.context.view_layer.objects.active = o
        bpy.ops.mesh.customdata_custom_splitnormals_clear()
    o.data.use_auto_smooth = True
    o.data.auto_smooth_angle = math.radians(38)
    for p in o.data.polygons:
        p.use_smooth = True


def copy(o, name):
    c = o.copy()
    c.data = o.data.copy()
    c.name = c.data.name = name
    bpy.context.collection.objects.link(c)
    return c


def drop(parts, *names):
    for n in names:
        bpy.data.objects.remove(parts.pop(n))


def grow(at, by):
    """Bigger or smaller round a point."""
    return lambda x, y, z: (at[0] + (x - at[0]) * by[0], at[1] + (y - at[1]) * by[1], at[2] + (z - at[2]) * by[2])


def turned(at, pitch, yaw, by=(1, 1, 1), to=(0, 0, 0)):
    """Scaled round `at`, tipped (nose down is positive), turned, and moved to `to`."""
    def f(x, y, z):
        x, y, z = (x - at[0]) * by[0], (y - at[1]) * by[1], (z - at[2]) * by[2]
        c, s = math.cos(pitch), math.sin(pitch)
        y, z = y * c + z * s, z * c - y * s
        c, s = math.cos(yaw), math.sin(yaw)
        x, z = x * c + z * s, z * c - x * s
        return x + to[0], y + to[1], z + to[2]
    return f


def wood(name, dark, light, plies):
    """Birch ply glued up and stained, the plies running the length of it."""
    w, h = 1024, 512
    y, x = np.mgrid[0:h, 0:w].astype(np.float32)
    tau = 2 * np.pi
    bend = 7 * np.sin(tau * x / w + 1.0) + 4 * np.sin(tau * 2 * x / w + y / 70) + 2 * np.sin(tau * 5 * x / w)
    v = (y + bend) / h * plies
    ply, f = np.floor(v).astype(int) % plies, v % 1
    rng = np.random.default_rng(5)
    tone = rng.uniform(0.15, 0.85, plies)[ply]
    # The grain in each ply: long soft streaks, every ply its own.
    grain = np.zeros((h, w), np.float32)
    for k in range(1, 9):
        a, b = rng.uniform(0, tau, plies), rng.uniform(0, tau, plies)
        grain += np.sin(tau * (k * x / w) + a[ply] + f * (3 + 2 * k)) * np.sin(b[ply] + f * tau * (0.5 + k * 0.6)) / k
    t = np.clip(tone * 0.7 + 0.15 + grain * 0.09, 0, 1)[..., None]
    rgb = np.array(dark) * (1 - t) + np.array(light) * t
    glue = np.exp(-(np.minimum(f, 1 - f) / 0.07) ** 2)[..., None]
    rgb = rgb * (1 - 0.45 * glue)
    # Handled more in some places than others.
    worn = 0.5 + 0.5 * np.sin(tau * x / w * 2 + 0.7) * np.sin(tau * y / h + 0.3)
    rgb = rgb * (0.86 + 0.2 * worn[..., None])

    def image(n, px, srgb):
        im = bpy.data.images.new(n, w, h, alpha=False)
        im.colorspace_settings.name = "sRGB" if srgb else "Non-Color"
        im.pixels.foreach_set(np.dstack([px, np.ones((h, w, 1))]).astype(np.float32).ravel())
        im.pack()
        im.file_format = "JPEG"
        return im

    rough = np.dstack([np.ones((h, w)), 0.36 + 0.12 * (1 - worn) + 0.10 * glue[..., 0], np.zeros((h, w))])
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    nt = m.node_tree
    b = nt.nodes["Principled BSDF"]
    base, orm = nt.nodes.new("ShaderNodeTexImage"), nt.nodes.new("ShaderNodeTexImage")
    base.image, orm.image = image(name + "_base", np.clip(rgb, 0, 1), True), image(name + "_orm", rough, False)
    split = nt.nodes.new("ShaderNodeSeparateColor")
    nt.links.new(base.outputs[0], b.inputs["Base Color"])
    nt.links.new(orm.outputs[0], split.inputs[0])
    nt.links.new(split.outputs[1], b.inputs["Roughness"])
    nt.links.new(split.outputs[2], b.inputs["Metallic"])
    return m


def panel(o, mat):
    """Give it this finish, wrapped round it from the sides, the top and the bottom."""
    o.data.materials.clear()
    o.data.materials.append(mat)
    uv = o.data.uv_layers[0].data
    for p in o.data.polygons:
        flat = abs(p.normal.x) >= abs(p.normal.z)
        for i in p.loop_indices:
            c = o.data.vertices[o.data.loops[i].vertex_index].co
            uv[i].uv = (c.y / 0.30, (c.z if flat else c.x + 0.07) / 0.15)


def curve_mag(drop_to, lean, top=0.0):
    """A longer magazine that bends forward the further down it goes."""
    def f(x, y, z):
        down = np.clip(top - y, 0, None)
        far = down * drop_to
        return x, np.where(y < top, top - far, y), z - lean * far ** 2 + lean * down ** 2
    return f


def rpk74():
    p = load("ak74m")
    # The long heavy barrel, with the sight and the brake out at the end of it.
    shape(p["Barrel"], lambda x, y, z: (x * np.where(z < -0.39, 1.28, 1), 0.035 + (y - 0.035) * np.where(z < -0.39, 1.28, 1), np.where(z < -0.50, z - 0.165, z)))
    for n in ("Barrel1", "IronsightFront"):
        shape(p[n], lambda x, y, z: (x, y, z - 0.165))
    shape(p["Magazine"], curve_mag(1.38, 1.1))
    birch = wood("ply_red", (0.20, 0.065, 0.028), (0.40, 0.165, 0.07), 18)
    for n in ("Stock", "Forend", "Forend1"):
        panel(p[n], birch)
    # A deeper butt, as the machine gun has.
    shape(p["Stock"], lambda x, y, z: (x, np.where(y < 0, y * (1 + np.clip((z - 0.10) / 0.19, 0, 1) * 0.22), y), z))
    # Bipod: two legs folded back under the barrel from a collar behind the sight.
    rod, collar = p["Ramrod"], p["Barrel"]
    middle = (0, 0.020, -0.469)
    for s in (-1, 1):
        leg = copy(rod, f"Bipod{s}")
        shape(leg, turned(middle, 0.035, 0.030 * s, (1.75, 1.75, 1.12), (0.0145 * s, 0.006, -0.588)))
        # The foot: the last of the leg, spread flat where it meets the ground.
        foot = copy(rod, f"Foot{s}")
        shape(foot, turned(middle, 0.035, 0.030 * s, (3.6, 1.5, 0.11), (0.0178 * s, 0.0035, -0.470)))
    ring = copy(p["IronsightFront"], "BipodCollar")
    shape(ring, lambda x, y, z: (x * 1.55, 0.030 + (np.clip(y, 0.015, 0.05) - 0.035) * 1.1, -0.690 + (z + 0.722) * 0.6))


def saiga12():
    p = load("ak74m")
    drop(p, "SightYoke", "DovetailSupport", "DovetailSupport1")
    shape(p["Barrel"], lambda x, y, z: (x * np.where(z < -0.37, 1.55, 1), 0.035 + (y - 0.035) * np.where(z < -0.37, 1.55, 1), z))
    # A plain choke where the rifle has its brake.
    shape(p["Barrel1"], lambda x, y, z: (np.clip(x, -0.0150, 0.0150), np.clip(y, 0.020, 0.050), -0.600 + (z + 0.569) * 0.40))
    choke = p["Barrel1"]
    r = lambda x, y: np.maximum(np.hypot(x, y - 0.035), 1e-6)
    shape(choke, lambda x, y, z: (x / r(x, y) * np.where(r(x, y) > 0.0075, 0.0158, 0.0098), 0.035 + (y - 0.035) / r(x, y) * np.where(r(x, y) > 0.0075, 0.0158, 0.0098), z))
    shape(p["IronsightFront"], lambda x, y, z: (x * 1.12, 0.035 + (y - 0.035) * 1.0, z - 0.004))
    # Eight shells, one on top of another: wide, and hardly curved at all.
    shape(p["Magazine"], lambda x, y, z: (x * np.where(y < 0.004, 1.62, 1.0), np.where(y < 0, y * 0.84, y), -0.157 + (z + 0.157 - np.clip(-y, 0, None) ** 2 * -1.9) * np.where(y < 0.004, 1.08, 1)))
    birch = wood("ply_brown", (0.10, 0.045, 0.022), (0.30, 0.15, 0.07), 11)
    for n in ("Stock", "Forend", "Forend1"):
        panel(p[n], birch)


def vityaz():
    p = load("ak74m")
    drop(p, "Barrel2", "Ramrod")
    short = lambda z: np.where(z < -0.385, -0.385 + (z + 0.385) * 0.36, z)
    shape(p["Barrel"], lambda x, y, z: (x * 0.96, 0.035 + (y - 0.035) * 0.96, short(z)))
    shape(p["Barrel1"], lambda x, y, z: (x * 0.82, 0.035 + (y - 0.035) * 0.82, -0.462 + (z + 0.569) * 0.42))
    shape(p["IronsightFront"], lambda x, y, z: (x, y, z + 0.150))
    # A pistol round's magazine: slim, and nearly straight.
    shape(p["Magazine"], lambda x, y, z: (x * 0.80, np.where(y < 0, y * 0.98, y), -0.150 + (z + 0.150 + np.clip(-y, 0, None) ** 2 * 1.5) * np.where(y < 0.010, 0.56, 0.75)))


def stechkin():
    p = load("makarov")
    # As big as a pistol gets: 30 mm more slide and barrel, and a deeper grip.
    longer = lambda z: np.where(z < -0.070, z - 0.030, z)
    for n, o in p.items():
        if n in ("Slider1", "Barrel1", "Body1", "Thing1"):
            shape(o, lambda x, y, z: (x, y, longer(z)))
    deep = lambda y: np.where(y < -0.030, -0.030 + (y + 0.030) * 1.22, y)
    lean = lambda y, z: np.where(y < -0.030, z - (y + 0.030) * 0.04, z)
    for n in ("BackThing1", "Ring1", "Ring2", "Mag1", "Handle1", "Magrelease1", "Body1"):
        if n in p:
            shape(p[n], lambda x, y, z: (x, deep(y), lean(y, z)))
    walnut = wood("bakelite", (0.09, 0.028, 0.014), (0.22, 0.075, 0.035), 5)
    panel(p["Handle1"], walnut)


for make in (rpk74, saiga12, vityaz, stechkin):
    if ONLY and make.__name__ not in ONLY:
        continue
    make()
    for img in bpy.data.images:
        if img.size[0] > 2048:
            img.scale(2048, int(img.size[1] * 2048 / img.size[0]))
    path = os.path.join(OUT, make.__name__ + ".glb")
    bpy.ops.export_scene.gltf(filepath=path, export_format="GLB", export_yup=True, export_image_format="AUTO", export_apply=True, export_tangents=False)
    lo = [min((o.data.vertices[i].co[k] for o in bpy.data.objects if o.type == "MESH" for i in range(0, len(o.data.vertices), 3))) for k in range(3)]
    hi = [max((o.data.vertices[i].co[k] for o in bpy.data.objects if o.type == "MESH" for i in range(0, len(o.data.vertices), 3))) for k in range(3)]
    print("BUILT", make.__name__, os.path.getsize(path), [round(v, 3) for v in lo], [round(v, 3) for v in hi])
