"""Pictures of the things in src/goods.rs, modelled here from simple shapes and rendered with the
same camera and lamps as everything else (render_icons.py).

    xvfb-run -a blender -b --python tools/goods_icons.py -- - OUT_DIR [ids...]
"""
import bpy, os, sys, math, random
from mathutils import Vector

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
src = open(os.path.join(HERE, "render_icons.py")).read()
exec(compile(src[:src.index("os.makedirs(OUT")], "render_icons.py", "exec"))
PI = math.pi

def m(name, color, metal=0.0, rough=0.5, wear=0.35, scale=9.0, bump=0.12):
    """A material with some life in it: blotches, scuffs, and a surface that isn't flat."""
    k = mat(name, color, metal, rough)
    nt = k.node_tree
    b = nt.nodes["Principled BSDF"]
    co = nt.nodes.new("ShaderNodeTexCoord")
    n = nt.nodes.new("ShaderNodeTexNoise")
    n.inputs["Scale"].default_value = scale
    n.inputs["Detail"].default_value = 8.0
    n.inputs["Roughness"].default_value = 0.65
    nt.links.new(co.outputs["Object"], n.inputs["Vector"])
    r = nt.nodes.new("ShaderNodeValToRGB")
    d = tuple(c * (1 - wear) for c in color)
    l = tuple(min(1.0, c * (1 + wear * 0.7) + 0.012) for c in color)
    r.color_ramp.elements[0].position, r.color_ramp.elements[1].position = 0.36, 0.68
    r.color_ramp.elements[0].color, r.color_ramp.elements[1].color = (*d, 1), (*l, 1)
    nt.links.new(n.outputs["Fac"], r.inputs[0])
    nt.links.new(r.outputs[0], b.inputs["Base Color"])
    if bump:
        bp = nt.nodes.new("ShaderNodeBump")
        bp.inputs["Strength"].default_value = bump
        bp.inputs["Distance"].default_value = 0.02
        nt.links.new(n.outputs["Fac"], bp.inputs["Height"])
        nt.links.new(bp.outputs[0], b.inputs["Normal"])
    return k

def glow(name, color, power=1.0):
    k = mat(name, color, 0, 0.3)
    b = k.node_tree.nodes["Principled BSDF"]
    b.inputs["Emission Color"].default_value = (*color, 1)
    b.inputs["Emission Strength"].default_value = power
    return k

def txt(s, size, loc, rot=(0, 0, 0), k=None, deep=0.002):
    bpy.ops.object.text_add(location=loc, rotation=rot)
    o = bpy.context.object
    o.data.body = s
    o.data.size = size
    o.data.align_x = "CENTER"
    o.data.align_y = "CENTER"
    o.data.extrude = deep
    bpy.ops.object.convert(target="MESH")
    o = bpy.context.object
    o.data.materials.clear()
    o.data.materials.append(k or mat("ink", (0.03, 0.03, 0.03)))
    return o

def lathe(outline, k, loc=(0, 0, 0), rot=(0, 0, 0), sides=48):
    """(radius, height) pairs turned round a post."""
    vs, fs = [], []
    for r, z in outline:
        for i in range(sides):
            a = 2 * PI * i / sides
            vs.append((r * math.cos(a), r * math.sin(a), z))
    for j in range(len(outline) - 1):
        for i in range(sides):
            a, b = j * sides + i, j * sides + (i + 1) % sides
            fs.append((a, b, b + sides, a + sides))
    fs.append(tuple(reversed(range(sides))))
    fs.append(tuple((len(outline) - 1) * sides + i for i in range(sides)))
    me = bpy.data.meshes.new("lathe")
    me.from_pydata(vs, [], fs)
    o = bpy.data.objects.new("lathe", me)
    bpy.context.scene.collection.objects.link(o)
    o.location, o.rotation_euler = loc, rot
    me.materials.append(k)
    for p in me.polygons:
        p.use_smooth = True
    me.use_auto_smooth = True
    me.auto_smooth_angle = 0.7
    return o

def tube(pts, r, k, closed=False):
    c = bpy.data.curves.new("tube", "CURVE")
    c.dimensions = "3D"
    c.bevel_depth, c.bevel_resolution = r, 6
    s = c.splines.new("NURBS")
    s.points.add(len(pts) - 1)
    for p, q in zip(s.points, pts):
        p.co = (*q, 1)
    s.use_cyclic_u, s.use_endpoint_u, s.order_u = closed, not closed, 4
    o = bpy.data.objects.new("tube", c)
    bpy.context.scene.collection.objects.link(o)
    c.materials.append(k)
    return o

def ring(r, thin, k, loc=(0, 0, 0), rot=(0, 0, 0)):
    bpy.ops.mesh.primitive_torus_add(major_radius=r, minor_radius=thin, location=loc, rotation=rot, major_segments=64, minor_segments=16)
    o = bpy.context.object
    o.data.materials.append(k)
    bpy.ops.object.shade_smooth()
    return o

def ball(r, loc, k, squash=(1, 1, 1)):
    bpy.ops.mesh.primitive_uv_sphere_add(radius=r, location=loc, segments=40, ring_count=24)
    o = bpy.context.object
    o.scale = squash
    o.data.materials.append(k)
    bpy.ops.object.shade_smooth()
    return o

def plate(outline, thick, k, loc=(0, 0, 0), rot=(0, 0, 0), bevel=0.006):
    """A flat shape cut out of sheet: outline in x, y."""
    n = len(outline)
    vs = [(x, y, -thick / 2) for x, y in outline] + [(x, y, thick / 2) for x, y in outline]
    fs = [tuple(reversed(range(n))), tuple(range(n, 2 * n))] + [(i, (i + 1) % n, (i + 1) % n + n, i + n) for i in range(n)]
    me = bpy.data.meshes.new("plate")
    me.from_pydata(vs, [], fs)
    o = bpy.data.objects.new("plate", me)
    bpy.context.scene.collection.objects.link(o)
    o.location, o.rotation_euler = loc, rot
    me.materials.append(k)
    if bevel:
        md = o.modifiers.new("b", "BEVEL")
        md.width, md.segments, md.limit_method = bevel, 2, "ANGLE"
    return o

SILVER = lambda: m("silver", (0.60, 0.60, 0.61), 1.0, 0.24, 0.30, 7)
GOLD = lambda: m("gold", (0.86, 0.56, 0.16), 1.0, 0.24, 0.15, 6)
BRASS = lambda: m("brass", (0.62, 0.42, 0.15), 1.0, 0.32, 0.4, 8)
STEEL = lambda: m("steel", (0.44, 0.45, 0.47), 1.0, 0.34, 0.3, 10)
DARK = lambda: m("dark", (0.035, 0.036, 0.04), 0.1, 0.5, 0.4, 14)
BLACK = lambda: m("black", (0.018, 0.018, 0.02), 0.0, 0.42, 0.3, 20)
COPPER = lambda: m("copper", (0.80, 0.34, 0.15), 1.0, 0.3, 0.2, 10)
WOOD = lambda: m("wood", (0.24, 0.11, 0.045), 0.0, 0.45, 0.5, 5)
PAPER = lambda: m("paper", (0.74, 0.68, 0.54), 0.0, 0.85, 0.16, 6)
CARD = lambda: m("card", (0.42, 0.29, 0.17), 0.0, 0.85, 0.2, 8)
OLIVE = lambda: m("olive", (0.115, 0.13, 0.06), 0.1, 0.55, 0.4, 9)

# --- worth something ------------------------------------------------------------------------------
def coins():
    s, b = SILVER(), BRASS()
    r = random.Random(2)
    for i in range(6):
        cyl("c", 0.20, 0.032, (-0.14 + r.uniform(-.015, .015), 0.05 + r.uniform(-.015, .015), 0.016 + i * 0.033), m=s if i % 3 else b)
    for x, y, a, k in [(0.24, -0.12, 0.0, b), (0.10, -0.30, 0.05, s), (0.38, 0.12, -0.06, s)]:
        cyl("c", 0.19, 0.03, (x, y, 0.02 + a * a), (a, a, 0), k)
        ring(0.165, 0.008, k, (x, y, 0.036), (a, a, 0))
        txt("5", 0.19, (x, y, 0.036), (a, a, -0.4), k, 0.006)

def locket():
    s = SILVER()
    o = ball(0.34, (0, 0, 0), s, (0.86, 1.0, 0.24))
    ring(0.30, 0.012, s, (0, 0, 0.02)).scale = (0.86, 1, 1)
    txt("R", 0.26, (0, 0, 0.078), (0, 0, 0), s, 0.006)
    ring(0.05, 0.014, s, (0, 0.40, 0), (0, PI / 2, 0))
    pts = [(0.0 + 0.62 * math.sin(a) * (1 + 0.1 * math.sin(3 * a)), 0.62 - 0.36 * math.cos(a) * 1.0, 0.0) for a in [i / 60 * 2 * PI for i in range(60)]]
    for i, p in enumerate(pts):
        ring(0.026, 0.008, s, p, ((i % 2) * PI / 2, 0, i / 60 * 2 * PI))

def ringbox():
    v = m("velvet", (0.02, 0.035, 0.14), 0, 0.95, 0.3, 30)
    lin = m("lining", (0.60, 0.57, 0.50), 0, 0.8, 0.1)
    box("base", (0.7, 0.62, 0.26), (0, 0, 0.13), v, 0.05)
    box("in", (0.6, 0.52, 0.03), (0, 0, 0.262), lin, 0.012)
    box("lid", (0.7, 0.62, 0.22), (0, 0.42, 0.50), v, 0.05, (-1.28, 0, 0))
    box("inl", (0.6, 0.52, 0.03), (0, 0.315, 0.47), lin, 0.012, (-1.28, 0, 0))
    g = GOLD()
    ring(0.135, 0.022, g, (0, 0, 0.36), (PI / 2, 0, 0.5))
    k = mat("diamond", (0.85, 0.95, 1.0), 0.3, 0.02)
    lathe([(0.001, 0), (0.075, 0.07), (0.075, 0.085), (0.045, 0.115)], k, (0, 0, 0.485), sides=8)

def pocketwatch():
    g = BRASS()
    cyl("case", 0.42, 0.11, (0, 0, 0), m=g)
    ring(0.40, 0.034, g, (0, 0, 0.05))
    cyl("face", 0.375, 0.02, (0, 0, 0.055), m=m("enamel", (0.80, 0.77, 0.68), 0, 0.35, 0.08))
    ink = mat("ink", (0.02, 0.02, 0.02))
    for i, n in enumerate(["XII", "I", "II", "III", "IV", "V", "VI", "VII", "VIII", "IX", "X", "XI"]):
        a = PI / 2 - i * PI / 6
        txt(n, 0.085, (0.29 * math.cos(a), 0.29 * math.sin(a), 0.067), (0, 0, a - PI / 2), ink, 0.001)
    for a, l, w in [(PI / 2 - (3 + 50 / 60) * PI / 6, 0.17, 0.026), (PI / 2 - 50 / 60 * 2 * PI, 0.26, 0.018)]:
        box("hand", (l, w, 0.008), (l / 2 * math.cos(a), l / 2 * math.sin(a), 0.075), ink, 0.002, (0, 0, a))
    cyl("stem", 0.045, 0.12, (0, 0.48, 0), (PI / 2, 0, 0), g)
    ring(0.10, 0.018, g, (0, 0.62, 0))
    for i in range(9):
        ring(0.045, 0.014, g, (0.05 + i * 0.062, 0.72 - i * i * 0.012, 0), ((i % 2) * PI / 2, 0, -i * 0.14))

def medal():
    b = BRASS()
    star = [((0.36 if i % 2 == 0 else 0.17) * math.sin(i * PI / 5), (0.36 if i % 2 == 0 else 0.17) * math.cos(i * PI / 5)) for i in range(10)]
    plate(star, 0.05, b, (0, 0, 0), bevel=0.016)
    cyl("mid", 0.13, 0.08, (0, 0, 0.01), m=b)
    txt("1", 0.15, (0, 0, 0.052), k=b, deep=0.008)
    ring(0.05, 0.014, b, (0, 0.40, 0))
    red, wh = m("rib", (0.30, 0.03, 0.03), 0, 0.9, 0.2, 40), m("rib2", (0.62, 0.58, 0.46), 0, 0.9, 0.1, 40)
    for i, k in enumerate([red, wh, red, wh, red]):
        box("r", (0.074, 0.52, 0.02), (-0.148 + i * 0.074, 0.72, 0), k, 0.003)
    box("bar", (0.44, 0.06, 0.05), (0, 1.0, 0), b, 0.012)

def silvercup():
    s = SILVER()
    lathe([(0.26, 0), (0.26, 0.05), (0.20, 0.08), (0.07, 0.16), (0.05, 0.30), (0.09, 0.36), (0.06, 0.42), (0.20, 0.52), (0.31, 0.72), (0.345, 1.0), (0.36, 1.16), (0.375, 1.17), (0.35, 1.15), (0.32, 0.95), (0.01, 0.6)], s)
    for f in (-1, 1):
        tube([(f * 0.30, 0, 0.72), (f * 0.46, 0, 0.70), (f * 0.62, 0, 0.88), (f * 0.56, 0, 1.08), (f * 0.42, 0, 1.10), (f * 0.35, 0, 1.02)], 0.024, s)
    cyl("base", 0.31, 0.12, (0, 0, -0.06), m=WOOD())
    txt("2nd", 0.17, (0.0, -0.352, 0.92), (PI / 2 + 0.12, 0, 0), s, 0.006)

def candlestick():
    b = BRASS()
    lathe([(0.27, 0), (0.28, 0.04), (0.22, 0.09), (0.10, 0.14), (0.07, 0.2), (0.12, 0.26), (0.06, 0.32), (0.05, 0.6), (0.10, 0.66), (0.05, 0.72), (0.055, 0.9), (0.16, 0.98), (0.17, 1.02), (0.08, 1.03), (0.08, 1.1)], b)
    w = m("wax", (0.80, 0.74, 0.58), 0, 0.5, 0.08)
    lathe([(0.062, 1.08), (0.062, 1.42), (0.05, 1.45), (0.02, 1.44)], w)
    for a, l in [(0.4, 0.2), (2.2, 0.12), (4.0, 0.26)]:
        tube([(0.06 * math.cos(a), 0.06 * math.sin(a), 1.43), (0.068 * math.cos(a), 0.068 * math.sin(a), 1.43 - l * 0.5), (0.066 * math.cos(a), 0.066 * math.sin(a), 1.43 - l)], 0.014, w)
    cyl("wick", 0.008, 0.06, (0, 0, 1.47), m=BLACK())

def brassstag():
    b = BRASS()
    box("plinth", (0.72, 0.36, 0.10), (0, 0, 0.05), m("marble", (0.05, 0.075, 0.06), 0, 0.2, 0.5, 5), 0.02)
    ball(0.17, (-0.02, 0, 0.66), b, (1.75, 0.85, 1.0))
    ball(0.15, (0.17, 0, 0.71), b, (1.0, 0.85, 1.15))
    for x, y, lean in [(0.20, 0.07, 0.02), (0.17, -0.07, -0.03), (-0.23, 0.07, -0.05), (-0.2, -0.07, 0.04)]:
        tube([(x, y, 0.66), (x + lean, y, 0.45), (x - lean * 0.6, y, 0.28), (x, y, 0.10)], 0.032, b)
    tube([(0.20, 0, 0.72), (0.30, 0, 0.88), (0.34, 0, 1.02), (0.36, 0, 1.06)], 0.075, b)
    ball(0.075, (0.41, 0, 1.08), b, (1.6, 0.8, 0.85))
    ball(0.025, (0.525, 0, 1.055), b)
    for s in (-1, 1):
        ball(0.05, (0.33, s * 0.09, 1.13), b, (0.5, 1.2, 0.45))
        tube([(0.35, s * 0.035, 1.13), (0.27, s * 0.12, 1.26), (0.28, s * 0.22, 1.42), (0.36, s * 0.24, 1.55)], 0.018, b)
        for p, q in [((0.28, s * 0.13, 1.28), (0.42, s * 0.13, 1.36)), ((0.27, s * 0.18, 1.36), (0.18, s * 0.24, 1.48)), ((0.29, s * 0.22, 1.44), (0.42, s * 0.24, 1.47))]:
            tube([p, tuple((a + c) / 2 for a, c in zip(p, q)), q, q], 0.014, b)
    ball(0.035, (-0.32, 0, 0.74), b)

def paintedsaint():
    w = WOOD()
    box("board", (1.0, 0.09, 1.25), (0, 0, 0.62), w, 0.02)
    g = m("leaf", (0.80, 0.50, 0.13), 0.9, 0.35, 0.45, 12, 0.3)
    box("leaf", (0.84, 0.02, 1.08), (0, -0.045, 0.62), g, 0.004)
    f = lambda n, c: m(n, c, 0, 0.6, 0.35, 16)
    robe, under, skin, hair = f("robe", (0.05, 0.10, 0.24)), f("under", (0.36, 0.05, 0.04)), f("skin", (0.52, 0.32, 0.18)), f("hair", (0.12, 0.06, 0.03))
    up = (PI / 2, 0, 0)
    cyl("halo", 0.24, 0.016, (0, -0.06, 0.86), up, g)
    ring(0.24, 0.012, under, (0, -0.066, 0.86), up)
    plate([(-0.36, 0.1), (-0.33, 0.42), (-0.2, 0.62), (0.2, 0.62), (0.33, 0.42), (0.36, 0.1)], 0.02, robe, (0, -0.07, 0), up, 0)
    plate([(-0.13, 0.1), (-0.10, 0.6), (0.10, 0.6), (0.13, 0.1)], 0.02, under, (0, -0.08, 0), up, 0)
    for r, k, z, y, sq in [(0.145, hair, 0.875, -0.075, 1.15), (0.105, skin, 0.85, -0.088, 1.35)]:
        cyl("h", r, 0.012, (0, y, z), up, k).scale = (1, sq, 1)
    plate([(-0.06, 0.70), (0.06, 0.70), (0.045, 0.79), (-0.045, 0.79)], 0.014, hair, (0, -0.095, 0), up, 0)
    for s in (-1, 1):
        cyl("e", 0.013, 0.01, (s * 0.04, -0.097, 0.88), up, hair)
    plate([(0.06, 0.34), (0.12, 0.33), (0.15, 0.50), (0.10, 0.56), (0.05, 0.50)], 0.014, skin, (0, -0.095, 0), up, 0)
    box("book", (0.17, 0.02, 0.21), (-0.14, -0.092, 0.36), g, 0.004)

def stampalbum():
    c = m("cover", (0.16, 0.035, 0.03), 0, 0.55, 0.35, 14)
    box("a", (1.36, 0.84, 0.04), (0, 0, 0.02), c, 0.02)
    p = PAPER()
    for s in (-1, 1):
        box("p", (0.64, 0.78, 0.06), (s * 0.325, 0, 0.07), p, 0.02, (0, s * 0.03, 0))
    r = random.Random(9)
    cols = [(0.50, 0.06, 0.05), (0.05, 0.16, 0.42), (0.06, 0.30, 0.13), (0.55, 0.32, 0.05), (0.30, 0.10, 0.35), (0.10, 0.10, 0.11)]
    white = mat("white", (0.8, 0.78, 0.7), 0, 0.8)
    for s in (-1, 1):
        for i in range(3):
            for j in range(3):
                if r.random() < 0.15:
                    continue
                x, y = s * 0.325 + (i - 1) * 0.19, (j - 1) * 0.235
                z = 0.108 + s * 0.0
                box("w", (0.15, 0.18, 0.008), (x, y, z), white, 0.0, (0, s * 0.03, r.uniform(-.05, .05)))
                box("s", (0.12, 0.15, 0.010), (x, y, z + 0.002), m("st%d%d%d" % (s, i, j), r.choice(cols), 0, 0.7, 0.5, 26), 0.0, (0, s * 0.03, r.uniform(-.05, .05)))

def musicbox():
    w = WOOD(); b = BRASS()
    box("base", (1.2, 0.7, 0.36), (0, 0, 0.18), w, 0.02)
    box("well", (1.08, 0.58, 0.02), (0, 0, 0.365), m("felt", (0.10, 0.012, 0.02), 0, 0.95, 0.2, 30), 0.0)
    box("lid", (1.2, 0.05, 0.7), (0, 0.44, 0.66), w, 0.02, (-0.22, 0, 0))
    cyl("drum", 0.13, 0.62, (-0.08, 0.04, 0.44), (0, PI / 2, 0), b)
    r = random.Random(3)
    for i in range(60):
        a, x = r.uniform(-0.3, 2.6), r.uniform(-0.36, 0.2)
        ball(0.008, (x, 0.04 + 0.134 * math.cos(a), 0.44 + 0.134 * math.sin(a)), b)
    for i in range(18):
        if i not in (6, 13):
            box("t", (0.024, 0.20, 0.012), (-0.36 + i * 0.033, -0.17, 0.48), STEEL() if i == 0 else bpy.data.materials["steel"], 0.0)
    box("comb", (0.62, 0.07, 0.03), (-0.08, -0.26, 0.48), bpy.data.materials["steel"], 0.004)
    cyl("spring", 0.12, 0.16, (0.42, 0.04, 0.42), m=b)

def goldbar():
    g = GOLD()
    o = box("bar", (1.1, 0.56, 0.26), (0, 0, 0.13), g, 0.02)
    for v in o.data.vertices:
        if v.co.z > 0:
            v.co.x *= 0.88; v.co.y *= 0.80
    k = m("cut", (0.62, 0.36, 0.08), 1, 0.4, 0.1)
    txt("1000 g", 0.17, (0, 0.07, 0.262), k=k, deep=0.003)
    txt("999.9", 0.13, (0, -0.10, 0.262), k=k, deep=0.003)

def glass(name, c, alpha=0.5):
    k = mat(name, c, 0, 0.05)
    b = k.node_tree.nodes["Principled BSDF"]
    b.inputs["Specular IOR Level"].default_value = 0.9
    return k

def oldwhisky():
    g = glass("amber", (0.32, 0.10, 0.012))
    box("b", (0.44, 0.30, 0.78), (0, 0, 0.40), g, 0.06)
    lathe([(0.15, 0.76), (0.13, 0.82), (0.07, 0.90), (0.065, 1.08), (0.08, 1.09), (0.08, 1.12)], g)
    lathe([(0.075, 1.02), (0.078, 1.24), (0.07, 1.25)], m("wax", (0.22, 0.02, 0.02), 0, 0.4, 0.2))
    box("l", (0.38, 0.31, 0.40), (0, 0, 0.38), PAPER(), 0.004)
    ink = mat("ink", (0.12, 0.06, 0.02)); up = (PI / 2, 0, 0)
    txt("OLD", 0.09, (0, -0.158, 0.50), up, ink); txt("STAG", 0.12, (0, -0.158, 0.40), up, ink); txt("18 YEARS", 0.055, (0, -0.158, 0.28), up, ink)

def cigarettes():
    c = m("pack", (0.60, 0.55, 0.44), 0, 0.5, 0.12)
    red = m("red", (0.34, 0.03, 0.03), 0, 0.5, 0.2)
    box("p", (0.56, 0.24, 0.80), (0, 0, 0.40), c, 0.012)
    box("r", (0.565, 0.245, 0.30), (0, 0, 0.62), red, 0.012)
    up = (PI / 2, 0, 0)
    txt("REDMARCH", 0.085, (0, -0.125, 0.62), up, mat("cream", (0.8, 0.74, 0.6)))
    txt("20", 0.16, (0, -0.125, 0.28), up, red)
    w, t = m("cig", (0.78, 0.76, 0.70), 0, 0.8, 0.06), m("tip", (0.55, 0.30, 0.10), 0, 0.8, 0.3)
    for i, (x, h) in enumerate([(-0.18, 0.12), (-0.09, 0.2), (0.0, 0.14)]):
        cyl("t", 0.036, h, (x, 0.03, 0.80 + h / 2), m=t)
    cyl("loose", 0.036, 0.42, (0.10, -0.32, 0.036), (0, PI / 2, 0.3), w)
    cyl("loose2", 0.0365, 0.16, (0.10 - 0.29 * math.cos(.3), -0.32 - 0.29 * math.sin(.3), 0.036), (0, PI / 2, 0.3), t)

def lighter():
    s = STEEL()
    box("b", (0.44, 0.17, 0.52), (0, 0, 0.26), s, 0.03)
    box("lid", (0.44, 0.17, 0.26), (0.33, 0, 0.64), s, 0.03, (0, 1.75, 0))
    box("in", (0.36, 0.12, 0.14), (-0.01, 0, 0.58), SILVER(), 0.01)
    for i in range(4):
        cyl("h", 0.016, 0.125, (-0.12 + i * 0.05, 0, 0.61), (PI / 2, 0, 0), BLACK(), 12)
    cyl("w", 0.055, 0.07, (0.13, 0, 0.68), (PI / 2, 0, 0), DARK())
    txt("M.V. TERN", 0.065, (0, -0.088, 0.28), (PI / 2, 0, 0), DARK(), 0.001)
    lathe([(0.001, 0.0), (0.045, 0.05), (0.03, 0.13), (0.001, 0.24)], glow("flame", (1.0, 0.45, 0.08), 3.0), (-0.05, 0, 0.66), sides=20)

