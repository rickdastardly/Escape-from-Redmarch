"""The bench tools/build_west.py makes guns on: solid shapes in the game's own directions (x right,
y up, z back, metres), cut and bevelled in Blender, then their finish worked out and baked: worn at
the edges, dirty in the corners, fine grit everywhere else. Nothing here is anybody else's model.
"""
import math
import os

import bmesh
import bpy
import numpy as np
from mathutils import Matrix, Vector


def clear():
    bpy.ops.wm.read_factory_settings(use_empty=True)


def _b(p):
    """The game's directions to Blender's."""
    return Vector((p[0], -p[2], p[1]))


def _obj(bm, name, mat, bevel=0.0, seg=2, limit=30):
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-6)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    me = bpy.data.meshes.new(name)
    bm.to_mesh(me)
    bm.free()
    o = bpy.data.objects.new(name, me)
    bpy.context.collection.objects.link(o)
    o["finish"], o["bevel"], o["seg"], o["limit"] = mat, bevel, seg, limit
    return o


def slab(name, mat, profile, x0, x1, bevel=0.0006, seg=2):
    """A side view (`z, y` points, in order) as thick as `x0` to `x1`."""
    bm = bmesh.new()
    a = [bm.verts.new(_b((x0, y, z))) for z, y in profile]
    c = [bm.verts.new(_b((x1, y, z))) for z, y in profile]
    n = len(profile)
    bm.faces.new(a)
    bm.faces.new(c[::-1])
    for i in range(n):
        bm.faces.new((a[i], a[(i + 1) % n], c[(i + 1) % n], c[i]))
    return _obj(bm, name, mat, bevel, seg)


def box(name, mat, lo, hi, bevel=0.0006, seg=2):
    (x0, y0, z0), (x1, y1, z1) = lo, hi
    return slab(name, mat, [(z0, y0), (z0, y1), (z1, y1), (z1, y0)], x0, x1, bevel, seg)


def loft(name, mat, rings, bevel=0.0, seg=2, cap=True, limit=30):
    """Skin over rings of the same number of points."""
    bm = bmesh.new()
    vs = [[bm.verts.new(_b(p)) for p in r] for r in rings]
    n = len(vs[0])
    for r, s in zip(vs, vs[1:]):
        for i in range(n):
            bm.faces.new((r[i], r[(i + 1) % n], s[(i + 1) % n], s[i]))
    if cap:
        bm.faces.new(vs[0][::-1])
        bm.faces.new(vs[-1])
    return _obj(bm, name, mat, bevel, seg, limit)


def round_z(name, mat, outline, at=(0, 0), n=32, squash=(1, 1), bevel=0.0, start=0.0, limit=30):
    """Turned about a line along z through `at` (x, y): the outline is `z, radius` points. Give the
    first and last points the same radius twice over for a tube with a hole down it (close=...)."""
    rings = [[(at[0] + r * squash[0] * math.cos(start + 2 * math.pi * i / n), at[1] + r * squash[1] * math.sin(start + 2 * math.pi * i / n), z) for i in range(n)] for z, r in outline]
    return loft(name, mat, rings, bevel, limit=limit)


def pipe_z(name, mat, z0, z1, r, hole, at=(0, 0), n=32, bevel=0.0004):
    """A tube along z, open right through."""
    bm = bmesh.new()
    prof = [(z0, r), (z1, r), (z1, hole), (z0, hole)]
    vs = [[bm.verts.new(_b((at[0] + q * math.cos(2 * math.pi * i / n), at[1] + q * math.sin(2 * math.pi * i / n), z))) for i in range(n)] for z, q in prof]
    for k in range(4):
        a, c = vs[k], vs[(k + 1) % 4]
        for i in range(n):
            bm.faces.new((a[i], a[(i + 1) % n], c[(i + 1) % n], c[i]))
    return _obj(bm, name, mat, bevel)


def pin(name, mat, x0, x1, y, z, r, n=20, bevel=0.0003):
    """A round bar across the gun."""
    ring = lambda x: [(x, y + r * math.cos(2 * math.pi * i / n), z + r * math.sin(2 * math.pi * i / n)) for i in range(n)]
    return loft(name, mat, [ring(x0), ring(x1)], bevel)


