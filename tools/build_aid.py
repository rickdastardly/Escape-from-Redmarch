"""What you hold while you treat a wound, eat or drink, and the bandage that builds up on your arm.

blender -b -P tools/build_aid.py -- <folder of Poly Haven models> <out aid.glb> <hands dir>
blender -b -P tools/build_aid.py -- wraps <arms/aid_arm.glb> <out wraps.glb>

The second form is run after tools/pose_hands.py: it fits the dressings to the left sleeve.

Writes one node per thing in the game's space (metres, +Y up along the thing, its middle at the
origin), and `<hands dir>/aid_*.npz`: plain tubes for tools/pose_hands.py to close a hand round.
Shapes shared with the inventory pictures come from tools/render_icons.py.
"""
import bpy, math, os, sys
import numpy as np
from mathutils import Matrix, Vector

SRC, OUT, HANDS = sys.argv[sys.argv.index("--") + 1:][:3]

# The left forearm in aid_arm.glb: the wrist, and the way to the elbow (printed by pose_hands.py).
WRIST, ELBOW = np.array([-0.0693, 0.0171, 0.0834]), np.array([-0.1368, -0.0774, 0.2771])
TURNS, SECTORS, START, PITCH, WIDE = 4, 4, 0.085, 0.017, 0.027

def wraps(arm, out):
    """A bandage in pieces that show one after another as it's wound on, a tourniquet and a splint."""
    from mathutils.bvhtree import BVHTree
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=arm)
    o = [o for o in bpy.data.objects if o.type == "MESH"][0]
    q = np.empty(len(o.data.vertices) * 3); o.data.vertices.foreach_get("co", q)
    v = np.array([o.matrix_world @ Vector(p) for p in q.reshape(-1, 3)]) @ np.array([[1, 0, 0], [0, 0, -1], [0, 1, 0]], float)   # to the game's axes
    tree = BVHTree.FromPolygons(v.tolist(), [tuple(p.vertices) for p in o.data.polygons])
    along = (ELBOW - WRIST) / np.linalg.norm(ELBOW - WRIST)
    e1 = np.array([0, 1, 0]) - along * along[1]; e1 /= np.linalg.norm(e1); e2 = np.cross(along, e1)
    ring = lambda a: e1 * math.cos(a) + e2 * math.sin(a)
    def sleeve(s, a):
        """How far the sleeve is from the forearm's middle: outside its folds, not down in them."""
        best = 0
        for da in np.linspace(-0.22, 0.22, 5):
            for ds in (-0.006, 0, 0.006):
                c, d = Vector(WRIST + along * (s + ds)), Vector(ring(a + da)); p = c + d * 0.12
                hit = tree.ray_cast(p, -d, 0.12)
                if hit[0] is not None: best = max(best, 0.12 - hit[3])
        return best
    A = 96
    S = np.arange(START - 0.045, START + 0.19, 0.004)
    R = np.array([[sleeve(s, i / A * math.tau) for i in range(A)] for s in S])
    R = np.where(R > 0, R, np.median(R))
    k = np.exp(-(np.arange(-6, 7) / 3.0) ** 2); k /= k.sum()
    R = np.apply_along_axis(lambda r: np.convolve(np.concatenate([r[-6:], r, r[:6]]), k, "valid"), 1, R)
    def radius(s, a):
        x = np.clip((s - S[0]) / (S[1] - S[0]), 0, len(S) - 1.001); y = (a / math.tau * A) % A; i, j = int(x), int(y); f, g = x - i, y - j
        return (R[i, j] * (1 - g) + R[i, (j + 1) % A] * g) * (1 - f) + (R[i + 1, j] * (1 - g) + R[i + 1, (j + 1) % A] * g) * f
    print("SLEEVE", R.min().round(4), R.max().round(4), "at the middle", radius(START + 0.04, 0).round(4))
    made = []
    def skin(name, a0, a1, s_of, half, up, colour, rough=0.95, steps=None):
        """A strip round the arm from angle a0 to a1, `half` either side of s_of(angle), `up` off the sleeve."""
        steps = steps or max(3, int(abs(a1 - a0) / math.tau * 60)); rows = [(-1, -0.002), (-0.97, up), (-0.5, up + 0.0007), (0, up + 0.0003), (0.5, up + 0.0007), (0.97, up), (1, -0.002)]
        pts, faces = [], []
        for i in range(steps + 1):
            a = a0 + (a1 - a0) * i / steps
            for w, h in rows:
                s = s_of(a) + w * half; p = WRIST + along * s + ring(a) * (radius(s, a) + h)
                pts.append((p[0], -p[2], p[1]))
        n = len(rows)
        for i in range(steps):
            for j in range(n - 1): faces.append((i * n + j, (i + 1) * n + j, (i + 1) * n + j + 1, i * n + j + 1))
        for i, turn in ((0, 1), (steps, -1)): faces.append(tuple(i * n + j for j in range(n))[::turn])
        me = bpy.data.meshes.new(name); me.from_pydata(pts, [], faces); me.update()
        m = bpy.data.materials.new(name if name[:4] != "Wrap" else "wrap"); m.use_nodes = True; m.use_backface_culling = False
        b = m.node_tree.nodes["Principled BSDF"]; b.inputs["Base Color"].default_value = (*colour, 1); b.inputs["Roughness"].default_value = rough
        me.materials.append(m)
        for p in me.polygons: p.use_smooth = len(p.vertices) == 4
        ob = bpy.data.objects.new(name, me); bpy.context.scene.collection.objects.link(ob); made.append(ob); return ob
    for i in range(TURNS * SECTORS):
        a0, a1 = i / SECTORS * math.tau, (i + 1.04) / SECTORS * math.tau
        k = 0.93 + 0.07 * ((i * 7) % 5) / 4
        skin("Wrap%02d" % i, a0, a1, lambda a: START + 0.012 + PITCH * a / math.tau, WIDE / 2, 0.0022 + 0.00045 * i / SECTORS, (0.62 * k, 0.60 * k, 0.54 * k))
    skin("Strap", 0.0, math.tau, lambda a: START + 0.115, 0.019, 0.0025, (0.035, 0.035, 0.04), 0.85, 60)
    top = 0.75
    p = WRIST + along * (START + 0.115) + ring(top) * (radius(START + 0.115, top) + 0.008)
    skin("StrapPlate", top - 0.34, top + 0.34, lambda a: START + 0.115, 0.022, 0.0055, (0.05, 0.05, 0.055), 0.45, 16)
    skin("StrapTab", top + 0.5, top + 1.0, lambda a: START + 0.115, 0.0195, 0.0042, (0.42, 0.03, 0.02), 0.7, 12)
    for n, (lo, hi) in enumerate(((0.35, 1.55), (math.pi + 0.35, math.pi + 1.55))):
        # Two padded strips either side of the bone.
        steps = 10; pts, faces = [], []; cuts = np.linspace(START - 0.03, START + 0.135, 12)
        for h in (0.0015, 0.0075):
            for s in cuts:
                for i in range(steps + 1):
                    a = lo + (hi - lo) * i / steps; edge = 0.0 if h > 0.005 and 0 < i < steps and s not in (cuts[0], cuts[-1]) else 0.0012
                    q = WRIST + along * s + ring(a) * (radius(s, a) + h - edge); pts.append((q[0], -q[2], q[1]))
        m1, m2 = len(cuts), steps + 1; at = lambda l, i, j: l * m1 * m2 + i * m2 + j
        for i in range(m1 - 1):
            for j in range(steps): faces.append((at(1, i, j), at(1, i, j + 1), at(1, i + 1, j + 1), at(1, i + 1, j)))
            for j in (0, steps): faces.append((at(0, i, j), at(0, i + 1, j), at(1, i + 1, j), at(1, i, j)))
        for i in (0, m1 - 1):
            for j in range(steps): faces.append((at(0, i, j), at(0, i, j + 1), at(1, i, j + 1), at(1, i, j)))
        me = bpy.data.meshes.new("Splint%d" % n); me.from_pydata(pts, [], faces); me.update()
        m = bpy.data.materials.new("foam"); m.use_nodes = True; m.use_backface_culling = False
        b = m.node_tree.nodes["Principled BSDF"]; b.inputs["Base Color"].default_value = (0.50, 0.17, 0.035, 1); b.inputs["Roughness"].default_value = 0.85
        me.materials.append(m)
        me.polygons.foreach_set("use_smooth", [True] * len(me.polygons))
        me.use_auto_smooth = True; me.auto_smooth_angle = math.radians(40)
        ob = bpy.data.objects.new("Brace%d" % n, me); bpy.context.scene.collection.objects.link(ob); made.append(ob)
    print("WINDLASS at", p.round(4).tolist(), "axis", along.round(4).tolist(), "e1", e1.round(4).tolist(), "e2", e2.round(4).tolist())
    bpy.ops.object.select_all(action="DESELECT")
    for ob in made: ob.select_set(True)
    bpy.ops.export_scene.gltf(filepath=out, export_format="GLB", use_selection=True, export_yup=True, export_animations=False)