# --- electrical -----------------------------------------------------------------------------------
def handphone():
    box("b", (0.50, 1.0, 0.07), (0, 0, 0), BLACK(), 0.05)
    box("s", (0.45, 0.90, 0.01), (0, 0, 0.034), mat("scr", (0.012, 0.016, 0.022), 0.2, 0.08), 0.02)
    w = mat("crack", (0.45, 0.5, 0.55), 0, 0.4)
    r = random.Random(5)
    for a in [0.2, 0.9, 1.6, 2.3, 3.2, 4.0, 4.9, 5.6]:
        l = r.uniform(0.10, 0.3)
        x, y = 0.09 + l / 2 * math.cos(a), 0.24 + l / 2 * math.sin(a)
        if abs(x) < 0.2:
            box("c", (l, 0.004, 0.002), (x, y, 0.040), w, 0, (0, 0, a + r.uniform(-.1, .1)))
    txt("17 missed", 0.075, (0, -0.10, 0.040), k=glow("ui", (0.6, 0.75, 0.85), 0.8), deep=0.0005)

def laptop():
    k = m("alu", (0.20, 0.205, 0.215), 0.8, 0.45, 0.2)
    box("base", (1.5, 1.0, 0.07), (0, 0, 0.035), k, 0.025)
    key = BLACK()
    for j in range(5):
        for i in range(14):
            box("k", (0.078, 0.085, 0.02), (-0.61 + i * 0.094, 0.32 - j * 0.105, 0.078), key, 0.008)
    box("pad", (0.42, 0.24, 0.006), (0, -0.34, 0.072), m("pad", (0.10, 0.10, 0.11), 0.5, 0.4), 0.004)
    box("lid", (1.5, 0.05, 1.0), (0, 0.60, 0.53), k, 0.025, (-0.26, 0, 0))
    box("scr", (1.40, 0.01, 0.88), (0, 0.572, 0.53), mat("scr", (0.01, 0.018, 0.03), 0.2, 0.08), 0.0, (-0.26, 0, 0))
    ui = glow("ui", (0.10, 0.45, 0.22), 1.2)
    for i, l in enumerate([0.5, 0.8, 0.36, 0.66, 0.2]):
        z = 0.80 - i * 0.09
        box("l", (l, 0.004, 0.028), (-0.62 + l / 2, 0.564 + (z - 0.53) * 0.266, z), ui, 0, (-0.26, 0, 0))

def harddrive():
    a = m("alu", (0.36, 0.37, 0.38), 1.0, 0.36, 0.15)
    box("b", (0.72, 1.0, 0.16), (0, 0, 0.08), a, 0.02)
    box("t", (0.64, 0.92, 0.03), (0, 0, 0.17), a, 0.03)
    box("l", (0.54, 0.46, 0.006), (0, 0.16, 0.188), PAPER(), 0.0)
    txt("BACKUP", 0.12, (0, 0.20, 0.193), (0, 0, 0.05), mat("felt", (0.03, 0.05, 0.25)), 0.0005)
    for y in (0.12, 0.085):
        box("u", (0.42, 0.012, 0.002), (0, y, 0.193), mat("felt2", (0.03, 0.05, 0.25)), 0, (0, 0, 0.05))
    for x, y in [(-0.27, 0.41), (0.27, 0.41), (-0.27, -0.41), (0.27, -0.41), (0.1, -0.2)]:
        cyl("s", 0.032, 0.012, (x, y, 0.19), m=STEEL(), verts=16)
    box("pcb", (0.5, 0.05, 0.05), (0, -0.50, 0.06), m("pcb", (0.02, 0.12, 0.05), 0, 0.5), 0.0)

def graphicscard():
    box("pcb", (1.7, 0.74, 0.03), (0, 0, 0.0), m("pcb", (0.012, 0.03, 0.02), 0, 0.5), 0.0)
    box("shroud", (1.66, 0.72, 0.20), (0, 0, 0.13), m("shroud", (0.03, 0.031, 0.035), 0.3, 0.45, 0.3), 0.04)
    for x in (-0.55, 0, 0.55):
        cyl("well", 0.255, 0.02, (x, 0, 0.225), m=BLACK())
        cyl("hub", 0.08, 0.05, (x, 0, 0.245), m=DARK())
        for i in range(9):
            a = i * 2 * PI / 9
            box("bl", (0.17, 0.085, 0.012), (x + 0.155 * math.cos(a), 0.155 * math.sin(a), 0.245), DARK() if i + x == 0 else m("blade", (0.05, 0.05, 0.055), 0.1, 0.4), 0.0, (0.5, 0, a))
        ring(0.26, 0.012, m("red", (0.35, 0.02, 0.02), 0, 0.4), (x, 0, 0.235))
    box("br", (0.03, 0.8, 0.40), (-0.86, 0, 0.10), STEEL(), 0.004)
    box("pins", (0.7, 0.08, 0.02), (-0.2, -0.40, 0.0), GOLD(), 0.0)
    for i in range(5):
        tube([(-0.7 + i * 0.05, 0.36, 0.05), (-0.7 + i * 0.05, 0.42, 0.12), (-0.7 + i * 0.05, 0.36, 0.2)], 0.018, COPPER())

def handradio():
    k = m("body", (0.05, 0.055, 0.045), 0, 0.55, 0.3)
    box("b", (0.46, 0.27, 0.98), (0, 0, 0.49), k, 0.05)
    box("clip", (0.34, 0.06, 0.4), (0, -0.14, 0.24), BLACK(), 0.03)
    for i in range(6):
        box("g", (0.30, 0.02, 0.022), (0, -0.14, 0.58 + i * 0.045), BLACK(), 0.0)
    cyl("ant", 0.045, 0.75, (-0.13, 0.02, 1.33), m=BLACK()); cyl("ant0", 0.06, 0.14, (-0.13, 0.02, 1.03), m=BLACK())
    for x in (0.04, 0.16):
        cyl("kn", 0.05, 0.09, (x, 0.02, 1.02), m=DARK(), verts=14)
    box("ptt", (0.04, 0.12, 0.2), (-0.24, 0, 0.72), m("or", (0.5, 0.16, 0.02), 0, 0.5), 0.012)
    box("scr", (0.28, 0.02, 0.10), (0, -0.142, 0.90), glow("lcd", (0.20, 0.36, 0.10), 0.6), 0.004)
    txt("CH 9", 0.07, (0, -0.156, 0.90), (PI / 2, 0, 0))

def copperwire():
    c = COPPER()
    r = random.Random(1)
    for i in range(16):
        a = r.uniform(-0.06, 0.06)
        ring(0.36 + r.uniform(-0.05, 0.05), 0.026, c, (r.uniform(-.02, .02), r.uniform(-.02, .02), 0.03 + i * 0.016), (a, r.uniform(-.06, .06), 0))
    for a in (0.6, 2.7, 4.8):
        ring(0.115, 0.03, m("tie", (0.02, 0.02, 0.02), 0, 0.5), (0.36 * math.cos(a), 0.36 * math.sin(a), 0.14), (PI / 2, 0, a))
    tube([(0.36, 0, 0.26), (0.5, -0.1, 0.24), (0.56, -0.28, 0.12), (0.50, -0.42, 0.04)], 0.026, c)

def lightbulbs():
    g = mat("glass", (0.62, 0.60, 0.50), 0.0, 0.06)
    s = STEEL()
    for x, y, turn in [(-0.22, 0.1, 0), (0.22, 0.1, 0)]:
        lathe([(0.02, 0), (0.07, 0.01), (0.10, 0.04), (0.10, 0.20), (0.11, 0.21)], s, (x, y, 0))
        for i in range(4):
            ring(0.10, 0.012, s, (x, y, 0.06 + i * 0.036))
        lathe([(0.105, 0.20), (0.12, 0.30), (0.20, 0.44), (0.225, 0.56), (0.19, 0.70), (0.10, 0.78), (0.01, 0.80)], g, (x, y, 0))
        tube([(x - 0.05, y - 0.21, 0.5), (x - 0.02, y - 0.225, 0.56), (x + 0.02, y - 0.225, 0.52), (x + 0.05, y - 0.215, 0.57)], 0.006, glow("fil", (0.9, 0.5, 0.15), 1.5))
    c = CARD()
    box("tray", (0.98, 0.50, 0.16), (0, 0.1, 0.06), c, 0.01)
    txt("60W", 0.12, (0, -0.156, 0.06), (PI / 2, 0, 0))

def sparkplugs():
    w = m("cer", (0.80, 0.78, 0.72), 0, 0.2, 0.06); s = STEEL(); d = DARK()
    for i, (x, a) in enumerate([(-0.3, 0.16), (0.0, 0.0), (0.3, -0.14)]):
        for r, h, z, k, n in [(0.028, 0.10, 0.90, s, 24), (0.045, 0.06, 0.85, s, 24), (0.06, 0.34, 0.66, w, 32), (0.115, 0.13, 0.44, s, 6), (0.095, 0.05, 0.36, s, 32), (0.072, 0.22, 0.24, d, 24), (0.02, 0.06, 0.11, w, 16)]:
            o = cyl("p", r, h, m=k, verts=n)
            o.location = (x + math.sin(a) * z, -0.05 * i, z * math.cos(a)); o.rotation_euler = (0, a, 0)
        tube([(x + 0.06, -0.05 * i, 0.13), (x + 0.06, -0.05 * i, 0.075), (x, -0.05 * i, 0.07), (x - 0.01, -0.05 * i, 0.07)], 0.014, s)

def carbattery():
    k = BLACK()
    box("b", (1.1, 0.72, 0.72), (0, 0, 0.36), k, 0.03)
    box("lid", (1.14, 0.76, 0.12), (0, 0, 0.76), m("lid", (0.045, 0.047, 0.05), 0, 0.5), 0.03)
    s = m("lead", (0.32, 0.33, 0.35), 0.9, 0.5, 0.4)
    for x, c, t in [(-0.4, (0.40, 0.02, 0.02), "+"), (0.4, (0.02, 0.04, 0.16), "-")]:
        cyl("t", 0.075, 0.13, (x, -0.16, 0.88), m=s)
        cyl("c", 0.13, 0.03, (x, -0.16, 0.83), m=m("c" + t, c, 0, 0.5))
        txt(t, 0.26, (x, -0.383, 0.62), (PI / 2, 0, 0), mat("w" + t, (0.6, 0.6, 0.55)))
    for i in range(6):
        cyl("cap", 0.055, 0.03, (-0.4 + i * 0.16, 0.16, 0.83), m=DARK(), verts=16)
    box("lab", (0.8, 0.73, 0.30), (0, 0, 0.32), m("lab", (0.55, 0.36, 0.03), 0, 0.5, 0.2), 0.0)
    txt("12V 70Ah", 0.14, (0, -0.368, 0.32), (PI / 2, 0, 0))
    tube([(-0.5, 0.0, 0.82), (-0.42, 0.0, 1.02), (0, 0, 1.10), (0.42, 0, 1.02), (0.5, 0, 0.82)], 0.022, DARK())

def powercell():
    o = OLIVE()
    box("b", (0.62, 0.42, 1.15), (0, 0, 0.58), o, 0.03)
    for z in (0.10, 1.06):
        box("band", (0.66, 0.46, 0.07), (0, 0, z), o, 0.012)
    for x in (-0.15, 0.15):
        cyl("t", 0.07, 0.10, (x, 0, 1.20), m=STEEL()); cyl("tc", 0.085, 0.07, (x, 0, 1.25), m=m("cap" + str(x), (0.35, 0.03, 0.02) if x < 0 else (0.02, 0.02, 0.02), 0, 0.5))
    tri = m("warn", (0.70, 0.44, 0.02), 0, 0.5, 0.2)
    plate([(-0.17, 0), (0.17, 0), (0, 0.29)], 0.012, tri, (0, -0.216, 0.66), (PI / 2, 0, 0), 0.0)
    txt("!", 0.22, (0, -0.226, 0.76), (PI / 2, 0, 0))
    y = mat("yel", (0.62, 0.56, 0.34))
    txt("BATT 24V", 0.10, (0, -0.215, 0.50), (PI / 2, 0, 0), y); txt("DO NOT OPEN", 0.068, (0, -0.215, 0.38), (PI / 2, 0, 0), y); txt("NICHT OFFNEN", 0.06, (0, -0.215, 0.29), (PI / 2, 0, 0), y)

def multimeter():
    y = m("yel", (0.62, 0.36, 0.02), 0, 0.5, 0.2)
    box("rub", (0.62, 0.94, 0.16), (0, 0, 0), y, 0.06)
    box("face", (0.52, 0.84, 0.17), (0, 0, 0.012), DARK(), 0.03)
    box("lcd", (0.42, 0.20, 0.01), (0, 0.25, 0.10), glow("lcd", (0.26, 0.32, 0.20), 0.4), 0.006)
    txt("230.4", 0.15, (0, 0.25, 0.107), k=BLACK(), deep=0.001)
    cyl("dial", 0.145, 0.05, (0, -0.06, 0.11), m=BLACK()); box("ptr", (0.03, 0.24, 0.05), (0, -0.06, 0.13), y, 0.006, (0, 0, 0.7))
    w = mat("w", (0.7, 0.7, 0.68))
    for i in range(14):
        a = i * 2 * PI / 14
        box("tick", (0.035, 0.008, 0.002), (0.185 * math.cos(a), -0.06 + 0.185 * math.sin(a), 0.099), w, 0, (0, 0, a))
    for x, c in [(-0.14, (0.02, 0.02, 0.02)), (0.14, (0.45, 0.02, 0.02))]:
        k = m("lead%s" % x, c, 0, 0.45)
        cyl("plug", 0.035, 0.10, (x, -0.33, 0.13), m=k)
        tube([(x, -0.33, 0.18), (x, -0.42, 0.26), (x * 2.6, -0.52, 0.1), (x * 3.4, -0.2, -0.04), (x * 3.0, 0.25, -0.05)], 0.018, k)
        cyl("probe", 0.032, 0.32, (x * 3.0, 0.40, -0.045), (PI / 2, 0, 0), k); cyl("tip", 0.010, 0.12, (x * 3.0, 0.62, -0.045), (PI / 2, 0, 0), STEEL())

def geigercounter():
    y = m("yel", (0.60, 0.36, 0.03), 0.1, 0.5, 0.35, 8)
    box("b", (0.60, 0.44, 0.74), (0, 0, 0.37), y, 0.03)
    cyl("dialrim", 0.21, 0.03, (0, -0.225, 0.48), (PI / 2, 0, 0), DARK()); cyl("dial", 0.185, 0.032, (0, -0.228, 0.48), (PI / 2, 0, 0), PAPER())
    ink = mat("ink", (0.02, 0.02, 0.02))
    for i in range(9):
        a = 0.35 + i * (PI - 0.7) / 8
        box("t", (0.035, 0.002, 0.008), (0.14 * math.cos(a), -0.2455, 0.44 + 0.14 * math.sin(a)), ink, 0, (0, -a, 0))
    box("n", (0.15, 0.003, 0.009), (-0.05, -0.247, 0.49), mat("red", (0.5, 0.02, 0.02)), 0, (0, 0.8, 0))
    for x in (-0.15, 0.15):
        cyl("k", 0.055, 0.05, (x, -0.235, 0.16), (PI / 2, 0, 0), BLACK(), 14)
    tube([(-0.2, 0, 0.74), (-0.2, 0, 0.92), (0.2, 0, 0.92), (0.2, 0, 0.74)], 0.03, DARK())
    cyl("wand", 0.06, 0.62, (0.47, -0.05, 0.42), m=STEEL()); cyl("wt", 0.066, 0.18, (0.47, -0.05, 0.18), m=BLACK())
    tube([(0.47, -0.05, 0.73), (0.46, -0.05, 0.95), (0.33, 0.0, 0.95), (0.30, 0.05, 0.68)], 0.02, BLACK())
    txt("CIVIL DEFENCE", 0.055, (0, -0.225, 0.06), (PI / 2, 0, 0))

def guidanceunit():
    o = OLIVE(); s = STEEL()
    box("b", (1.5, 0.66, 0.44), (0, 0, 0.22), o, 0.03)
    for x in (-0.76, 0.76):
        box("e", (0.05, 0.72, 0.50), (x, 0, 0.24), s, 0.012)
    cyl("g", 0.24, 0.10, (-0.34, 0, 0.48), m=s); cyl("gl", 0.20, 0.11, (-0.34, 0, 0.485), m=mat("lens", (0.01, 0.02, 0.03), 0.2, 0.05))
    ring(0.13, 0.012, BRASS(), (-0.34, 0, 0.545), (0.4, 0.2, 0)); cyl("ro", 0.06, 0.03, (-0.34, 0, 0.55), m=BRASS())
    for i in range(3):
        cyl("c", 0.075, 0.12, (0.12 + i * 0.2, 0.14, 0.49), m=s); ring(0.075, 0.012, DARK(), (0.12 + i * 0.2, 0.14, 0.54))
    y = mat("yel", (0.62, 0.52, 0.22))
    txt("GYRO UNIT  MK 4", 0.115, (0, -0.334, 0.28), (PI / 2, 0, 0), y); txt("PROPERTY OF THE GARRISON", 0.07, (0, -0.334, 0.14), (PI / 2, 0, 0), y)
    for i in range(4):
        for f in (-1, 1):
            cyl("s", 0.022, 0.02, (0.02 + i * 0.22, -0.26, 0.44), m=s, verts=6)

def codebook():
    box("b", (0.66, 0.92, 0.14), (0, 0, 0.07), PAPER(), 0.008)
    c = m("cov", (0.10, 0.018, 0.018), 0, 0.6, 0.35, 12)
    for z in (0.0, 0.15):
        box("c", (0.70, 0.96, 0.022), (0, 0, z), c, 0.01)
    box("sp", (0.03, 0.96, 0.16), (-0.345, 0, 0.075), c, 0.01)
    g = mat("g", (0.62, 0.44, 0.16), 0.8, 0.4)
    txt("MOST SECRET", 0.088, (0.01, 0.28, 0.163), k=g); txt("CODES", 0.15, (0.01, 0.08, 0.163), k=g); txt("No. 214", 0.08, (0.01, -0.30, 0.163), k=g)
    box("tag", (0.05, 0.3, 0.004), (0.2, -0.56, 0.08), m("rib", (0.4, 0.02, 0.02), 0, 0.8), 0)

def fielddiary():
    l = m("lea", (0.13, 0.065, 0.03), 0, 0.6, 0.5, 9, 0.3)
    box("p", (0.62, 0.86, 0.16), (0, 0, 0.09), PAPER(), 0.02)
    for z in (0.0, 0.18):
        box("c", (0.68, 0.92, 0.026), (0, 0, z), l, 0.02)
    box("s", (0.04, 0.92, 0.19), (-0.33, 0, 0.09), l, 0.018)
    ring(0.4, 0.014, BLACK(), (0.17, 0, 0.09), (0, PI / 2, 0)).scale = (0.27, 1.17, 1)
    cyl("pen", 0.024, 0.8, (0.40, 0.02, 0.10), (PI / 2, 0, 0), m("pencil", (0.50, 0.30, 0.03), 0, 0.5), 6)
    box("e", (0.24, 0.12, 0.004), (-0.05, 0.22, 0.196), PAPER(), 0, (0, 0, 0.06))
    txt("H. MOSS", 0.05, (-0.05, 0.22, 0.2), (0, 0, 0.06))

def samplecase():
    a = m("alu", (0.40, 0.41, 0.43), 1.0, 0.36, 0.15)
    box("b", (1.4, 0.78, 0.26), (0, 0, 0.13), a, 0.04)
    box("foam", (1.28, 0.66, 0.03), (0, 0, 0.255), BLACK(), 0.0)
    box("lid", (1.4, 0.10, 0.78), (0, 0.50, 0.60), a, 0.04, (-0.3, 0, 0))
    txt("+", 0.6, (0, 0.436, 0.62), (PI / 2 - 0.3, 0, 0), m("green", (0.02, 0.26, 0.10), 0, 0.5), 0.004)
    cols = [(0.36, 0.01, 0.02), (0.50, 0.30, 0.02), (0.36, 0.01, 0.02), (0.05, 0.30, 0.34), (0.50, 0.30, 0.02), (0.36, 0.01, 0.02), (0.05, 0.30, 0.34)]
    for i, c in enumerate(cols):
        x = -0.51 + i * 0.17
        cyl("v", 0.055, 0.42, (x, -0.04, 0.29), (PI / 2, 0, 0), glass("v%d" % i, c)); cyl("t", 0.06, 0.09, (x, 0.20, 0.29), (PI / 2, 0, 0), mat("cap%d" % i, (0.7, 0.7, 0.7), 0, 0.4))
        box("l", (0.07, 0.12, 0.004), (x, -0.08, 0.346), PAPER(), 0)

# --- for making and mending -----------------------------------------------------------------------
def ducttape():
    s = m("tape", (0.42, 0.43, 0.45), 0.5, 0.35, 0.12, 20)
    lathe([(0.24, 0), (0.46, 0), (0.46, 0.30), (0.24, 0.30), (0.24, 0.0)], s, sides=72)
    lathe([(0.20, 0.0), (0.24, 0), (0.24, 0.302), (0.20, 0.302), (0.20, 0.0)], CARD(), sides=48)
    box("end", (0.22, 0.008, 0.30), (0.10, -0.462, 0.15), s, 0, (0, 0, 0.06))

def nails():
    c = CARD(); s = STEEL()
    box("b", (0.66, 0.46, 0.34), (0, 0.1, 0.17), c, 0.01); box("d", (0.60, 0.40, 0.01), (0, 0.1, 0.342), BLACK(), 0)
    r = random.Random(4)
    def nail(p, rot):
        o = cyl("n", 0.016, 0.42, p, rot, s, 10); h = cyl("h", 0.036, 0.014, m=s, verts=16)
        h.location = o.location + o.rotation_euler.to_matrix() @ Vector((0, 0, 0.21)); h.rotation_euler = rot
    for i in range(16):
        nail((r.uniform(-.24, .24), 0.1 + r.uniform(-.14, .14), 0.33 + r.uniform(0, .05)), (r.uniform(-.7, .7), r.uniform(-.7, .7), 0))
    for i in range(6):
        nail((r.uniform(-.3, .34), -0.32 + r.uniform(-.1, .1), 0.02 + 0.012 * i), (PI / 2, 0, r.uniform(0, 6)))
    box("l", (0.67, 0.47, 0.18), (0, 0.1, 0.16), PAPER(), 0); txt("75 mm", 0.12, (0, -0.138, 0.16), (PI / 2, 0, 0))

def screws():
    t = m("tin", (0.10, 0.16, 0.10), 0.7, 0.4, 0.5); b = BRASS(); s = STEEL()
    lathe([(0.42, 0), (0.42, 0.20), (0.40, 0.20), (0.40, 0.04), (0.01, 0.04)], t)
    lathe([(0.43, 0), (0.43, 0.09), (0.41, 0.09), (0.40, 0.02), (0.01, 0.02)], t, (0.34, 0.30, 0.16), (1.0, 0.3, 0))
    r = random.Random(8)
    for i in range(34):
        a, q = r.uniform(0, 6.28), 0.34 * math.sqrt(r.random())
        rot = (PI / 2 + r.uniform(-.5, .5), 0, r.uniform(0, 6.28)); k = b if i % 3 == 0 else s
        o = cyl("s", 0.016, 0.20, (q * math.cos(a), q * math.sin(a), 0.12 + r.uniform(0, .10)), rot, k, 10)
        h = cyl("h", 0.036, 0.022, m=k, verts=14); h.location = o.location + o.rotation_euler.to_matrix() @ Vector((0, 0, 0.10)); h.rotation_euler = rot

def hammer():
    w = m("ash", (0.40, 0.23, 0.10), 0, 0.5, 0.35, 6); s = STEEL()
    tube([(0, 0, 0), (0, 0, 0.4), (0.012, 0, 0.8), (0, 0, 1.25)], 0.052, w)
    box("eye", (0.20, 0.15, 0.17), (0, 0, 1.24), s, 0.03)
    cyl("neck", 0.062, 0.16, (0.17, 0, 1.24), (0, PI / 2, 0), s); cyl("face", 0.085, 0.10, (0.28, 0, 1.24), (0, PI / 2, 0), s)
    for y in (-0.04, 0.04):
        tube([(-0.05, y, 1.25), (-0.20, y * 1.2, 1.27), (-0.32, y * 1.4, 1.20), (-0.40, y * 1.5, 1.08)], 0.03, s)

def screwdriver():
    r = m("handle", (0.42, 0.03, 0.02), 0, 0.25, 0.2)
    lathe([(0.03, 0), (0.09, 0.03), (0.10, 0.10), (0.085, 0.28), (0.095, 0.38), (0.06, 0.44), (0.04, 0.46)], r, (-0.42, 0, 0), (0, PI / 2, 0), 8)
    s = STEEL()
    cyl("sh", 0.026, 0.52, (0.26, 0, 0), (0, PI / 2, 0), s); box("tip", (0.10, 0.075, 0.018), (0.55, 0, 0), s, 0.004)