def rod(name, mat, points, r, n=12):
    """A bent wire or tube through these points."""
    pts = [Vector(p) for p in points]
    rings = []
    side = None
    for i, p in enumerate(pts):
        d = (pts[min(i + 1, len(pts) - 1)] - pts[max(i - 1, 0)]).normalized()
        if side is None:
            side = d.cross(Vector((0, 1, 0)) if abs(d.y) < 0.9 else Vector((1, 0, 0))).normalized()
        side = (side - d * side.dot(d)).normalized()
        up = d.cross(side)
        rings.append([tuple(p + side * r * math.cos(2 * math.pi * k / n) + up * r * math.sin(2 * math.pi * k / n)) for k in range(n)])
    return loft(name, mat, rings)


def bend(points, n=6):
    """Points along a smooth line through these."""
    p = [Vector(points[0])] + [Vector(q) for q in points] + [Vector(points[-1])]
    out = []
    for i in range(1, len(p) - 2):
        for k in range(n):
            t = k / n
            a, b, c, d = p[i - 1], p[i], p[i + 1], p[i + 2]
            out.append(tuple(0.5 * ((2 * b) + (c - a) * t + (2 * a - 5 * b + 4 * c - d) * t * t + (3 * b - a - 3 * c + d) * t ** 3)))
    return out + [tuple(p[-1])]


def turn(o, axis, degrees, about):
    m = Matrix.Translation(_b(about)) @ Matrix.Rotation(math.radians(degrees), 4, _b(axis)) @ Matrix.Translation(-_b(about))
    o.data.transform(m)
    return o


def shift(o, by):
    o.data.transform(Matrix.Translation(_b(by)))
    return o


def twin(o, name=None):
    """The same on the other side."""
    c = o.copy()
    c.data = o.data.copy()
    c.name = name or o.name + "_l"
    c.data.transform(Matrix.Scale(-1, 4, (1, 0, 0)))
    c.data.flip_normals()
    bpy.context.collection.objects.link(c)
    return c


def _apply(o):
    bpy.context.view_layer.objects.active = o
    for m in list(o.modifiers):
        bpy.ops.object.modifier_apply(modifier=m.name)


def cut(o, *tools, keep=False, op="DIFFERENCE"):
    """Take these out of it."""
    for t in tools:
        m = o.modifiers.new("cut", "BOOLEAN")
        m.operation, m.object, m.solver = op, t, "EXACT"
        _apply(o)
        if not keep:
            bpy.data.objects.remove(t)
    return o


def fuse(o, *more):
    return cut(o, *more, op="UNION")


def finish(o):
    """Take the sharp off its edges."""
    if o["bevel"] > 0:
        m = o.modifiers.new("bevel", "BEVEL")
        m.width, m.segments, m.limit_method, m.angle_limit = o["bevel"], int(o["seg"]), "ANGLE", math.radians(o["limit"])
        m.use_clamp_overlap = True
        m.miter_outer = "MITER_ARC"
        _apply(o)
    bm = bmesh.new()
    bm.from_mesh(o.data)
    bmesh.ops.dissolve_degenerate(bm, edges=bm.edges, dist=1e-6)
    bmesh.ops.triangulate(bm, faces=[f for f in bm.faces if len(f.verts) > 4])
    bm.to_mesh(o.data)
    bm.free()
    o.data.use_auto_smooth = True
    o.data.auto_smooth_angle = math.radians(35)
    for p in o.data.polygons:
        p.use_smooth = True


def letters(text, side, x, y, z, tall, mat="mark"):
    """Words stamped into the side of something, `tall` metres high with their middle at y, z: `side` is
    -1 for the left, read from the muzzle back, and 1 for the right."""
    c = bpy.data.curves.new("letters", "FONT")
    c.body, c.size, c.align_x, c.align_y, c.resolution_u, c.space_character = text, 1.0, "CENTER", "CENTER", 1, 1.12
    o = bpy.data.objects.new("letters", c)
    bpy.context.collection.objects.link(o)
    me = bpy.data.meshes.new_from_object(o.evaluated_get(bpy.context.evaluated_depsgraph_get()))
    bpy.data.objects.remove(o)
    ys = [v.co.y for v in me.vertices]
    k, mid = tall / (max(ys) - min(ys)), (max(ys) + min(ys)) / 2
    for v in me.vertices:
        v.co = _b((side * (abs(x) + 0.00013), y + (v.co.y - mid) * k, z - side * v.co.x * k))
    bm = bmesh.new()
    bm.from_mesh(me)
    bpy.data.meshes.remove(me)
    o = _obj(bm, "letters", mat)
    # Outwards, whatever it was before.
    for p in o.data.polygons:
        if p.normal.x * side < 0:
            p.flip()
    return o


