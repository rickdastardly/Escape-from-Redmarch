"""make_icon.py: the game's icon. Somebody in a gas mask and a hood, and in the lenses what they're
looking at: the sun going down red behind the ridge, the pines, and the road out.

    blender -b --python tools/make_icon.py -- OUT.png [size] [samples]

`tools/make_emblem.py` then cuts it to shape and writes every size the game, the launcher and the
setup program use.
"""
import math
import os
import random
import sys

import bmesh
import bpy
import numpy as np
from mathutils import Matrix, Vector, noise

argv = sys.argv[sys.argv.index("--") + 1 :]
OUT, SIZE, SAMPLES = argv[0], int((argv + [512])[1]), int((argv + [0, 64])[2] if len(argv) > 2 else 64)
random.seed(7)

bpy.ops.wm.read_factory_settings(use_empty=True)
sc = bpy.context.scene
sc.render.engine = "CYCLES"
sc.cycles.samples = SAMPLES
sc.cycles.use_denoising = False  # the build of Blender it was made with has no denoiser: it takes more samples instead
sc.cycles.max_bounces = 6
sc.render.resolution_x = sc.render.resolution_y = SIZE
sc.view_settings.view_transform = "Filmic"
sc.view_settings.look = "Medium High Contrast"


# --- What they're looking at, painted ------------------------------------------------------------


def dusk(n=1024):
    """The view in the lenses."""
    y, x = np.mgrid[0:n, 0:n].astype(np.float32) / n
    rng = np.random.default_rng(3)
    t = np.clip(y / 0.62, 0, 1)[..., None] ** 1.4
    im = np.array([0.10, 0.012, 0.012]) * (1 - t) + np.array([1.0, 0.17, 0.035]) * t
    r = np.hypot(x - 0.5, y - 0.43)
    im = im + np.array([1.0, 0.30, 0.07]) * (np.exp(-((r / 0.27) ** 2)) * 0.8)[..., None]
    # Bars of cloud across the sun.
    bars = sum(np.sin(y * f + np.sin(x * g + p) * a + p) for f, g, a, p in [(95, 5, 1.1, 0.3), (61, 7, 0.8, 1.7), (140, 9, 0.7, 4.0)]) / 3
    sun = np.clip((0.165 - r) / 0.006, 0, 1)
    im = im * (1 - sun[..., None]) + np.array([1.0, 0.72, 0.34]) * 1.9 * sun[..., None]
    im *= 1 - 0.55 * np.clip((bars - 0.25) * 4, 0, 1)[..., None] * np.clip((y - 0.2) * 5, 0, 1)[..., None]

    def ridge(base, rough, seed, colour, im):
        k = np.random.default_rng(seed)
        h = np.full(n, base, np.float32)
        for o in range(1, 9):
            pts = k.uniform(-1, 1, 2**o + 2)
            h += np.interp(np.arange(n) / n * 2**o, np.arange(2**o + 2), pts) * rough / 1.75**o
        m = np.clip((y - h[None, :]) * n / 2, 0, 1)[..., None]
        return im * (1 - m) + np.array(colour) * m

    im = ridge(0.47, 0.17, 5, (0.30, 0.035, 0.018), im)
    im = ridge(0.545, 0.10, 9, (0.11, 0.013, 0.010), im)
    im = ridge(0.62, 0.04, 2, (0.016, 0.007, 0.007), im)
    # The road, wet, with the sky in it.
    d = np.clip((y - 0.63) / 0.37, 0, 1)
    mid, half = 0.51 + 0.05 * np.sin(d * 3.1), 0.006 + 0.20 * d**1.4
    road = (np.abs(x - mid) < half) & (y > 0.63)
    im[road] = (np.array([0.75, 0.20, 0.07]) * (1 - 0.6 * d[road])[:, None])
    dash = (np.abs(x - mid) < half * 0.06) & (y > 0.63) & ((d**0.55 * 9) % 1 < 0.5)
    im[dash] = (1.0, 0.72, 0.45)
    # Pines either side.
    for px, foot, tall in [(0.30, 0.74, 0.32), (0.70, 0.74, 0.36), (0.18, 0.80, 0.42), (0.82, 0.80, 0.46), (0.38, 0.68, 0.17), (0.63, 0.68, 0.19), (0.08, 0.86, 0.5), (0.93, 0.86, 0.48)]:
        u = (foot - y) / tall
        teeth = 0.5 + 0.5 * np.abs(((u * 13 + 0.15 * np.sin(x * 90)) % 1) - 0.1)
        w = np.clip(1 - u, 0, 1) * tall * 0.23 * teeth * (0.85 + 0.3 * np.sin(u * 37 + px * 50) ** 2)
        m = ((np.abs(x - px) < w) & (u > 0.06) & (u < 1)) | ((np.abs(x - px) < tall * 0.012) & (u > -0.03) & (u < 0.2))
        im[m] = (0.006, 0.004, 0.004)
    img = bpy.data.images.new("dusk", n, n, float_buffer=True)
    rgba = np.ones((n, n, 4), np.float32)
    rgba[..., :3] = im
    img.pixels.foreach_set(rgba[::-1].ravel())
    img.pack()
    return img