def spanner():
    s = STEEL()
    box("h", (0.13, 0.05, 0.92), (0, 0, 0.46), s, 0.02); box("in", (0.06, 0.056, 0.62), (0, 0, 0.42), DARK(), 0.01)
    plate([(-0.09, 0.86), (-0.20, 1.0), (-0.22, 1.18), (-0.13, 1.32), (-0.10, 1.14), (0.02, 1.10), (0.09, 1.0), (0.09, 0.88)], 0.10, s, (0, 0, 0), (PI / 2, 0, 0), 0.012)
    plate([(0.05, 1.02), (0.20, 1.02), (0.20, 1.20), (0.10, 1.34), (0.06, 1.14)], 0.09, s, (0, 0, 0), (PI / 2, 0, 0), 0.012)
    cyl("w", 0.05, 0.10, (0.05, 0, 0.97), (0, PI / 2, 0), BRASS(), 16)
    ring(0.045, 0.02, s, (0, 0, 0.03), (PI / 2, 0, 0))

def pliers():
    r = m("grip", (0.42, 0.025, 0.02), 0, 0.4, 0.2); s = STEEL()
    for f in (-1, 1):
        tube([(f * 0.03, 0, 0.55), (f * 0.10, 0, 0.44), (f * 0.17, 0, 0.24), (f * 0.13, 0, 0.0)], 0.046, r)
        plate([(f * 0.005, 0.60), (f * 0.10, 0.56), (f * 0.12, 0.66), (f * 0.05, 0.96), (f * 0.005, 0.96)][::f], 0.10, s, (0, 0, 0), (PI / 2, 0, 0), 0.01)
    cyl("piv", 0.065, 0.13, (0, 0, 0.60), (PI / 2, 0, 0), s)

def handdrill():
    g = m("case", (0.02, 0.12, 0.13), 0, 0.45, 0.25); k = BLACK()
    cyl("body", 0.17, 0.62, (0, 0, 0.92), (0, PI / 2, 0), g); cyl("back", 0.175, 0.08, (-0.33, 0, 0.92), (0, PI / 2, 0), k)
    cyl("collar", 0.14, 0.14, (0.37, 0, 0.92), (0, PI / 2, 0), k); lathe([(0.12, 0), (0.12, 0.14), (0.05, 0.24)], DARK(), (0.44, 0, 0.92), (0, PI / 2, 0))
    cyl("bit", 0.022, 0.42, (0.86, 0, 0.92), (0, PI / 2, 0), STEEL())
    box("grip", (0.21, 0.17, 0.62), (-0.10, 0, 0.52), g, 0.05, (0, 0.14, 0)); box("trig", (0.06, 0.07, 0.15), (0.04, 0, 0.70), m("tr", (0.4, 0.03, 0.02), 0, 0.5), 0.02)
    box("batt", (0.46, 0.25, 0.20), (-0.10, 0, 0.14), k, 0.03); txt("18V", 0.13, (-0.10, -0.128, 0.14), (PI / 2, 0, 0), mat("w", (0.6, 0.6, 0.6)))
    txt("VARN", 0.13, (0.0, -0.172, 0.92), (PI / 2, 0, 0), mat("w2", (0.7, 0.7, 0.66)))

def rope():
    k = m("rope", (0.03, 0.12, 0.26), 0, 0.8, 0.4, 40, 0.6)
    r = random.Random(7)
    for i in range(9):
        o = ring(0.30 + r.uniform(-0.05, 0.05), 0.042, k, (0, r.uniform(-.05, .05), 0.05 + i * 0.026), (r.uniform(-.08, .08), r.uniform(-.08, .08), 0))
        o.scale = (1.9, 1, 1)
    for i in range(6):
        ring(0.15, 0.042, k, (-0.08 + i * 0.05, 0.0, 0.17), (0, PI / 2, 0)).scale = (1, 2.4, 1)
    tube([(0.5, -0.2, 0.2), (0.66, -0.34, 0.08), (0.52, -0.46, 0.05), (0.3, -0.44, 0.05)], 0.042, k)

def painttin():
    s = STEEL(); g = m("green", (0.03, 0.15, 0.08), 0, 0.3, 0.15)
    lathe([(0.36, 0), (0.37, 0.02), (0.36, 0.04), (0.36, 0.70), (0.38, 0.73), (0.36, 0.76), (0.31, 0.76), (0.30, 0.70), (0.01, 0.70)], s)
    cyl("lab", 0.364, 0.5, (0, 0, 0.36), m=PAPER(), verts=64); cyl("band", 0.367, 0.16, (0, 0, 0.36), m=g, verts=64); cyl("paint", 0.305, 0.02, (0, 0, 0.70), m=g)
    for a, l in [(4.4, 0.34), (4.7, 0.2), (5.2, 0.45)]:
        tube([(0.35 * math.cos(a), 0.35 * math.sin(a), 0.76), (0.385 * math.cos(a), 0.385 * math.sin(a), 0.72), (0.374 * math.cos(a), 0.374 * math.sin(a), 0.74 - l)], 0.024, g)
    tube([(-0.37, 0, 0.62), (-0.40, -0.1, 0.9), (0, -0.16, 1.08), (0.40, -0.1, 0.9), (0.37, 0, 0.62)], 0.012, s)

def canvas():
    k = m("canvas", (0.20, 0.19, 0.11), 0, 0.9, 0.3, 14, 0.4)
    cyl("roll", 0.24, 1.35, (0, 0, 0.24), (0, PI / 2, 0), k)
    for f in (-1, 1):
        for q in (0.20, 0.15, 0.10, 0.05):
            ring(q, 0.012, m("e", (0.12, 0.11, 0.07), 0, 0.9), (f * 0.678, 0, 0.24), (0, PI / 2, 0))
    box("flap", (1.35, 0.30, 0.025), (0, -0.26, 0.05), k, 0.01, (0.25, 0, 0))
    for x in (-0.4, 0.4):
        ring(0.25, 0.024, m("strap", (0.12, 0.06, 0.03), 0, 0.7), (x, 0, 0.24), (0, PI / 2, 0)); box("bk", (0.09, 0.03, 0.09), (x, -0.25, 0.30), BRASS(), 0.01)
    txt("K 41", 0.20, (0.0, -0.19, 0.39), (0.9, 0, 0), mat("st", (0.5, 0.48, 0.4)))

def gascylinder():
    b = m("blue", (0.02, 0.10, 0.34), 0.3, 0.4, 0.3)
    lathe([(0.30, 0), (0.34, 0.03), (0.40, 0.14), (0.42, 0.3), (0.42, 0.72), (0.38, 0.88), (0.24, 0.98), (0.10, 1.01)], b)
    lathe([(0.30, -0.05), (0.31, 0.08), (0.29, 0.08), (0.29, -0.05)], b)
    cyl("v", 0.06, 0.16, (0, 0, 1.08), m=BRASS()); cyl("w", 0.13, 0.05, (0, 0, 1.18), m=m("wh", (0.35, 0.03, 0.02), 0, 0.5), verts=9)
    for a in (0.5, 2.6, 4.7):
        box("p", (0.05, 0.16, 0.30), (0.25 * math.cos(a), 0.25 * math.sin(a), 1.09), b, 0.01, (0, 0, a))
    ring(0.26, 0.03, b, (0, 0, 1.24)); txt("BUTANE", 0.16, (0, -0.424, 0.52), (PI / 2, 0, 0), mat("w", (0.7, 0.7, 0.68)))

def waterfilter():
    b = m("body", (0.05, 0.16, 0.22), 0, 0.35, 0.15); w = m("cer", (0.76, 0.75, 0.70), 0, 0.5, 0.08)
    lathe([(0.20, 0), (0.24, 0.02), (0.24, 0.72), (0.20, 0.80), (0.10, 0.84)], b); lathe([(0.10, 0.84), (0.10, 0.94), (0.06, 0.95), (0.055, 1.08)], BLACK())
    cyl("win", 0.243, 0.34, (0, 0, 0.36), m=w, verts=48); box("ha", (0.12, 0.10, 0.62), (0.31, 0, 0.42), BLACK(), 0.03)
    tube([(0, 0, 1.06), (0.05, 0, 1.22), (0.30, 0, 1.24), (0.46, 0, 1.0), (0.48, 0, 0.6)], 0.028, m("hose", (0.5, 0.5, 0.48), 0, 0.3))
    txt("PURE", 0.12, (0, -0.246, 0.62), (PI / 2, 0, 0), mat("w3", (0.75, 0.75, 0.72)))

def seedpacket():
    r = random.Random(6)
    for i, (x, a, c, name) in enumerate([(0.20, -0.20, (0.52, 0.36, 0.10), "BARLEY"), (0.0, 0.02, (0.34, 0.05, 0.10), "BEET"), (-0.22, 0.22, (0.10, 0.28, 0.06), "BEANS")]):
        y = -0.05 * i
        o = box("p", (0.44, 0.03, 0.66), (x, y, 0.33), PAPER(), 0.008, (0, -a, 0))
        box("c", (0.38, 0.032, 0.34), (x + math.sin(-a) * 0.06, y - 0.002, 0.39), m("pic%d" % i, c, 0, 0.6, 0.5, 14), 0.0, (0, -a, 0))
        txt(name, 0.085, (x + math.sin(-a) * -0.2 * -1 * 0 + math.sin(-a) * -0.2, y - 0.018, 0.13), (PI / 2, 0, 0), None).rotation_euler = (PI / 2, -a, 0)
    k = m("seed", (0.36, 0.24, 0.12), 0, 0.5, 0.4, 20)
    for i in range(16):
        ball(0.032, (r.uniform(-.42, .42), -0.28 + r.uniform(-.09, .07), 0.02), k, (1.3, 0.9, 0.7)).rotation_euler = (0, 0, r.uniform(0, 6))

def fertiliser():
    k = m("sack", (0.50, 0.49, 0.42), 0, 0.7, 0.2, 7, 0.5)
    o = box("s", (0.86, 0.44, 1.05), (0, 0, 0.55), k, 0.10)
    sb = o.modifiers.new("s", "SUBSURF"); sb.render_levels = sb.levels = 3
    tx = bpy.data.textures.new("n", "CLOUDS"); tx.noise_scale = 0.5
    d = o.modifiers.new("d", "DISPLACE"); d.texture, d.strength = tx, 0.10
    box("top", (0.74, 0.06, 0.12), (0, 0, 1.10), k, 0.02)
    g = m("g", (0.03, 0.24, 0.08), 0, 0.6, 0.15)
    txt("NPK", 0.30, (0, -0.30, 0.70), (PI / 2, 0, 0), g, 0.02); txt("GREYFIELD", 0.12, (0, -0.30, 0.46), (PI / 2, 0, 0), g, 0.02); txt("5 KG", 0.12, (0, -0.30, 0.30), (PI / 2, 0, 0), g, 0.02)

def soap():
    l = m("soap", (0.40, 0.34, 0.52), 0, 0.4, 0.08)
    box("b", (0.72, 0.46, 0.22), (0, 0, 0.13), l, 0.09); txt("LAVENDER", 0.10, (0, 0, 0.243), k=m("sd", (0.28, 0.23, 0.38), 0, 0.5), deep=0.003)
    p = PAPER(); box("w", (0.38, 0.50, 0.25), (0.22, 0, 0.13), p, 0.09); box("st", (0.10, 0.51, 0.255), (0.26, 0, 0.13), m("pu", (0.20, 0.08, 0.30), 0, 0.6), 0.09)

def matches():
    c = m("box", (0.50, 0.30, 0.04), 0, 0.7, 0.15); w = m("st", (0.62, 0.45, 0.25), 0, 0.8, 0.15); r = m("hd", (0.36, 0.03, 0.02), 0, 0.7)
    box("b", (0.72, 0.42, 0.18), (0.06, 0, 0.09), c, 0.006); box("str", (0.70, 0.422, 0.10), (0.06, 0, 0.09), m("sand", (0.10, 0.05, 0.04), 0, 0.95), 0)
    box("tray", (0.30, 0.38, 0.13), (-0.38, 0, 0.08), PAPER(), 0.004)
    for i in range(9):
        cyl("m", 0.013, 0.24, (-0.40, -0.15 + i * 0.037, 0.155), (0, PI / 2, 0), w, 6); ball(0.022, (-0.50, -0.15 + i * 0.037, 0.155), r)
    txt("STAG", 0.15, (0.08, 0.02, 0.182), k=mat("i", (0.26, 0.03, 0.02))); 
    for y, a in [(-0.34, 0.2), (-0.44, -0.15)]:
        cyl("m", 0.014, 0.44, (0.1, y, 0.014), (0, PI / 2, a), w, 6); ball(0.024, (0.1 - 0.22 * math.cos(a), y - 0.22 * math.sin(a), 0.016), r)

def toiletroll():
    w = m("w", (0.78, 0.77, 0.74), 0, 0.95, 0.05, 20); c = CARD()
    for x, y, z in [(-0.26, 0.1, 0), (0.26, 0.1, 0), (0.0, -0.32, 0), (0.0, 0.0, 0.45)]:
        lathe([(0.09, 0), (0.25, 0), (0.25, 0.44), (0.09, 0.44), (0.09, 0)], w, (x, y, z)); lathe([(0.08, 0.0), (0.09, 0), (0.09, 0.442), (0.08, 0.442), (0.08, 0)], c, (x, y, z), sides=32)

# --- to eat and drink -----------------------------------------------------------------------------
def chocolate():
    c = m("choc", (0.10, 0.038, 0.014), 0, 0.4, 0.2); f = m("foil", (0.62, 0.62, 0.62), 1, 0.25, 0.1, 24, 0.5); p = m("wrap", (0.24, 0.03, 0.05), 0, 0.5, 0.15)
    for i in range(3):
        for j in range(3):
            box("q", (0.15, 0.15, 0.07), (0.18 + i * 0.16 - 0.0, -0.16 + j * 0.16, 0.06), c, 0.02)
    box("bk", (0.5, 0.48, 0.04), (0.34, 0, 0.02), c, 0.006); box("foil", (0.18, 0.54, 0.10), (0.08, 0, 0.05), f, 0.02); box("w", (0.62, 0.53, 0.095), (-0.24, 0, 0.05), p, 0.012)
    txt("MERIDIAN", 0.10, (-0.24, 0.05, 0.10), k=mat("g", (0.7, 0.5, 0.2), 0.8, 0.4)); txt("DARK", 0.07, (-0.24, -0.10, 0.10), k=mat("g2", (0.7, 0.5, 0.2), 0.8, 0.4))

def tin(label, colour, name, r=0.30, h=0.66, sub=None, lid=None):
    def f():
        s = STEEL()
        lathe([(r, 0), (r * 1.03, 0.01), (r * 1.03, 0.035), (r, 0.05), (r, h - 0.05), (r * 1.03, h - 0.035), (r * 1.03, h), (r * 0.96, h), (r * 0.95, h - 0.025), (0.01, h - 0.025)], lid and m("lid", lid, 0.6, 0.4) or s, sides=64)
        cyl("l", r * 1.004, h - 0.12, (0, 0, h / 2), m=m("lab", label, 0, 0.45, 0.12), verts=64); cyl("b", r * 1.008, h * 0.30, (0, 0, h * 0.54), m=m("band", colour, 0, 0.45, 0.15), verts=64)
        w = mat("cream", (0.80, 0.75, 0.62)); txt(name, r * 0.36, (0, -r * 1.012, h * 0.54), (PI / 2, 0, 0), w)
        if sub:
            txt(sub, r * 0.24, (0, -r * 1.01, h * 0.25), (PI / 2, 0, 0), mat("d", tuple(c * 0.6 for c in colour)))
        if not lid:
            ring(r * 0.30, r * 0.03, s, (0, -r * 0.35, h - 0.01))
    return f

def jerky():
    k = m("meat", (0.14, 0.03, 0.015), 0, 0.45, 0.6, 9, 0.7)
    r = random.Random(3)
    for i in range(6):
        o = tube([(-0.42 + r.uniform(-.05, .05), -0.26 + i * 0.10, 0.05 + r.uniform(0, .05)), (-0.15, -0.24 + i * 0.10 + r.uniform(-.04, .04), 0.12), (0.15, -0.24 + i * 0.10 + r.uniform(-.04, .04), 0.04), (0.42 + r.uniform(-.06, .06), -0.26 + i * 0.10, 0.09)], 0.048, k)
        o.scale = (1, 1, 0.55)
    tube([(-0.02, -0.36, 0.06), (0.0, -0.1, 0.16), (0.02, 0.15, 0.16), (0.0, 0.34, 0.06)], 0.013, m("string", (0.5, 0.42, 0.28), 0, 0.9))

def honey():
    g = glass("honey", (0.52, 0.22, 0.012))
    lathe([(0.24, 0), (0.29, 0.04), (0.30, 0.12), (0.30, 0.48), (0.26, 0.56), (0.24, 0.60)], g); lathe([(0.27, 0.59), (0.275, 0.60), (0.275, 0.72), (0.26, 0.73), (0.01, 0.73)], BRASS(), sides=40)
    box("lab", (0.36, 0.05, 0.26), (0, -0.285, 0.30), PAPER(), 0.004); txt("HONEY", 0.095, (0, -0.313, 0.33), (PI / 2, 0, 0), mat("i", (0.2, 0.09, 0.02))); txt("GRINDLE", 0.055, (0, -0.313, 0.23), (PI / 2, 0, 0), mat("i2", (0.2, 0.09, 0.02)))

def lemonade():
    g = m("can", (0.05, 0.30, 0.10), 0.7, 0.3, 0.12); s = STEEL()
    lathe([(0.18, 0), (0.22, 0.05), (0.22, 0.74), (0.18, 0.80)], g, sides=64); lathe([(0.18, 0.80), (0.19, 0.82), (0.17, 0.82), (0.165, 0.80), (0.01, 0.80)], s, sides=48)
    box("tab", (0.06, 0.12, 0.012), (0, -0.03, 0.815), s, 0.004); y = mat("y", (0.75, 0.62, 0.10))
    o = txt("STAG", 0.17, (0, -0.226, 0.46), (PI / 2, 0, 0), mat("w", (0.8, 0.8, 0.75))); txt("LEMON", 0.10, (0, -0.226, 0.30), (PI / 2, 0, 0), y)

def potatoes():
    k = m("spud", (0.38, 0.25, 0.12), 0, 0.85, 0.4, 7, 0.6)
    for i, (x, y, z, r, s) in enumerate([(-0.26, 0.1, 0.17, 0.2, (1.25, 0.95, 0.85)), (0.24, 0.14, 0.18, 0.21, (1.1, 1.0, 0.85)), (0.02, -0.2, 0.15, 0.19, (1.3, 0.9, 0.8)), (0.0, 0.08, 0.42, 0.18, (1.2, 0.95, 0.9))]):
        o = ball(r, (x, y, z), k, s); o.rotation_euler = (0.2 * i, 0.1, 0.8 * i)
        tx = bpy.data.textures.new("p%d" % i, "CLOUDS"); tx.noise_scale = 0.22
        d = o.modifiers.new("d", "DISPLACE"); d.texture, d.strength, d.texture_coords = tx, 0.06, "GLOBAL"

def cabbage():
    random.seed(4)
    core = m("cab", (0.42, 0.60, 0.26), 0, 0.6, 0.5, 9, 0.35)
    ball(0.36, (0, 0, 0.36), core)
    for i in range(15):
        t = i / 15
        k = m("cab%d" % i, (0.13 + 0.26 * t, 0.30 + 0.26 * t, 0.10 + 0.13 * t), 0, 0.55, 0.45, 9, 0.35)
        o = ball(0.40, (0, 0, 0), k, (1.0, 0.9, 0.16))
        w = o.modifiers.new("w", "DISPLACE"); x = bpy.data.textures.new("c%d" % i, "CLOUDS"); x.noise_scale = 0.2
        w.texture, w.strength, w.texture_coords = x, 0.12, "LOCAL"
        a, up = i * 2.4, 0.35 + 1.0 * t
        r = 0.42 - 0.12 * t
        o.location = (math.cos(a) * r, math.sin(a) * r, 0.22 + 0.32 * t)
        o.rotation_euler = (0, -up, a)

def beetroot():
    red = m("beet", (0.24, 0.02, 0.07), 0, 0.6, 0.45, 8, 0.5)
    stem = m("bstem", (0.42, 0.03, 0.10), 0, 0.5, 0.5)
    green = m("bleaf", (0.10, 0.26, 0.07), 0, 0.6, 0.45, 8, 0.3)
    for x, y, z, s in [(-0.24, 0.05, 0.27, 1.0), (0.26, -0.06, 0.24, 0.9)]:
        ball(0.27 * s, (x, y, z), red, (1, 1, 0.92))
        for i in range(5):
            a = i * 1.26 + x
            p = [(x, y, z + 0.2 * s), (x + math.cos(a) * 0.05, y + math.sin(a) * 0.05, z + 0.42 * s), (x + math.cos(a) * 0.16, y + math.sin(a) * 0.16, z + 0.62 * s)]
            tube(p, 0.02, stem)
            o = ball(0.15 * s, (p[2][0] + math.cos(a) * 0.05, p[2][1] + math.sin(a) * 0.05, p[2][2] + 0.05), green, (0.8, 1.15, 0.16))
            o.rotation_euler = (0, -0.9, a)

# --- keys -----------------------------------------------------------------------------------------
def key(metal, tag, shape="round", teeth=0, fob="tag", mark=False, word=None):
    """A key, its bow at the top, on a split ring with something to tell it by."""
    def f():
        k = {"steel": STEEL, "brass": BRASS, "silver": SILVER, "gold": GOLD, "iron": lambda: m("iron", (0.10, 0.085, 0.075), 0.9, 0.55, 0.5)}[metal]()
        t = 0.055
        if shape == "round":
            lathe([(0.075, -t / 2), (0.21, -t / 2), (0.21, t / 2), (0.075, t / 2), (0.075, -t / 2)], k, (0, 0.30, 0))
        elif shape == "square":
            plate([(-0.2, 0.12), (0.2, 0.12), (0.2, 0.42), (0.13, 0.50), (-0.13, 0.50), (-0.2, 0.42)], t, k, bevel=0.02); cyl("h", 0.06, t * 1.1, (0, 0.38, 0), m=BLACK())
        elif shape == "old":
            ring(0.15, 0.036, k, (0, 0.34, 0)); cyl("col", 0.06, 0.05, (0, 0.17, 0), (PI / 2, 0, 0), k)
        elif shape == "trefoil":
            for x, y in [(-0.13, 0.28), (0.13, 0.28), (0, 0.46)]:
                ring(0.09, 0.034, k, (x, y, 0))
        if shape == "old":
            cyl("sh", 0.036, 0.78, (0, -0.22, 0), (PI / 2, 0, 0), k); box("bit", (0.20, 0.17, 0.036), (0.12, -0.48, 0), k, 0.006); box("n1", (0.05, 0.05, 0.05), (0.16, -0.48, 0), BLACK(), 0); box("n2", (0.07, 0.035, 0.05), (0.21, -0.43, 0), BLACK(), 0)
        else:
            r = random.Random(teeth)
            edge = [(-0.055, 0.14), (-0.055, -0.60), (0.0, -0.66), (0.045, -0.60)]
            y = -0.58
            while y < -0.05:
                d = r.choice([0.0, 0.03, 0.055])
                edge += [(0.065 - d, y), (0.065 - d, y + 0.045)]; y += 0.075
            edge += [(0.075, 0.0), (0.075, 0.14)]
            plate(edge, t * 0.75, k, bevel=0.004); box("gr", (0.016, 0.6, t * 0.80), (-0.02, -0.26, 0), BLACK(), 0)
        ry = 0.50 if shape != "round" else 0.52
        ring(0.14, 0.014, SILVER(), (0.03, ry + 0.08, 0), (0.5, 0.3, 0))
        if fob == "tag":
            c = m("fob", tag, 0, 0.45, 0.15)
            plate([(0.13, 0.42), (0.23, 0.36), (0.55, -0.18), (0.29, -0.33), (0.0 + 0.05, 0.10), (0.07, 0.34)][::1], 0.045, c, (0.10, 0.12, -0.06), bevel=0.012)
            if word:
                txt(word, 0.12, (0.42, 0.13, -0.034), (0, 0, -1.03), mat("tw", (0.85, 0.82, 0.72)), 0.001)
        elif fob == "ball":
            ball(0.17, (0.30, 0.24, -0.02), m("fob", tag, 0.8 if tag[0] > tag[2] * 2 else 0, 0.35, 0.3))
        elif fob == "wood":
            cyl("fob", 0.10, 0.44, (0.36, 0.22, -0.03), (PI / 2, 0, 0.5), m("fob", tag, 0, 0.6, 0.45, 6))
        elif fob == "ribbon":
            c = m("fob", tag, 0, 0.75, 0.2, 30)
            for d in (0.0, 0.09):
                tube([(0.06 + d, 0.62, 0), (0.24 + d, 0.40, 0.04), (0.20 + d, 0.10, -0.02), (0.34 + d, -0.22, 0.02)], 0.026, c)
        if mark:
            red = m("paint", (0.42, 0.012, 0.01), 0, 0.35, 0.25)
            up = t / 2 + 0.012
            for s in (-1, 1):
                for a in [[(0.02, 0.22), (0.05, 0.30), (0.035, 0.34)], [(0.035, 0.34), (0.10, 0.40), (0.15, 0.48)], [(0.08, 0.38), (0.07, 0.45), (0.05, 0.49)], [(0.12, 0.43), (0.17, 0.42), (0.19, 0.44)]]:
                    tube([(s * x, y, up) for x, y in a for _ in (0, 1)], 0.014, red)
            tube([(-0.02, 0.22, up)] * 2 + [(0.02, 0.22, up)] * 2, 0.016, red)
    return f