if SRC == "wraps":
    wraps(OUT, HANDS)
    sys.exit()
here = os.path.dirname(os.path.abspath(__file__))
code = open(os.path.join(here, "render_icons.py")).read().split("os.makedirs(OUT, exist_ok=True)")[0]
sys.argv = ["", "--", SRC, "/tmp"]
icons = {"__name__": "icons", "__file__": os.path.join(here, "render_icons.py")}
exec(compile(code, "render_icons.py", "exec"), icons)
box, cyl, mat, turned = (icons[k] for k in ("box", "cyl", "mat", "turned"))

def roll():
    """A roll of gauze, its loose end hanging off."""
    white = mat("gauze", (0.80, 0.79, 0.74), 0, 0.95)
    edge = mat("gauze_edge", (0.66, 0.64, 0.58), 0, 0.95)
    turned("roll", [(0.0, 0.0), (0.235, 0.0), (0.25, 0.015), (0.25, 0.585), (0.235, 0.60), (0.0, 0.60)], white)
    for z in (-0.001, 0.601):
        for r in (0.07, 0.12, 0.17, 0.21):
            cyl("turn%s%s" % (z, r), r, 0.004, (0, 0, z), m=edge if r in (0.21, 0.12) else white, verts=48)
    for i in range(7):
        # The tail hangs away in a curve.
        a = i / 6
        box("tail%d" % i, (0.006, 0.105, 0.56), (0.25 + 0.03 * math.sin(a * 2.2), 0.05 + 0.10 * i, 0.30), white, 0.0, (0, 0, -0.35 * a))