# --- Stuff ---------------------------------------------------------------------------------------


def stuff(name, colour, rough, metal=0.0, bumps=(), wear=None, sheen=0.0):
    """A material: colour broken up with dirt, bumps as (scale, depth, detail), wear showing on edges."""
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    n, l = m.node_tree.nodes, m.node_tree.links
    b = n["Principled BSDF"]
    b.inputs["Metallic"].default_value = metal
    b.inputs["Sheen Weight"].default_value = sheen
    co = n.new("ShaderNodeTexCoord").outputs["Object"]

    def cloud(scale, detail=6.0, rough=0.62):
        t = n.new("ShaderNodeTexNoise")
        t.inputs["Scale"].default_value, t.inputs["Detail"].default_value, t.inputs["Roughness"].default_value = scale, detail, rough
        l.new(co, t.inputs["Vector"])
        return t.outputs["Fac"]

    def ramp(v, a, b_, ca, cb):
        r = n.new("ShaderNodeValToRGB")
        r.color_ramp.elements[0].position, r.color_ramp.elements[1].position = a, b_
        r.color_ramp.elements[0].color, r.color_ramp.elements[1].color = (*ca, 1), (*cb, 1)
        l.new(v, r.inputs[0])
        return r.outputs[0]

    def mix(f, a, b_):
        x = n.new("ShaderNodeMix")
        x.data_type = "RGBA"
        l.new(f, x.inputs[0]), l.new(a, x.inputs[6]), l.new(b_, x.inputs[7])
        return x.outputs[2]

    dark = tuple(c * 0.45 for c in colour)
    base = ramp(cloud(3.2), 0.35, 0.68, dark, colour)
    dust = ramp(cloud(8.0, 9.0, 0.72), 0.52, 0.74, (0, 0, 0), (0.55, 0.55, 0.55))
    brown = n.new("ShaderNodeRGB")
    brown.outputs[0].default_value = (0.16, 0.10, 0.06, 1)
    base = mix(dust, base, brown.outputs[0])
    if wear:
        g = n.new("ShaderNodeNewGeometry").outputs["Pointiness"]
        e = ramp(g, 0.515, 0.56, (0, 0, 0), (1, 1, 1))
        k = ramp(cloud(14.0, 8.0, 0.75), 0.40, 0.60, (0, 0, 0), (1, 1, 1))
        x = n.new("ShaderNodeMath")
        x.operation = "MULTIPLY"
        l.new(e, x.inputs[0]), l.new(k, x.inputs[1])
        w = n.new("ShaderNodeRGB")
        w.outputs[0].default_value = (*wear, 1)
        base = mix(x.outputs[0], base, w.outputs[0])
    l.new(base, b.inputs["Base Color"])
    l.new(ramp(cloud(11.0), 0.3, 0.75, (rough - 0.12,) * 3, (min(1.0, rough + 0.18),) * 3), b.inputs["Roughness"])
    prev = None
    for scale, depth, detail in bumps:
        p = n.new("ShaderNodeBump")
        p.inputs["Distance"].default_value, p.inputs["Strength"].default_value = depth, 1.0
        l.new(cloud(scale, detail), p.inputs["Height"])
        if prev:
            l.new(prev, p.inputs["Normal"])
        prev = p.outputs[0]
    if prev:
        l.new(prev, b.inputs["Normal"])
    return m