# --- cases ----------------------------------------------------------------------------------------
def keycase():
    l = m("lea", (0.15, 0.06, 0.025), 0, 0.5, 0.45, 9, 0.35)
    for x, a in [(-0.40, 0.35), (0.0, 0.0), (0.40, -0.35)]:
        box("f", (0.40, 0.86, 0.035), (x, 0, abs(a) * 0.17), l, 0.03, (0, a, 0))
    box("rail", (0.36, 0.07, 0.03), (0, 0.30, 0.035), BRASS(), 0.008)
    for i, k in enumerate([STEEL(), BRASS(), SILVER(), STEEL()]):
        x = -0.135 + i * 0.09
        ring(0.034, 0.009, k, (x, 0.24, 0.05)); lathe([(0.012, -0.012), (0.038, -0.012), (0.038, 0.012), (0.012, 0.012), (0.012, -0.012)], k, (x, 0.18, 0.05), sides=24)
        plate([(-0.012, 0.15), (-0.012, -0.20 + 0.03 * (i % 2)), (0.014, -0.18), (0.022, -0.12), (0.012, -0.08), (0.022, -0.04), (0.012, 0.15)], 0.018, k, (x, 0, 0.05), bevel=0.002)
    cyl("snap", 0.035, 0.02, (0.52, 0, 0.0), (0, -0.35, 0), BRASS())

def ammocase():
    o = OLIVE()
    box("b", (1.0, 0.52, 0.72), (0, 0, 0.36), o, 0.03); box("lid", (1.06, 0.58, 0.12), (0, 0, 0.75), o, 0.03)
    tube([(-0.26, 0, 0.80), (-0.26, 0, 0.94), (0.26, 0, 0.94), (0.26, 0, 0.80)], 0.026, STEEL()); box("latch", (0.16, 0.05, 0.30), (0, -0.29, 0.64), STEEL(), 0.012)
    y = mat("yel", (0.60, 0.48, 0.12)); txt("AMMUNITION", 0.115, (0, -0.264, 0.38), (PI / 2, 0, 0), y); txt("KEEP DRY", 0.08, (0, -0.264, 0.24), (PI / 2, 0, 0), y); box("st", (0.8, 0.525, 0.03), (0, 0, 0.12), y, 0)

def medcase():
    l = m("lea", (0.022, 0.018, 0.018), 0, 0.42, 0.4, 14, 0.4); b = BRASS()
    o = box("b", (1.0, 0.48, 0.56), (0, 0, 0.30), l, 0.07)
    for f in (-1, 1):
        plate([(-0.50, 0.50), (0.50, 0.50), (0.40, 0.80), (-0.40, 0.80)], 0.05, l, (0, f * 0.10, 0), (PI / 2 + f * 0.36, 0, 0), 0.02)
    box("fr", (0.84, 0.09, 0.05), (0, 0, 0.80), b, 0.014); tube([(-0.2, 0, 0.82), (-0.18, 0, 1.0), (0.18, 0, 1.0), (0.2, 0, 0.82)], 0.034, l); box("cl", (0.12, 0.13, 0.09), (0, -0.03, 0.80), b, 0.02)
    c = m("cross", (0.62, 0.60, 0.55), 0, 0.6, 0.15); box("c1", (0.24, 0.02, 0.075), (0, -0.245, 0.30), c, 0.0); box("c2", (0.075, 0.02, 0.24), (0, -0.245, 0.30), c, 0.0)

def weaponcase():
    k = m("shell", (0.03, 0.032, 0.034), 0, 0.5, 0.35, 12)
    box("b", (2.5, 0.42, 0.95), (0, 0, 0.475), k, 0.05)
    for i in range(7):
        x = -1.05 + i * 0.35
        if abs(x) > 0.3:
            box("rib", (0.10, 0.46, 0.80), (x, 0, 0.475), k, 0.02)
    s = STEEL()
    for x in (-0.88, -0.45, 0.45, 0.88):
        box("la", (0.12, 0.05, 0.16), (x, -0.23, 0.86), s, 0.012)
    tube([(-0.2, -0.05, 0.94), (-0.17, -0.05, 1.07), (0.17, -0.05, 1.07), (0.2, -0.05, 0.94)], 0.034, BLACK()); box("seam", (2.51, 0.02, 0.96), (0, 0, 0.475), BLACK(), 0.05)
    w = mat("w", (0.62, 0.60, 0.52)); txt("FRAGILE", 0.17, (0, -0.24, 0.44), (PI / 2, 0, 0), w)

def strongbox():
    g = m("grey", (0.055, 0.07, 0.065), 0.6, 0.45, 0.4, 8); b = BRASS()
    box("b", (1.0, 0.74, 0.50), (0, 0, 0.25), g, 0.025); box("lid", (1.04, 0.78, 0.15), (0, 0, 0.57), g, 0.03)
    for x in (-0.36, 0.36):
        box("st", (0.09, 0.80, 0.66), (x, 0, 0.32), m("strap", (0.12, 0.12, 0.12), 0.9, 0.45, 0.3), 0.012)
        for z in (0.12, 0.38, 0.57):
            ball(0.022, (x, -0.402, z), b)
    cyl("dial", 0.11, 0.05, (0.0, -0.39, 0.30), (PI / 2, 0, 0), b); cyl("kn", 0.05, 0.09, (0, -0.41, 0.30), (PI / 2, 0, 0), STEEL(), 12); box("keyh", (0.05, 0.03, 0.09), (0.16, -0.375, 0.30), b, 0.01)
    tube([(-0.16, 0, 0.64), (-0.15, 0, 0.76), (0.15, 0, 0.76), (0.16, 0, 0.64)], 0.022, STEEL())

def pen(col, word):
    """An injector: a coloured barrel, a window with the stuff in it, a grey cap over the needle."""
    def draw():
        k = m("barrel", col, 0, 0.38, 0.18, 12)
        g = m("grey", (0.30, 0.31, 0.32), 0, 0.5, 0.2)
        lathe([(0.0, 0.0), (0.085, 0.0), (0.10, 0.02), (0.10, 0.30), (0.135, 0.33), (0.15, 0.36), (0.15, 1.08), (0.135, 1.12), (0.11, 1.13)], k)
        lathe([(0.0, 0.0), (0.09, 0.0), (0.112, 0.02), (0.112, 0.27), (0.10, 0.29)], g, (0, 0, -0.01))
        lathe([(0.115, 0.0), (0.115, 0.13), (0.09, 0.16), (0.0, 0.16)], BLACK(), (0, 0, 1.12))
        for z in (0.40, 1.02):
            ring(0.151, 0.008, BLACK(), (0, 0, z))
        box("window", (0.10, 0.03, 0.26), (0, -0.142, 0.84), glow("stuff", tuple(min(1.0, c * 2.2 + 0.1) for c in col), 0.5), 0.012)
        box("label", (0.17, 0.02, 0.24), (0, -0.146, 0.55), PAPER(), 0.006)
        txt(word, 0.12, (0, -0.158, 0.55), (PI / 2, 0, 0))
    return draw

def fieldglasses():
    r = m("rubber", (0.045, 0.055, 0.035), 0, 0.72, 0.3, 26, 0.35)
    glass = mat("lens", (0.10, 0.03, 0.09), 0.9, 0.06)
    for s in (-1, 1):
        # Lying on their backs with the big ends towards you.
        x = s * 0.36
        lathe([(0.0, 0), (0.27, 0.0), (0.30, 0.02), (0.30, 0.16), (0.275, 0.20), (0.25, 0.44), (0.245, 0.74), (0.20, 0.80), (0.155, 0.84), (0.155, 0.98), (0.175, 1.0), (0.175, 1.10), (0.0, 1.10)], r, (x, -0.45, 0.31), (-PI / 2, 0, 0))
        ring(0.265, 0.028, BLACK(), (x, -0.455, 0.31), (PI / 2, 0, 0))
        ball(0.25, (x, -0.41, 0.31), glass, (1, 0.28, 1))
        ring(0.285, 0.012, DARK(), (x, -0.24, 0.31), (PI / 2, 0, 0))
        ring(0.162, 0.014, STEEL(), (x, 0.44, 0.31), (PI / 2, 0, 0))
        tube([(x + s * 0.24, 0.2, 0.36), (x + s * 0.40, 0.1, 0.22), (x + s * 0.44, -0.3, 0.05), (x + s * 0.24, -0.62, 0.03), (0.0, -0.70, 0.03)], 0.022, BLACK())
    box("bridge", (0.34, 0.34, 0.10), (0, 0.10, 0.38), r, 0.03)
    cyl("hinge", 0.05, 0.52, (0, 0.10, 0.40), (PI / 2, 0, 0), DARK())
    cyl("wheel", 0.085, 0.14, (0, 0.26, 0.42), (PI / 2, 0, 0), DARK(), verts=22)

def tripmine():
    w = WOOD()
    k = m("body", (0.10, 0.12, 0.05), 0.2, 0.55, 0.4, 14, 0.25)
    plate([(-0.05, 0), (0.05, 0), (0.05, 1.3), (-0.05, 1.3)], 0.08, w, (-0.20, 0.06, 0.02), (PI / 2, 0, 0))
    ball(0.21, (0.06, -0.05, 0.66), k, (1, 1, 1.22))
    for z in (0.52, 0.66, 0.80):
        ring(0.205 if z == 0.66 else 0.178, 0.010, m("groove", (0.05, 0.06, 0.03), 0.1, 0.6), (0.06, -0.05, z))
    cyl("neck", 0.075, 0.13, (0.06, -0.05, 0.96), m=STEEL())
    box("lever", (0.07, 0.035, 0.42), (0.22, -0.05, 0.84), STEEL(), 0.008, (0, 0.24, 0))
    ring(0.075, 0.012, STEEL(), (-0.06, -0.13, 1.0), (PI / 2, 0, 0.3))
    for z in (0.56, 0.76):
        ring(0.235, 0.022, m("tape", (0.24, 0.25, 0.26), 0, 0.45), (0.0, -0.02, z))
    c = STEEL()
    for i in range(6):
        ring(0.22 + 0.012 * (i % 3), 0.010, c, (0.36, -0.30, 0.03 + i * 0.016), (0.03 * (i % 2), 0.02, 0))
    tube([(-0.06, -0.13, 0.93), (-0.10, -0.35, 0.6), (0.08, -0.5, 0.2), (0.20, -0.46, 0.06)], 0.009, c)

# --- added 27 Dec: for making and mending ------------------------------------------------------------
UP = (PI / 2, 0, 0)
def ink(c=(0.03, 0.03, 0.03)): return mat("ink%g%g%g" % c, c, 0, 0.6)
def white(): return m("white", (0.72, 0.72, 0.69), 0, 0.45, 0.1)
def cream(): return mat("cream", (0.80, 0.75, 0.62), 0, 0.5)

def bolts():
    s = STEEL(); d = m("zinc", (0.40, 0.37, 0.28), 1.0, 0.4, 0.3)
    r = random.Random(4)
    for i, (x, y, a, z) in enumerate([(-0.20, -0.22, 0.3, 0.09), (0.16, -0.30, 1.9, 0.09), (0.02, 0.10, -0.6, 0.10), (0.30, 0.16, 0.9, 0.10), (-0.28, 0.24, 2.4, 0.09), (0.02, -0.10, 1.2, 0.24)]):
        k = s if i % 2 else d
        dx, dy = math.cos(a), math.sin(a)
        cyl("sh", 0.052, 0.42, (x, y, z), (0, PI / 2, a), k, 20)
        cyl("hd", 0.11, 0.08, (x + dx * 0.22, y + dy * 0.22, z), (0, PI / 2, a), k, 6)
        for j in range(8):
            q = -0.20 + j * 0.032
            ring(0.053, 0.009, k, (x + dx * q, y + dy * q, z), (0, PI / 2, a))
    for x, y in [(-0.42, -0.02), (0.44, -0.12), (-0.06, 0.40), (0.24, 0.42)]:
        o = ring(0.075, 0.036, d if x > 0 else s, (x, y, 0.036)); o.scale = (1, 1, 1)
        cyl("nut", 0.12, 0.07, (x, y, 0.03), m=s if x > 0 else d, verts=6); cyl("hole", 0.055, 0.076, (x, y, 0.034), m=BLACK(), verts=20)

def steelpipe():
    s = m("pipe", (0.30, 0.31, 0.32), 0.9, 0.42, 0.5, 6, 0.2)
    cyl("p", 0.13, 2.7, (0, 0, 0.15), (0, PI / 2, 0), s, 40)
    cyl("in", 0.10, 2.71, (0, 0, 0.15), (0, PI / 2, 0), BLACK(), 32)
    cyl("cp", 0.165, 0.30, (0.95, 0, 0.15), (0, PI / 2, 0), m("cast", (0.10, 0.10, 0.10), 0.8, 0.6, 0.4, 12, 0.4), 40)
    for i in range(7): ring(0.13, 0.010, s, (-1.33 + i * 0.035, 0, 0.15), (0, PI / 2, 0))

def planks():
    w = m("pine", (0.52, 0.33, 0.16), 0, 0.65, 0.35, 5, 0.2); e = m("end", (0.42, 0.25, 0.11), 0, 0.8, 0.3, 12)
    for i, (y, z, a) in enumerate([(-0.18, 0.06, 0.01), (0.18, 0.06, -0.015), (-0.16, 0.18, -0.02), (0.17, 0.18, 0.02), (0.01, 0.30, 0.05)]):
        box("b", (2.8, 0.32, 0.10), (0, y, z), w, 0.008, (0, 0, a))
        for s in (-1, 1): box("e", (0.01, 0.30, 0.085), (s * 1.402, y + s * 1.4 * a, z), e, 0, (0, 0, a))
    for x in (-0.8, 0.8): box("st", (0.07, 0.72, 0.34), (x, 0, 0.185), m("strap", (0.03, 0.10, 0.28), 0, 0.5, 0.2), 0.01)

def superglue():
    y = m("tube", (0.70, 0.50, 0.04), 0, 0.35, 0.12); r = m("cap", (0.45, 0.03, 0.02), 0, 0.4)
    vs = lathe([(0.02, 0.98), (0.10, 0.94), (0.19, 0.84), (0.20, 0.72), (0.20, 0.35), (0.20, 0.0)], y, (0, 0, 0))
    for v in vs.data.vertices:
        k = max(0.0, (0.72 - v.co.z) / 0.72); v.co.y *= 1 - 0.93 * k; v.co.x *= 1 + 0.35 * k
    box("crimp", (0.54, 0.03, 0.08), (0, 0, 0.0), y, 0.006)
    lathe([(0.075, 0.94), (0.075, 1.12), (0.05, 1.30), (0.02, 1.30)], r)
    box("l", (0.34, 0.30, 0.01), (0, -0.155, 0.52), ink((0.02, 0.02, 0.02)), 0.0, (PI / 2 - 0.16, 0, 0)); txt("GRIP", 0.13, (0, -0.175, 0.53), (PI / 2 - 0.16, 0, 0), cream())

def cement():
    p = m("sack", (0.50, 0.45, 0.36), 0, 0.92, 0.22, 7, 0.4)
    o = box("b", (1.3, 0.55, 1.5), (0, 0, 0.75), p, 0.16)
    for i in range(14): box("st", (0.05, 0.02, 0.03), (-0.55 + i * 0.085, -0.10, 1.505), PAPER(), 0)
    b = m("band", (0.05, 0.16, 0.10), 0, 0.85, 0.3); box("bd", (1.305, 0.555, 0.40), (0, 0, 0.78), b, 0.14)
    txt("CEMENT", 0.27, (0, -0.282, 0.78), UP, cream()); txt("CINDERBROOK WORKS", 0.085, (0, -0.282, 0.45), UP, ink()); txt("25 kg", 0.12, (0, -0.282, 1.16), UP, ink())

def hose():
    k = m("hose", (0.045, 0.05, 0.055), 0, 0.5, 0.35, 14)
    n = 150; pts = []
    for i in range(n):
        t = i / (n - 1); a = -0.6 + t * 9.2; r = 0.34 + 0.05 * t
        pts.append((r * 1.55 * math.cos(a), r * 1.15 * math.sin(a), 0.09 + 0.045 * a / 3))
    tube(pts, 0.066, k)
    for i in range(0, n, 1):
        p, q = pts[max(0, i - 1)], pts[min(n - 1, i + 1)]
        d = Vector(q) - Vector(p); ring(0.070, 0.014, k, pts[i], d.to_track_quat("Z", "Y").to_euler())
    for p, q in ((pts[0], pts[1]), (pts[-1], pts[-2])):
        d = Vector(p) - Vector(q); cyl("e", 0.088, 0.16, p, d.to_track_quat("Z", "Y").to_euler(), STEEL())

def weldingrods():
    g = m("flux", (0.36, 0.34, 0.30), 0, 0.85, 0.2, 20); s = STEEL()
    box("bx", (1.5, 0.52, 0.17), (-0.10, 0, 0.085), m("carton", (0.46, 0.14, 0.03), 0, 0.8, 0.2), 0.012)
    txt("RODS 3.2", 0.20, (-0.15, 0, 0.172), k=cream())
    for i in range(7):
        y = -0.18 + i * 0.06
        cyl("r", 0.022, 0.42, (0.80, y, 0.08 + 0.02 * (i % 2)), (0, PI / 2, 0.03 * (i - 3)), g, 12); cyl("t", 0.013, 0.14, (1.06, y + 0.008 * (i - 3), 0.08 + 0.02 * (i % 2)), (0, PI / 2, 0.03 * (i - 3)), s, 10)

# --- wires and what's on the end of them ---------------------------------------------------------------
def powercord():
    k = BLACK()
    tube([(0.30 * math.cos(a) * (1 + 0.05 * math.sin(a * 3)), 0.30 * math.sin(a), 0.05 + 0.012 * a) for a in [i * 0.35 for i in range(48)]], 0.032, k)
    tube([(0.24, -0.2, 0.2), (0.30, -0.36, 0.14), (0.16, -0.48, 0.10)], 0.032, k); box("pl", (0.24, 0.24, 0.16), (0.02, -0.52, 0.10), k, 0.04, (0, 0, 0.5))
    for f in (-1, 1): box("pin", (0.13, 0.05, 0.03), (-0.14 + f * 0.03, -0.58 + f * -0.055, 0.10), BRASS(), 0.004, (0, 0, 0.5))
    ring(0.075, 0.03, m("tie", (0.6, 0.58, 0.5), 0, 0.6), (-0.30, 0.0, 0.13), (PI / 2, 0, 0))

def relay():
    c = glass("clear", (0.32, 0.36, 0.36)); b = m("base", (0.04, 0.045, 0.05), 0, 0.5)
    box("b", (0.66, 0.50, 0.12), (0, 0, 0.16), b, 0.02)
    cyl("coil", 0.15, 0.42, (-0.08, 0, 0.46), m=COPPER()); cyl("cc", 0.17, 0.03, (-0.08, 0, 0.68), m=BLACK()); cyl("cd", 0.17, 0.03, (-0.08, 0, 0.25), m=BLACK())
    box("arm", (0.44, 0.16, 0.025), (0.05, 0, 0.72), STEEL(), 0.006); box("fr", (0.03, 0.2, 0.46), (0.26, 0, 0.48), STEEL(), 0.006)
    for z in (0.40, 0.55): cyl("ct", 0.03, 0.06, (0.22, 0, z), (0, PI / 2, 0), SILVER())
    for x in (-0.27, 0.27):
        for y in (-0.19, 0.19): box("post", (0.035, 0.035, 0.68), (x * 1.12, y * 1.15, 0.54), c, 0.008)
    box("top", (0.66, 0.50, 0.04), (0, 0, 0.88), c, 0.02)
    for x in (-0.22, 0, 0.22): box("leg", (0.07, 0.02, 0.16), (x, 0, 0.03), BRASS(), 0.003)

def capacitors():
    s = m("al", (0.50, 0.51, 0.53), 1.0, 0.3, 0.1)
    for x, y, r, h, c in [(-0.22, 0.12, 0.17, 0.62, (0.03, 0.06, 0.20)), (0.20, 0.10, 0.15, 0.50, (0.02, 0.02, 0.025)), (0.0, -0.24, 0.12, 0.38, (0.16, 0.05, 0.02))]:
        cyl("c", r, h, (x, y, 0.10 + h / 2), m=m("sl%s" % x, c, 0, 0.35, 0.15)); cyl("t", r * 0.88, 0.012, (x, y, 0.10 + h), m=s)
        for a in (0, PI / 2): box("x", (r * 1.3, 0.010, 0.006), (x, y, 0.108 + h), DARK(), 0, (0, 0, a))
        box("st", (r * 0.5, 0.012, h * 0.94), (x, y - r + 0.002, 0.10 + h / 2), mat("stripe", (0.65, 0.65, 0.62)), 0.003)
        for f in (-1, 1): cyl("l", 0.012, 0.2, (x + f * r * 0.4, y, 0.02), m=s, verts=8)

def fuses():
    c = glass("fg", (0.55, 0.60, 0.58)); s = STEEL(); r = random.Random(1)
    for i, (x, y, a) in enumerate([(-0.24, 0.24, 0.2), (0.16, 0.26, -0.5), (0.0, 0.0, 0.15), (-0.26, -0.24, -0.3), (0.24, -0.22, 0.9)]):
        d = (math.cos(a), math.sin(a))
        cyl("g", 0.065, 0.42, (x, y, 0.08), (0, PI / 2, a), c, 24); cyl("w", 0.007, 0.43, (x, y, 0.08), (0, PI / 2, a), BRASS(), 8)
        for f in (-1, 1): cyl("e", 0.076, 0.12, (x + f * d[0] * 0.21, y + f * d[1] * 0.21, 0.08), (0, PI / 2, a), s, 24)

def solarpanel():
    f = m("frame", (0.48, 0.49, 0.50), 1, 0.35, 0.1); c = m("cell", (0.012, 0.022, 0.075), 0.4, 0.18, 0.4, 5, 0)
    box("bk", (1.5, 1.5, 0.05), (0, 0, 0), f, 0.01)
    for i in range(4):
        for j in range(4): box("c", (0.335, 0.335, 0.01), (-0.525 + i * 0.35, -0.525 + j * 0.35, 0.028), c, 0.0)
    for i in range(12): box("w", (1.40, 0.006, 0.004), (0, -0.66 + i * 0.12, 0.035), SILVER() if i == 0 else bpy.data.materials["silver"], 0)
    for s in (-1, 1): box("e", (1.56, 0.06, 0.09), (0, s * 0.75, 0.01), f, 0.01); box("e2", (0.06, 1.56, 0.09), (s * 0.75, 0, 0.01), f, 0.01)

def electricmotor():
    g = m("case", (0.05, 0.13, 0.20), 0.2, 0.5, 0.3)
    cyl("b", 0.36, 1.0, (0, 0, 0.42), (0, PI / 2, 0), g, 48)
    for i in range(12):
        a = i * PI / 6; box("fin", (0.84, 0.035, 0.07), (0, 0.38 * math.cos(a), 0.42 + 0.38 * math.sin(a)), g, 0.006, (a - PI / 2, 0, 0))
    for s in (-1, 1): cyl("e", 0.39, 0.10, (s * 0.50, 0, 0.42), (0, PI / 2, 0), DARK(), 48)
    cyl("sh", 0.07, 0.42, (0.74, 0, 0.42), (0, PI / 2, 0), STEEL()); box("ft", (0.8, 0.70, 0.07), (0, 0, 0.035), DARK(), 0.015)
    box("tb", (0.34, 0.26, 0.16), (-0.1, 0, 0.86), DARK(), 0.02); box("pl", (0.32, 0.01, 0.16), (0, -0.405, 0.44), BRASS(), 0.004)

def powersupply():
    k = m("psu", (0.09, 0.092, 0.10), 0.6, 0.5, 0.25)
    box("b", (1.20, 1.05, 0.60), (0, 0, 0.30), k, 0.015)
    cyl("fan", 0.42, 0.02, (0, 0, 0.602), m=BLACK(), verts=48)
    for r in (0.12, 0.2, 0.28, 0.36, 0.42): ring(r, 0.010, STEEL() if r < 0.13 else bpy.data.materials["steel"], (0, 0, 0.62))
    cyl("hub", 0.09, 0.05, (0, 0, 0.61), m=PAPER()); box("lb", (0.52, 0.01, 0.34), (-0.28, -0.53, 0.30), PAPER(), 0); txt("550 W", 0.13, (-0.28, -0.537, 0.34), UP)
    for i, c in enumerate([(0.55, 0.40, 0.02), (0.45, 0.02, 0.02), (0.02, 0.02, 0.02), (0.50, 0.18, 0.01)]):
        tube([(0.45, -0.52 , 0.18 + i * 0.05), (0.52, -0.72, 0.15 + i * 0.04), (0.35 - i * 0.05, -0.82, 0.05 + i * 0.02), (0.05 - i * 0.06, -0.78, 0.05)], 0.024, m("w%d" % i, c, 0, 0.5))