def part(name, *objs):
    """These are one part, under this name."""
    for o in objs:
        finish(o)
        me = o.data
        a = me.attributes.new("finish", "FLOAT", "POINT")
        a.data.foreach_set("value", np.full(len(me.vertices), FINISHES.index(o["finish"]) / 16, np.float32))
    bpy.ops.object.select_all(action="DESELECT")
    for o in objs:
        o.select_set(True)
    bpy.context.view_layer.objects.active = objs[0]
    if len(objs) > 1:
        bpy.ops.object.join()
    objs[0].name = objs[0].data.name = name
    return objs[0]


# --- finishes -----------------------------------------------------------------------------------

# Its colour, what shows where that's worn off, how metal and how rough it is, how rough where it's
# worn, and how grainy. Linear.
LOOKS = {
    "phosphate": ((0.030, 0.031, 0.032), (0.21, 0.205, 0.20), 0.9, 0.56, 0.32, 0.5),
    "anodised": ((0.026, 0.027, 0.030), (0.30, 0.30, 0.305), 0.85, 0.50, 0.30, 0.35),
    "blued": ((0.020, 0.022, 0.028), (0.24, 0.23, 0.22), 0.95, 0.33, 0.24, 0.15),
    "bright": ((0.34, 0.335, 0.325), (0.5, 0.49, 0.48), 1.0, 0.30, 0.22, 0.12),
    "polymer": ((0.015, 0.015, 0.016), (0.060, 0.060, 0.061), 0.0, 0.62, 0.42, 1.0),
    "green": ((0.036, 0.044, 0.025), (0.085, 0.096, 0.062), 0.0, 0.64, 0.45, 0.9),
    "tan": ((0.180, 0.130, 0.075), (0.26, 0.20, 0.13), 0.0, 0.62, 0.45, 0.9),
    "paint": ((0.024, 0.026, 0.026), (0.22, 0.215, 0.21), 0.45, 0.58, 0.32, 0.8),
    "walnut": ((0.052, 0.020, 0.0085), (0.12, 0.054, 0.024), 0.0, 0.44, 0.52, 0.2),
    "beech": ((0.185, 0.085, 0.032), (0.29, 0.155, 0.07), 0.0, 0.47, 0.55, 0.2),
    "brass": ((0.55, 0.36, 0.13), (0.66, 0.46, 0.20), 1.0, 0.28, 0.24, 0.1),
    "mark": ((0.20, 0.20, 0.195), (0.20, 0.20, 0.195), 0.35, 0.55, 0.5, 0.1),
    "white": ((0.70, 0.70, 0.66), (0.5, 0.5, 0.5), 0.0, 0.5, 0.5, 0.0),
    "rubber": ((0.016, 0.016, 0.017), (0.035, 0.035, 0.036), 0.0, 0.82, 0.7, 0.8),
    "hole": ((0.002, 0.002, 0.002), (0.002, 0.002, 0.002), 0.0, 0.95, 0.95, 0.0),
}
FINISHES = list(LOOKS)