RUBBER = stuff("rubber", (0.030, 0.031, 0.030), 0.44, bumps=[(2.4, 0.03, 4), (60, 0.004, 5)], wear=(0.16, 0.145, 0.12))
STEEL = stuff("steel", (0.17, 0.165, 0.15), 0.34, 0.9, bumps=[(30, 0.004, 6)], wear=(0.72, 0.68, 0.60))
TIN = stuff("tin", (0.090, 0.105, 0.060), 0.46, 0.25, bumps=[(9, 0.006, 6)], wear=(0.50, 0.47, 0.42))
CLOTH = stuff("cloth", (0.060, 0.058, 0.044), 0.95, bumps=[(3.0, 0.05, 5), (70, 0.012, 3)], sheen=0.25)
STRAP = stuff("strap", (0.13, 0.11, 0.075), 0.9, bumps=[(95, 0.008, 2)])


def add(name, bm, mat, smooth=True, bevel=0.0, sub=0):
    me = bpy.data.meshes.new(name)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    bm.to_mesh(me)
    bm.free()
    o = bpy.data.objects.new(name, me)
    sc.collection.objects.link(o)
    me.materials.append(mat)
    me.shade_smooth() if hasattr(me, "shade_smooth") else [setattr(p, "use_smooth", smooth) for p in me.polygons]
    if bevel:
        b = o.modifiers.new("b", "BEVEL")
        b.width, b.segments, b.angle_limit = bevel, 3, 0.6
    if sub:
        s = o.modifiers.new("s", "SUBSURF")
        s.levels = s.render_levels = sub
    return o


def lathe(name, profile, mat, at, way, seg=96, ribs=None):
    """Turn an outline, (radius, along) pairs, about `way` from `at`."""
    bm = bmesh.new()
    q = Vector((0, 0, 1)).rotation_difference(Vector(way).normalized()).to_matrix()
    rings = []
    for r, z in profile:
        ring = []
        for i in range(seg):
            a = i / seg * math.tau
            rr = r * (1 + (ribs[1] * (math.cos(a * ribs[0]) > 0) if ribs and ribs[2] <= z <= ribs[3] else 0))
            ring.append(bm.verts.new(Vector(at) + q @ Vector((rr * math.cos(a), rr * math.sin(a), z))))
        rings.append(ring)
    for a, b in zip(rings, rings[1:]):
        for i in range(seg):
            bm.faces.new((a[i], a[(i + 1) % seg], b[(i + 1) % seg], b[i]))
    return add(name, bm, mat)


# --- The mask. x across, y toward the back, z up; the face looks along -y. ------------------------


def skin(p):
    """The rubber, drawn out over a face: brow, cheeks, and a snout for the filter."""
    x, y, z = p
    front = max(0.0, -y)
    w = 1.0 - 0.20 * max(0.0, -z) ** 1.3 + 0.03 * max(0.0, z)
    x *= w * 0.93
    z *= 1.17
    # Hollow under the eyes, and the snout coming forward.
    snout = math.exp(-((x / 0.42) ** 2) - ((z + 0.52) / 0.36) ** 2)
    y -= 0.42 * snout * front
    ridge = math.exp(-((x / 0.10) ** 2)) * math.exp(-(((z - 0.18) / 0.55) ** 2))
    y -= 0.03 * ridge * front
    for s in (-1, 1):
        d = math.hypot(x - s * 0.40, z - 0.20)
        # A raised seat round each lens, and the socket inside it.
        y -= front * (0.10 * math.exp(-(((d - 0.36) / 0.07) ** 2)) - 0.02)
        fold = math.hypot(x - s * 0.34, z + 0.30)
        y += front * 0.05 * math.exp(-(((fold - 0.30) / 0.028) ** 2)) * (0.5 + 0.5 * s * math.copysign(1, x)) * (z < -0.05)
    # The edge that seals to the face.
    edge = math.exp(-(((p[1] - 0.12) / 0.05) ** 2))
    k = 1 + 0.045 * edge
    return Vector((x * k, y, z * k))