def processor():
    box("pcb", (0.92, 0.92, 0.05), (0, 0, 0.03), m("pcb", (0.02, 0.10, 0.045), 0, 0.5, 0.2), 0.004)
    a = m("lid", (0.55, 0.56, 0.57), 1, 0.28, 0.12)
    box("lid", (0.74, 0.74, 0.05), (0, 0, 0.08), a, 0.02); box("lid2", (0.62, 0.62, 0.04), (0, 0, 0.11), a, 0.02)
    txt("VARN", 0.17, (0, 0.10, 0.131), k=DARK(), deep=0.0005); txt("4.2 GHz", 0.09, (0, -0.08, 0.131), k=bpy.data.materials["dark"], deep=0.0005)
    plate([(-0.44, -0.44), (-0.36, -0.44), (-0.44, -0.36)], 0.004, GOLD(), (0, 0, 0.058), bevel=0)
    for i in range(16):
        for s in (-1, 1): box("p", (0.025, 0.012, 0.03), (-0.40 + i * 0.053, s * 0.445, 0.0), bpy.data.materials["gold"], 0)

def memorysticks():
    g = m("pcb", (0.015, 0.09, 0.04), 0, 0.5, 0.2); b = BLACK(); au = GOLD()
    for n, (y, z, a) in enumerate([(0.18, 0.02, 0.06), (-0.16, 0.05, -0.12)]):
        dx, dy = math.cos(a), math.sin(a)
        box("p", (1.0, 0.28, 0.025), (0, y, z), g, 0.0, (0, 0, a))
        for i in range(8):
            q = -0.42 + i * 0.12; box("c", (0.09, 0.13, 0.03), (q * dx - 0.03 * dy, y + q * dy + 0.03 * dx, z + 0.022), b, 0.004, (0, 0, a))
        for i in range(24):
            q = -0.46 + i * 0.04; box("g", (0.022, 0.05, 0.006), (q * dx + 0.112 * dy, y + q * dy - 0.112 * dx, z + 0.013), au, 0, (0, 0, a))

def coolingfan():
    k = BLACK()
    for s in (-1, 1):
        box("h", (0.98, 0.10, 0.22), (0, s * 0.44, 0.11), k, 0.02); box("v", (0.10, 0.98, 0.22), (s * 0.44, 0, 0.11), k, 0.02)
        for t in (-1, 1): cyl("sc", 0.05, 0.23, (s * 0.41, t * 0.41, 0.11), m=STEEL(), verts=16)
    ring(0.42, 0.05, k, (0, 0, 0.11)); d = m("bl", (0.07, 0.075, 0.085), 0, 0.35, 0.2)
    cyl("hub", 0.15, 0.18, (0, 0, 0.12), m=d)
    for i in range(7):
        a = i * 2 * PI / 7; plate([(0.12, -0.05), (0.38, -0.13), (0.40, 0.02), (0.36, 0.12), (0.12, 0.07)], 0.02, d, (0, 0, 0.12), (0.35 * math.cos(a), 0.35 * math.sin(a), a), 0.004)
    cyl("st", 0.12, 0.01, (0, 0, 0.215), m=PAPER())
    for i, c in enumerate([(0.4, 0.02, 0.02), (0.02, 0.02, 0.02)]): tube([(0.48, -0.3 + i * 0.05, 0.05), (0.62, -0.2 + i * 0.04, 0.03), (0.56, 0.1, 0.03), (0.68, 0.3 + i * 0.04, 0.03)], 0.016, m("w%d" % i, c, 0, 0.5))

def flashdrive():
    r = m("body", (0.36, 0.03, 0.02), 0, 0.35, 0.15)
    box("b", (0.34, 0.66, 0.14), (0, -0.12, 0.07), r, 0.04); s = STEEL()
    box("u", (0.24, 0.28, 0.085), (0, 0.34, 0.07), s, 0.004)
    for x in (-0.055, 0.055): box("h", (0.05, 0.06, 0.088), (x, 0.38, 0.07), BLACK(), 0)
    ring(0.05, 0.014, s, (0, -0.46, 0.07)); tube([(0, -0.50, 0.07), (-0.16, -0.62, 0.03), (-0.36, -0.36, 0.02), (-0.34, 0.10, 0.02), (-0.24, 0.34, 0.02)], 0.018, m("cord", (0.05, 0.08, 0.20), 0, 0.9))
    box("l", (0.24, 0.34, 0.004), (0, -0.13, 0.142), PAPER(), 0); txt("DO NOT", 0.06, (0, -0.08, 0.146), deep=0.0005); txt("OPEN", 0.06, (0, -0.17, 0.146), deep=0.0005)

def oldcamera():
    l = m("lea", (0.03, 0.03, 0.032), 0, 0.75, 0.4, 30, 0.5); s = SILVER()
    box("b", (1.0, 0.32, 0.48), (0, 0, 0.26), l, 0.05); box("t", (1.0, 0.32, 0.14), (0, 0, 0.56), s, 0.04); box("bt", (1.0, 0.32, 0.05), (0, 0, 0.03), s, 0.02); box("pr", (0.32, 0.30, 0.13), (0, 0, 0.67), s, 0.05)
    cyl("l1", 0.22, 0.16, (0, -0.22, 0.29), UP, s, 48); cyl("l2", 0.19, 0.14, (0, -0.34, 0.29), UP, BLACK(), 48); ball(0.15, (0, -0.38, 0.29), mat("lens", (0.05, 0.03, 0.10), 0.9, 0.05), (1, 0.3, 1)); ring(0.17, 0.016, s, (0, -0.41, 0.29), UP)
    for x, r in ((-0.36, 0.09), (0.34, 0.075), (0.20, 0.035)): cyl("k", r, 0.09, (x, 0, 0.67), m=s, verts=24)
    box("w", (0.13, 0.01, 0.07), (0, -0.152, 0.67), BLACK(), 0.004)

def gamepad():
    g = m("grey", (0.05, 0.20, 0.22), 0, 0.5, 0.12)
    box("b", (0.62, 1.02, 0.18), (0, 0, 0.09), g, 0.05); box("bz", (0.52, 0.44, 0.02), (0, 0.22, 0.182), DARK(), 0.02); box("s", (0.36, 0.32, 0.01), (0, 0.23, 0.192), glow("lcd", (0.22, 0.27, 0.05), 0.25), 0)
    for i, (x, y) in enumerate([(-0.10, 0.16), (-0.05, 0.16), (0, 0.16), (0.05, 0.16), (0.05, 0.21), (0.05, 0.26), (-0.1, 0.32), (0.10, 0.30)]): box("px", (0.045, 0.045, 0.004), (x, y, 0.198), ink((0.05, 0.07, 0.02)), 0)
    for a in (0, PI / 2): box("d", (0.20, 0.065, 0.05), (-0.16, -0.20, 0.19), BLACK(), 0.01, (0, 0, a))
    for x, y in ((0.12, -0.23), (0.22, -0.17)): cyl("bt", 0.05, 0.05, (x, y, 0.19), m=m("mag", (0.62, 0.36, 0.02), 0, 0.4), verts=24)
    for i in range(4): box("sp", (0.02, 0.13, 0.01), (0.10 + i * 0.045, -0.41, 0.182), BLACK(), 0, (0, 0, -0.5))

def radiovalve():
    g = glass("gl", (0.30, 0.33, 0.34))
    for x, h in ((-0.21, 0.98), (0.21, 0.80)):
        cyl("b", 0.165, 0.20, (x, 0, 0.18), m=m("bake", (0.05, 0.02, 0.012), 0, 0.35, 0.3)); lathe([(0.15, 0.27), (0.17, 0.36), (0.17, h - 0.2), (0.11, h - 0.06), (0.03, h)], g, (x, 0, 0))
        box("pl", (0.20, 0.06, h * 0.36), (x, -0.142, h * 0.55), DARK(), 0.01); lathe([(0.172, h - 0.22), (0.115, h - 0.055), (0.034, h + 0.003)], SILVER(), (x, 0, 0.004))
        box("ht", (0.02, 0.02, h * 0.36), (x, -0.176, h * 0.55), glow("heat", (0.9, 0.35, 0.05), 1.2), 0.004)
        for i in range(6): a = i * PI / 3; cyl("p", 0.014, 0.14, (x + 0.10 * math.cos(a), 0.10 * math.sin(a), 0.03), m=STEEL(), verts=8)

def militarycable():
    k = m("ol", (0.10, 0.12, 0.05), 0, 0.6, 0.35, 12)
    for i in range(5): o = ring(0.42, 0.055, k, (0.01 * (i % 2), 0.012 * (i % 3), 0.07 + i * 0.075)); o.scale = (1.5, 1.0, 1)
    for x in (-0.62, 0.62): box("st", (0.09, 0.26, 0.46), (x, 0, 0.22), BLACK(), 0.03)
    for y, a, e in ((-0.60, 0.2, 1), (0.02, -0.3, -1)):
        x = 0.05 * e
        cyl("c1", 0.11, 0.42, (x, y, 0.40), (0, PI / 2, a), m("con", (0.20, 0.21, 0.16), 0.8, 0.45, 0.2), 32)
        for q in (-0.12, 0.0, 0.12): ring(0.112, 0.015, DARK(), (x + q * math.cos(a), y + q * math.sin(a), 0.40), (0, PI / 2, a))

def satphone():
    k = m("body", (0.035, 0.037, 0.042), 0, 0.5, 0.25)
    box("b", (0.50, 0.26, 1.10), (0, 0, 0.55), k, 0.06); cyl("a", 0.075, 0.95, (0.20, 0.08, 1.42), m=k); lathe([(0.075, 0), (0.10, 0.03), (0.10, 0.22), (0.05, 0.27), (0.01, 0.27)], BLACK(), (0.20, 0.08, 1.86))
    box("s", (0.36, 0.01, 0.20), (0, -0.132, 0.84), glow("lcd", (0.35, 0.42, 0.30), 0.5), 0.003); txt("SEARCHING", 0.05, (0, -0.14, 0.84), UP)
    w = m("key", (0.34, 0.35, 0.36), 0, 0.5, 0.1)
    for i in range(4):
        for j in range(3): box("k", (0.09, 0.03, 0.06), (-0.12 + j * 0.12, -0.132, 0.24 + i * 0.105), w, 0.012)
    for i in range(3): box("g", (0.16, 0.01, 0.012), (0, -0.131, 1.0 + i * 0.025), BLACK(), 0)

def thermalcore():
    a = m("gold", (0.50, 0.34, 0.10), 1, 0.3, 0.2); d = DARK()
    box("b", (0.66, 0.66, 0.34), (0, 0, 0.17), d, 0.02)
    for i in range(6): box("f", (0.70, 0.70, 0.02), (0, 0, 0.05 + i * 0.05), m("fin", (0.12, 0.12, 0.13), 0.8, 0.4), 0.004)
    cyl("n", 0.26, 0.12, (0, 0, 0.40), m=a, verts=48); cyl("l", 0.21, 0.02, (0, 0, 0.462), m=mat("ge", (0.24, 0.05, 0.16), 1.0, 0.08), verts=48); ring(0.23, 0.02, a, (0, 0, 0.46))
    for x in (-0.27, 0.27):
        for y in (-0.27, 0.27): cyl("s", 0.035, 0.02, (x, y, 0.345), m=STEEL(), verts=6)
    box("rb", (0.20, 0.30, 0.012), (0, -0.46, 0.05), m("flex", (0.50, 0.22, 0.03), 0, 0.4, 0.15), 0.003); box("cn", (0.24, 0.07, 0.04), (0, -0.62, 0.05), BLACK(), 0.004)

# --- tools ---------------------------------------------------------------------------------------------
def tapemeasure():
    y = m("yel", (0.66, 0.44, 0.02), 0, 0.4, 0.15)
    box("b", (0.72, 0.36, 0.66), (0, 0, 0.35), y, 0.12); cyl("d", 0.24, 0.38, (0.0, 0, 0.37), UP, BLACK(), 48); cyl("d2", 0.19, 0.385, (0, 0, 0.37), UP, y, 48); txt("5m", 0.17, (0, -0.196, 0.37), UP)
    box("t", (0.34, 0.20, 0.012), (0.52, 0, 0.07), m("tape", (0.72, 0.58, 0.08), 0.2, 0.35, 0.08), 0); box("h", (0.02, 0.22, 0.09), (0.69, 0, 0.05), STEEL(), 0.004)
    for i in range(9): box("tk", (0.006, 0.09 if i % 3 else 0.15, 0.002), (0.38 + i * 0.034, -0.02, 0.077), ink(), 0)

def ratchetset():
    c = m("case", (0.30, 0.025, 0.02), 0, 0.45, 0.25); s = SILVER()
    box("b", (1.50, 0.82, 0.16), (0, 0, 0.08), c, 0.04); box("in", (1.40, 0.72, 0.02), (0, 0, 0.155), BLACK(), 0.02); box("lid", (1.50, 0.08, 0.80), (0, 0.47, 0.52), c, 0.04, (-0.18, 0, 0))
    for i in range(9): r = 0.036 + i * 0.0052; cyl("so", r, 0.14, (-0.60 + i * 0.147, 0.22, 0.20), m=s, verts=32); cyl("sh", r * 0.62, 0.142, (-0.60 + i * 0.147, 0.22, 0.202), m=BLACK(), verts=6)
    for i in range(7): r = 0.032 + i * 0.004; cyl("so", r, 0.10, (-0.60 + i * 0.12, 0.02, 0.18), m=s, verts=32); cyl("sh", r * 0.62, 0.102, (-0.60 + i * 0.12, 0.02, 0.182), m=BLACK(), verts=6)
    cyl("h", 0.042, 0.62, (0.02, -0.20, 0.20), (0, PI / 2, 0), s); cyl("g", 0.058, 0.36, (-0.26, -0.20, 0.20), (0, PI / 2, 0), BLACK()); cyl("hd", 0.11, 0.11, (0.40, -0.20, 0.20), m=s)

def hacksaw():
    b = m("fr", (0.03, 0.10, 0.28), 0.2, 0.4, 0.25); s = STEEL()
    tube([(-0.80, 0, 0.12), (-0.84, 0, 0.34), (-0.80, 0, 0.50), (-0.6, 0, 0.52), (0.4, 0, 0.52), (0.60, 0, 0.50), (0.64, 0, 0.34), (0.62, 0, 0.12)], 0.042, b)
    box("bl", (1.44, 0.014, 0.075), (-0.09, 0, 0.10), s, 0)
    for i in range(48): box("t", (0.016, 0.014, 0.022), (-0.79 + i * 0.0295, 0, 0.060), s, 0, (0, 0.7, 0))
    plate([(0.60, 0.02), (0.92, -0.16), (1.02, -0.10), (0.96, 0.12), (0.94, 0.42), (0.86, 0.50), (0.62, 0.44)], 0.12, b, (0, 0, 0), UP, 0.03); plate([(0.69, 0.10), (0.83, 0.03), (0.84, 0.34), (0.70, 0.33)], 0.14, BLACK(), (0, 0, 0), UP, 0.01)
    cyl("w", 0.05, 0.12, (-0.88, 0, 0.11), (0, PI / 2, 0), s)

def pipewrench():
    r = m("red", (0.40, 0.025, 0.02), 0.2, 0.45, 0.35); s = m("jaw", (0.28, 0.28, 0.29), 1, 0.45, 0.3)
    plate([(-1.0, -0.09), (-0.9, -0.12), (0.45, -0.10), (0.80, -0.16), (0.98, -0.16), (0.98, 0.0), (0.5, 0.10), (-0.9, 0.12), (-1.0, 0.09)], 0.14, r, (0, 0, 0.09), bevel=0.03)
    box("tj", (0.20, 0.10, 0.12), (0.86, 0.03, 0.09), s, 0.01); plate([(0.45, 0.20), (0.62, 0.12), (0.76, 0.15), (0.98, 0.14), (0.98, 0.30), (0.70, 0.38), (0.45, 0.34)], 0.13, s, (0, 0, 0.09), bevel=0.012)
    box("sh", (0.52, 0.10, 0.12), (0.40, 0.18, 0.09), s, 0.01, (0, 0, 0.0)); cyl("nut", 0.13, 0.11, (0.36, 0.17, 0.09), (0, PI / 2, 0), DARK(), 24); cyl("hole", 0.045, 0.15, (-0.90, 0, 0.09), m=BLACK())
    for i in range(6):
        box("t", (0.012, 0.03, 0.125), (0.78 + i * 0.034, 0.085, 0.09), BLACK(), 0); box("t", (0.012, 0.03, 0.135), (0.78 + i * 0.034, 0.145, 0.09), BLACK(), 0)
    txt("18", 0.13, (-0.2, 0, 0.162), k=cream())

def boltcutters():
    r = m("grip", (0.42, 0.03, 0.02), 0, 0.45, 0.2); s = m("hd", (0.12, 0.12, 0.13), 0.9, 0.45, 0.3)
    for f in (-1, 1):
        tube([(-1.45, f * 0.30, 0.09), (-0.8, f * 0.27, 0.09), (-0.1, f * 0.17, 0.09), (0.50, f * 0.11, 0.09)], 0.055, STEEL()); tube([(-1.48, f * 0.30, 0.09), (-1.2, f * 0.295, 0.09), (-0.95, f * 0.28, 0.09)], 0.082, r)
        plate([(0.42, f * 0.05), (0.42, f * 0.19), (0.85, f * 0.21), (1.05, f * 0.13), (0.90, f * 0.01)][::f], 0.10, s, (0, 0, 0.09), bevel=0.01); plate([(0.95, f * 0.0), (0.98, f * 0.17), (1.22, f * 0.17), (1.46, f * 0.015)][::f], 0.11, s, (0, 0, 0.09), bevel=0.01)
    for x, y in ((0.55, 0.11), (0.55, -0.11), (1.0, 0.09), (1.0, -0.09)): cyl("p", 0.045, 0.16, (x, y, 0.09), m=STEEL(), verts=6)
    box("ln", (0.12, 0.30, 0.03), (1.0, 0, 0.155), s, 0.01)

def solderingiron():
    h = m("han", (0.02, 0.16, 0.30), 0, 0.45, 0.2)
    lathe([(0.03, 0), (0.07, 0.02), (0.085, 0.2), (0.07, 0.42), (0.10, 0.50), (0.10, 0.54), (0.03, 0.55)], h, (-0.45, -0.32, 0.12), (0, PI / 2, 0.55))
    d = (math.cos(0.55), math.sin(0.55)); at = lambda q: (-0.45 + d[0] * q, -0.32 + d[1] * q, 0.12)
    cyl("br", 0.04, 0.34, at(0.72), (0, PI / 2, 0.55), STEEL()); lathe([(0.025, 0), (0.025, 0.14), (0.002, 0.24)], COPPER(), at(0.88), (0, PI / 2, 0.55))
    tube([at(0.0), (-0.62, -0.38, 0.06), (-0.55, 0.0, 0.03), (-0.62, 0.32, 0.03), (-0.2, 0.42, 0.03), (-0.1, 0.25, 0.03), (-0.35, 0.18, 0.03)], 0.024, BLACK())
    for i in range(5): ring(0.12, 0.016, SILVER(), (0.32, -0.32, 0.03 + i * 0.028))
    cyl("sp", 0.10, 0.2, (0.32, -0.32, 0.10), m=m("spool", (0.3, 0.3, 0.05), 0, 0.5))

def whetstone():
    box("a", (1.0, 0.40, 0.10), (0, 0, 0.17), m("fine", (0.40, 0.31, 0.20), 0, 0.85, 0.15, 30, 0.2), 0.01); box("b", (1.0, 0.40, 0.10), (0, 0, 0.07), m("coarse", (0.12, 0.13, 0.14), 0, 0.95, 0.3, 40, 0.4), 0.01)
    box("base", (1.12, 0.50, 0.07), (0, 0, 0.0), WOOD(), 0.02)
    for x, a in ((-0.2, 0.3), (0.1, 0.25), (0.28, 0.35)): box("sc", (0.32, 0.008, 0.002), (x, 0.02, 0.221), ink((0.10, 0.09, 0.08)), 0, (0, 0, a))

def fileset():
    s = m("file", (0.26, 0.265, 0.27), 1, 0.5, 0.25, 30, 0.3); cols = [(0.42, 0.03, 0.02), (0.50, 0.34, 0.03), (0.03, 0.12, 0.30)]
    box("roll", (1.02, 0.03, 0.72), (0, 0.06, 0.36), m("cv", (0.17, 0.15, 0.09), 0, 0.92, 0.3, 14, 0.4), 0.01)
    for i, c in enumerate(cols):
        x = -0.32 + i * 0.32
        lathe([(0.03, 0), (0.075, 0.03), (0.085, 0.16), (0.055, 0.34), (0.065, 0.42), (0.03, 0.44)], m("h%d" % i, c, 0, 0.4, 0.2), (x, -0.03, 0.02))
        if i == 1: cyl("f", 0.055, 0.95, (x, -0.03, 0.92), m=s)
        else: box("f", (0.14 if i else 0.10, 0.045, 0.95), (x, -0.03, 0.92), s, 0.004)
    box("strap", (1.03, 0.10, 0.07), (0, -0.02, 0.60), m("lea", (0.11, 0.05, 0.02), 0, 0.6, 0.4), 0.02)

def gunoil():
    k = m("tin", (0.05, 0.10, 0.05), 0.4, 0.4, 0.25); box("b", (0.46, 0.26, 0.62), (0, 0, 0.31), k, 0.05); lathe([(0.12, 0.61), (0.10, 0.66), (0.055, 0.68), (0.05, 0.75), (0.018, 0.98), (0.010, 0.98)], BRASS())
    box("l", (0.38, 0.265, 0.34), (0, 0, 0.32), PAPER(), 0.004); txt("GUN OIL", 0.082, (0, -0.136, 0.39), UP); txt("ALDOUS", 0.055, (0, -0.136, 0.27), UP, ink((0.35, 0.03, 0.02)))

def cleaningkit():
    k = m("pouch", (0.13, 0.14, 0.07), 0, 0.9, 0.3, 18, 0.4); box("p", (1.02, 0.72, 0.05), (0, 0, 0.025), k, 0.02); s = BRASS()
    for i, l in enumerate((0.72, 0.72, 0.72)): cyl("rod", 0.022, l, (-0.05, 0.24 - i * 0.08, 0.075), (0, PI / 2, 0), s if i < 2 else STEEL(), 12)
    br = m("br", (0.42, 0.22, 0.05), 0.3, 0.7, 0.4, 40, 0.8); cyl("b1", 0.06, 0.26, (-0.22, -0.02, 0.10), (0, PI / 2, 0), br, 20); cyl("b2", 0.022, 0.42, (-0.14, -0.02, 0.10), (0, PI / 2, 0), s, 10); cyl("b3", 0.055, 0.22, (0.26, -0.02, 0.10), (0, PI / 2, 0), m("bl", (0.05, 0.05, 0.05), 0, 0.9, 0.4, 40, 0.8), 20)
    lathe([(0.075, 0), (0.08, 0.02), (0.08, 0.20), (0.03, 0.24), (0.03, 0.30), (0.01, 0.30)], m("bot", (0.55, 0.50, 0.36), 0, 0.4), (-0.32, -0.23, 0.05)); box("cl", (0.30, 0.22, 0.04), (0.18, -0.22, 0.07), white(), 0.015, (0, 0, 0.12)); box("cl2", (0.30, 0.22, 0.04), (0.19, -0.21, 0.10), white(), 0.015, (0, 0, -0.05))

# --- filters, and things that burn ------------------------------------------------------------------------
def airfilter():
    o = m("urethane", (0.46, 0.14, 0.02), 0, 0.6, 0.15); p = m("pleat", (0.62, 0.56, 0.40), 0, 0.9, 0.12)
    cyl("in", 0.56, 0.42, (0, 0, 0.24), m=BLACK(), verts=48)
    for i in range(72): a = i * PI / 36; box("p", (0.11, 0.022, 0.42), (0.60 * math.cos(a), 0.60 * math.sin(a), 0.24), p, 0, (0, 0, a))
    for z in (0.03, 0.45): ring(0.60, 0.075, o, (0, 0, z)).scale = (1, 1, 0.7)
    cyl("cap", 0.53, 0.02, (0, 0, 0.44), m=DARK(), verts=48)

def filtercartridge():
    k = m("ol", (0.12, 0.14, 0.07), 0.2, 0.5, 0.25)
    lathe([(0.30, 0), (0.44, 0.02), (0.46, 0.06), (0.46, 0.34), (0.44, 0.40), (0.30, 0.44), (0.24, 0.45)], k, sides=64)
    for z in (0.10, 0.20, 0.30): ring(0.46, 0.012, k, (0, 0, z))
    cyl("th", 0.21, 0.18, (0, 0, 0.50), m=STEEL(), verts=40); cyl("ho", 0.165, 0.182, (0, 0, 0.502), m=BLACK(), verts=40)
    for i in range(4): ring(0.212, 0.010, bpy.data.materials["steel"], (0, 0, 0.45 + i * 0.036))
    box("l", (0.30, 0.02, 0.16), (0, -0.46, 0.20), PAPER(), 0.003); txt("NBC 40", 0.075, (0, -0.474, 0.20), UP)

