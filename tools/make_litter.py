"""assets/textures/weather/litter.png: what lies about in streets nobody sweeps, seen from above.

    blender -b --python tools/make_litter.py -- OUT.png [samples]

Sixteen patches, four by four, each a little heap modelled and drawn here with its own soft shadow
round it: 0-4 dead leaves, 5-7 grit and crumbled mortar, 8-9 brick, 10-11 broken glass, 12-13 paper,
14 packets, tins and butts, 15 needles and twigs. (KEEP IN STEP WITH `mason.rs`, `litter`.)
"""
import math
import os
import random
import sys

import bmesh
import bpy
from mathutils import Euler, Matrix, Vector

argv = sys.argv[sys.argv.index("--") + 1 :]
OUT, SAMPLES = os.path.abspath(argv[0]), int((argv + ["48"])[1])
CELL = 512
bpy.ops.wm.read_factory_settings(use_empty=True)
sc = bpy.context.scene
sc.render.engine = "CYCLES"
sc.cycles.samples, sc.cycles.max_bounces, sc.cycles.use_denoising = SAMPLES, 3, False
sc.render.resolution_x = sc.render.resolution_y = CELL * 4
sc.render.film_transparent = True
sc.view_settings.view_transform = "Standard"
R = random.Random(5)
MATS = {}


def mat(name, colour, rough=0.9, alpha=1.0):
    if name not in MATS:
        m = MATS[name] = bpy.data.materials.new(name)
        m.use_nodes = True
        p = m.node_tree.nodes["Principled BSDF"]
        p.inputs["Base Color"].default_value = (*colour, 1)
        p.inputs["Roughness"].default_value, p.inputs["Alpha"].default_value = rough, alpha
    return MATS[name]


class Heap:
    """One mesh for everything of one colour in a patch."""

    def __init__(self):
        self.by = {}

    def add(self, m, verts, faces):
        v, f = self.by.setdefault(m.name, (m, [], []))[1:]
        n = len(v)
        v.extend(verts)
        f.extend([tuple(i + n for i in q) for q in faces])

    def done(self, name):
        for m, v, f in self.by.values():
            me = bpy.data.meshes.new(name)
            me.from_pydata(v, [], f)
            me.materials.append(m)
            sc.collection.objects.link(bpy.data.objects.new(name, me))


LONG = 1.0


def spot(cx, cy, r, tight=1.0):
    """Somewhere in the patch: thick in the middle, thinning out, never over the edge. (What drifts
    is laid out longways, for the kerbs and walls it lies against.)"""
    while True:
        x, y = R.gauss(0, 0.44 / tight), R.gauss(0, 0.44 / tight * LONG)
        # Not evenly: there are gaps, and places it's caught.
        if x * x + y * y < 0.9 and R.random() < 0.45 + 0.55 * math.sin(x * 7 + cx * 3) * math.sin(y * 9 + cy * 5):
            return Vector((cx + x * r, cy + y * r, 0))


LEAF = [mat("leaf%d" % i, c) for i, c in enumerate([(0.13, 0.065, 0.028), (0.19, 0.10, 0.04), (0.085, 0.048, 0.027), (0.24, 0.145, 0.055), (0.11, 0.075, 0.04), (0.16, 0.12, 0.05), (0.06, 0.04, 0.028)])]


def leaf(h, at, size):
    """A lobed or a plain one, curled up as it dried."""
    n, lobes, curl, fold = 18, R.choice([0, 0, 0, 5, 7]), R.uniform(-0.5, 1.6), R.uniform(0.1, 0.8)
    wide = R.uniform(0.42, 0.62)
    turn = Euler((R.gauss(0, 0.28), R.gauss(0, 0.28), R.uniform(0, math.tau))).to_matrix()
    pts, faces = [], []
    for ring in (0.5, 1.0):
        for i in range(n):
            a = i / n * math.tau
            r = ring * (1 - 0.30 * (lobes > 0) * (0.5 + 0.5 * math.cos(a * lobes)) * ring)
            pts.append(Vector((math.cos(a) * r, math.sin(a) * r * wide * (1 - 0.35 * math.cos(a)), 0)))
    pts.append(Vector((0, 0, 0)))
    for i in range(n):
        j = (i + 1) % n
        faces += [(i, j, 2 * n), (i, n + i, n + j, j)]
    out = []
    for p in pts:
        z = curl * 0.32 * p.x * p.x + fold * abs(p.y) * 0.7 + 0.03 * math.sin(p.x * 9) * abs(p.y)
        out.append(at + turn @ (Vector((p.x, p.y, z)) * size))
    low = min(v.z for v in out)
    out = [v - Vector((0, 0, low - at.z - 0.001)) for v in out]
    h.add(R.choice(LEAF), out, faces)