bm = bmesh.new()
bmesh.ops.create_uvsphere(bm, u_segments=220, v_segments=160, radius=1.0)
for v in bm.verts:
    v.co = skin(v.co)
    v.co += v.normal * 0.018 * noise.noise(v.co * 3.1) if v.normal.length else Vector()
bmesh.ops.delete(bm, geom=[v for v in bm.verts if v.co.y > 0.42], context="VERTS")
add("mask", bm, RUBBER)

view = dusk()
for s in (-1, 1):
    at, way = Vector((s * 0.425, -0.885, 0.235)), Vector((s * 0.15, -1, 0.02))
    # Rubber lip, steel ring with a rolled edge, and its screws.
    lathe("lip", [(0.27, -0.12), (0.395, -0.10), (0.405, -0.02), (0.385, 0.03), (0.35, 0.04)], RUBBER, at, way)
    lathe("ring", [(0.30, 0.0), (0.365, 0.01), (0.372, 0.055), (0.362, 0.082), (0.342, 0.090), (0.322, 0.082), (0.312, 0.052), (0.300, 0.045), (0.295, 0.0)], STEEL, at, way)
    q = Vector((0, 0, 1)).rotation_difference(way.normalized()).to_matrix()
    for i in range(8):
        a = i / 8 * math.tau + 0.2
        c = at + q @ Vector((0.341 * math.cos(a), 0.341 * math.sin(a), 0.086))
        lathe("screw", [(0.0001, 0.012), (0.012, 0.011), (0.017, 0.004), (0.017, -0.01)], STEEL, c, way, 20)
    # The glass: a shallow dome that holds the dusk.
    bm = bmesh.new()
    uv = bm.loops.layers.uv.new()
    N, M = 72, 14
    right, up = Vector((1, 0, 0)), Vector((0, 0, 1))
    w = way.normalized()
    right = (right - w * right.dot(w)).normalized()
    up = (up - w * up.dot(w)).normalized()
    rows = [[bm.verts.new(at + w * (0.05 + 0.055 * (1 - (j / M) ** 2)) + (right * math.cos(i / N * math.tau) + up * math.sin(i / N * math.tau)) * 0.305 * max(j / M, 1e-4)) for i in range(N)] for j in range(M + 1)]
    for a, b in zip(rows, rows[1:]):
        for i in range(N):
            bm.faces.new((a[i], a[(i + 1) % N], b[(i + 1) % N], b[i]))
    for f in bm.faces:
        for lp in f.loops:
            d = (lp.vert.co - at) / 0.305
            u, v = d.dot(right), d.dot(up)
            r = math.hypot(u, v)
            bend = 1 + 0.22 * r * r
            lp[uv].uv = (0.5 + u * 0.40 * bend + s * 0.015, 0.505 + v * 0.40 * bend)
    g = bpy.data.materials.new("glass")
    g.use_nodes = True
    n, l = g.node_tree.nodes, g.node_tree.links
    b = n["Principled BSDF"]
    t = n.new("ShaderNodeTexImage")
    t.image, t.extension = view, "EXTEND"
    # Scratches and dust keep it from being a screen.
    d = n.new("ShaderNodeTexNoise")
    d.inputs["Scale"].default_value, d.inputs["Detail"].default_value, d.inputs["Roughness"].default_value = 9, 10, 0.75
    r = n.new("ShaderNodeMapRange")
    r.inputs[1].default_value, r.inputs[2].default_value, r.inputs[3].default_value, r.inputs[4].default_value = 0.45, 0.75, 1.0, 0.45
    l.new(d.outputs["Fac"], r.inputs[0])
    x = n.new("ShaderNodeVectorMath")
    x.operation = "SCALE"
    l.new(t.outputs[0], x.inputs[0]), l.new(r.outputs[0], x.inputs["Scale"])
    l.new(x.outputs[0], b.inputs["Emission Color"])
    b.inputs["Emission Strength"].default_value = 1.25
    b.inputs["Base Color"].default_value = (0.01, 0.008, 0.008, 1)
    b.inputs["Roughness"].default_value = 0.05
    b.inputs["Coat Weight"].default_value = 1.0
    b.inputs["Coat Roughness"].default_value = 0.03
    add("glass", bm, g)