def motoroil():
    k = m("jug", (0.03, 0.10, 0.26), 0, 0.35, 0.15); box("b", (0.62, 0.32, 0.92), (0, 0, 0.46), k, 0.07); box("sh", (0.44, 0.26, 0.20), (-0.06, 0, 0.98), k, 0.07); cyl("n", 0.095, 0.12, (-0.14, 0, 1.12), m=k); cyl("c", 0.115, 0.13, (-0.14, 0, 1.20), m=m("cap", (0.55, 0.36, 0.02), 0, 0.4), verts=20)
    tube([(0.10, 0, 1.04), (0.26, 0, 1.03), (0.33, 0, 0.88), (0.34, 0, 0.70)], 0.05, k); box("l", (0.50, 0.33, 0.52), (-0.01, 0, 0.42), m("lab", (0.60, 0.40, 0.03), 0, 0.5, 0.1), 0.006); txt("OIL", 0.21, (-0.01, -0.168, 0.50), UP); txt("15W-40", 0.10, (-0.01, -0.168, 0.29), UP)

def lampoil():
    t = m("tin", (0.36, 0.05, 0.03), 0.4, 0.38, 0.3); box("b", (0.62, 0.36, 0.98), (0, 0, 0.49), t, 0.03); cyl("n", 0.08, 0.10, (-0.17, 0, 1.02), m=STEEL()); cyl("c", 0.10, 0.09, (-0.17, 0, 1.09), m=BLACK(), verts=18)
    tube([(0.02, 0, 0.98), (0.03, 0, 1.10), (0.24, 0, 1.10), (0.25, 0, 0.98)], 0.022, STEEL()); box("l", (0.52, 0.37, 0.46), (0, 0, 0.50), PAPER(), 0.004); txt("PARAFFIN", 0.095, (0, -0.19, 0.62), UP); txt("FOR LAMPS", 0.06, (0, -0.19, 0.50), UP)
    plate([(0, 0.10), (0.05, 0.0), (0.035, -0.07), (0, -0.09), (-0.035, -0.07), (-0.05, 0.0)], 0.006, ink((0.6, 0.2, 0.02)), (0, -0.19, 0.38), UP, 0)

def gunpowder():
    k = m("can", (0.035, 0.036, 0.04), 0.3, 0.45, 0.3); r = m("red", (0.40, 0.03, 0.02), 0, 0.45, 0.15)
    lathe([(0.32, 0), (0.33, 0.02), (0.33, 0.66), (0.30, 0.72), (0.18, 0.76), (0.18, 0.78)], k, sides=56); cyl("c", 0.20, 0.13, (0, 0, 0.83), m=r, verts=28); cyl("l", 0.334, 0.40, (0, 0, 0.34), m=m("lab", (0.62, 0.50, 0.24), 0, 0.7, 0.12), verts=56); cyl("b", 0.337, 0.09, (0, 0, 0.50), m=r, verts=56)
    txt("POWDER", 0.115, (0, -0.336, 0.36), UP); txt("KEEP DRY", 0.066, (0, -0.336, 0.24), UP)

# --- from hospitals and laboratories ------------------------------------------------------------------------
def syringe_at(x, y, a, col):
    c = glass("sy", (0.55, 0.60, 0.62)); d = (math.cos(a), math.sin(a)); at = lambda q, z=0.09: (x + d[0] * q, y + d[1] * q, z); t = (0, PI / 2, a)
    cyl("b", 0.065, 0.46, at(0), t, c, 24); cyl("f", 0.067, 0.22, at(0.11), t, col, 24); cyl("fl", 0.11, 0.02, at(-0.23), t, c, 24); cyl("pl", 0.03, 0.26, at(-0.36), t, white(), 12); cyl("pe", 0.075, 0.02, at(-0.49), t, white(), 20)
    cyl("hub", 0.035, 0.08, at(0.27), t, m("hub", (0.45, 0.22, 0.03), 0, 0.4), 14); cyl("n", 0.008, 0.24, at(0.42), t, STEEL(), 8)

def syringes():
    for i, (x, y, a) in enumerate([(-0.06, 0.26, 0.12), (0.02, 0.02, -0.10), (-0.05, -0.24, 0.2)]): syringe_at(x, y, a, glass("fl%d" % i, [(0.60, 0.62, 0.60), (0.55, 0.45, 0.10), (0.60, 0.62, 0.60)][i]))

def bottle(col, name, sub, cap, r=0.24, h=0.62, lab=(0.74, 0.72, 0.66), dark=(0.03, 0.03, 0.03)):
    def f():
        g = glass("btl", col); lathe([(r * 0.9, 0), (r, 0.03), (r, h - 0.08), (r * 0.75, h), (r * 0.42, h + 0.07), (r * 0.42, h + 0.13)], g); cyl("c", r * 0.52, 0.15, (0, 0, h + 0.17), m=m("cap", cap, 0, 0.4, 0.1), verts=24)
        cyl("l", r * 1.012, h * 0.50, (0, 0, h * 0.44), m=m("lab", lab, 0, 0.7, 0.08), verts=48); txt(name, r * 0.36, (0, -r * 1.02, h * 0.52), UP, ink(dark)); txt(sub, r * 0.22, (0, -r * 1.02, h * 0.32), UP)
    return f

def testtubes():
    w = WOOD(); g = glass("tt", (0.50, 0.55, 0.56))
    for z in (0.05, 0.46): box("r", (1.0, 0.34, 0.05), (0, 0, z), w, 0.012)
    for s in (-1, 1): box("e", (0.05, 0.34, 0.50), (s * 0.49, 0, 0.25), w, 0.012)
    for i, c in enumerate([(0.35, 0.03, 0.02), (0.55, 0.42, 0.05), (0.05, 0.25, 0.35), (0.50, 0.52, 0.48), (0.10, 0.30, 0.08)]):
        x = -0.36 + i * 0.18; h = 0.18 + 0.06 * ((i * 3) % 4)
        lathe([(0.02, 0.07), (0.058, 0.12), (0.06, 0.82), (0.072, 0.84)], g, (x, 0, 0)); lathe([(0.02, 0.066), (0.0605, 0.12), (0.0615, 0.12 + h * 1.6), (0.01, 0.12 + h * 1.6)], glass("liq%d" % i, c), (x, 0, 0)); cyl("ck", 0.058, 0.09, (x, 0, 0.87), m=CARD())

def antibiotics():
    o = glass("amb", (0.45, 0.16, 0.015)); lathe([(0.24, 0), (0.26, 0.02), (0.26, 0.62), (0.22, 0.65), (0.22, 0.68)], o); cyl("c", 0.275, 0.17, (0, 0, 0.75), m=white(), verts=36); cyl("l", 0.264, 0.38, (0, 0, 0.30), m=PAPER(), verts=48)
    txt("QUEENSWELL", 0.056, (0, -0.268, 0.41), UP, ink((0.03, 0.10, 0.30))); txt("ONE, 3x DAILY", 0.043, (0, -0.268, 0.31), UP); txt("FINISH THEM", 0.045, (0, -0.268, 0.21), UP, ink((0.4, 0.03, 0.02)))
    for x, y, a in ((0.34, -0.30, 0.4), (0.12, -0.42, -0.5), (0.46, -0.10, 1.2)):
        d = (math.cos(a) * 0.045, math.sin(a) * 0.045)
        for f, c in ((-1, (0.45, 0.04, 0.03)), (1, (0.70, 0.62, 0.42))): k = m("cap%s" % f, c, 0, 0.3, 0.05); cyl("p", 0.042, 0.08, (x + f * d[0], y + f * d[1], 0.042), (0, PI / 2, a), k, 20); ball(0.042, (x + f * d[0] * 1.9, y + f * d[1] * 1.9, 0.042), k)

def salinebottle():
    c = m("sal", (0.52, 0.58, 0.60), 0, 0.15, 0.06); lathe([(0.28, 0), (0.30, 0.03), (0.30, 0.66), (0.24, 0.76), (0.12, 0.82), (0.12, 0.90)], c); cyl("c", 0.14, 0.10, (0, 0, 0.94), m=m("al", (0.03, 0.16, 0.36), 0.3, 0.4)); cyl("st", 0.09, 0.02, (0, 0, 1.0), m=m("rb", (0.38, 0.12, 0.08), 0, 0.7))
    for i in range(8): box("tk", (0.05 if i % 2 else 0.09, 0.005, 0.008), (0.17, -0.249, 0.14 + i * 0.065), ink((0.03, 0.12, 0.3)), 0, (0, 0, 0.6))
    box("l", (0.30, 0.02, 0.34), (-0.05, -0.294, 0.38), white(), 0.003); txt("0.9%", 0.12, (-0.05, -0.306, 0.44), UP, ink((0.03, 0.12, 0.3))); txt("SALINE", 0.068, (-0.05, -0.306, 0.30), UP)

def reagent():
    g = glass("br", (0.16, 0.055, 0.012)); lathe([(0.27, 0), (0.29, 0.03), (0.29, 0.46), (0.22, 0.58), (0.11, 0.62), (0.11, 0.72), (0.14, 0.73)], g); lathe([(0.10, 0.72), (0.13, 0.76), (0.15, 0.84), (0.10, 0.90), (0.02, 0.91)], glass("stp", (0.30, 0.12, 0.03)))
    box("l", (0.36, 0.02, 0.30), (0, -0.285, 0.28), PAPER(), 0.003); plate([(0, 0.13), (0.13, 0), (0, -0.13), (-0.13, 0)], 0.006, ink((0.62, 0.30, 0.02)), (0, -0.297, 0.30), UP, 0); txt("!", 0.19, (0, -0.302, 0.30), UP); txt("No. 7", 0.06, (0, -0.302, 0.155), UP)

def microscope():
    k = m("enamel", (0.045, 0.047, 0.05), 0.1, 0.3, 0.2); b = BRASS()
    plate([(-0.36, -0.40), (0.36, -0.40), (0.30, 0.36), (0.12, 0.46), (-0.12, 0.46), (-0.30, 0.36)], 0.10, k, (0, 0, 0.05), bevel=0.03)
    tube([(0, 0.30, 0.08), (0, 0.40, 0.4), (0, 0.42, 0.8), (0, 0.30, 1.12), (0, 0.10, 1.20)], 0.085, k); box("stg", (0.52, 0.46, 0.05), (0, -0.05, 0.52), k, 0.015); box("sl", (0.34, 0.10, 0.012), (0, -0.06, 0.552), glass("sl", (0.6, 0.65, 0.66)), 0); cyl("sm", 0.03, 0.006, (0, -0.06, 0.56), m=ink((0.4, 0.05, 0.1)))
    lathe([(0.075, 0), (0.075, 0.55), (0.09, 0.56), (0.09, 0.62), (0.06, 0.64), (0.06, 0.74), (0.075, 0.75), (0.075, 0.80)], b, (0, -0.0, 0.92), (0.32, 0, 0)); cyl("nose", 0.12, 0.05, (0, -0.02, 0.90), m=b)
    for a in (-0.9, 0.0, 0.9): lathe([(0.02, -0.24), (0.04, -0.20), (0.045, 0)], b if a else STEEL(), (0.07 * math.sin(a), -0.04, 0.88), (0, -a * 0.6, 0))
    for s in (-1, 1): cyl("kn", 0.085, 0.09, (s * 0.13, 0.36, 0.66), (0, PI / 2, 0), b, 24); cyl("kn2", 0.055, 0.09, (s * 0.13, 0.34, 0.46), (0, PI / 2, 0), b, 24)
    cyl("mir", 0.12, 0.02, (0, -0.06, 0.24), (0.7, 0, 0), SILVER(), 32); ring(0.12, 0.016, b, (0, -0.06, 0.24), (0.7, 0, 0))

def stethoscope():
    k = m("rub", (0.03, 0.05, 0.10), 0, 0.45, 0.2); s = SILVER()
    tube([(0.02, -0.30, 0.05), (0.30, -0.34, 0.05), (0.42, -0.05, 0.05), (0.26, 0.10, 0.06), (0.06, 0.04, 0.07)], 0.034, k)
    for f in (-1, 1): tube([(0.06, 0.04, 0.07), (0.02 + f * 0.12, 0.18, 0.06), (f * 0.26, 0.34, 0.05), (f * 0.24, 0.52, 0.05)], 0.026, k); tube([(f * 0.24, 0.50, 0.05), (f * 0.23, 0.66, 0.05), (f * 0.10, 0.78, 0.05)], 0.016, s); ball(0.036, (f * 0.09, 0.79, 0.05), BLACK())
    cyl("ch", 0.17, 0.07, (-0.14, -0.30, 0.04), m=s, verts=48); cyl("dia", 0.145, 0.072, (-0.14, -0.30, 0.045), m=m("dia", (0.55, 0.53, 0.46), 0, 0.4), verts=48); ring(0.155, 0.018, s, (-0.14, -0.30, 0.078))

def thermometer():
    g = glass("gt", (0.62, 0.66, 0.66)); cyl("c", 0.05, 0.95, (0, 0, 0.10), (0, PI / 2, 0.75), g, 20); d = (math.cos(0.75), math.sin(0.75)); cyl("q", 0.010, 0.62, (-0.12 * d[0], -0.12 * d[1], 0.152), (0, PI / 2, 0.75), ink((0.45, 0.02, 0.02)), 8)
    ball(0.045, (-0.49 * d[0], -0.49 * d[1], 0.10), SILVER(), (1.4, 1, 1)); box("case", (0.98, 0.18, 0.09), (0.10, -0.16, 0.045), m("cs", (0.05, 0.12, 0.10), 0, 0.4, 0.2), 0.035, (0, 0, 0.75))
    for i in range(16): q = -0.34 + i * 0.045; box("t", (0.005, 0.045 if i % 5 else 0.07, 0.003), (q * d[0], q * d[1], 0.152), ink(), 0, (0, 0, 0.75))

def rubbergloves():
    b = m("cart", (0.60, 0.62, 0.62), 0, 0.7, 0.08); box("b", (0.98, 0.52, 0.40), (0, 0, 0.20), b, 0.012); box("bd", (0.985, 0.525, 0.13), (0, 0, 0.11), m("bl", (0.03, 0.20, 0.38), 0, 0.6, 0.1), 0.012); cyl("ho", 0.17, 0.01, (0, 0, 0.402), m=BLACK()).scale = (1.7, 0.8, 1)
    g = m("lat", (0.24, 0.42, 0.55), 0, 0.5, 0.15); box("g1", (0.26, 0.12, 0.22), (-0.02, 0, 0.48), g, 0.05, (0.2, 0.3, 0))
    for i in range(4): tube([(-0.12 + i * 0.07, 0, 0.54), (-0.15 + i * 0.095, -0.03, 0.66), (-0.20 + i * 0.12, -0.10, 0.70 - 0.02 * i)], 0.036, g)
    txt("GLOVES", 0.14, (0, -0.264, 0.28), UP, ink((0.03, 0.12, 0.28))); txt("100", 0.09, (0.34, -0.268, 0.11), UP, cream())

def defibrillator():
    y = m("yel", (0.62, 0.42, 0.02), 0, 0.42, 0.18); k = DARK(); box("b", (1.45, 1.10, 0.42), (0, 0, 0.21), y, 0.09); box("f", (1.20, 0.86, 0.02), (0, 0, 0.42), k, 0.04)
    tube([(-0.35, 0.55, 0.21), (-0.33, 0.78, 0.21), (0.33, 0.78, 0.21), (0.35, 0.55, 0.21)], 0.06, k); box("scr", (0.50, 0.32, 0.01), (-0.26, 0.20, 0.434), glow("scr", (0.01, 0.05, 0.03), 0.4), 0.008)
    tube([(-0.49, 0.20, 0.442), (-0.36, 0.20, 0.442), (-0.33, 0.24, 0.442), (-0.29, 0.31, 0.442), (-0.25, 0.10, 0.442), (-0.21, 0.20, 0.442), (-0.03, 0.20, 0.442)], 0.007, glow("tr", (0.1, 0.9, 0.3), 1.5))
    r = m("red", (0.50, 0.03, 0.02), 0, 0.4); cyl("sh", 0.12, 0.05, (0.36, 0.20, 0.44), m=r, verts=36); plate([(0.02, 0.09), (-0.05, -0.01), (0.0, -0.01), (-0.02, -0.09), (0.05, 0.01), (0.0, 0.01)], 0.01, cream(), (0.36, 0.20, 0.468), bevel=0)
    for x in (-0.36, 0.24): box("pd", (0.42, 0.24, 0.07), (x, -0.24, 0.46), m("pad", (0.60, 0.60, 0.57), 0, 0.5, 0.08), 0.05); cyl("co", 0.045, 0.09, (x, -0.24, 0.47), m=r, verts=20)

def xrayplates():
    box("env", (1.35, 0.90, 0.03), (-0.05, 0.02, 0.015), m("man", (0.46, 0.32, 0.16), 0, 0.85, 0.15), 0.004, (0, 0, 0.05)); box("film", (1.10, 0.82, 0.01), (0.12, -0.04, 0.036), mat("film", (0.012, 0.018, 0.03), 0.1, 0.12), 0, (0, 0, -0.06)); b = mat("bone", (0.36, 0.44, 0.50), 0, 0.3)
    tube([(0.12, 0.30, 0.043), (0.12, 0.0, 0.043), (0.12, -0.36, 0.043)], 0.022, b).scale = (1, 1, 1)
    for i in range(6):
        for s in (-1, 1): w = 0.30 + 0.03 * min(i, 3); y = 0.26 - i * 0.095; tube([(0.12, y, 0.042), (0.12 + s * w * 0.7, y + 0.03, 0.042), (0.12 + s * w, y - 0.06, 0.042), (0.12 + s * w * 0.62, y - 0.12, 0.042)], 0.010, b)
    txt("L", 0.09, (0.56, 0.26, 0.043), k=b, deep=0.0005)

# --- out of people's houses ----------------------------------------------------------------------------------
def towel():
    k = m("terry", (0.34, 0.12, 0.10), 0, 0.98, 0.25, 40, 0.9); w = m("stripe", (0.66, 0.60, 0.48), 0, 0.98, 0.15, 40, 0.9)
    for i in range(3): box("f", (0.92, 0.66, 0.125), (0, 0, 0.07 + i * 0.128), k, 0.055)
    for x in (-0.26, 0.26): box("s", (0.06, 0.67, 0.39), (x, 0, 0.195), w, 0.05)

def bleach():
    k = m("jug", (0.62, 0.63, 0.62), 0, 0.4, 0.08); lathe([(0.29, 0), (0.31, 0.04), (0.31, 0.72), (0.25, 0.92), (0.11, 1.06), (0.10, 1.16)], k); cyl("c", 0.13, 0.15, (0, 0, 1.20), m=m("cap", (0.02, 0.14, 0.40), 0, 0.4), verts=20); tube([(0.20, 0, 0.98), (0.38, 0, 1.0), (0.42, 0, 0.8), (0.31, 0, 0.62)], 0.045, k)
    cyl("l", 0.314, 0.42, (0, 0, 0.40), m=m("lab", (0.02, 0.14, 0.40), 0, 0.5, 0.1), verts=56); txt("BLEACH", 0.125, (0, -0.317, 0.46), UP, cream()); txt("DON'T DRINK IT", 0.052, (0, -0.317, 0.31), UP, cream())

def washingpowder():
    box("b", (0.76, 0.32, 1.12), (0, 0, 0.56), m("cart", (0.03, 0.22, 0.46), 0, 0.6, 0.12), 0.01); r = m("sun", (0.70, 0.45, 0.03), 0, 0.6, 0.08); cyl("s", 0.25, 0.01, (0, -0.162, 0.66), UP, r, 40)
    for i in range(12): a = i * PI / 6; plate([(0.27, -0.03), (0.36, 0), (0.27, 0.03)], 0.006, r, (0, -0.163, 0.66), (PI / 2, -a, 0), 0)
    txt("DAZE", 0.18, (0, -0.172, 0.66), UP, ink((0.45, 0.02, 0.02))); txt("WHITER THAN IT WAS", 0.052, (0, -0.165, 0.26), UP, cream())

def toothpaste():
    k = m("tube", (0.66, 0.67, 0.66), 0, 0.35, 0.06); o = lathe([(0.02, 1.02), (0.11, 1.0), (0.17, 0.94), (0.17, 0.80), (0.17, 0.4), (0.17, 0.0)], k)
    for v in o.data.vertices: q = max(0.0, (0.85 - v.co.z) / 0.85); v.co.y *= 1 - 0.92 * q; v.co.x *= 1 + 0.4 * q
    box("cr", (0.49, 0.03, 0.07), (0, 0, 0.0), k, 0.005); cyl("c", 0.09, 0.15, (0, 0, 1.09), m=m("cap", (0.02, 0.26, 0.16), 0, 0.4), verts=18); box("s", (0.33, 0.26, 0.004), (0, -0.125, 0.52), m("g", (0.02, 0.26, 0.16), 0, 0.4), 0, (PI / 2 - 0.15, 0, 0)); txt("MINT", 0.12, (0, -0.142, 0.52), (PI / 2 - 0.15, 0, 0), cream())

def razor():
    s = SILVER(); a = 0.7; d = (math.cos(a), math.sin(a)); at = lambda q: (d[0] * q, d[1] * q, 0.09)
    cyl("h", 0.05, 0.66, at(-0.10), (0, PI / 2, a), s, 24)
    for i in range(9): ring(0.052, 0.008, s, at(-0.36 + i * 0.05), (0, PI / 2, a))
    ball(0.06, at(-0.44), s); box("hd", (0.10, 0.44, 0.08), at(0.27), s, 0.03, (0, 0, a)); box("bl", (0.20, 0.42, 0.010), (at(0.27)[0], at(0.27)[1], 0.10), STEEL(), 0, (0, 0, a)); box("pk", (0.32, 0.20, 0.05), (0.22, -0.26, 0.025), m("pk", (0.03, 0.12, 0.32), 0, 0.7), 0.004, (0, 0, -0.2)); txt("BLADES", 0.06, (0.22, -0.26, 0.052), (0, 0, -0.2), cream())

def scissors():
    s = STEEL(); k = m("han", (0.42, 0.10, 0.02), 0, 0.4, 0.15)
    for f in (-1, 1):
        plate([(-0.055, -0.05), (0.055, -0.05), (0.05, 0.10), (0.012, 0.66), (-0.012, 0.66), (-0.05, 0.10)], 0.022, s, (0, 0, 0.05 + f * 0.012), (0, 0, f * 0.24), 0.003)
        tube([(0, 0, 0.05), (f * 0.05, -0.12, 0.05), (f * 0.09, -0.20, 0.05)], 0.034, k); ring(0.125, 0.034, k, (f * 0.17, -0.34, 0.05)).scale = (0.85, 1.25, 1)
    cyl("p", 0.035, 0.07, (0, 0, 0.05), m=BRASS(), verts=20)

def alarmclock():
    k = m("body", (0.03, 0.18, 0.17), 0.3, 0.35, 0.2); b = BRASS(); cyl("c", 0.38, 0.26, (0, 0, 0.46), UP, k, 56); ring(0.37, 0.035, b, (0, -0.13, 0.46), UP); cyl("f", 0.34, 0.01, (0, -0.135, 0.46), UP, white(), 56)
    for i in range(12): a = i * PI / 6; box("t", (0.018, 0.004, 0.06 if i % 3 else 0.09), (0.28 * math.sin(a), -0.142, 0.46 + 0.28 * math.cos(a)), ink(), 0, (0, a, 0))
    for a, l, w in ((-2.0, 0.17, 0.03), (0.9, 0.25, 0.02)): box("h", (w, 0.004, l), (l / 2 * math.sin(a), -0.147, 0.46 + l / 2 * math.cos(a)), ink(), 0, (0, a, 0))
    for s in (-1, 1): ball(0.15, (s * 0.21, 0, 0.88), b, (1, 0.9, 0.7)); tube([(s * 0.2, 0, 0.16), (s * 0.26, 0, 0.08), (s * 0.30, 0, 0.0)], 0.03, b); cyl("po", 0.02, 0.12, (s * 0.17, 0, 0.80), m=b)
    cyl("hm", 0.022, 0.18, (0, 0, 0.90), m=b); box("hh", (0.12, 0.05, 0.05), (0, 0, 0.98), b, 0.015)

def packet_of(col, name, sub, size=(0.60, 0.34, 0.86), paper=False, tc=None):
    def f():
        k = m("pk", col, 0, 0.88 if paper else 0.65, 0.12, 9, 0.35 if paper else 0.08); w, d, h = size; box("b", size, (0, 0, h / 2), k, 0.05 if paper else 0.01)
        if paper: box("fold", (w * 0.96, d * 0.45, 0.07), (0, 0, h + 0.02), k, 0.02)
        box("l", (w * 0.8, 0.01, h * 0.44), (0, -d / 2 - 0.002, h * 0.52), m("lab", (0.72, 0.68, 0.56), 0, 0.75, 0.06), 0.003); txt(name, w * 0.23, (0, -d / 2 - 0.009, h * 0.59), UP, ink(tc or (0.03, 0.05, 0.16))); txt(sub, w * 0.095, (0, -d / 2 - 0.009, h * 0.42), UP)
    return f