def stone(h, at, size, m, box=False):
    bm = bmesh.new()
    if box:
        bmesh.ops.create_cube(bm, size=1)
        bmesh.ops.subdivide_edges(bm, edges=bm.edges[:], cuts=2, use_grid_fill=True)
    else:
        bmesh.ops.create_icosphere(bm, subdivisions=2 if size > 0.012 else 1, radius=0.5)
    turn = Euler([R.uniform(0, math.tau) for _ in range(3)]).to_matrix()
    s = Vector((R.uniform(0.7, 1.4), R.uniform(0.6, 1.1), R.uniform(0.45, 0.9)))
    cut = [(Vector((R.gauss(0, 1), R.gauss(0, 1), R.gauss(0, 1))).normalized(), R.uniform(0.22, 0.42)) for _ in range(5)]
    v = []
    for p in bm.verts:
        c = p.co.copy()
        for nrm, d in cut:
            over = c.dot(nrm) - d
            if over > 0:
                c -= nrm * over
        c += Vector((R.gauss(0, 0.02), R.gauss(0, 0.02), R.gauss(0, 0.02)))
        c = turn @ Vector((c.x * s.x, c.y * s.y, c.z * s.z)) * size
        v.append(c)
    low = min(c.z for c in v)
    h.add(m, [at + c - Vector((0, 0, low)) for c in v], [tuple(p.index for p in f.verts) for f in bm.faces])
    bm.free()


GRIT = [mat("grit%d" % i, c) for i, c in enumerate([(0.20, 0.185, 0.16), (0.13, 0.12, 0.105), (0.28, 0.26, 0.23), (0.10, 0.085, 0.07)])]
BRICK = [mat("brick%d" % i, c) for i, c in enumerate([(0.155, 0.078, 0.057), (0.12, 0.062, 0.05), (0.19, 0.115, 0.085)])]
GLASS = [mat("glass0", (0.30, 0.36, 0.34), 0.08, 0.50), mat("glass1", (0.46, 0.52, 0.50), 0.05, 0.65), mat("glass2", (0.12, 0.17, 0.10), 0.08, 0.8)]
PAPER = [mat("paper%d" % i, c) for i, c in enumerate([(0.27, 0.25, 0.205), (0.20, 0.175, 0.13), (0.33, 0.32, 0.285)])]
INK = mat("ink", (0.09, 0.085, 0.075))
PACK = [mat("pack%d" % i, c, 0.5) for i, c in enumerate([(0.19, 0.05, 0.04), (0.06, 0.10, 0.15), (0.27, 0.255, 0.22), (0.21, 0.165, 0.07), (0.065, 0.12, 0.07)])]
TIN = mat("tin", (0.36, 0.35, 0.33), 0.35)
CARD = mat("card", (0.27, 0.185, 0.105))
TWIG = [mat("twig%d" % i, c) for i, c in enumerate([(0.10, 0.065, 0.042), (0.16, 0.11, 0.07)])]
NEEDLE = [mat("needle%d" % i, c) for i, c in enumerate([(0.17, 0.085, 0.035), (0.11, 0.06, 0.03), (0.20, 0.12, 0.05)])]


def shard(h, at, size):
    n = R.choice([3, 3, 4, 5])
    ang = sorted(R.uniform(0, math.tau) for _ in range(n))
    if max((ang[(i + 1) % n] - ang[i]) % math.tau for i in range(n)) > 3.0:
        ang = [i / n * math.tau + R.uniform(-0.4, 0.4) for i in range(n)]
    pts = [Vector((math.cos(a), math.sin(a) * R.uniform(0.4, 1), 0)) * size * R.uniform(0.6, 1) for a in ang]
    t = Euler((R.gauss(0, 0.10), R.gauss(0, 0.10), R.uniform(0, 6))).to_matrix()
    top = [at + t @ p + Vector((0, 0, 0.004)) for p in pts]
    h.add(R.choice(GLASS), top + [p - Vector((0, 0, 0.003)) for p in top], [tuple(range(n)), tuple(range(2 * n - 1, n - 1, -1))] + [(i, (i + 1) % n, n + (i + 1) % n, n + i) for i in range(n)])