def _finish_material():
    """One material for the lot: which finish a point has picks its numbers off a strip."""
    m = bpy.data.materials.new("gun")
    m.use_nodes = True
    nt = m.node_tree
    nt.nodes.clear()
    N, L = nt.nodes.new, nt.links.new

    def math_(op, a, b=None, c=None, clamp=False):
        n = N("ShaderNodeMath")
        n.operation, n.use_clamp = op, clamp
        for i, v in enumerate((a, b, c)):
            if v is None:
                continue
            if isinstance(v, (int, float)):
                n.inputs[i].default_value = v
            else:
                L(v, n.inputs[i])
        return n.outputs[0]

    def ramp(x, lo, hi):
        n = N("ShaderNodeMapRange")
        n.interpolation_type = "SMOOTHSTEP"
        L(x, n.inputs[0])
        n.inputs[1].default_value, n.inputs[2].default_value = lo, hi
        return n.outputs[0]

    def noise(scale, detail=4, stretch=(1, 1, 1), rough=0.5):
        c, mp, n = N("ShaderNodeTexCoord"), N("ShaderNodeMapping"), N("ShaderNodeTexNoise")
        mp.inputs["Scale"].default_value = stretch
        n.inputs["Scale"].default_value, n.inputs["Detail"].default_value, n.inputs["Roughness"].default_value = scale, detail, rough
        L(c.outputs["Object"], mp.inputs[0])
        L(mp.outputs[0], n.inputs["Vector"])
        return n.outputs[0]

    w = len(FINISHES)
    strip = {}
    for name, f in (("base", lambda k: k[0]), ("worn", lambda k: k[1]), ("rest", lambda k: (k[2], k[3], k[4])), ("grit", lambda k: (k[5], float(k[0][0] > 0.06 and k[2] == 0.0 and k[5] == 0.2), 0))):
        im = bpy.data.images.new("strip_" + name, w, 1, float_buffer=True, alpha=False)
        im.colorspace_settings.name = "Non-Color"
        im.pixels.foreach_set(np.array([(*f(LOOKS[k]), 1.0) for k in FINISHES], np.float32).ravel())
        im.pack()
        strip[name] = im
    at = N("ShaderNodeAttribute")
    at.attribute_name = "finish"
    u = math_("DIVIDE", math_("ADD", math_("MULTIPLY", at.outputs["Fac"], 16.0), 0.5), float(w))
    uv = N("ShaderNodeCombineXYZ")
    L(u, uv.inputs[0])
    uv.inputs[1].default_value = 0.5
    look = {}
    for name, im in strip.items():
        t = N("ShaderNodeTexImage")
        t.image, t.interpolation, t.extension = im, "Closest", "EXTEND"
        L(uv.outputs[0], t.inputs[0])
        look[name] = t.outputs[0]
    split = lambda c: [s for s in (lambda n: (L(c, n.inputs[0]), n)[1])(N("ShaderNodeSeparateColor")).outputs]
    metal, rough0, rough1 = split(look["rest"])
    grit, isn_wood, _ = split(look["grit"])

    # Worn where an edge sticks out and hands get to it.
    geo, bev = N("ShaderNodeNewGeometry"), N("ShaderNodeBevel")
    bev.samples = 12
    bev.inputs[0].default_value = 0.0014
    dot = N("ShaderNodeVectorMath")
    dot.operation = "DOT_PRODUCT"
    L(bev.outputs[0], dot.inputs[0])
    L(geo.outputs["Normal"], dot.inputs[1])
    edge = ramp(math_("SUBTRACT", 1.0, dot.outputs["Value"]), 0.006, 0.09)
    ao, ao_in = N("ShaderNodeAmbientOcclusion"), N("ShaderNodeAmbientOcclusion")
    ao.samples = ao_in.samples = 24
    ao.inputs["Distance"].default_value = 0.02
    ao_in.inside = True
    ao_in.inputs["Distance"].default_value = 0.004
    # (Edges that go in are dirty, not worn: only count those with nothing round them.)
    open_ = ramp(ao.outputs["AO"], 0.55, 0.9)
    patch = ramp(noise(55, 5), 0.42, 0.62)
    wear = math_("MULTIPLY", math_("MULTIPLY", edge, open_), math_("ADD", 0.25, math_("MULTIPLY", patch, 0.75)))
    # Long fine scratches, and a rub here and there.
    lines = ramp(noise(900, 2, (1.0, 0.03, 1.0)), 0.70, 0.78)
    rub = math_("MULTIPLY", ramp(noise(28, 6), 0.60, 0.80), 0.30)
    wear = math_("MAXIMUM", wear, math_("MULTIPLY", math_("ADD", math_("MULTIPLY", lines, 0.30), rub), open_))
    wear = math_("MINIMUM", wear, 0.92)

    # The wood's grain runs the length of it.
    grain = noise(48, 8, (1.0, 0.055, 1.0), 0.62)
    pores = ramp(noise(900, 3, (1.0, 0.022, 1.0)), 0.56, 0.72)
    figure = math_("ADD", math_("MULTIPLY", math_("SUBTRACT", grain, 0.5), 2.6), 1.0)
    figure = math_("MULTIPLY", figure, math_("SUBTRACT", 1.0, math_("MULTIPLY", pores, 0.45)))
    cloud = math_("ADD", 0.80, math_("MULTIPLY", noise(22, 5), 0.40))
    speck = math_("ADD", 0.86, math_("MULTIPLY", noise(2600, 2), 0.28))
    tone = N("ShaderNodeMix")
    tone.data_type = "FLOAT"
    L(isn_wood, tone.inputs[0])
    L(math_("MULTIPLY", cloud, speck), tone.inputs[2])
    L(figure, tone.inputs[3])
    dirt = math_("SUBTRACT", 1.0, ramp(ao.outputs["AO"], 0.25, 0.85))
    shade = math_("MULTIPLY", tone.outputs[0], math_("SUBTRACT", 1.0, math_("MULTIPLY", dirt, 0.45)))

    def mix(f, a, b):
        n = N("ShaderNodeMix")
        n.data_type = "RGBA"
        L(f, n.inputs[0])
        L(a, n.inputs[6])
        L(b, n.inputs[7])
        return n.outputs[2]

    def times(c, k):
        n = N("ShaderNodeVectorMath")
        n.operation = "SCALE"
        L(c, n.inputs[0])
        L(k, n.inputs[3])
        return n.outputs[0]
    base = mix(wear, times(look["base"], shade), look["worn"])
    r = N("ShaderNodeMix")
    r.data_type = "FLOAT"
    L(wear, r.inputs[0])
    L(rough0, r.inputs[2])
    L(rough1, r.inputs[3])
    rough = math_("ADD", r.outputs[0], math_("ADD", math_("MULTIPLY", math_("SUBTRACT", noise(140, 6), 0.5), 0.22), math_("MULTIPLY", dirt, 0.16)), clamp=True)
    orm = N("ShaderNodeCombineColor")
    L(math_("ADD", 0.25, math_("MULTIPLY", ao.outputs["AO"], 0.75)), orm.inputs[0])
    L(rough, orm.inputs[1])
    L(math_("MULTIPLY", metal, math_("SUBTRACT", 1.0, math_("MULTIPLY", dirt, 0.4))), orm.inputs[2])

    # The grit you feel, and the grain of the wood.
    bump, bump2 = N("ShaderNodeBump"), N("ShaderNodeBump")
    bump.inputs["Strength"].default_value = 1.0
    bump.inputs["Distance"].default_value = 1.0
    height = math_("ADD", math_("MULTIPLY", math_("MULTIPLY", noise(1500, 3), grit), 0.00007), math_("MULTIPLY", math_("MULTIPLY", pores, isn_wood), -0.00007))
    height = math_("SUBTRACT", height, math_("MULTIPLY", lines, 0.000012))
    L(height, bump.inputs["Height"])
    L(bev.outputs[0], bump.inputs["Normal"])

    out = N("ShaderNodeOutputMaterial")
    emit, bsdf = N("ShaderNodeEmission"), N("ShaderNodeBsdfDiffuse")
    L(bump.outputs[0], bsdf.inputs["Normal"])
    target = N("ShaderNodeTexImage")
    return m, dict(base=base, orm=orm.outputs[0]), emit, bsdf, out, target