# The filter, screwed into the snout.
at, way = Vector((0, -1.12, -0.56)), Vector((0, -1, -0.42))
lathe("thread", [(0.24, -0.25), (0.25, -0.05), (0.27, -0.04), (0.27, 0.03), (0.24, 0.04)], STEEL, at, way)
lathe(
    "filter",
    [(0.172, 0.0), (0.310, 0.03), (0.337, 0.06), (0.337, 0.115), (0.323, 0.13), (0.323, 0.16), (0.337, 0.175), (0.337, 0.23), (0.323, 0.245), (0.323, 0.275), (0.337, 0.29), (0.337, 0.345), (0.320, 0.375), (0.297, 0.378), (0.288, 0.355), (0.284, 0.352), (0.189, 0.351), (0.095, 0.3505), (0.017, 0.35)],
    TIN, at, way,
)
q = Vector((0, 0, 1)).rotation_difference(way.normalized()).to_matrix()
black = stuff("holes", (0.004, 0.004, 0.004), 0.9)
for ring, count in [(0.0, 1), (0.065, 6), (0.13, 12), (0.195, 18), (0.255, 24)]:
    for i in range(count):
        a = i / count * math.tau
        lathe("hole", [(0.0001, 0.003), (0.0175, 0.003), (0.0175, -0.01)], black, at + q @ Vector((ring * math.cos(a), ring * math.sin(a), 0.351)), way, 16)
lathe("boss", [(0.0001, 0.02), (0.012, 0.019), (0.016, 0.0)], STEEL, at + q @ Vector((0, 0, 0.352)), way, 20)

# The outlet valve under the chin of one cheek, and harness straps with their buckles.
for s in (-1, 1):
    for z0, z1 in [(0.62, 0.98), (0.12, 0.16), (-0.42, -0.36)]:
        bm = bmesh.new()
        rows = []
        for i in range(25):
            t = i / 24
            a = 0.35 + t * 1.3
            half = 0.055
            r = 1.02 + 0.02 * math.sin(t * 9)
            c = Vector((s * math.sin(a) * r * 0.985, -math.cos(a) * r, 0))
            z = z0 + (z1 - z0) * t
            k = math.sqrt(max(0.06, 1 - (z / 1.22) ** 2))
            rows.append([bm.verts.new((c.x * k * o, c.y * k * o, z + h * half)) for o, h in [(1.045, -1), (1.065, -1), (1.065, 1), (1.045, 1)]])
        for a, b in zip(rows[8:], rows[9:]):
            for i in range(4):
                bm.faces.new((a[i], a[(i + 1) % 4], b[(i + 1) % 4], b[i]))
        mid = (rows[11][1].co + rows[11][2].co) / 2
        nxt = (rows[13][1].co + rows[13][2].co) / 2
        for r_ in rows[:8]:
            for v in r_:
                bm.verts.remove(v)
        add("strap", bm, STRAP, bevel=0.006)
        # Buckle: a wire frame with a bar.
        along = (nxt - mid).normalized()
        out = Vector((mid.x, mid.y, 0)).normalized()
        up = out.cross(along).normalized()
        cu = bpy.data.curves.new("buckle", "CURVE")
        cu.dimensions, cu.bevel_depth, cu.bevel_resolution = "3D", 0.012, 4
        for pts, cyc in [([(-1, -1), (1, -1), (1, 1), (-1, 1)], True), ([(0, -1), (0, 1)], False)]:
            sp = cu.splines.new("POLY")
            sp.points.add(len(pts) - 1)
            for p, (a, b) in zip(sp.points, pts):
                p.co = (*(mid + out * 0.022 + along * a * 0.05 + up * b * 0.078), 1)
            sp.use_cyclic_u = cyc
        o = bpy.data.objects.new("buckle", cu)
        cu.materials.append(STEEL)
        sc.collection.objects.link(o)