def scalpel():
    steel = mat("blade", (0.72, 0.73, 0.75), 1.0, 0.22)
    handle = mat("handle", (0.42, 0.43, 0.45), 1.0, 0.36)
    box("handle", (0.11, 0.05, 1.1), (0, 0, 0.0), handle, 0.018)
    for i in range(5):
        box("rib%d" % i, (0.114, 0.056, 0.02), (0, 0, 0.15 + 0.07 * i), handle, 0.004)
    box("neck", (0.07, 0.035, 0.22), (0, 0, 0.62), steel, 0.01)
    box("blade", (0.095, 0.012, 0.30), (0.012, 0, 0.84), steel, 0.005, (0, 0.10, 0))

def pen():
    """The adrenaline pen, standing on its nose."""
    body = mat("penbody", (0.72, 0.58, 0.07), 0, 0.42)
    grey = mat("pengrey", (0.16, 0.17, 0.18), 0, 0.5)
    orange = mat("penorange", (0.80, 0.22, 0.04), 0, 0.42)
    label = mat("penlabel", (0.80, 0.79, 0.73), 0, 0.7)
    for n, r, l, z, m in (("b", 0.125, 0.78, 0.0, body), ("lab", 0.128, 0.36, 0.02, label), ("cap", 0.135, 0.20, 0.45, grey), ("tip", 0.11, 0.16, -0.46, orange), ("nose", 0.07, 0.08, -0.57, orange)):
        cyl(n, r, l, (0, 0, z), (0, 0, 0), m, 40)

def pills():
    icons["proc_pills"]()
    for o in list(bpy.context.scene.objects):
        if o.name.startswith("tab"):
            bpy.data.objects.remove(o)

P = lambda name: (lambda: icons[name]())
G = lambda *a: (lambda: icons["load_source"](a[0] if len(a) == 1 else a))
def bottle(liquid):
    icons["proc_bottle"](liquid, (0, 0, 0))
    for o in list(bpy.context.scene.objects):
        if o.name.startswith("cap"):
            bpy.data.objects.remove(o)                 # it's off while you drink