def teabox():
    k = m("tin", (0.05, 0.11, 0.07), 0.5, 0.35, 0.3); g = BRASS(); box("b", (0.66, 0.50, 0.66), (0, 0, 0.33), k, 0.03); box("lid", (0.69, 0.53, 0.16), (0, 0, 0.72), k, 0.04); box("rim", (0.70, 0.54, 0.02), (0, 0, 0.64), g, 0.004); ring(0.07, 0.018, g, (0, 0, 0.84), UP)
    box("l", (0.44, 0.01, 0.36), (0, -0.252, 0.33), m("lab", (0.60, 0.48, 0.22), 0.3, 0.5, 0.1), 0.004); txt("TEA", 0.17, (0, -0.26, 0.37), UP, ink((0.20, 0.02, 0.02))); txt("BEST BLACK LEAF", 0.043, (0, -0.26, 0.23), UP)

def salt():
    k = m("dr", (0.03, 0.12, 0.34), 0, 0.6, 0.1); cyl("b", 0.30, 0.84, (0, 0, 0.42), m=k, verts=56); cyl("t", 0.302, 0.03, (0, 0, 0.83), m=white(), verts=56); cyl("bt", 0.302, 0.03, (0, 0, 0.015), m=white(), verts=56); box("sp", (0.13, 0.12, 0.05), (0.12, -0.10, 0.85), STEEL(), 0.008)
    cyl("l", 0.303, 0.30, (0, 0, 0.46), m=white(), verts=56); txt("SALT", 0.17, (0, -0.305, 0.47), UP, ink((0.03, 0.10, 0.30))); txt("PORT MERROW", 0.055, (0, -0.302, 0.20), UP, cream())

def writingpaper():
    p = m("ream", (0.74, 0.73, 0.69), 0, 0.9, 0.05); r = random.Random(6)
    for i in range(12): box("s", (0.72, 1.0, 0.020), (r.uniform(-.008, .008), r.uniform(-.008, .008), 0.01 + i * 0.021), p, 0, (0, 0, r.uniform(-.01, .01)))
    box("wr", (0.735, 0.44, 0.27), (0, -0.05, 0.128), m("wrap", (0.05, 0.16, 0.32), 0, 0.7, 0.12), 0.004); txt("PAPER", 0.17, (0, 0.0, 0.265), k=cream()); txt("500 SHEETS", 0.07, (0, -0.16, 0.265), k=cream())

def paperback():
    p = PAPER(); k = m("cov", (0.46, 0.13, 0.03), 0, 0.55, 0.25, 6); box("p", (0.60, 0.90, 0.14), (0.01, 0, 0.08), p, 0.005)
    for z in (0.005, 0.158): box("c", (0.63, 0.93, 0.012), (0, 0, z), k, 0.004)
    box("s", (0.012, 0.93, 0.165), (-0.315, 0, 0.081), k, 0.005); txt("A LONG", 0.11, (0, 0.28, 0.166), k=cream(), deep=0.0005); txt("WAY OFF", 0.11, (0, 0.15, 0.166), k=cream(), deep=0.0005); cyl("moon", 0.13, 0.002, (0.05, -0.12, 0.165), m=cream()); plate([(-0.31, -0.46), (0.31, -0.46), (0.31, -0.22), (0.16, -0.12), (0.02, -0.26), (-0.14, -0.10), (-0.31, -0.24)], 0.003, ink((0.05, 0.03, 0.05)), (0, 0, 0.167), bevel=0)

def teapot():
    k = m("glaze", (0.16, 0.055, 0.02), 0, 0.15, 0.3, 5); lathe([(0.18, 0), (0.20, 0.03), (0.34, 0.14), (0.40, 0.32), (0.34, 0.50), (0.18, 0.60), (0.17, 0.62)], k); lathe([(0.19, 0.60), (0.16, 0.66), (0.05, 0.70), (0.035, 0.73), (0.06, 0.78), (0.03, 0.82), (0.005, 0.82)], k)
    tube([(0.32, 0, 0.24), (0.50, 0, 0.30), (0.54, 0, 0.48), (0.66, 0, 0.60)], 0.062, k); tube([(-0.33, 0, 0.44), (-0.52, 0, 0.52), (-0.62, 0, 0.36), (-0.52, 0, 0.18), (-0.35, 0, 0.18)], 0.038, k)
    for z, r in ((0.40, 0.392), (0.24, 0.385)): ring(r, 0.009, cream(), (0, 0, z))

# --- things worth having ----------------------------------------------------------------------------------------
def chinacat():
    k = m("china", (0.72, 0.71, 0.68), 0, 0.12, 0.05); b = ink((0.03, 0.09, 0.30)); lathe([(0.24, 0), (0.28, 0.04), (0.30, 0.18), (0.24, 0.42), (0.15, 0.60), (0.12, 0.66)], k); ball(0.18, (0, -0.03, 0.78), k, (1.05, 0.95, 0.9))
    for s in (-1, 1):
        lathe([(0.075, 0), (0.05, 0.08), (0.004, 0.17)], k, (s * 0.10, -0.02, 0.88), (0, s * 0.25, 0)); ball(0.022, (s * 0.07, -0.186, 0.81), b); ball(0.085, (s * 0.11, -0.22, 0.05), k, (0.8, 1.2, 0.7))
        for j in (-1, 0, 1): tube([(s * 0.04, -0.195, 0.75), (s * 0.13, -0.19, 0.75 + j * 0.02), (s * 0.21, -0.15, 0.75 + j * 0.05)], 0.004, b)
    ball(0.018, (0, -0.205, 0.765), ink((0.45, 0.10, 0.10))); tube([(0.2, 0.14, 0.05), (0.36, 0.0, 0.05), (0.30, -0.22, 0.06), (0.16, -0.30, 0.06)], 0.05, k); ring(0.135, 0.022, b, (0, -0.01, 0.645)); ball(0.035, (0, -0.15, 0.62), GOLD())

def playingcards():
    p = m("cd", (0.76, 0.74, 0.68), 0, 0.5, 0.04); red, bk = ink((0.45, 0.02, 0.02)), ink(); box("bx", (0.40, 0.58, 0.16), (-0.22, 0.14, 0.08), m("bx", (0.36, 0.03, 0.03), 0, 0.6, 0.15), 0.008); txt("52", 0.17, (-0.22, 0.14, 0.162), k=cream())
    for i, (n, c) in enumerate([("K", bk), ("Q", red), ("A", bk), ("7", red)]):
        a = 0.35 - i * 0.24; x, y = 0.05 + i * 0.13, -0.22 - 0.02 * (i - 1.5) ** 2; z = 0.012 + i * 0.012
        box("c", (0.36, 0.54, 0.006), (x, y, z), p, 0, (0, 0, a)); q = Matrix.Rotation(a, 4, "Z") @ Vector((-0.11, 0.18, 0)); txt(n, 0.13, (x + q.x, y + q.y, z + 0.005), (0, 0, a), c, 0.0005); cyl("p", 0.055, 0.002, (x, y, z + 0.004), m=c, verts=4 if c is red else 20)

def chessset():
    l, d = m("lt", (0.50, 0.34, 0.17), 0, 0.4, 0.2), m("dk", (0.10, 0.045, 0.02), 0, 0.4, 0.3); box("b", (1.20, 1.20, 0.09), (0, 0, 0.045), WOOD(), 0.015)
    for i in range(8):
        for j in range(8): box("q", (0.135, 0.135, 0.006), (-0.4725 + i * 0.135, -0.4725 + j * 0.135, 0.093), l if (i + j) % 2 else d, 0)
    for x, y, h, k in [(-0.34, -0.20, 1, l), (0.20, -0.34, 0.62, l), (0.06, 0.07, 0.62, d), (0.34, 0.20, 1.0, d), (-0.07, -0.47, 0.8, l), (-0.2, 0.34, 0.8, d)]:
        lathe([(0.055, 0), (0.058, 0.02), (0.028, 0.06), (0.024, 0.20 * h), (0.04, 0.23 * h), (0.03, 0.25 * h), (0.045, 0.32 * h), (0.02, 0.36 * h), (0.004, 0.37 * h)], k, (x, y, 0.097), sides=24)
        if h == 1: box("x", (0.05, 0.014, 0.014), (x, y, 0.50), k, 0); box("x", (0.014, 0.014, 0.06), (x, y, 0.49), k, 0)

def vinylrecord():
    box("sl", (1.50, 1.50, 0.03), (-0.10, 0, 0.0), m("slv", (0.05, 0.13, 0.20), 0, 0.6, 0.35, 4), 0.004); k = m("vin", (0.012, 0.012, 0.013), 0.1, 0.2, 0.2); cyl("v", 0.70, 0.02, (0.26, 0.0, 0.028), m=k, verts=96)
    for i in range(14): ring(0.30 + i * 0.028, 0.004, k, (0.26, 0, 0.038))
    cyl("lb", 0.24, 0.024, (0.26, 0, 0.028), m=m("lab", (0.50, 0.10, 0.03), 0, 0.5, 0.1), verts=48); txt("REDMARCH", 0.06, (0.26, 0.10, 0.041), k=cream(), deep=0.0005); txt("RADIO BAND", 0.045, (0.26, -0.11, 0.041), k=cream(), deep=0.0005); cyl("h", 0.022, 0.026, (0.26, 0, 0.028), m=cream())
    txt("SLOW", 0.16, (-0.55, 0.52, 0.017), k=cream()); txt("DANCES", 0.11, (-0.55, 0.36, 0.017), k=cream())

def silverspoons():
    s = SILVER(); box("bx", (0.94, 0.80, 0.09), (0, 0, 0.045), WOOD(), 0.02); box("v", (0.86, 0.72, 0.02), (0, 0, 0.088), m("vel", (0.10, 0.015, 0.03), 0, 0.95, 0.3, 30), 0.01)
    for i in range(5): x = -0.32 + i * 0.16; ball(0.062, (x, 0.20, 0.115), s, (0.85, 1.35, 0.35)); tube([(x, 0.13, 0.115), (x, 0.0, 0.125), (x, -0.18, 0.118), (x, -0.28, 0.118)], 0.013, s); ball(0.026, (x, -0.28, 0.116), s, (1, 1.3, 0.5))

def pearlnecklace():
    p = m("pearl", (0.74, 0.70, 0.64), 0.15, 0.16, 0.05); n = 44
    for i in range(n): a = i * 2 * PI / n; r = 0.40 + 0.05 * math.sin(3 * a + 1); ball(0.026 + 0.010 * (0.5 - 0.5 * math.cos(a)), (r * math.sin(a), r * math.cos(a) * 0.95, 0.04), p)
    ring(0.03, 0.010, GOLD(), (0.0, 0.43, 0.04)); ball(0.022, (0.045, 0.43, 0.04), bpy.data.materials["gold"])

def brooch():
    g = GOLD(); r = glass("ruby", (0.42, 0.01, 0.03)); p = m("pearl", (0.74, 0.70, 0.64), 0.15, 0.16, 0.05); cyl("b", 0.30, 0.05, (0, 0, 0.03), m=g, verts=48).scale = (1, 1.2, 1); ball(0.20, (0, 0, 0.07), r, (0.95, 1.2, 0.45)); ring(0.20, 0.022, g, (0, 0, 0.07)).scale = (0.98, 1.22, 1)
    for i in range(18): a = i * PI / 9; ball(0.036, (0.285 * math.cos(a), 0.345 * math.sin(a), 0.07), p); ring(0.05, 0.012, g, (0.37 * math.cos(a), 0.44 * math.sin(a), 0.03))

def scent():
    g = glass("gl", (0.50, 0.24, 0.20)); box("b", (0.46, 0.24, 0.50), (0, 0, 0.27), g, 0.07); lathe([(0.075, 0.50), (0.06, 0.55), (0.06, 0.62)], GOLD()); lathe([(0.03, 0.60), (0.12, 0.66), (0.15, 0.76), (0.10, 0.88), (0.02, 0.92)], glass("st", (0.62, 0.52, 0.48)), sides=8)
    box("l", (0.28, 0.01, 0.18), (0, -0.122, 0.27), PAPER(), 0.003); txt("Rose", 0.105, (0, -0.13, 0.28), UP, ink((0.30, 0.04, 0.08))); ring(0.075, 0.014, ink((0.30, 0.04, 0.08)), (0, 0, 0.56))

def enamelegg():
    e = m("en", (0.03, 0.10, 0.26), 0.4, 0.14, 0.2, 5); g = GOLD(); pr = [(max(0.004, 0.32 * math.sin(t) * (1 + 0.12 * math.cos(t) * -1)), 0.62 - 0.42 * math.cos(t)) for t in [i * PI / 24 for i in range(25)]]; lathe(pr, e, sides=64)
    for z, r in ((0.62, 0.324), (0.44, 0.300), (0.82, 0.272)): ring(r, 0.018, g, (0, 0, z))
    for i in range(8):
        a = i * PI / 4; tube([(0.31 * math.cos(a), 0.31 * math.sin(a), 0.80 - 0.04) if False else (0.286 * math.cos(a), 0.286 * math.sin(a), 0.44), (0.345 * math.cos(a + 0.2), 0.345 * math.sin(a + 0.2), 0.62), (0.27 * math.cos(a + 0.4), 0.27 * math.sin(a + 0.4), 0.82)], 0.009, g); ball(0.026, (0.33 * math.cos(a), 0.33 * math.sin(a), 0.62), glass("rub", (0.45, 0.01, 0.03)))
        if i % 2: tube([(0.12 * math.cos(a), 0.12 * math.sin(a), 0.22), (0.24 * math.cos(a), 0.24 * math.sin(a), 0.12), (0.22 * math.cos(a), 0.22 * math.sin(a), 0.02)], 0.022, g)
    ring(0.21, 0.022, g, (0, 0, 0.02)); ball(0.045, (0, 0, 1.06), g)

def oilpainting():
    g = m("gilt", (0.52, 0.34, 0.09), 0.85, 0.38, 0.45, 10, 0.4); W, H = 2.6, 1.7
    for s in (-1, 1): box("h", (W, 0.12, 0.20), (0, 0, H / 2 + s * (H / 2 - 0.10)), g, 0.05); box("v", (0.20, 0.12, H), (s * (W / 2 - 0.10), 0, H / 2), g, 0.05); box("h2", (W - 0.36, 0.14, 0.05), (0, 0, H / 2 + s * (H / 2 - 0.20)), GOLD(), 0.015); box("v2", (0.05, 0.14, H - 0.36), (s * (W / 2 - 0.20), 0, H / 2), GOLD(), 0.015)
    f = lambda n, c: m(n, c, 0, 0.45, 0.45, 5, 0.3); box("sky", (2.2, 0.02, 1.3), (0, 0.01, H / 2), f("sky", (0.44, 0.36, 0.24)), 0); u = lambda o, k, y: plate(o, 0.006, k, (0, y, 0), UP, 0)
    u([(-1.08, 0.95), (-0.6, 1.18), (-0.1, 0.92), (0.35, 1.26), (0.8, 1.0), (1.08, 1.12), (1.08, 0.7), (-1.08, 0.7)], f("hill", (0.13, 0.17, 0.20)), -0.006); u([(-1.08, 0.82), (-0.4, 0.72), (0.3, 0.86), (1.08, 0.70), (1.08, 0.22), (-1.08, 0.22)], f("field", (0.14, 0.13, 0.045)), -0.012); u([(-0.2, 0.22), (0.35, 0.22), (0.30, 0.45), (0.46, 0.62), (0.40, 0.78), (0.33, 0.78), (0.32, 0.62), (0.12, 0.46)], f("river", (0.38, 0.38, 0.32)), -0.018)
    st = f("stag", (0.07, 0.03, 0.015)); ball(0.10, (-0.55, -0.02, 0.74), st, (1.5, 0.1, 0.8)); ball(0.05, (-0.38, -0.02, 0.92), st, (1.2, 0.1, 0.9))
    for a, b in (((-0.42, 0.78), (-0.39, 0.90)), ((-0.66, 0.70), (-0.67, 0.50)), ((-0.60, 0.70), (-0.59, 0.50)), ((-0.47, 0.70), (-0.46, 0.50)), ((-0.42, 0.70), (-0.40, 0.50)), ((-0.39, 0.95), (-0.46, 1.10)), ((-0.37, 0.95), (-0.31, 1.10))): tube([(a[0], -0.022, a[1]), ((a[0] + b[0]) / 2, -0.022, (a[1] + b[1]) / 2), (b[0], -0.022, b[1])], 0.014, st)

def photoalbum():
    k = m("cov", (0.12, 0.07, 0.04), 0, 0.7, 0.35, 12, 0.3); box("p", (0.86, 0.72, 0.12), (0, 0, 0.08), PAPER(), 0.006)
    for z in (0.01, 0.15): box("c", (0.94, 0.78, 0.022), (0, 0, z), k, 0.015)
    box("s", (0.04, 0.78, 0.16), (-0.46, 0, 0.08), k, 0.015); box("fr", (0.46, 0.36, 0.006), (0.04, 0.02, 0.164), cream(), 0.003); box("ph", (0.40, 0.30, 0.004), (0.04, 0.02, 0.168), m("sep", (0.26, 0.18, 0.10), 0, 0.5, 0.3, 6), 0); d = ink((0.05, 0.03, 0.015))
    for x, h in ((-0.05, 0.16), (0.05, 0.19), (0.13, 0.11)): plate([(-0.035, 0), (0.035, 0), (0.028, h * 0.6), (-0.028, h * 0.6)], 0.002, d, (x, -0.12, 0.171), bevel=0); cyl("h", 0.024, 0.002, (x, -0.12 + h * 0.75, 0.171), m=d)
    for y in (-0.2, 0.2): cyl("ey", 0.03, 0.03, (-0.38, y, 0.155), m=BRASS(), verts=16)

def brasscompass():
    b = BRASS(); cyl("c", 0.36, 0.14, (0, -0.06, 0.07), m=b, verts=56); ring(0.35, 0.03, b, (0, -0.06, 0.14)); cyl("f", 0.32, 0.01, (0, -0.06, 0.142), m=white(), verts=56)
    for i in range(8): a = i * PI / 4; plate([(0, 0.24 if i % 2 == 0 else 0.15), (0.035, 0.04), (-0.035, 0.04)], 0.002, ink((0.10, 0.07, 0.04)), (0, -0.06, 0.150), (0, 0, a), 0)
    for f, c in ((1, (0.45, 0.02, 0.02)), (-1, (0.05, 0.05, 0.06))): plate([(-0.03, 0), (0.03, 0), (0, f * 0.28)][::f], 0.006, ink(c), (0, -0.06, 0.160), (0, 0, -0.5), 0)
    cyl("lid", 0.36, 0.04, (0, 0.36, 0.40), (1.15, 0, 0), b, 56); ring(0.06, 0.016, b, (0, -0.48, 0.07)); ball(0.02, (0, -0.06, 0.165), b)

def tinglobe():
    s = m("sea", (0.04, 0.17, 0.27), 0.2, 0.3, 0.15); l = m("land", (0.40, 0.32, 0.12), 0.1, 0.45, 0.35, 9); b = BRASS(); ball(0.46, (0, 0, 0.92), s); r = random.Random(12)
    for i in range(26):
        a, h = r.uniform(PI * 1.05, PI * 2.0), r.uniform(-0.85, 0.9); q = math.asin(h) ; p = Vector((math.cos(a) * math.cos(q), math.sin(a) * math.cos(q), h)); w = r.uniform(0.08, 0.17); o = ball(w, tuple(Vector((0, 0, 0.92)) + p * 0.452), l, (1.2, 0.8, 0.12)); o.rotation_euler = p.to_track_quat("Z", "Y").to_euler()
    ring(0.462, 0.006, b, (0, 0, 0.92)); tube([(0.50 * math.sin(t), 0, 0.92 + 0.50 * math.cos(t)) for t in [0.35 + i * 0.29 for i in range(11)]], 0.022, b); cyl("po", 0.03, 0.34, (0, 0, 0.27), m=b); lathe([(0.32, 0), (0.33, 0.04), (0.16, 0.09), (0.05, 0.15)], WOOD())

def prayerbook():
    k = m("lea", (0.025, 0.02, 0.022), 0, 0.5, 0.4, 14, 0.35); g = GOLD(); box("p", (0.62, 0.88, 0.20), (0.01, 0, 0.12), g, 0.01)
    for z in (0.01, 0.23): box("c", (0.68, 0.95, 0.03), (0, 0, z), k, 0.02)
    box("s", (0.05, 0.95, 0.24), (-0.33, 0, 0.12), k, 0.02); box("c1", (0.05, 0.42, 0.006), (0.02, 0.06, 0.248), g, 0.002); box("c2", (0.26, 0.05, 0.006), (0.02, 0.13, 0.248), g, 0.002); box("rb", (0.05, 0.30, 0.006), (0.10, -0.55, 0.05), ink((0.40, 0.02, 0.02)), 0, (0.2, 0, 0.1))
    for y in (-0.25, 0.25): box("cl", (0.10, 0.07, 0.25), (0.33, y, 0.12), g, 0.01)

def incense():
    b = m("cop", (0.50, 0.26, 0.09), 1, 0.32, 0.4, 8); lathe([(0.16, 0), (0.17, 0.03), (0.08, 0.09), (0.26, 0.20), (0.31, 0.34), (0.29, 0.44)], b); lathe([(0.30, 0.44), (0.27, 0.54), (0.15, 0.66), (0.06, 0.72), (0.08, 0.78), (0.02, 0.86)], b)
    for i in range(10): a = i * PI / 5; cyl("h", 0.032, 0.03, (0.225 * math.cos(a), 0.225 * math.sin(a), 0.585), (0, 0.75, a), BLACK(), 12)
    for i in range(3):
        a = i * 2 * PI / 3 - 0.5
        for j in range(12): t = j / 11; r_ = 0.30 * (1 - t) + 0.03 * t; ring(0.026, 0.008, b, (r_ * math.cos(a), r_ * math.sin(a), 0.45 + t * 0.80), (0, 0 if j % 2 else PI / 2, a))
    ring(0.06, 0.016, b, (0, 0, 1.30), UP)

# --- for people who sit in offices with the blinds down ------------------------------------------------------------
def surveymap():
    p = m("map", (0.62, 0.58, 0.40), 0, 0.85, 0.12, 5); r = random.Random(8); g, w, c = ink((0.20, 0.30, 0.12)), ink((0.12, 0.28, 0.42)), ink((0.40, 0.16, 0.05))
    for i in range(4): box("f", (0.27, 0.94, 0.012), (-0.39 + i * 0.262, 0, 0.05), p, 0, (0, 0.22 if i % 2 else -0.22, 0))
    z = lambda x: 0.062
    for i in range(7): x, y = r.uniform(-0.4, 0.4), r.uniform(-0.35, 0.35); [ring(q, 0.0035, c, (x, y, 0.075)) for q in (0.05, 0.085, 0.12)]
    tube([(-0.5, 0.2, 0.082), (-0.2, 0.1, 0.082), (0.05, 0.22, 0.082), (0.2, -0.05, 0.082), (0.5, -0.12, 0.082)], 0.012, w); tube([(-0.45, -0.38, 0.082), (-0.1, -0.2, 0.082), (0.1, 0.0, 0.082), (0.3, 0.42, 0.082)], 0.007, ink((0.45, 0.05, 0.03)))
    for a in (0.78, -0.78): box("x", (0.16, 0.022, 0.008), (0.24, -0.26, 0.085), ink((0.5, 0.02, 0.02)), 0, (0, 0, a))

def sealedorders():
    e = m("env", (0.52, 0.40, 0.22), 0, 0.85, 0.14); box("e", (1.0, 0.70, 0.04), (0, 0, 0.02), e, 0.006); plate([(-0.50, 0.35), (0.50, 0.35), (0.0, -0.08)], 0.008, e, (0, 0, 0.044), bevel=0.003); w = m("wax", (0.36, 0.015, 0.015), 0, 0.3, 0.2); ball(0.12, (0, -0.06, 0.05), w, (1, 0.95, 0.25)); ring(0.075, 0.012, w, (0, -0.06, 0.077)); txt("R", 0.09, (0, -0.06, 0.078), k=w, deep=0.004)
    txt("MOST SECRET", 0.10, (0, -0.25, 0.042), (0, 0, 0.05), ink((0.45, 0.02, 0.02)), 0.0005)
    for s in (-1, 1): box("st", (0.02, 0.70, 0.046), (s * 0.36, 0, 0.024), ink((0.3, 0.03, 0.03)), 0)

def microfilm():
    s = m("can", (0.34, 0.35, 0.36), 1, 0.36, 0.2); cyl("c", 0.32, 0.22, (-0.12, 0.10, 0.11), m=s, verts=56); ring(0.32, 0.018, s, (-0.12, 0.10, 0.14)); cyl("l", 0.22, 0.005, (-0.12, 0.10, 0.223), m=PAPER(), verts=40); txt("PLATE 9", 0.09, (-0.12, 0.12, 0.227), deep=0.0005); f = mat("film", (0.02, 0.012, 0.008), 0.2, 0.15); w = mat("fw", (0.38, 0.30, 0.20), 0, 0.4)
    for i in range(9): x, y, a = 0.05 + i * 0.065, -0.30 + 0.05 * math.sin(i * 0.9), 0.25 * math.cos(i * 0.9); box("f", (0.075, 0.17, 0.005), (x, y, 0.02 + 0.03 * abs(math.sin(i * 0.7))), f, 0, (0, 0, a)); box("w", (0.045, 0.08, 0.006), (x, y, 0.021 + 0.03 * abs(math.sin(i * 0.7))), w, 0, (0, 0, a))