def sheet(h, at, w, d, m, crush, print_=False):
    """Paper, creased and lifted at the corners."""
    n = 26
    turn = Matrix.Rotation(R.uniform(0, math.tau), 3, "Z")
    creases = [(R.uniform(0, math.tau), R.uniform(-0.45, 0.45), R.uniform(0.2, 1)) for _ in range(7)]
    lift = [R.uniform(0, 0.18) * crush for _ in range(4)]

    def z(u, v):
        s = sum(abs(math.cos(a) * u + math.sin(a) * v - o) * k for a, o, k in creases) * 0.035 * crush
        c = [(u - 0.5) ** 2 + (v - 0.5) ** 2, (u + 0.5) ** 2 + (v - 0.5) ** 2, (u + 0.5) ** 2 + (v + 0.5) ** 2, (u - 0.5) ** 2 + (v + 0.5) ** 2]
        return s + sum(l * max(0, 1 - q * 5) ** 2 for l, q in zip(lift, c))

    low = min(z(i / n - 0.5, j / n - 0.5) for i in range(n + 1) for j in range(n + 1))
    put = lambda u, v, up=0.0: at + turn @ Vector((u * w, v * d, 0)) + Vector((0, 0, (z(u, v) - low) * w * 1.5 + 0.002 + up))
    v = [put(i / n - 0.5, j / n - 0.5) for j in range(n + 1) for i in range(n + 1)]
    tear = set(R.sample(range(n), 5)) if crush > 0.7 else set()
    f = [(j * (n + 1) + i, j * (n + 1) + i + 1, (j + 1) * (n + 1) + i + 1, (j + 1) * (n + 1) + i) for j in range(n) for i in range(n) if not (j == 0 and i in tear)]
    h.add(m, v, f)
    if print_:
        # Lines of type, too worn to read, round a picture.
        for col in range(3):
            y = 0.44
            while y > -0.44:
                tall = R.choice([0.010, 0.010, 0.010, 0.010, 0.05 if R.random() < 0.12 else 0.010])
                a, b = -0.45 + col * 0.31, -0.45 + col * 0.31 + 0.27 * R.choice([1, 1, 1, 0.6])
                k = 9
                vs = [put(a + (b - a) * i / k, y - s * tall, 0.0022) for s in (0, 1) for i in range(k + 1)]
                h.add(INK, vs, [(i, i + 1, k + 2 + i, k + 1 + i) for i in range(k)])
                y -= tall + 0.014


def rod(h, a, b, r, m):
    d = (b - a).normalized()
    s = d.cross(Vector((0, 0, 1))).normalized()
    u = s.cross(d)
    v = [p + (s * math.cos(k / 6 * math.tau) + u * math.sin(k / 6 * math.tau)) * r for p in (a, b) for k in range(6)]
    h.add(m, v, [(k, (k + 1) % 6, 6 + (k + 1) % 6, 6 + k) for k in range(6)] + [tuple(range(5, -1, -1)), tuple(range(6, 12))])


def tin(h, at, m):
    a = R.uniform(0, math.tau)
    d = Vector((math.cos(a), math.sin(a), 0))
    n, r, long = 20, 0.033, 0.11
    up, side = Vector((0, 0, 1)), Vector((-d.y, d.x, 0))
    flat = R.uniform(0.35, 1.0)
    v = [at + d * (e * long) + (side * math.cos(k / n * math.tau) * (1 + 0.35 * (1 - flat)) + up * (math.sin(k / n * math.tau) * flat + flat)) * r for e in (-0.5, -0.4, 0.4, 0.5) for k in range(n)]
    rings = [[(e * n + k, e * n + (k + 1) % n, (e + 1) * n + (k + 1) % n, (e + 1) * n + k) for k in range(n)] for e in range(3)]
    h.add(TIN, v, rings[0] + rings[2] + [tuple(range(n)), tuple(range(4 * n - 1, 3 * n - 1, -1))])
    h.add(m, v, rings[1])


def packet(h, at, w, d, t, m):
    turn = Euler((R.gauss(0, 0.05), R.gauss(0, 0.05), R.uniform(0, math.tau))).to_matrix()
    v = [at + turn @ Vector((x * w / 2 * R.uniform(0.9, 1), y * d / 2 * R.uniform(0.9, 1), z * t + 0.003)) for z in (0, 1) for x, y in ((-1, -1), (1, -1), (1, 1), (-1, 1))]
    h.add(m, v, [(3, 2, 1, 0), (4, 5, 6, 7), (0, 1, 5, 4), (1, 2, 6, 5), (2, 3, 7, 6), (3, 0, 4, 7)])