def bake(size=2048, samples=6, objs=None):
    """Unwrap everything (or just `objs`) on to one sheet and paint it. Leaves each part with a plain textured finish."""
    objs = objs or [o for o in bpy.data.objects if o.type == "MESH"]
    bpy.ops.object.select_all(action="DESELECT")
    for o in objs:
        o.select_set(True)
        while o.data.uv_layers:
            o.data.uv_layers.remove(o.data.uv_layers[0])
        o.data.uv_layers.new(name="UVMap")
    bpy.context.view_layer.objects.active = objs[0]
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.uv.smart_project(angle_limit=math.radians(58), island_margin=0.0016, area_weight=0.0, correct_aspect=True, scale_to_bounds=False)
    bpy.ops.uv.select_all(action="SELECT")
    bpy.ops.uv.average_islands_scale()
    bpy.ops.uv.pack_islands(rotate=True, margin=0.0016)
    bpy.ops.object.mode_set(mode="OBJECT")
    m, sockets, emit, bsdf, out, target = _finish_material()
    nt = m.node_tree
    for o in objs:
        o.data.materials.clear()
        o.data.materials.append(m)
    sc = bpy.context.scene
    sc.render.engine = "CYCLES"
    sc.cycles.device, sc.cycles.samples, sc.cycles.use_denoising = "CPU", samples, False
    sc.render.bake.margin = 6
    if sc.world is None:
        sc.world = bpy.data.worlds.new("w")
    made = {}
    for what in ("base", "orm", "normal"):
        im = bpy.data.images.new("gun_" + what, size, size, alpha=False)
        im.colorspace_settings.name = "sRGB" if what == "base" else "Non-Color"
        target.image = im
        nt.nodes.active = target
        for l in list(out.inputs[0].links):
            nt.links.remove(l)
        if what == "normal":
            nt.links.new(bsdf.outputs[0], out.inputs[0])
            bpy.ops.object.bake(type="NORMAL", normal_space="TANGENT")
        else:
            nt.links.new(sockets[what], emit.inputs[0])
            nt.links.new(emit.outputs[0], out.inputs[0])
            bpy.ops.object.bake(type="EMIT")
        im.file_format = "PNG"
        im.pack()
        made[what] = im
    g = bpy.data.materials.new("gun_finish")
    g.use_nodes = True
    nt = g.node_tree
    p = nt.nodes["Principled BSDF"]
    tex = {}
    for k, im in made.items():
        tex[k] = nt.nodes.new("ShaderNodeTexImage")
        tex[k].image = im
    nt.links.new(tex["base"].outputs[0], p.inputs["Base Color"])
    s = nt.nodes.new("ShaderNodeSeparateColor")
    nt.links.new(tex["orm"].outputs[0], s.inputs[0])
    nt.links.new(s.outputs[1], p.inputs["Roughness"])
    nt.links.new(s.outputs[2], p.inputs["Metallic"])
    nm = nt.nodes.new("ShaderNodeNormalMap")
    nt.links.new(tex["normal"].outputs[0], nm.inputs["Color"])
    nt.links.new(nm.outputs[0], p.inputs["Normal"])
    for o in objs:
        o.data.materials.clear()
        o.data.materials.append(g)
        for a in [a for a in o.data.attributes if a.name == "finish"]:
            o.data.attributes.remove(a)