# name: how it's made, how it's turned (degrees about each Blender axis), its longest side in
# metres, and how far its middle is from the middle of the hand
THINGS = {
    "Roll": (roll, (0, 0, 0), 0.075), "Tourniquet": (P("proc_tourniquet"), (0, -90, 0), 0.105), "Medkit": (G("medical_box"), (90, 0, 0), 0.190, (-0.072, 0, 0)),
    "Splint": (P("proc_splint"), (0, 0, 0), 0.170), "Pills": (pills, (0, 0, 0), 0.066), "Scalpel": (scalpel, (0, 0, 0), 0.150),
    "Saline": (P("proc_saline"), (0, 0, 0), 0.215), "Pen": (pen, (0, 0, 0), 0.132),
    "Water": (lambda: bottle((0.20, 0.38, 0.50)), (0, 0, 0), 0.190),
    "Tea": (lambda: bottle((0.42, 0.28, 0.03)), (0, 0, 0), 0.190),
    "Can": (G("long_life_food", "beans"), (0, 0, 0), 0.108), "Crackers": (P("proc_crackers"), (0, 0, 90), 0.130, (-0.045, 0, 0)),
}
made = []
for name, (make, turn, long, *off) in THINGS.items():
    before = set(bpy.data.objects) if made else None
    if not made:
        bpy.ops.wm.read_factory_settings(use_empty=True)
        before = set()
    make()
    new = [o for o in bpy.data.objects if o not in before]
    for o in new:
        if o.type == "CURVE":
            bpy.ops.object.select_all(action="DESELECT"); o.select_set(True); bpy.context.view_layer.objects.active = o
            bpy.ops.object.convert(target="MESH")
    dg = bpy.context.evaluated_depsgraph_get(); dg.update()
    meshes = []
    for o in [o for o in bpy.data.objects if o not in before]:
        if o.type == "MESH":
            me = bpy.data.meshes.new_from_object(o.evaluated_get(dg)); me.transform(o.matrix_world); meshes.append(me)
    for o in [o for o in bpy.data.objects if o not in before]:
        bpy.data.objects.remove(o)
    bpy.ops.object.select_all(action="DESELECT")
    objs = []
    for me in meshes:
        o = bpy.data.objects.new(name, me); bpy.context.scene.collection.objects.link(o); o.select_set(True); objs.append(o)
    bpy.context.view_layer.objects.active = objs[0]
    if len(objs) > 1: bpy.ops.object.join()
    o = bpy.context.view_layer.objects.active; o.name = name; o.data.name = name
    for a, axis in zip(turn, "XYZ"): o.data.transform(Matrix.Rotation(math.radians(a), 4, axis))
    q = np.empty(len(o.data.vertices) * 3); o.data.vertices.foreach_get("co", q); q = q.reshape(-1, 3)
    lo, hi = q.min(0), q.max(0); s = long / (hi - lo).max()
    o.data.transform(Matrix.Translation(off[0] if off else (0, 0, 0)) @ Matrix.Scale(s, 4) @ Matrix.Translation(Vector(-(lo + hi) / 2)))
    if hasattr(o.data, "use_auto_smooth"):
        o.data.use_auto_smooth = True; o.data.auto_smooth_angle = math.radians(45)
    print("THING", name, ((hi - lo) * s).round(3), len(o.data.vertices), [m.name for m in o.data.materials])
    made.append(o)
for im in bpy.data.images:
    if im.size[0] > 512: im.scale(512, 512)
bpy.ops.object.select_all(action="DESELECT")
for o in made: o.select_set(True)
os.makedirs(os.path.dirname(OUT), exist_ok=True)
bpy.ops.export_scene.gltf(filepath=OUT, export_format="GLB", use_selection=True, export_yup=True, export_image_format="JPEG", export_animations=False)

def tube(r, h, n=40):
    a = np.linspace(0, 2 * math.pi, n, endpoint=False); ring = np.stack([np.cos(a) * r, np.zeros(n), np.sin(a) * r], 1)
    v = np.concatenate([ring + (0, -h / 2, 0), ring + (0, h / 2, 0), [(0, -h / 2, 0), (0, h / 2, 0)]]); f = []
    for i in range(n):
        j = (i + 1) % n; f += [(i, j, n + i), (j, n + j, n + i), (2 * n, j, i), (2 * n + 1, n + i, n + j)]
    return v, np.array(f)
os.makedirs(HANDS, exist_ok=True)
for name, r, h in (("aid_thin", 0.011, 0.16), ("aid_mid", 0.024, 0.09), ("aid_wide", 0.035, 0.20), ("aid_arm", 0.017, 0.12)):
    v, f = tube(r, h); np.savez(f"{HANDS}/{name}.npz", v=v, f=f)