# Each patch is 2 m across, laid out 2 m apart.
for c in range(16):
    cx, cy = (c % 4 - 1.5) * 2, (1.5 - c // 4) * 2
    h, mid, LONG = Heap(), Vector((cx, cy, 0)), 0.5 if c < 8 or c == 15 else 0.9
    dust = lambda n, tight=1.0: [stone(h, spot(cx, cy, 0.95, tight), R.uniform(0.004, 0.013), R.choice(GRIT)) for _ in range(n)]
    if c < 5:
        for _ in range([420, 260, 150, 70, 340][c]):
            p = spot(cx, cy, 0.88, [1.0, 0.8, 0.6, 0.5, 1.2][c])
            p.z = R.uniform(0, 0.03)
            leaf(h, p, R.uniform(0.022, 0.052))
        dust(140, 0.7)
    elif c < 8:
        dust([1500, 900, 1300][c - 5], [1.1, 0.7, 0.9][c - 5])
        for _ in range([14, 6, 30][c - 5]):
            stone(h, spot(cx, cy, 0.85), R.uniform(0.02, 0.055), R.choice(GRIT))
        for _ in range(12):
            leaf(h, spot(cx, cy, 0.85, 0.6), R.uniform(0.02, 0.045))
    elif c < 10:
        for _ in range([10, 5][c - 8]):
            stone(h, spot(cx, cy, 0.72, 1.1), R.uniform(0.08, 0.17), R.choice(BRICK), True)
        for _ in range(130):
            stone(h, spot(cx, cy, 0.85), R.uniform(0.012, 0.05), R.choice(BRICK + GRIT[:1]))
        dust(900, 0.9)
    elif c < 12:
        for _ in range([260, 140][c - 10]):
            shard(h, spot(cx, cy, 0.85, 1.0), abs(R.gauss(0, 0.030)) + 0.006)
        dust(150, 0.7)
    elif c == 12:
        sheet(h, mid + Vector((-0.14, 0.12, 0)), 0.40, 0.56, PAPER[1], 0.8, True)
        sheet(h, mid + Vector((0.34, -0.26, 0)), 0.40, 0.56, PAPER[0], 1.2, True)
        for _ in range(16):
            leaf(h, spot(cx, cy, 0.85, 0.6), R.uniform(0.02, 0.045))
        dust(160, 0.6)
    elif c == 13:
        for _ in range(6):
            sheet(h, spot(cx, cy, 0.66, 0.7), 0.21, 0.297, R.choice(PAPER), R.uniform(0.7, 1.9), R.random() < 0.5)
        dust(120, 0.6)
    elif c == 14:
        for _ in range(4):
            tin(h, spot(cx, cy, 0.75, 0.7), R.choice(PACK))
        for _ in range(8):
            packet(h, spot(cx, cy, 0.8, 0.7), R.uniform(0.05, 0.09), R.uniform(0.08, 0.15), R.uniform(0.003, 0.02), R.choice(PACK))
        packet(h, mid + Vector((0.2, 0.1, 0)), 0.34, 0.24, 0.006, CARD)
        for _ in range(45):
            p, a = spot(cx, cy, 0.85, 0.7) + Vector((0, 0, 0.004)), R.uniform(0, 6)
            d = Vector((math.cos(a), math.sin(a), 0))
            rod(h, p, p + d * 0.018, 0.0038, PAPER[2])
            rod(h, p + d * 0.018, p + d * 0.028, 0.0038, LEAF[3])
        dust(200, 0.6)
    else:
        for _ in range(1500):
            p, a = spot(cx, cy, 0.9, 0.8) + Vector((0, 0, R.uniform(0.001, 0.02))), R.uniform(0, 6.3)
            rod(h, p, p + Vector((math.cos(a), math.sin(a), R.uniform(-0.1, 0.1))) * R.uniform(0.015, 0.035), 0.0011, R.choice(NEEDLE))
        for _ in range(26):
            p, a = spot(cx, cy, 0.7, 0.8) + Vector((0, 0, 0.008)), R.uniform(0, 6.3)
            rod(h, p, p + Vector((math.cos(a), math.sin(a), 0.02)) * R.uniform(0.06, 0.24), R.uniform(0.002, 0.006), R.choice(TWIG))
        dust(150, 0.7)
    h.done(f"p{c}")

bpy.ops.mesh.primitive_plane_add(size=8.6)
bpy.context.object.is_shadow_catcher = True
w = bpy.data.worlds.new("w")
sc.world = w
w.use_nodes = True
w.node_tree.nodes["Background"].inputs[0].default_value, w.node_tree.nodes["Background"].inputs[1].default_value = (1, 1, 1, 1), 0.85
d = bpy.data.lights.new("sun", "SUN")
d.energy, d.angle = 0.9, 0.9
o = bpy.data.objects.new("sun", d)
o.rotation_euler = (0.5, 0.35, 0)
sc.collection.objects.link(o)
cam = bpy.data.cameras.new("c")
cam.type, cam.ortho_scale = "ORTHO", 8
o = bpy.data.objects.new("c", cam)
o.location = (0, 0, 4)
sc.collection.objects.link(o)
sc.camera = o
sc.render.image_settings.file_format, sc.render.image_settings.color_mode = "PNG", "RGBA"
sc.render.filepath = OUT
bpy.ops.render.render(write_still=True)
