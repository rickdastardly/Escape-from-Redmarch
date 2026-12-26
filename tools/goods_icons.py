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