def rubberstamp():
    w = WOOD(); lathe([(0.09, 0.14), (0.06, 0.24), (0.05, 0.36), (0.10, 0.48), (0.13, 0.60), (0.10, 0.70), (0.02, 0.73)], w, (-0.12, 0.08, 0)); box("b", (0.46, 0.32, 0.10), (-0.12, 0.08, 0.09), w, 0.02); box("r", (0.44, 0.30, 0.04), (-0.12, 0.08, 0.02), m("rub", (0.35, 0.04, 0.03), 0, 0.7), 0.004)
    box("t", (0.52, 0.38, 0.06), (0.22, -0.32, 0.03), m("tin", (0.05, 0.055, 0.06), 0.6, 0.4, 0.3), 0.02, (0, 0, 0.2)); box("pd", (0.44, 0.30, 0.02), (0.22, -0.32, 0.062), m("pad", (0.12, 0.02, 0.10), 0, 0.9, 0.3, 30), 0.01, (0, 0, 0.2))

# --- to eat and drink ------------------------------------------------------------------------------------------------
def sardines():
    s = STEEL(); o = m("lab", (0.03, 0.16, 0.36), 0.3, 0.4, 0.12); box("b", (0.92, 0.60, 0.17), (0, 0, 0.09), o, 0.07); box("r", (0.94, 0.62, 0.03), (0, 0, 0.18), s, 0.012); box("t", (0.84, 0.52, 0.02), (0, 0, 0.188), m("top", (0.62, 0.42, 0.06), 0.4, 0.4, 0.1), 0.04)
    ring(0.055, 0.012, s, (0.36, 0, 0.208)); f = ink((0.05, 0.12, 0.26))
    for y in (0.10, -0.10): plate([(-0.30, 0), (-0.22, 0.05), (0.0, 0.06), (0.14, 0.01), (0.22, 0.05), (0.22, -0.05), (0.14, -0.01), (0.0, -0.06), (-0.22, -0.05)], 0.006, f, (-0.02, y, 0.201), bevel=0)

def oatbar():
    k = m("wrap", (0.10, 0.28, 0.08), 0.3, 0.35, 0.2, 8, 0.3); box("b", (1.0, 0.36, 0.15), (0, 0, 0.085), k, 0.06)
    for s in (-1, 1): box("c", (0.10, 0.40, 0.015), (s * 0.53, 0, 0.08), k, 0)
    box("st", (0.60, 0.365, 0.153), (0, 0, 0.085), m("lab", (0.68, 0.56, 0.30), 0, 0.5, 0.08), 0.06); txt("OATS", 0.18, (0, 0.02, 0.164), k=ink((0.25, 0.10, 0.02))); txt("AND HONEY", 0.055, (0, -0.10, 0.164))

def juicecarton():
    k = m("ct", (0.62, 0.30, 0.03), 0, 0.5, 0.1); box("b", (0.44, 0.34, 0.76), (0, 0, 0.38), k, 0.008); w = m("wh", (0.72, 0.70, 0.62), 0, 0.5, 0.05); box("l", (0.445, 0.345, 0.26), (0, 0, 0.40), w, 0.008); txt("APPLE", 0.115, (0, -0.176, 0.44), UP, ink((0.35, 0.05, 0.02))); txt("JUICE", 0.08, (0, -0.176, 0.33), UP)
    cyl("st", 0.020, 0.30, (0.10, 0, 0.88), (0, 0.15, 0), w, 14); tube([(0.12, 0, 1.02), (0.15, 0, 1.08), (0.24, 0, 1.12)], 0.020, w); ball(0.09, (-0.10, -0.165, 0.16), ink((0.40, 0.05, 0.02)), (1, 0.1, 0.95))

def beer():
    g = glass("brn", (0.13, 0.05, 0.012)); lathe([(0.17, 0), (0.185, 0.03), (0.185, 0.58), (0.15, 0.74), (0.075, 0.90), (0.068, 1.12), (0.082, 1.13), (0.082, 1.16)], g); cyl("c", 0.085, 0.05, (0, 0, 1.17), m=GOLD(), verts=21); cyl("l", 0.188, 0.32, (0, 0, 0.34), m=PAPER(), verts=48); cyl("nl", 0.086, 0.10, (0, 0, 0.96), m=PAPER())
    txt("STAG", 0.095, (0, -0.19, 0.39), UP, ink((0.35, 0.03, 0.02))); txt("BROWN ALE", 0.045, (0, -0.19, 0.27), UP)

def gherkins():
    g = glass("jar", (0.20, 0.28, 0.06)); lathe([(0.25, 0), (0.29, 0.03), (0.29, 0.56), (0.24, 0.64), (0.24, 0.68)], g); cyl("c", 0.265, 0.12, (0, 0, 0.72), m=m("lid", (0.42, 0.03, 0.02), 0.4, 0.35, 0.15), verts=40); k = m("gh", (0.12, 0.20, 0.03), 0, 0.35, 0.45, 14, 0.5)
    for i in range(7): a = PI + 0.25 + i * 0.44; ball(0.062, (0.25 * math.cos(a), 0.25 * math.sin(a), 0.46 + 0.02 * (i % 2)), k, (0.8, 0.8, 1.8)); ball(0.058, (0.25 * math.cos(a + 0.2), 0.25 * math.sin(a + 0.2), 0.14), k, (0.8, 0.8, 1.9))
    cyl("l", 0.294, 0.19, (0, 0, 0.30), m=PAPER(), verts=48); txt("GHERKINS", 0.082, (0, -0.297, 0.30), UP, ink((0.05, 0.14, 0.03)))

def rationpack():
    k = m("poly", (0.17, 0.16, 0.09), 0, 0.5, 0.25, 8, 0.4); box("b", (1.35, 0.78, 0.30), (0, 0, 0.16), k, 0.12)
    for s in (-1, 1): box("c", (0.10, 0.80, 0.02), (s * 0.71, 0, 0.14), k, 0.004)
    d = ink(); txt("RATION, ONE DAY", 0.105, (0, 0.18, 0.312), k=d); txt("GARRISON ISSUE", 0.075, (0, 0.03, 0.312), k=d); txt("MENU 4: STEW", 0.075, (0, -0.10, 0.312), k=d); box("ln", (0.9, 0.012, 0.003), (0, -0.19, 0.312), d, 0)

# --- and the rest ---------------------------------------------------------------------------------------------------------
def fishingreel():
    s = SILVER(); k = m("rk", (0.02, 0.05, 0.06), 0.2, 0.35, 0.2)
    for x in (-0.20, 0.20): cyl("p", 0.36, 0.06, (x, 0, 0.42), (0, PI / 2, 0), k, 48); ring(0.36, 0.022, s, (x, 0, 0.42), (0, PI / 2, 0))
    cyl("ln", 0.26, 0.34, (0, 0, 0.42), (0, PI / 2, 0), m("line", (0.40, 0.44, 0.34), 0, 0.35, 0.2, 40, 0.5), 40); box("ft", (0.12, 0.66, 0.04), (0, 0.0, 0.03), s, 0.01); box("ft2", (0.10, 0.14, 0.12), (0, 0, 0.08), s, 0.02)
    box("cr", (0.03, 0.40, 0.06), (0.30, 0, 0.42), s, 0.01, (0.5, 0, 0))
    for f in (-1, 1): cyl("kn", 0.05, 0.13, (0.38, f * 0.175, 0.42 + f * 0.096), (0, PI / 2, 0), WOOD(), 20)

def messtin():
    a = m("al", (0.34, 0.345, 0.35), 1, 0.45, 0.35, 8, 0.25); lathe([(0.34, 0), (0.38, 0.04), (0.39, 0.34), (0.41, 0.35)], a, sides=64).scale = (1.25, 0.8, 1); lathe([(0.40, 0.34), (0.40, 0.42), (0.36, 0.45), (0.01, 0.45)], a, sides=64).scale = (1.25, 0.8, 1)
    tube([(-0.40, -0.10, 0.20), (-0.62, -0.30, 0.18), (0.0, -0.46, 0.17), (0.62, -0.30, 0.18), (0.40, -0.10, 0.20)], 0.018, STEEL()); txt("H.M.", 0.13, (0, 0, 0.452), k=DARK())

def bootpolish():
    k = m("tin", (0.03, 0.03, 0.032), 0.4, 0.35, 0.25); cyl("b", 0.38, 0.17, (0, 0, 0.085), m=k, verts=56); cyl("l", 0.395, 0.11, (0, 0, 0.17), m=k, verts=56); cyl("t", 0.33, 0.006, (0, 0, 0.227), m=m("red", (0.36, 0.03, 0.02), 0.2, 0.4, 0.15), verts=56); ring(0.33, 0.008, GOLD(), (0, 0, 0.229)); txt("BLACK", 0.15, (0, 0.05, 0.231), k=cream()); txt("BOOT POLISH", 0.065, (0, -0.10, 0.231), k=cream()); box("kn", (0.16, 0.05, 0.05), (0.40, -0.05, 0.15), STEEL(), 0.012)

def raillamp():
    k = m("bl", (0.022, 0.023, 0.026), 0.4, 0.45, 0.35); box("b", (0.62, 0.62, 0.72), (0, 0, 0.42), k, 0.03); box("ft", (0.70, 0.70, 0.08), (0, 0, 0.04), k, 0.02); lathe([(0.30, 0.78), (0.20, 0.92), (0.14, 0.94), (0.14, 1.04), (0.19, 1.05), (0.19, 1.09), (0.02, 1.13)], k); cyl("r", 0.24, 0.08, (0, -0.33, 0.45), UP, BRASS(), 48)
    ball(0.20, (0, -0.35, 0.45), mat("red", (0.42, 0.008, 0.006), 0.1, 0.06), (1, 0.35, 1)); ring(0.215, 0.018, bpy.data.materials["brass"], (0, -0.375, 0.45), UP); tube([(-0.26, 0, 0.84), (-0.30, 0, 1.20), (0, 0, 1.38), (0.30, 0, 1.20), (0.26, 0, 0.84)], 0.022, STEEL())

def twine():
    k = m("jute", (0.42, 0.29, 0.14), 0, 0.95, 0.35, 30, 0.7); ball(0.34, (0, 0, 0.34), k)
    r = random.Random(2)
    for i in range(34): ring(0.345, 0.014, k, (0, 0, 0.34), (r.uniform(0, PI), r.uniform(0, PI), r.uniform(0, PI)))
    tube([(0.20, -0.26, 0.10), (0.36, -0.40, 0.02), (0.16, -0.52, 0.02), (-0.16, -0.44, 0.02), (-0.38, -0.52, 0.02)], 0.015, k)

TQ, TOP, FR = dict(view="tq"), dict(view="top"), dict(view="front")
def turned(v, a): return dict(v, turn=a)
KEYV = dict(view="top", turn=-38, light=1.25)
C = {
    "FlatPines": ((0.05, 0.17, 0.07), "round", 1, "tag", "PW"), "FlatCinder": ((0.10, 0.05, 0.03), "square", 2, "tag", "CB"), "FlatOrrin": ((0.32, 0.30, 0.24), "trefoil", 3, "tag", "SO"),
    "FlatMerrow": ((0.50, 0.30, 0.14), "round", 4, "ball", None), "FlatVarn": ((0.42, 0.27, 0.02), "square", 5, "tag", "VH"), "FlatMarches": ((0.12, 0.13, 0.06), "square", 6, "tag", "FA"),
    "FlatFen": ((0.04, 0.16, 0.14), "round", 7, "tag", "SM"), "FlatWells": ((0.30, 0.08, 0.16), "trefoil", 8, "ribbon", None), "FlatBarrows": ((0.16, 0.13, 0.11), "old", 9, "tag", "BG"),
    "FlatHarrock": ((0.45, 0.38, 0.27), "round", 10, "wood", None), "FlatWeald": ((0.20, 0.10, 0.04), "old", 11, "wood", None), "FlatGrey": ((0.55, 0.50, 0.40), "square", 12, "tag", "GR"),
}
GOODS = [
    ("oldcoins", (1, 1), coins, TQ), ("locket", (1, 1), locket, TOP), ("ringbox", (1, 1), ringbox, TQ), ("pocketwatch", (1, 1), pocketwatch, TOP), ("medal", (1, 1), medal, TOP), ("silvercup", (1, 2), silvercup, FR),
    ("candlestick", (1, 2), candlestick, FR), ("brassstag", (1, 2), brassstag, FR), ("paintedsaint", (2, 2), paintedsaint, FR), ("stampalbum", (2, 1), stampalbum, TQ), ("musicbox", (2, 1), musicbox, TQ), ("goldbar", (1, 1), goldbar, TQ),
    ("oldwhisky", (1, 2), oldwhisky, FR), ("cigarettes", (1, 1), cigarettes, TQ), ("lighter", (1, 1), lighter, FR), ("handphone", (1, 1), handphone, turned(TQ, 20)), ("laptopcomputer", (2, 2), laptop, TQ), ("harddrive", (1, 1), harddrive, TQ),
    ("graphicscard", (2, 1), graphicscard, TQ), ("handradio", (1, 2), handradio, FR), ("copperwire", (1, 1), copperwire, TQ), ("lightbulbs", (1, 1), lightbulbs, FR), ("sparkplugs", (1, 1), sparkplugs, FR), ("carbattery", (2, 2), carbattery, TQ),
    ("powercell", (1, 2), powercell, FR), ("multimeter", (1, 1), multimeter, TOP), ("geigercounter", (1, 2), geigercounter, FR), ("guidanceunit", (2, 1), guidanceunit, TQ), ("codebook", (1, 1), codebook, TQ), ("fielddiary", (1, 1), fielddiary, TQ), ("samplecase", (2, 1), samplecase, TQ),
    ("ducttape", (1, 1), ducttape, TQ), ("nails", (1, 1), nails, TQ), ("screws", (1, 1), screws, TQ), ("hammer", (1, 2), hammer, FR), ("screwdriver", (1, 1), screwdriver, turned(TOP, 45)), ("spanner", (1, 2), spanner, FR), ("pliers", (1, 1), pliers, FR), ("handdrill", (2, 2), handdrill, FR),
    ("rope", (2, 1), rope, TQ), ("painttin", (1, 1), painttin, TQ), ("canvas", (2, 1), canvas, TQ), ("gascylinder", (2, 2), gascylinder, FR), ("waterfilter", (1, 2), waterfilter, FR), ("seedpacket", (1, 1), seedpacket, FR), ("fertiliser", (2, 2), fertiliser, FR), ("soap", (1, 1), soap, TQ), ("matches", (1, 1), matches, TQ), ("toiletroll", (2, 2), toiletroll, TQ),
    ("chocolate", (1, 1), chocolate, turned(TQ, 15)), ("peaches", (1, 1), tin((0.60, 0.50, 0.34), (0.55, 0.20, 0.03), "PEACHES", sub="IN SYRUP"), FR), ("jerky", (1, 1), jerky, TQ), ("honey", (1, 1), honey, FR), ("lemonade", (1, 1), lemonade, FR),
    ("coffeetin", (1, 1), tin((0.10, 0.04, 0.02), (0.30, 0.04, 0.03), "COFFEE", 0.32, 0.72, "250 g", (0.30, 0.20, 0.08)), FR), ("milktin", (1, 1), tin((0.66, 0.66, 0.62), (0.03, 0.12, 0.34), "MILK", 0.30, 0.56, "SWEET"), FR), ("potatoes", (1, 1), potatoes, TQ), ("cabbage", (1, 1), cabbage, TQ), ("beetroot", (1, 1), beetroot, FR),
    ("officekey", (1, 1), key("brass", (0.60, 0.55, 0.42), "round", 21, "tag", word="OFF"), KEYV), ("wardkey", (1, 1), key("silver", (0.02, 0.28, 0.12), "round", 22, "tag", word="+"), KEYV), ("schoolkey", (1, 1), key("iron", (0.30, 0.16, 0.06), "old", 23, "wood"), KEYV),
    ("cellkey", (1, 1), key("iron", (0.03, 0.08, 0.26), "old", 24, "tag", word="CELL"), KEYV), ("barrackskey", (1, 1), key("steel", (0.10, 0.12, 0.05), "square", 25, "tag", word="B 7"), KEYV), ("hotelkey", (1, 1), key("brass", (0.60, 0.36, 0.10), "trefoil", 26, "ball"), KEYV),
] + [(k.lower(), (1, 1), key("brass" if v[2] % 3 == 0 else "iron" if v[1] == "old" else "steel", v[0], v[1], v[2], v[3], word=v[4]), KEYV) for k, v in C.items()] + [
    (k, (1, 1), key(metal, col, shape, 40 + i, "ribbon", True), KEYV) for i, (k, metal, shape, col) in enumerate([
        ("markedpines", "steel", "round", (0.05, 0.16, 0.07)), ("markedcinder", "iron", "round", (0.50, 0.16, 0.02)), ("markedorrin", "silver", "round", (0.60, 0.56, 0.44)), ("markedmerrow", "brass", "round", (0.02, 0.14, 0.34)),
        ("markedvarn", "steel", "square", (0.55, 0.36, 0.02)), ("markedmarches", "gold", "square", (0.10, 0.12, 0.05)), ("markedfen", "iron", "square", (0.03, 0.22, 0.18)), ("markedwells", "silver", "square", (0.38, 0.08, 0.20)),
        ("markedbarrows", "brass", "square", (0.14, 0.11, 0.09)), ("markedharrock", "silver", "round", (0.32, 0.42, 0.50)), ("markedweald", "iron", "round", (0.40, 0.02, 0.02)), ("markedgrey", "gold", "round", (0.55, 0.42, 0.16))])
] + [("keycase", (1, 1), keycase, TQ), ("ammocase", (2, 2), ammocase, TQ), ("medcase", (2, 2), medcase, TQ), ("weaponcase", (5, 2), weaponcase, FR), ("strongbox", (2, 2), strongbox, TQ)] + [
    (k, (1, 1), pen(c, w), turned(FR, 0)) for k, c, w in (("courserpen", (0.50, 0.20, 0.02), "CR"), ("oxpen", (0.34, 0.03, 0.03), "OX"), ("clotpen", (0.42, 0.34, 0.04), "CL"), ("hawkpen", (0.03, 0.16, 0.40), "HK"), ("mendpen", (0.04, 0.26, 0.09), "MD"))
] + [("fieldglasses", (2, 1), fieldglasses, TQ), ("tripmine", (1, 1), tripmine, FR)]

GOODS += [
    ("bolts", (1, 1), bolts, TQ), ("steelpipe", (3, 1), steelpipe, turned(TQ, -12)), ("planks", (3, 1), planks, turned(TQ, -10)), ("superglue", (1, 1), superglue, FR), ("cement", (2, 2), cement, FR), ("hose", (2, 1), hose, TQ), ("weldingrods", (2, 1), weldingrods, TQ),
    ("powercord", (1, 1), powercord, TQ), ("relay", (1, 1), relay, TQ), ("capacitors", (1, 1), capacitors, TQ), ("fuses", (1, 1), fuses, TQ), ("solarpanel", (2, 2), solarpanel, dict(view="top", turn=0)), ("electricmotor", (2, 1), electricmotor, TQ), ("powersupply", (2, 2), powersupply, TQ),
    ("processor", (1, 1), processor, TQ), ("memorysticks", (1, 1), memorysticks, TOP), ("coolingfan", (1, 1), coolingfan, TQ), ("flashdrive", (1, 1), flashdrive, turned(TOP, -35)), ("oldcamera", (1, 1), oldcamera, FR), ("gamepad", (1, 1), gamepad, turned(TQ, 15)), ("radiovalve", (1, 1), radiovalve, FR),
    ("militarycable", (2, 1), militarycable, TQ), ("satphone", (1, 2), satphone, FR), ("thermalcore", (1, 1), thermalcore, TQ),
    ("tapemeasure", (1, 1), tapemeasure, FR), ("ratchetset", (2, 1), ratchetset, TQ), ("hacksaw", (2, 1), hacksaw, FR), ("pipewrench", (3, 1), pipewrench, TOP), ("boltcutters", (3, 1), boltcutters, TOP), ("solderingiron", (1, 1), solderingiron, TQ), ("whetstone", (1, 1), whetstone, TQ), ("fileset", (1, 2), fileset, FR), ("gunoil", (1, 1), gunoil, FR), ("cleaningkit", (1, 1), cleaningkit, TQ),
    ("airfilter", (2, 2), airfilter, TQ), ("filtercartridge", (1, 1), filtercartridge, TQ), ("motoroil", (1, 2), motoroil, FR), ("lampoil", (1, 2), lampoil, FR), ("gunpowder", (1, 1), gunpowder, FR),
    ("syringes", (1, 1), syringes, TOP), ("surgicalspirit", (1, 1), bottle((0.10, 0.20, 0.34), "SPIRIT", "SURGICAL", (0.03, 0.03, 0.035)), FR), ("peroxide", (1, 1), bottle((0.16, 0.07, 0.015), "PEROXIDE", "KEEP DARK", (0.66, 0.66, 0.62), 0.25, 0.60), FR), ("testtubes", (1, 1), testtubes, FR), ("antibiotics", (1, 1), antibiotics, FR), ("salinebottle", (1, 1), salinebottle, FR), ("reagent", (1, 1), reagent, FR),
    ("microscope", (2, 2), microscope, FR), ("stethoscope", (1, 1), stethoscope, TOP), ("thermometer", (1, 1), thermometer, TOP), ("rubbergloves", (1, 1), rubbergloves, TQ), ("defibrillator", (2, 2), defibrillator, TQ), ("xrayplates", (2, 1), xrayplates, TOP),
    ("towel", (1, 1), towel, TQ), ("bleach", (1, 2), bleach, FR), ("washingpowder", (1, 2), washingpowder, FR), ("toothpaste", (1, 1), toothpaste, FR), ("razor", (1, 1), razor, TOP), ("scissors", (1, 1), scissors, turned(TOP, -30)), ("alarmclock", (1, 1), alarmclock, FR), ("sugar", (1, 1), packet_of((0.50, 0.50, 0.55), "SUGAR", "WHITE  1 kg", paper=True), FR), ("teabox", (1, 1), teabox, FR), ("salt", (1, 1), salt, FR),
    ("writingpaper", (1, 1), writingpaper, TQ), ("paperback", (1, 1), paperback, turned(TQ, 20)), ("teapot", (1, 1), teapot, FR),
    ("chinacat", (1, 1), chinacat, FR), ("playingcards", (1, 1), playingcards, TOP), ("chessset", (2, 2), chessset, TQ), ("vinylrecord", (2, 2), vinylrecord, TOP), ("silverspoons", (1, 1), silverspoons, TQ), ("pearlnecklace", (1, 1), pearlnecklace, TOP), ("brooch", (1, 1), brooch, TOP), ("scent", (1, 1), scent, FR), ("enamelegg", (1, 1), enamelegg, FR), ("oilpainting", (3, 2), oilpainting, FR),
    ("photoalbum", (1, 1), photoalbum, TQ), ("brasscompass", (1, 1), brasscompass, TQ), ("tinglobe", (1, 1), tinglobe, FR), ("prayerbook", (1, 1), prayerbook, turned(TQ, 15)), ("incense", (1, 1), incense, FR),
    ("surveymap", (1, 1), surveymap, TQ), ("sealedorders", (1, 1), sealedorders, TOP), ("microfilm", (1, 1), microfilm, TQ), ("rubberstamp", (1, 1), rubberstamp, TQ),
    ("sardines", (1, 1), sardines, TQ), ("souptin", (1, 1), tin((0.44, 0.03, 0.02), (0.66, 0.60, 0.46), "SOUP", 0.28, 0.72, "TOMATO"), FR), ("oatbar", (1, 1), oatbar, TQ), ("juicecarton", (1, 1), juicecarton, FR), ("beer", (1, 2), beer, FR), ("gherkins", (1, 1), gherkins, FR), ("rationpack", (2, 1), rationpack, TQ), ("energydrink", (1, 1), tin((0.05, 0.05, 0.06), (0.02, 0.42, 0.30), "WAKE", 0.21, 0.78, "UP"), FR),
    ("fishingreel", (1, 1), fishingreel, FR), ("messtin", (1, 1), messtin, TQ), ("bootpolish", (1, 1), bootpolish, TQ), ("raillamp", (1, 2), raillamp, FR), ("twine", (1, 1), twine, FR),
]

# (And what's in src/finds.rs and src/makings.rs.)
exec(compile(open(os.path.join(HERE, "goods_more.py")).read(), "goods_more.py", "exec"))
exec(compile(open(os.path.join(HERE, "goods_makings.py")).read(), "goods_makings.py", "exec"))

os.makedirs(OUT, exist_ok=True)
for item_id, cells, src_, opts in GOODS:
    if ONLY and item_id not in ONLY:
        continue
    try:
        render(item_id, cells, src_, dict({"light": 1.2}, **opts))
    except Exception as e:
        import traceback
        traceback.print_exc()
        print("ICONFAIL", item_id, e)