# The hood: heavy cloth over the top and down both sides, its edge turned back.
bm = bmesh.new()
U, V = 200, 130
grid = []
for j in range(V + 1):
    v = j / V
    row = []
    for i in range(U + 1):
        u = i / U * 2 - 1
        a = u * math.pi * 0.80
        # An arch over the face, widening into the shoulders; v runs from its edge toward the back.
        flare = max(0.0, abs(u) - 0.62) / 0.38
        rx = 1.13 + 0.40 * flare**1.5 + 0.10 * math.sin(v * math.pi)
        rz = 1.36 + 0.05 * math.sin(v * math.pi)
        x, z = math.sin(a) * rx, math.cos(a) * rz + 0.02
        z -= flare * 0.75
        y = -0.52 + 0.30 * abs(u) ** 2 - 0.20 * math.exp(-((u / 0.35) ** 2)) + v * 1.7
        # Rolled edge.
        roll = math.exp(-((v / 0.022) ** 2))
        k = 1 + 0.035 * math.exp(-(((v - 0.03) / 0.025) ** 2)) - 0.05 * roll
        p = Vector((x * k, y, z * k))
        f = Vector((x * 1.3, y * 3.0 + abs(u) * 2.0, z * 1.1))
        fold = noise.noise(f) * 0.13 + noise.noise(f * 2.3 + Vector((5, 0, 0))) * 0.06 + noise.noise(f * 5.0) * 0.022
        drape = 0.05 * flare * math.sin(v * 24 + 5 * noise.noise(f * 0.8)) * min(1, v * 6)
        p += Vector((x, 0, z)).normalized() * (fold * (0.35 + 0.65 * min(1, v * 8)) + drape)
        p.y += 0.05 * noise.noise(f * 1.7 + Vector((0, 9, 0)))
        row.append(bm.verts.new(p))
    grid.append(row)
for a, b in zip(grid, grid[1:]):
    for i in range(U):
        bm.faces.new((a[i], a[i + 1], b[i + 1], b[i]))
hood = add("hood", bm, CLOTH)
sm = hood.modifiers.new("t", "SOLIDIFY")
sm.thickness = 0.05
# Stitching along the edge.
for i in range(2, U - 2, 3):
    a, b = grid_co = [Vector(hood.data.vertices[(9 * (U + 1)) + i + k].co) for k in (0, 1)]
    n_ = Vector((a.x, -0.35, a.z)).normalized()
    cu = bpy.data.curves.new("s", "CURVE")
    cu.dimensions, cu.bevel_depth, cu.use_fill_caps = "3D", 0.0085, True
    sp = cu.splines.new("POLY")
    sp.points.add(1)
    sp.points[0].co, sp.points[1].co = (*(a + n_ * 0.012), 1), (*(a + (b - a) * 1.6 + n_ * 0.012), 1)
    o = bpy.data.objects.new("s", cu)
    cu.materials.append(STRAP)
    sc.collection.objects.link(o)

# Dark inside it.
bm = bmesh.new()
bmesh.ops.create_uvsphere(bm, u_segments=64, v_segments=32, radius=1.0)
for v in bm.verts:
    v.co = Vector((v.co.x * 1.15, 0.66 + v.co.y * 0.45, v.co.z * 1.75 - 0.45))
add("inside", bm, black)

# Shoulders, out of the light.
bm = bmesh.new()
bmesh.ops.create_uvsphere(bm, u_segments=96, v_segments=48, radius=1.0)
for v in bm.verts:
    v.co = Vector((v.co.x * 2.1, v.co.y * 1.0 + 0.7, v.co.z * 1.0 - 2.05))
    v.co += v.normal * (0.14 * noise.noise(v.co * 1.7) + 0.06 * noise.noise(v.co * 4))