def save(path):
    bpy.ops.export_scene.gltf(filepath=path, export_format="GLB", export_yup=True, export_image_format="JPEG", export_jpeg_quality=90, export_apply=True, export_tangents=False)
    objs = [o for o in bpy.data.objects if o.type == "MESH"]
    tris = sum(len(p.vertices) - 2 for o in objs for p in o.data.polygons)
    co = np.array([o.matrix_world @ v.co for o in objs for v in o.data.vertices])
    print("BUILT", path, os.path.getsize(path), tris, "tris; z", -co[:, 1].max().round(4), -co[:, 1].min().round(4), "y", co[:, 2].min().round(4), co[:, 2].max().round(4))


def picture(path, view="left", size=(1600, 700), near=None, samples=48):
    """What it looks like on the bench."""
    sc = bpy.context.scene
    sc.render.engine = "CYCLES"
    sc.cycles.device, sc.cycles.samples, sc.cycles.use_denoising = "CPU", samples, False
    objs = [o for o in bpy.data.objects if o.type == "MESH"]
    co = np.array([o.matrix_world @ v.co for o in objs for v in o.data.vertices])
    lo, hi = co.min(0), co.max(0)
    mid = Vector((lo + hi) / 2) if near is None else _b(near[0])
    wide = (hi[1] - lo[1]) * 1.08 if near is None else near[1]
    way = {"left": (-1, 0, 0.0), "right": (1, 0, 0.0), "over": (0.75, 0.55, 0.55), "eye": (-0.55, -0.75, 0.6), "under": (-0.8, 0.4, -0.5)}[view]
    d = Vector(way).normalized()
    cam = bpy.data.objects.new("cam", bpy.data.cameras.new("cam"))
    bpy.context.collection.objects.link(cam)
    cam.data.type, cam.data.ortho_scale = "ORTHO", wide
    cam.location = mid + d * 2
    cam.rotation_euler = (-d).to_track_quat("-Z", "Y").to_euler()
    cam.data.clip_start = 0.01
    sc.camera = cam
    w = sc.world or bpy.data.worlds.new("w")
    sc.world = w
    w.use_nodes = True
    w.node_tree.nodes["Background"].inputs[0].default_value = (0.42, 0.45, 0.5, 1)
    w.node_tree.nodes["Background"].inputs[1].default_value = 0.7
    lamps = []
    for at, e, s in (((-1.2, -0.6, 1.6), 38, 0.9), ((1.4, 0.8, 1.2), 26, 0.7), ((0.2, 1.6, 0.3), 14, 0.5)):
        l = bpy.data.objects.new("l", bpy.data.lights.new("l", "AREA"))
        l.data.energy, l.data.size = e, s
        l.location = mid + Vector(at)
        l.rotation_euler = (-Vector(at)).to_track_quat("-Z", "Y").to_euler()
        bpy.context.collection.objects.link(l)
        lamps.append(l)
    sc.render.resolution_x, sc.render.resolution_y = size
    sc.render.image_settings.file_format = "JPEG"
    sc.view_settings.view_transform = "Filmic"
    sc.view_settings.exposure = 0.9
    sc.render.filepath = path
    bpy.ops.render.render(write_still=True)
    for o in lamps + [cam]:
        bpy.data.objects.remove(o)