add("coat", bm, CLOTH)

# --- Behind them, and the light -------------------------------------------------------------------

bm = bmesh.new()
uv = bm.loops.layers.uv.new()
f = bm.faces.new([bm.verts.new(p) for p in [(-7, 6, -7), (7, 6, -7), (7, 6, 7), (-7, 6, 7)]])
for lp, c in zip(f.loops, [(0, 0), (1, 0), (1, 1), (0, 1)]):
    lp[uv].uv = c
m = bpy.data.materials.new("sky")
m.use_nodes = True
n, l = m.node_tree.nodes, m.node_tree.links
n.clear()
out, em = n.new("ShaderNodeOutputMaterial"), n.new("ShaderNodeEmission")
l.new(em.outputs[0], out.inputs[0])
co = n.new("ShaderNodeTexCoord")
sep = n.new("ShaderNodeVectorMath")
sep.operation = "DISTANCE"
sep.inputs[1].default_value = (0.5, 0.56, 0)
l.new(co.outputs["UV"], sep.inputs[0])
no = n.new("ShaderNodeTexNoise")
no.inputs["Scale"].default_value, no.inputs["Detail"].default_value, no.inputs["Distortion"].default_value = 4.5, 8, 0.6
l.new(co.outputs["UV"], no.inputs["Vector"])
ma = n.new("ShaderNodeMath")
ma.operation = "MULTIPLY_ADD"
ma.inputs[1].default_value, ma.inputs[2].default_value = 0.22, -0.11
l.new(no.outputs["Fac"], ma.inputs[0])
ad = n.new("ShaderNodeMath")
l.new(sep.outputs["Value"], ad.inputs[0]), l.new(ma.outputs[0], ad.inputs[1])
r = n.new("ShaderNodeValToRGB")
e = r.color_ramp.elements
e[0].position, e[0].color = 0.06, (0.75, 0.10, 0.022, 1)
e[1].position, e[1].color = 0.27, (0.020, 0.004, 0.005, 1)
k = e.new(0.17)
k.color = (0.24, 0.018, 0.010, 1)
l.new(ad.outputs[0], r.inputs[0]), l.new(r.outputs[0], em.inputs[0])
em.inputs[1].default_value = 1.3
add("sky", bm, m)

sc.world = bpy.data.worlds.new("w")
sc.world.use_nodes = True
sc.world.node_tree.nodes["Background"].inputs[0].default_value = (0.05, 0.028, 0.026, 1)


def lamp(at, to, watts, size, colour):
    d = bpy.data.lights.new("l", "AREA")
    d.energy, d.size, d.color = watts, size, colour
    o = bpy.data.objects.new("l", d)
    o.location = at
    o.rotation_euler = (Vector(to) - Vector(at)).to_track_quat("-Z", "Y").to_euler()
    sc.collection.objects.link(o)


lamp((-3.6, -4.2, 3.4), (0, -0.4, 0), 430, 1.8, (1.0, 0.80, 0.62))
lamp((3.8, -2.4, 0.6), (0, -0.4, -0.2), 120, 1.6, (0.42, 0.56, 0.80))
for s in (-1, 1):
    lamp((s * 3.4, 2.8, 2.6), (0, 0, 0.3), 900, 1.4, (1.0, 0.20, 0.06))
lamp((0, -3.6, -3.0), (0, -0.8, -0.6), 60, 2.4, (1.0, 0.32, 0.12))

cam = bpy.data.cameras.new("c")
cam.lens = 92
o = bpy.data.objects.new("c", cam)
o.location = (0.0, -9.0, 0.10)
o.rotation_euler = (Vector((0, 0, -0.08)) - o.location).to_track_quat("-Z", "Y").to_euler()
sc.collection.objects.link(o)
sc.camera = o
sc.render.filepath = os.path.abspath(OUT)
bpy.ops.render.render(write_still=True)
