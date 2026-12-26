"""Render inventory item pictures with Blender (Eevee: clean, no sampling noise).

    DISPLAY=:99 blender -b --python tools/render_icons.py -- SRC_DIR OUT_DIR [ids...]

SRC_DIR holds Poly Haven 1k glTF folders (`<id>/model.gltf` with textures) and the game's
`ak_kit.glb` / `pistol.glb`. Each picture is `cells` grid cells big at PX pixels per cell (the
game shows them at 46 px per cell, so they stay sharp up to about 2x UI scale). Items with no
free model are built here from simple shapes (cloth, parts, ammo cartons, packs, cash...).
"""
import bpy, bmesh, sys, os, math, json
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from plain_gear import plain
from mathutils import Vector, Matrix, Euler

argv = sys.argv[sys.argv.index("--") + 1:]
SRC, OUT = argv[0], argv[1]
ONLY = set(argv[2:])
PX = 192  # rendered pixels per cell; downscaled 2x afterwards

def reset():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    s = bpy.context.scene
    s.render.engine = "BLENDER_EEVEE"
    s.eevee.taa_render_samples = 64
    s.eevee.use_gtao = True
    s.eevee.gtao_distance = 0.2
    s.eevee.use_soft_shadows = True
    s.eevee.shadow_cube_size = "2048"
    s.eevee.shadow_cascade_size = "2048"
    s.render.film_transparent = True
    s.render.image_settings.file_format = "PNG"
    s.render.image_settings.color_mode = "RGBA"
    s.view_settings.view_transform = "Standard"
    s.view_settings.look = "None"
    s.view_settings.exposure = 0.0
    w = bpy.data.worlds.new("w")
    w.use_nodes = True
    w.node_tree.nodes["Background"].inputs[0].default_value = (0.42, 0.43, 0.45, 1)
    w.node_tree.nodes["Background"].inputs[1].default_value = 0.9
    s.world = w

def mat(name, color, metal=0.0, rough=0.5):
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    b = m.node_tree.nodes["Principled BSDF"]
    b.inputs["Base Color"].default_value = (*color, 1)
    b.inputs["Metallic"].default_value = metal
    b.inputs["Roughness"].default_value = rough
    return m

def tint_all(objs, rgb):
    """Multiply every material's base colour by rgb."""
    seen = set()
    for o in objs:
        for slot in o.material_slots:
            m = slot.material
            if not m or m.name in seen or not m.use_nodes:
                continue
            seen.add(m.name)
            nt = m.node_tree
            b = next((n for n in nt.nodes if n.type == "BSDF_PRINCIPLED"), None)
            if not b:
                continue
            inp = b.inputs["Base Color"]
            mix = nt.nodes.new("ShaderNodeMixRGB")
            mix.blend_type = "MULTIPLY"
            mix.inputs[0].default_value = 1.0
            mix.inputs[2].default_value = (*rgb, 1)
            if inp.links:
                nt.links.new(inp.links[0].from_socket, mix.inputs[1])
            else:
                mix.inputs[1].default_value = inp.default_value
            nt.links.new(mix.outputs[0], inp)

def recolor_all(objs, rgb):
    """Replace every material's colour with a grey of its brightness times rgb (keeps detail)."""
    seen = set()
    for o in objs:
        for slot in o.material_slots:
            m = slot.material
            if not m or m.name in seen or not m.use_nodes:
                continue
            seen.add(m.name)
            nt = m.node_tree
            b = next((n for n in nt.nodes if n.type == "BSDF_PRINCIPLED"), None)
            if not b or not b.inputs["Base Color"].links:
                continue
            inp = b.inputs["Base Color"]
            src = inp.links[0].from_socket
            bw = nt.nodes.new("ShaderNodeRGBToBW")
            mix = nt.nodes.new("ShaderNodeMixRGB")
            mix.blend_type = "MULTIPLY"
            mix.inputs[0].default_value = 1.0
            mix.inputs[2].default_value = (*rgb, 1)
            nt.links.new(src, bw.inputs[0])
            nt.links.new(bw.outputs[0], mix.inputs[1])
            nt.links.new(mix.outputs[0], inp)

def box(name, size, loc=(0, 0, 0), m=None, bevel=0.02, rot=(0, 0, 0)):
    bpy.ops.mesh.primitive_cube_add(size=1, location=loc, rotation=rot)
    o = bpy.context.object
    o.name = name
    o.scale = size
    bpy.ops.object.transform_apply(scale=True)
    if bevel > 0:
        md = o.modifiers.new("b", "BEVEL")
        md.width = bevel
        md.segments = 3
    if m:
        o.data.materials.append(m)
    bpy.ops.object.shade_smooth()
    return o

def cyl(name, r, depth, loc=(0, 0, 0), rot=(0, 0, 0), m=None, verts=32):
    bpy.ops.mesh.primitive_cylinder_add(radius=r, depth=depth, location=loc, rotation=rot, vertices=verts)
    o = bpy.context.object
    o.name = name
    if m:
        o.data.materials.append(m)
    md = o.modifiers.new("b", "BEVEL")
    md.width = min(r * 0.15, depth * 0.1)
    md.segments = 2
    bpy.ops.object.shade_smooth()
    return o

def import_gltf(path, keep=None):
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=path)
    new = [o for o in bpy.data.objects if o not in before]
    if keep:
        for o in list(new):
            if o.type == "MESH" and not keep(o.name):
                bpy.data.objects.remove(o, do_unlink=True)
        new = [o for o in bpy.data.objects if o not in before]
    return new

# ---- procedural items -------------------------------------------------------------------
def cartridge(loc, rot, scale=1.0, brass=None, tip=None, slim=1.0):
    brass = brass or mat("brass", (0.78, 0.55, 0.22), 1.0, 0.3)
    tip = tip or mat("copper", (0.72, 0.38, 0.2), 1.0, 0.35)
    r = 0.045 * scale * slim
    a = cyl("case", r, 0.19 * scale, m=brass)
    bpy.ops.mesh.primitive_cone_add(radius1=r * 0.9, radius2=r * 0.25, depth=0.1 * scale, location=(0, 0, 0.14 * scale), vertices=32)
    b = bpy.context.object
    b.data.materials.append(tip)
    bpy.ops.object.shade_smooth()
    for o in (a, b):
        o.location = Vector(o.location) + Vector((0, 0, 0))
    bpy.ops.object.select_all(action="DESELECT")
    a.select_set(True); b.select_set(True)
    bpy.context.view_layer.objects.active = a
    bpy.ops.object.join()
    a.rotation_euler = rot
    a.location = loc
    return a

def proc_logs():
    bark = mat("bark", (0.22, 0.15, 0.10), 0, 0.9)
    end = mat("end", (0.72, 0.58, 0.40), 0, 0.8)
    for i, (x, z, r) in enumerate([(-0.17, 0.14, 0.15), (0.17, 0.14, 0.14), (0.0, 0.4, 0.14)]):
        o = cyl("log%d" % i, r, 1.0, (x, 0, z), (math.pi / 2, 0, 0.05 * (i - 1)), bark, 10)
        for s_ in (-1, 1):
            c = cyl("end%d" % i, r * 0.92, 0.012, (x, s_ * 0.501, z), (math.pi / 2, 0, 0.05 * (i - 1)), end, 10)

def proc_ammo762():
    steel = mat("steelcase", (0.30, 0.33, 0.27), 0.8, 0.45)
    tip = mat("tip", (0.72, 0.38, 0.2), 1.0, 0.35)
    for i in range(5):
        cartridge((0.03 * i, 0.3 - 0.15 * i, 0.07), (math.pi / 2, 0, math.pi / 2 + 0.05 * (i - 2)), 1.35, steel, tip, 0.62)

def proc_ammo762x51():
    brass = mat("brass51", (0.72, 0.50, 0.20), 1.0, 0.32)
    tip = mat("tip51", (0.62, 0.32, 0.16), 1.0, 0.32)
    for i in range(4):
        cartridge((0.03 * i, 0.27 - 0.18 * i, 0.075), (math.pi / 2, 0, math.pi / 2 + 0.05 * (i - 2)), 1.7, brass, tip, 0.6)

def proc_cloth():
    cols = [(0.36, 0.33, 0.24), (0.30, 0.31, 0.27), (0.40, 0.36, 0.28)]
    for i, c in enumerate(cols):
        box("cloth%d" % i, (1.0, 0.7, 0.09), (0.03 * i, -0.02 * i, 0.09 * i), mat("c%d" % i, c, 0, 0.95), bevel=0.04, rot=(0, 0, 0.06 * (i - 1)))

def proc_parts():
    steel = mat("steel", (0.55, 0.56, 0.58), 1.0, 0.35)
    dark = mat("dark", (0.12, 0.12, 0.13), 0.9, 0.45)
    box("plate", (0.8, 0.45, 0.04), (0, 0, 0.02), steel, 0.02, (0, 0, 0.2))
    box("plate2", (0.5, 0.3, 0.05), (0.25, 0.25, 0.07), dark, 0.015, (0, 0, -0.4))
    for i, (x, y) in enumerate([(-0.3, 0.3), (-0.15, 0.4), (0.0, 0.45)]):
        cyl("pin%d" % i, 0.03, 0.45, (x, y, 0.06), (math.pi / 2, 0, 0.3 + 0.2 * i), steel)
    bpy.ops.curve.primitive_bezier_circle_add(radius=0.07, location=(0.35, -0.25, 0.08))
    c = bpy.context.object
    c.data.bevel_depth = 0.012
    sc = c.modifiers.new("s", "SCREW")
    sc.screw_offset = 0.05
    sc.iterations = 6
    c.rotation_euler = (math.pi / 2, 0, 0.5)
    c.data.materials.append(steel)

def proc_ammo9():
    card = mat("card", (0.55, 0.45, 0.3), 0, 0.8)
    band = mat("band", (0.75, 0.72, 0.62), 0, 0.7)
    box("carton", (0.9, 0.55, 0.32), (0, 0.1, 0.16), card, 0.015)
    box("label", (0.91, 0.25, 0.33), (0, 0.1, 0.16), band, 0.0)
    for i in range(3):
        cartridge((-0.3 + 0.28 * i, -0.45, 0.045), (math.pi / 2, 0, 0.15 * i - 0.2 + math.pi / 2), 0.9)

def proc_ammo545():
    lacquer = mat("lacquer", (0.26, 0.27, 0.16), 0.7, 0.4)
    tip = mat("tip545", (0.70, 0.40, 0.22), 1.0, 0.35)
    for i in range(6):
        cartridge((0.03 * i - 0.08, 0.36 - 0.14 * i, 0.06), (math.pi / 2, 0, math.pi / 2 + 0.05 * (i - 2)), 1.4, lacquer, tip, 0.5)

def proc_ammo556():
    brass = mat("brass556", (0.80, 0.58, 0.26), 1.0, 0.28)
    tip = mat("tip556", (0.72, 0.42, 0.24), 1.0, 0.33)
    for i in range(6):
        cartridge((0.03 * i - 0.08, 0.36 - 0.14 * i, 0.06), (math.pi / 2, 0, math.pi / 2 + 0.05 * (i - 2)), 1.5, brass, tip, 0.48)

def proc_ammo303():
    brass = mat("brass303", (0.74, 0.52, 0.22), 1.0, 0.3)
    tip = mat("tip303", (0.62, 0.55, 0.46), 1.0, 0.3)
    for i in range(5):
        cartridge((0.03 * i - 0.06, 0.32 - 0.16 * i, 0.07), (math.pi / 2, 0, math.pi / 2 + 0.05 * (i - 2)), 1.6, brass, tip, 0.55)

def proc_ammo45():
    card = mat("card45", (0.50, 0.12, 0.09), 0, 0.8)
    band = mat("band45", (0.86, 0.80, 0.62), 0, 0.7)
    box("carton", (0.9, 0.55, 0.32), (0, 0.1, 0.16), card, 0.015)
    box("label", (0.91, 0.24, 0.33), (0, 0.1, 0.16), band, 0.0)
    for i in range(3):
        cartridge((-0.3 + 0.28 * i, -0.45, 0.055), (math.pi / 2, 0, 0.15 * i - 0.2 + math.pi / 2), 1.0)

def proc_ammo9x39():
    steel = mat("steel939", (0.34, 0.33, 0.27), 0.8, 0.42)
    tip = mat("tip939", (0.20, 0.20, 0.22), 0.9, 0.4)
    for i in range(4):
        cartridge((0.04 * i - 0.06, 0.28 - 0.19 * i, 0.08), (math.pi / 2, 0, math.pi / 2 + 0.06 * (i - 1.5)), 1.25, steel, tip, 0.85)

def proc_ammo12g():
    hull = mat("hull", (0.55, 0.07, 0.05), 0.0, 0.45)
    brass = mat("brass12", (0.78, 0.55, 0.22), 1.0, 0.3)
    for i in range(3):
        y = 0.3 - 0.3 * i
        x = 0.05 * (i - 1)
        rot = (0, math.pi / 2, 0)
        cyl("hull%d" % i, 0.12, 0.62, (x + 0.04, y, 0.12), rot, hull)
        cyl("head%d" % i, 0.125, 0.14, (x - 0.25, y, 0.12), rot, brass)

def proc_ammo9x18():
    card = mat("card918", (0.42, 0.46, 0.36), 0, 0.8)
    band = mat("band918", (0.82, 0.78, 0.66), 0, 0.7)
    box("carton", (0.9, 0.55, 0.32), (0, 0.1, 0.16), card, 0.015)
    box("label", (0.91, 0.22, 0.33), (0, 0.1, 0.16), band, 0.0)
    for i in range(3):
        cartridge((-0.3 + 0.28 * i, -0.45, 0.042), (math.pi / 2, 0, 0.15 * i - 0.2 + math.pi / 2), 0.82)

def proc_ammo762_extra():
    for i in range(3):
        cartridge((-0.25 + 0.25 * i, -0.55, 0.05), (math.pi / 2, 0, math.pi / 2 + 0.1 * i), 1.3)

def proc_crackers():
    box("pack", (0.35, 1.0, 0.75), (0, 0, 0.375), mat("pk", (0.80, 0.55, 0.20), 0, 0.6), 0.02)
    box("band", (0.36, 1.01, 0.22), (0, 0, 0.5), mat("pb", (0.85, 0.82, 0.70), 0, 0.6), 0.0)

def proc_pack(size, col, pockets, sling=False):
    w, d, h = size
    fab = mat("fab", col, 0, 0.9)
    trim = mat("trim", tuple(c * 0.5 for c in col), 0, 0.85)
    body = box("body", (w, d, h), (0, 0, h / 2), fab, 0.12)
    sub = body.modifiers.new("ss", "SUBSURF"); sub.levels = 2
    lid = box("lid", (w * 0.95, d * 1.02, h * 0.22), (0, 0, h * 0.93), trim, 0.08)
    lid.modifiers.new("ss", "SUBSURF").levels = 2
    fp = box("front", (w * 0.75, d * 0.35, h * 0.45), (0, -d * 0.6, h * 0.35), fab, 0.08)
    fp.modifiers.new("ss", "SUBSURF").levels = 2
    if pockets:
        for s in (-1, 1):
            p = box("side", (w * 0.22, d * 0.6, h * 0.35), (s * w * 0.58, 0, h * 0.3), trim, 0.06)
            p.modifiers.new("ss", "SUBSURF").levels = 2
    for s in (-1, 1):
        if sling and s > 0:
            continue
        box("strap", (0.07, 0.05, h * 0.9), (s * w * 0.28, d * 0.55, h * 0.5), trim, 0.01)
    if sling:
        box("sling", (0.08, 0.05, h * 1.6), (0, d * 0.55, h * 0.7), trim, 0.01, (0, 0.7, 0))
    box("buckle", (w * 0.2, 0.03, 0.06), (0, -d * 0.79, h * 0.5), mat("blk", (0.05, 0.05, 0.05), 0, 0.5), 0.005)

def worn(name):
    """A helmet from the file scavs wear theirs from (tools/render_loadout.py), turned upright: it's
    kept in the head bone's space, where x is up and y is forward."""
    def make():
        before = set(bpy.data.objects)
        bpy.ops.import_scene.gltf(filepath=os.path.join(SRC, "worn.glb"))
        for o in [o for o in bpy.data.objects if o not in before]:
            if not o.name.startswith(name):
                bpy.data.objects.remove(o, do_unlink=True)
                continue
            # The importer has already turned y-up into z-up: (x, y, z) came in as (x, -z, y).
            o.data.transform(Matrix(((0, -1, 0, 0), (0, 0, -1, 0), (1, 0, 0, 0), (0, 0, 0, 1))) * 0.05)
            o.data.transform(Matrix.Scale(1.0, 4))
    return make

def proc_cash():
    note = mat("note", (0.62, 0.66, 0.52), 0, 0.85)
    band = mat("band", (0.85, 0.82, 0.72), 0, 0.8)
    for i, (x, y, r) in enumerate([(0, 0, 0.05), (0.12, -0.25, -0.15)]):
        box("stack%d" % i, (1.4, 0.65, 0.12), (x, y, 0.06 + 0.125 * i), note, 0.01, (0, 0, r))
        box("band%d" % i, (0.18, 0.66, 0.125), (x, y, 0.06 + 0.125 * i), band, 0.0, (0, 0, r))

def proc_gold():
    gold = mat("gold", (1.0, 0.72, 0.30), 1.0, 0.22)
    n = 46
    for i in range(n):
        t = i / n * 2.2 * math.pi
        rr = 0.22 + 0.06 * t
        x, y = rr * math.cos(t), rr * math.sin(t)
        bpy.ops.mesh.primitive_torus_add(major_radius=0.05, minor_radius=0.014, location=(x, y, 0.02 + (0.01 if i % 2 else 0)),
                                         rotation=(math.pi / 2 if i % 2 else 0, 0, t + math.pi / 2), major_segments=24, minor_segments=10)
        o = bpy.context.object
        o.scale = (1.4, 1, 1)
        o.data.materials.append(gold)
        bpy.ops.object.shade_smooth()
    bpy.ops.mesh.primitive_torus_add(major_radius=0.09, minor_radius=0.02, location=(0.0, 0.0, 0.02))
    bpy.context.object.data.materials.append(gold)

def proc_dogtag():
    """Two stamped steel identity tags, one over the other, on a loop of ball chain."""
    steel = mat("tagsteel", (0.20, 0.205, 0.215), 0.85, 0.5)
    dark = mat("tagdark", (0.10, 0.10, 0.11), 0.6, 0.6)
    for n, (x, y, z, turn) in enumerate(((-0.10, -0.10, 0.03, 0.30), (0.10, -0.16, 0.075, -0.22))):
        rot = Matrix.Translation((x, y, z)) @ Matrix.Rotation(turn, 4, "Z")
        # A plate with round corners.
        w, h, r = 0.23, 0.40, 0.13
        pts = [(cx + r * math.cos(t), cy + r * math.sin(t), 0.015) for q, (cx, cy) in enumerate(((w - r, h - r), (r - w, h - r), (r - w, r - h), (w - r, r - h))) for t in [(q + k / 10) * math.pi / 2 for k in range(11)]]
        me = bpy.data.meshes.new(f"tag{n}")
        me.from_pydata(pts, [], [list(range(len(pts)))])
        o = bpy.data.objects.new(f"tag{n}", me)
        bpy.context.scene.collection.objects.link(o)
        o.data.materials.append(steel)
        sd = o.modifiers.new("thick", "SOLIDIFY"); sd.thickness = 0.03
        bv = o.modifiers.new("edge", "BEVEL"); bv.width = 0.01; bv.segments = 2; bv.limit_method = "ANGLE"
        o.matrix_world = rot
        for k, w in enumerate((0.26, 0.30, 0.22, 0.28)):
            l = box(f"line{n}{k}", (w, 0.035, 0.012), (0, 0, 0), dark, 0.0)
            l.matrix_world = rot @ Matrix.Translation((-0.15 + w / 2, 0.10 - 0.11 * k, 0.018))
        h = cyl(f"hole{n}", 0.035, 0.04, (0, 0, 0), (0, 0, 0), dark, 24)
        h.matrix_world = rot @ Matrix.Translation((0, 0.31, 0.0))
    for i in range(46):
        a = i / 46 * math.tau
        bpy.ops.mesh.primitive_uv_sphere_add(radius=0.024, segments=16, ring_count=10, location=(0.02 + 0.30 * math.sin(a), 0.44 - 0.27 * math.cos(a), 0.06 + 0.02 * math.sin(3 * a)))
        bpy.context.object.data.materials.append(steel)
        bpy.ops.object.shade_smooth()

def proc_batteries():
    body = mat("bb", (0.06, 0.06, 0.07), 0.2, 0.4)
    top = mat("bt", (0.78, 0.42, 0.16), 0.8, 0.35)
    cap = mat("bc", (0.7, 0.7, 0.72), 1.0, 0.3)
    for i in range(4):
        x = -0.36 + 0.24 * i
        cyl("b%d" % i, 0.1, 0.62, (x, 0, 0.31), (0, 0, 0), body)
        cyl("t%d" % i, 0.101, 0.16, (x, 0, 0.56), (0, 0, 0), top)
        cyl("c%d" % i, 0.035, 0.05, (x, 0, 0.64), (0, 0, 0), cap)

def proc_fiber():
    straw = mat("straw", (0.55, 0.47, 0.28), 0, 0.85)
    import random
    random.seed(4)
    for i in range(36):
        a = random.uniform(0, 2 * math.pi); r = random.uniform(0, 0.09)
        cyl("s%d" % i, 0.012, 1.1, (r * math.cos(a), r * math.sin(a), 0.1), (math.pi / 2 + random.uniform(-0.05, 0.05), 0, random.uniform(-0.08, 0.08)), straw, 8)
    cyl("tie", 0.11, 0.06, (0, 0, 0.1), (math.pi / 2, 0, 0), mat("tie", (0.35, 0.25, 0.15), 0, 0.8))

# Field medicine and special rounds (22 Dec).
def proc_tourniquet():
    web = mat("web", (0.045, 0.045, 0.05), 0, 0.85)
    red = mat("redtab", (0.62, 0.08, 0.05), 0, 0.7)
    plastic = mat("windlass", (0.09, 0.09, 0.10), 0.0, 0.42)
    # A folded strap: two layers of webbing with rounded ends, buckle, windlass rod and clip.
    for i, z in enumerate((0.05, 0.16)):
        box("strap%d" % i, (1.0, 0.34, 0.07), (0.03 * i, 0, z), web, 0.03)
    for x in (-0.5, 0.52):
        cyl("fold%s" % x, 0.09, 0.34, (x, 0, 0.105), (math.pi / 2, 0, 0), web)
    box("tab", (0.24, 0.345, 0.03), (0.40, 0, 0.205), red, 0.01)
    box("plate", (0.52, 0.40, 0.05), (-0.12, 0, 0.215), plastic, 0.02)
    cyl("rod", 0.045, 0.72, (-0.12, 0, 0.30), (math.pi / 2, 0, 0.5), plastic)
    for y in (-0.1, 0.1):
        box("clip%s" % y, (0.10, 0.05, 0.12), (0.06, y, 0.28), plastic, 0.015)

def proc_gauze():
    foil = mat("foil", (0.33, 0.36, 0.27), 0.35, 0.38)
    label = mat("lab", (0.86, 0.85, 0.80), 0, 0.75)
    red = mat("redlab", (0.66, 0.10, 0.07), 0, 0.6)
    white = mat("gz", (0.90, 0.89, 0.85), 0, 0.95)
    box("pouch", (0.95, 0.72, 0.16), (0, 0, 0.09), foil, 0.07)
    for x in (-0.5, 0.5):
        box("seal%s" % x, (0.10, 0.74, 0.03), (x, 0, 0.09), foil, 0.01)
    box("label", (0.56, 0.44, 0.012), (0, 0, 0.176), label, 0.004)
    box("stripe", (0.56, 0.11, 0.014), (0, 0.12, 0.178), red, 0.003)
    for i in range(4):
        box("pad%d" % i, (0.46, 0.34, 0.035), (0.34 + 0.012 * i, -0.42, 0.03 + 0.042 * i), white, 0.014, (0, 0, 0.25 + 0.03 * i))

def proc_splint():
    foam = mat("foam", (0.80, 0.38, 0.12), 0, 0.85)
    grey = mat("foamback", (0.30, 0.34, 0.40), 0, 0.85)
    tape = mat("tape", (0.86, 0.84, 0.78), 0, 0.9)
    # A rolled foam splint standing up, with straps round it.
    cyl("roll", 0.34, 1.5, (0, 0, 0.75), (0, 0, 0), foam, 48)
    cyl("core", 0.245, 1.52, (0, 0, 0.75), (0, 0, 0), grey, 48)
    cyl("hole", 0.14, 1.53, (0, 0, 0.75), (0, 0, 0), mat("dk", (0.05, 0.05, 0.05), 0, 0.9), 48)
    box("edge", (0.05, 0.10, 1.5), (0.30, -0.18, 0.75), foam, 0.02, (0, 0, -0.5))
    for z in (0.32, 1.18):
        cyl("strap%s" % z, 0.352, 0.16, (0, 0, z), (0, 0, 0), tape, 48)

def proc_pills():
    glass = mat("amber", (0.42, 0.16, 0.03), 0.0, 0.16)
    cap = mat("cap", (0.88, 0.87, 0.84), 0, 0.5)
    label = mat("plabel", (0.90, 0.89, 0.84), 0, 0.8)
    blue = mat("pblue", (0.12, 0.26, 0.46), 0, 0.7)
    pill = mat("pill", (0.90, 0.90, 0.87), 0, 0.5)
    cyl("bottle", 0.28, 0.66, (-0.08, 0.05, 0.33), m=glass, verts=48)
    cyl("cap", 0.245, 0.20, (-0.08, 0.05, 0.78), m=cap, verts=48)
    cyl("label", 0.287, 0.36, (-0.08, 0.05, 0.33), m=label, verts=48)
    cyl("band", 0.290, 0.09, (-0.08, 0.05, 0.43), m=blue, verts=48)
    for i, (x, y) in enumerate([(0.30, -0.22), (0.44, -0.02), (0.18, -0.40)]):
        cyl("tab%d" % i, 0.085, 0.05, (x, y, 0.03), (0, 0, 0), pill)

def proc_surgical():
    case = mat("case", (0.16, 0.20, 0.17), 0, 0.75)
    inner = mat("inner", (0.09, 0.11, 0.10), 0, 0.9)
    steel = mat("ssteel", (0.80, 0.81, 0.83), 1.0, 0.22)
    red = mat("scross", (0.70, 0.08, 0.06), 0, 0.6)
    # An open roll of instruments.
    box("mat", (2.0, 0.95, 0.06), (0, 0, 0.03), case, 0.03)
    box("felt", (1.86, 0.80, 0.03), (0, 0, 0.065), inner, 0.01)
    box("flap", (0.34, 0.95, 0.13), (-0.98, 0, 0.09), case, 0.05)
    box("c1", (0.17, 0.05, 0.02), (-0.98, 0, 0.165), red, 0.004)
    box("c2", (0.05, 0.17, 0.02), (-0.98, 0, 0.165), red, 0.004)
    # Scalpel, forceps, scissors, clamp: long steel shapes.
    box("sc_h", (0.42, 0.06, 0.03), (-0.45, 0.27, 0.10), steel, 0.012)
    box("sc_b", (0.20, 0.045, 0.012), (-0.15, 0.275, 0.10), steel, 0.005, (0, 0, 0.08))
    for k, y in ((-1, 0.08), (1, 0.08)):
        box("fc%d" % k, (0.78, 0.035, 0.03), (-0.25, y + 0.03 * k, 0.10), steel, 0.01, (0, 0, -0.035 * k))
    for k in (-1, 1):
        box("sx%d" % k, (0.62, 0.05, 0.022), (0.50, 0.17, 0.10 + 0.012 * k), steel, 0.01, (0, 0, 0.16 * k))
        bpy.ops.mesh.primitive_torus_add(major_radius=0.085, minor_radius=0.02, location=(0.17, 0.17 - 0.12 * k, 0.10))
        bpy.context.object.data.materials.append(steel); bpy.ops.object.shade_smooth()
    for k in (-1, 1):
        box("cl%d" % k, (0.86, 0.045, 0.025), (0.12, -0.22, 0.10 + 0.012 * k), steel, 0.01, (0, 0, 0.09 * k))
        bpy.ops.mesh.primitive_torus_add(major_radius=0.075, minor_radius=0.018, location=(-0.36, -0.22 - 0.09 * k, 0.10))
        bpy.context.object.data.materials.append(steel); bpy.ops.object.shade_smooth()
    cyl("spool", 0.10, 0.10, (0.75, -0.22, 0.12), (0, 0, 0), mat("thread", (0.12, 0.25, 0.55), 0, 0.6))

def turned(name, profile, m, seg=64):
    """(radius, height) points turned round the upright axis."""
    bm = bmesh.new()
    vs = [bm.verts.new((r, 0, z)) for r, z in profile]
    es = [bm.edges.new(e) for e in zip(vs, vs[1:])]
    bmesh.ops.spin(bm, geom=vs + es, axis=(0, 0, 1), cent=(0, 0, 0), steps=seg, angle=math.tau)
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-5)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    me = bpy.data.meshes.new(name)
    bm.to_mesh(me)
    o = bpy.data.objects.new(name, me)
    bpy.context.scene.collection.objects.link(o)
    for p in me.polygons:
        p.use_smooth = True
    me.use_auto_smooth = True
    me.auto_smooth_angle = math.radians(40)
    me.materials.append(m)
    return o

def proc_bottle(liquid, cap):
    """A clear drinks bottle, with what's in it (or nothing)."""
    clear = mat("clear", (0.72, 0.80, 0.84), 0.0, 0.08)
    clear.node_tree.nodes["Principled BSDF"].inputs["Alpha"].default_value = 0.30 if liquid else 0.42
    clear.blend_method = "BLEND"
    clear.show_transparent_back = False
    body = [(0.0, 0.0), (0.24, 0.0), (0.29, 0.04)]
    for i in range(7):
        # Ribs round the lower half.
        z = 0.10 + i * 0.085
        body += [(0.295, z), (0.295, z + 0.045), (0.278, z + 0.065)]
    body += [(0.295, 0.72), (0.295, 0.98), (0.27, 1.10), (0.20, 1.24), (0.115, 1.34), (0.10, 1.38), (0.10, 1.47)]
    turned("bottle", body, clear)
    if liquid:
        fill = mat("fill", liquid, 0.0, 0.12)
        turned("liquid", [(0.0, 0.02), (0.25, 0.03), (0.268, 0.08), (0.268, 0.98), (0.25, 1.09), (0.20, 1.20), (0.0, 1.20)], fill)
    label = mat("blabel", (0.80, 0.82, 0.80), 0.0, 0.6)
    turned("label", [(0.298, 0.74), (0.298, 0.96)], label)
    lid = mat("cap", cap, 0.0, 0.4)
    turned("cap", [(0.0, 1.55), (0.118, 1.55), (0.125, 1.535), (0.125, 1.42), (0.105, 1.42)], lid)

def proc_hot_stew():
    """A mess tin of stew with its handle out."""
    tin = mat("tin", (0.34, 0.35, 0.36), 1.0, 0.38)
    soot = mat("soot", (0.05, 0.05, 0.05), 0.3, 0.7)
    gravy = mat("gravy", (0.22, 0.075, 0.018), 0.0, 0.22)
    meat = mat("meat", (0.16, 0.055, 0.025), 0.0, 0.5)
    carrot = mat("carrot", (0.62, 0.20, 0.02), 0.0, 0.45)
    potato = mat("potato", (0.60, 0.44, 0.16), 0.0, 0.5)
    turned("pan", [(0.0, 0.0), (0.42, 0.0), (0.47, 0.04), (0.50, 0.30), (0.53, 0.30), (0.53, 0.32), (0.49, 0.32), (0.455, 0.06), (0.0, 0.05)], tin)
    turned("burnt", [(0.0, -0.004), (0.425, -0.004), (0.474, 0.036), (0.480, 0.09)], soot)
    turned("gravy", [(0.0, 0.235), (0.484, 0.235)], gravy)
    import random
    rnd = random.Random(4)
    for i in range(26):
        a, r = rnd.uniform(0, math.tau), 0.42 * math.sqrt(rnd.random())
        m = [meat, meat, carrot, potato][i % 4]
        box("lump%d" % i, (rnd.uniform(0.07, 0.13), rnd.uniform(0.06, 0.10), 0.07), (r * math.cos(a), r * math.sin(a), 0.235), m, 0.022, (rnd.uniform(-0.4, 0.4), rnd.uniform(-0.4, 0.4), a))
    box("handle", (0.52, 0.075, 0.018), (0.78, 0.0, 0.29), tin, 0.008, (0, 0.06, 0))

def proc_saline():
    bag = mat("bag", (0.72, 0.80, 0.86), 0.0, 0.12)
    label = mat("slabel", (0.93, 0.94, 0.94), 0, 0.7)
    blue = mat("sblue", (0.10, 0.30, 0.55), 0, 0.6)
    tube = mat("tube", (0.80, 0.86, 0.90), 0, 0.2)
    b = box("bag", (0.92, 0.24, 1.3), (0, 0, 1.0), bag, 0.11)
    md = b.modifiers.new("s", "SUBSURF"); md.levels = 2; md.render_levels = 2
    box("seam", (0.80, 0.03, 0.16), (0, 0, 1.68), bag, 0.012)
    cyl("eye", 0.06, 0.05, (0, 0, 1.70), (math.pi / 2, 0, 0), mat("dk2", (0.1, 0.1, 0.1), 0, 0.8))
    box("label", (0.58, 0.02, 0.62), (0, -0.125, 1.02), label, 0.005)
    box("bar", (0.58, 0.022, 0.12), (0, -0.127, 1.24), blue, 0.004)
    for i in range(4):
        box("ln%d" % i, (0.40 - 0.06 * (i % 2), 0.022, 0.018), (-0.04, -0.127, 1.08 - 0.08 * i), mat("ink", (0.3, 0.32, 0.36), 0, 0.8), 0.0)
    for x in (-0.16, 0.16):
        cyl("port%s" % x, 0.05, 0.22, (x, 0, 0.30), m=tube)
    c = bpy.data.curves.new("line", "CURVE"); c.dimensions = "3D"; c.bevel_depth = 0.022
    sp = c.splines.new("BEZIER"); sp.bezier_points.add(3)
    for bp, co in zip(sp.bezier_points, [(-0.16, 0, 0.22), (0.05, -0.25, 0.03), (0.46, -0.05, 0.10), (0.34, -0.34, 0.03)]):
        bp.co = co; bp.handle_left_type = bp.handle_right_type = "AUTO"
    o = bpy.data.objects.new("line", c); bpy.context.scene.collection.objects.link(o); c.materials.append(tube)

def proc_adrenaline():
    body = mat("penbody", (0.86, 0.72, 0.10), 0, 0.42)
    grey = mat("pengrey", (0.20, 0.21, 0.22), 0, 0.5)
    orange = mat("penorange", (0.90, 0.30, 0.06), 0, 0.42)
    label = mat("penlabel", (0.94, 0.93, 0.88), 0, 0.7)
    rot = (0, math.pi / 2, 0.45)
    d = Vector((math.cos(0.45), math.sin(0.45), 0))
    for n, r, l, t, m in (("b", 0.125, 0.78, 0.0, body), ("lab", 0.128, 0.36, -0.02, label), ("cap", 0.135, 0.20, 0.45, grey), ("tip", 0.11, 0.16, -0.46, orange), ("nose", 0.07, 0.08, -0.57, orange)):
        cyl(n, r, l, tuple(d * t + Vector((0, 0, 0.14))), rot, m, 40)

def proc_key(name, tag=None, turn=0.0):
    """A key off Sketchfab. The one on a ring has its printed fob made into a plain plastic tag."""
    def f():
        objs = [o for o in import_gltf(os.path.join(SKETCHFAB, name, "model.glb")) if o.type == "MESH"]
        far = max((o.matrix_world @ Vector(c)).length for o in objs for c in o.bound_box)
        for o in objs:
            if tag and "KeyChainRWS" in o.name:
                o.data.materials.clear()
                o.data.materials.append(mat("tag", tag, 0, 0.45))
            o.data.transform(Matrix.Rotation(turn, 4, "Y") @ Matrix.Scale(1 / far, 4) @ o.matrix_world)
            if tag and "KeyChainRWS" in o.name:
                # Smaller, hanging from the same eye, so the key shows.
                top = max((v.co.copy() for v in o.data.vertices), key=lambda c: c.z)
                o.data.transform(Matrix.Translation(top) @ Matrix.Scale(0.62, 4) @ Matrix.Translation(-top))
            o.parent = None
            o.matrix_world = Matrix.Identity(4)
    return f

def ap(case, tip, slim, n, scale):
    def f():
        c = mat("apcase", case, 0.85, 0.38); t = mat("aptip", tip, 0.6, 0.4)
        for i in range(n):
            cartridge((0.03 * i - 0.06, 0.32 - 0.62 / n * i, 0.07), (math.pi / 2, 0, math.pi / 2 + 0.05 * (i - 2)), scale, c, t, slim)
    return f

def proc_pistol_mag(depth, steel, bullet):
    """A single-stack pistol magazine: folded steel body with witness holes, a toe plate, feed lips
    and the top two rounds."""
    st = mat("magsteel", steel, 0.9, 0.38); dark = mat("maghole", (0.01, 0.01, 0.01), 0.2, 0.8)
    br = mat("magbrass", (0.60, 0.42, 0.17), 1.0, 0.28); tip = mat("magtip", bullet, 1.0, 0.3)
    w, h = 0.0125, 0.092
    lean = 0.20
    body = box("body", (w, depth, h), (0, 0, h / 2), st, 0.0022)
    objs = [body, box("toe", (w * 1.25, depth * 1.28, 0.0055), (0, -0.0015, -0.0015), st, 0.0016)]
    for i in range(5):
        for s in (-1, 1):
            objs.append(cyl("hole", 0.0016, 0.0006, (s * (w / 2), -depth * 0.22, 0.022 + i * 0.013), (0, math.pi / 2, 0), dark, 16))
    objs.append(box("rib", (w * 1.06, depth * 0.10, h * 0.78), (0, depth * 0.27, h * 0.44), st, 0.001))
    for s in (-1, 1):
        objs.append(box("lip", (0.0014, depth * 0.62, 0.009), (s * (w / 2 - 0.0008), depth * 0.14, h + 0.0035), st, 0.0005, (0, s * -0.28, 0)))
    r = 0.0047
    for dz, dy in ((h + 0.0025, 0.0),):
        c = cyl("case", r, depth * 0.62, (0, depth * 0.16 + dy, dz), (math.pi / 2 + 0.06, 0, 0), br, 32)
        n = cyl("nose", r * 0.92, depth * 0.10, (0, -depth * 0.19 + dy, dz + 0.0007), (math.pi / 2 + 0.06, 0, 0), tip, 32)
        bpy.ops.mesh.primitive_uv_sphere_add(radius=r * 0.92, location=(0, -depth * 0.24 + dy, dz + 0.0012)); o = bpy.context.object
        o.scale = (1, 1.35, 1); o.data.materials.append(tip); bpy.ops.object.shade_smooth()
        objs += [c, n, o]
    for o in objs:
        o.rotation_euler.x += lean
        o.location = Matrix.Rotation(lean, 3, "X") @ o.location

def top_rounds(r):
    """The lips of a double-stack magazine with two rounds showing, on top of what's loaded."""
    pts = [o.matrix_world @ v.co for o in bpy.context.scene.objects if o.type == "MESH" for v in o.data.vertices]
    lo = Vector([min(p[i] for p in pts) for i in range(3)]); hi = Vector([max(p[i] for p in pts) for i in range(3)])
    c = (lo + hi) / 2; long = hi.y - lo.y; st = mat("lipsteel", (0.07, 0.07, 0.075), 0.7, 0.4)
    br = mat("rbrass", (0.36, 0.30, 0.17), 1.0, 0.33); tip = mat("rtip", (0.42, 0.22, 0.12), 1.0, 0.3)
    w = 2.9 * r
    for s in (-1, 1):
        box("lip", (0.0016, long * 0.72, 0.010), (c.x + s * w * 0.62, c.y + long * 0.06, hi.z + 0.003), st, 0.0005, (0, -0.35 * s, 0))
    for dx, dz in ((-r * 0.62, 0.0002), (r * 0.62, 0.0046)):
        cyl("case", r, long * 0.60, (c.x + dx, c.y + long * 0.12, hi.z + dz + r * 0.4), (math.pi / 2, 0, 0), br, 32)
        bpy.ops.mesh.primitive_cone_add(radius1=r * 0.95, radius2=r * 0.25, depth=long * 0.24, location=(c.x + dx, c.y - long * 0.30, hi.z + dz + r * 0.4), rotation=(math.pi / 2, 0, 0), vertices=32)
        o = bpy.context.object; o.data.materials.append(tip); bpy.ops.object.shade_smooth()

def proc_slug():
    hull = mat("shull", (0.10, 0.24, 0.13), 0.0, 0.42); brass = mat("sbrass", (0.78, 0.55, 0.22), 1.0, 0.3); lead = mat("lead", (0.42, 0.43, 0.45), 0.9, 0.45)
    for i in range(3):
        y, x = 0.3 - 0.3 * i, 0.05 * (i - 1); rot = (0, math.pi / 2, 0)
        cyl("hull%d" % i, 0.12, 0.58, (x + 0.02, y, 0.12), rot, hull)
        cyl("head%d" % i, 0.125, 0.14, (x - 0.25, y, 0.12), rot, brass)
        cyl("slug%d" % i, 0.095, 0.16, (x + 0.34, y, 0.12), rot, lead)

# ---- the item list ----------------------------------------------------------------------
# id, cells (w, h), source, extra. View "side" = profile (guns, tools), "tq" = three-quarter.
ITEMS = [
    ("wood", (1, 1), proc_logs, dict(view="tq")),
    ("stone", (1, 1), "stone_01", dict(view="tq")),
    ("fiber", (1, 1), proc_fiber, dict(view="tq")),
    ("cloth", (1, 1), proc_cloth, dict(view="tq")),
    ("ironore", (1, 1), "rock_09", dict(view="tq", tint=(0.75, 0.48, 0.36))),
    ("metalparts", (1, 1), proc_parts, dict(view="tq")),
    ("ammo762", (1, 1), proc_ammo762, dict(view="tq")),
    ("ammo9", (1, 1), proc_ammo9, dict(view="tq")),
    ("ammo545", (1, 1), proc_ammo545, dict(view="tq")),
    ("ammo12g", (1, 1), proc_ammo12g, dict(view="tq")),
    ("ammo9x39", (1, 1), proc_ammo9x39, dict(view="tq")),
    ("ammo9x18", (1, 1), proc_ammo9x18, dict(view="tq")),
    ("ammo762x51", (1, 1), proc_ammo762x51, dict(view="tq")),
    # Guns normalised by tools/build_gun.py (assets/guns/<name>.glb, muzzle along -Z).
    ("ak74m", (5, 2), "gun:ak74m", dict(view="side", up="z")),
    ("rpk74", (6, 2), "gun:rpk74", dict(view="side", up="z")),
    ("saiga12", (5, 2), "gun:saiga12", dict(view="side", up="z")),
    ("vityaz", (4, 2), "gun:vityaz", dict(view="side", up="z")),
    # The Western guns, from tools/build_west.py.
    ("m4", (5, 2), "gun:m4", dict(light=1.6, view="side", up="z")),
    ("mp5", (4, 2), "gun:mp5", dict(light=1.6, view="side", up="z")),
    ("sterling", (4, 2), "gun:sterling", dict(light=1.6, view="tq", turn=-62)),
    ("m1911", (2, 1), "gun:m1911", dict(light=1.4, view="side", up="z")),
    ("l85", (5, 2), "gun:l85", dict(light=1.6, view="side", up="z")),
    ("no4", (6, 2), "gun:no4", dict(light=1.4, view="side", up="z")),
    ("magno4", (1, 1), "gun:no4", dict(light=1.9, view="tq", turn=60, keep="Magazine")),
    ("ammo303", (1, 1), proc_ammo303, dict(view="tq")),
    ("magm4", (1, 2), "gun:m4", dict(light=1.9, view="tq", turn=60, keep="Magazine")),
    ("magmp5", (1, 2), "gun:mp5", dict(light=1.9, view="tq", turn=60, keep="Magazine")),
    ("magsterling", (1, 2), "gun:sterling", dict(roll=-90, light=1.9, view="tq", turn=60, keep="Magazine")),
    ("magm1911", (1, 1), "gun:m1911", dict(light=1.9, view="tq", turn=60, keep="Magazine")),
    ("ammo556", (1, 1), proc_ammo556, dict(view="tq")),
    ("ammo45", (1, 1), proc_ammo45, dict(view="tq")),
    ("stechkin", (2, 1), "gun:stechkin", dict(view="side", up="z")),
    ("aks74u", (4, 2), "gun:aks74u", dict(view="side", up="z")),
    ("slr", (5, 2), "gun:slr", dict(light=1.4, view="side", up="z", without=("furniture/black", "Magazine_30"))),
    ("mr133", (5, 1), "gun:mr133", dict(view="side", up="z")),
    ("vss", (5, 2), "gun:vss", dict(view="side", up="z")),
    ("makarov", (2, 1), "gun:makarov", dict(view="side", up="z")),
    ("rifle", (5, 2), "ak_kit", dict(view="side")),
    ("pistol", (2, 1), ("service_pistol", "_a"), dict(view="side")),
    ("hatchet", (2, 1), "hatchet", dict(view="side")),
    ("pickaxe", (3, 1), "miners_pick", dict(view="side")),
    ("bandage", (1, 1), "medical_tape", dict(view="tq")),
    ("medkit", (1, 2), "medical_box", dict(view="top", turn=90)),
    ("tourniquet", (1, 1), proc_tourniquet, dict(view="tq")),
    ("clottinggauze", (1, 1), proc_gauze, dict(view="tq")),
    ("splint", (1, 2), proc_splint, dict(view="tq")),
    ("painkillers", (1, 1), proc_pills, dict(view="tq")),
    ("surgicalkit", (2, 1), proc_surgical, dict(view="tq")),
    ("salinedrip", (1, 2), proc_saline, dict(view="tq")),
    ("adrenaline", (1, 1), proc_adrenaline, dict(view="tq")),
    ("ammo762ap", (1, 1), ap((0.26, 0.28, 0.24), (0.05, 0.05, 0.055), 0.62, 5, 1.35), dict(view="tq")),
    ("ammo545ap", (1, 1), ap((0.24, 0.26, 0.15), (0.05, 0.05, 0.055), 0.5, 6, 1.4), dict(view="tq")),
    ("ammo12gslug", (1, 1), proc_slug, dict(view="tq")),
    # Gun parts: from tools/build_attachments.py, the AKM kit, or a gun's own magazine made longer.
    ("suppressor762", (2, 1), "part:Suppressor762", dict(light=1.9, view="tq", turn=-74)),
    ("suppressor545", (2, 1), "part:Suppressor545", dict(light=1.9, view="tq", turn=-74)),
    ("suppressorpistol", (2, 1), "part:SuppressorPistol", dict(light=1.9, view="tq", turn=-74)),
    ("muzzlebrake", (1, 1), "part:MuzzleBrake", dict(light=1.9, view="tq", turn=80)),
    ("choke", (1, 1), "part:Choke", dict(light=1.9, view="tq", turn=80)),
    ("shelltube", (2, 1), "part:ShellTube", dict(light=1.9, view="tq", turn=-74)),
    ("reddot", (1, 1), "part:RedDot", dict(light=1.9, view="tq", turn=175)),
    ("prismsight", (2, 1), "part:PrismSight", dict(light=1.9, view="tq", turn=-74)),
    ("holosight", (1, 1), "part:HoloSight", dict(light=1.9, view="tq", turn=175)),
    ("longscope", (3, 1), "part:LongScope", dict(light=1.9, view="tq", turn=-74)),
    ("brake556", (1, 1), "part:Brake556", dict(light=1.9, view="tq", turn=80)),
    ("bipod", (2, 1), "part:Bipod", dict(light=1.9, view="tq", turn=-74)),
    ("handstop", (1, 1), "part:HandStop", dict(light=1.9, view="tq", turn=-60)),
    ("weaponlight", (1, 1), "part:WeaponLight", dict(light=1.9, view="tq", turn=80)),
    ("lasersight", (1, 1), "part:LaserSight", dict(light=1.9, view="tq", turn=80)),
    ("fraggrenade", (1, 1), "part:FragGrenade", dict(light=1.9, view="tq", turn=40)),
    ("smokegrenade", (1, 1), "part:SmokeGrenade", dict(light=1.9, view="tq", turn=40)),
    # The magazines the guns come with (mags.rs).
    ("magakm", (1, 2), "kit:mag/steel", dict(light=1.9, view="tq", turn=60)),
    ("mag545", (1, 2), "gun:ak74m", dict(light=1.9, view="tq", turn=60, keep="Magazine")),
    ("magsaiga", (1, 2), "gun:saiga12", dict(light=1.9, view="tq", turn=60, keep="Magazine")),
    ("magvityaz", (1, 2), "gun:vityaz", dict(light=1.9, view="tq", turn=60, keep="Magazine")),
    ("magaps", (1, 1), lambda: proc_pistol_mag(0.034, (0.055, 0.057, 0.062), (0.45, 0.26, 0.15)), dict(light=1.6, view="tq", turn=50)),
    ("vssmag10", (1, 1), "part:VssMag20", dict(light=2.3, view="tq", turn=62, stretch=(0.86, 0.92, 0.66), extra=lambda: top_rounds(0.0046))),
    ("slrmag20", (1, 2), "gun:slr", dict(light=1.9, view="tq", turn=60, keep="Magazine_20")),
    ("magp38", (1, 1), lambda: proc_pistol_mag(0.0285, (0.10, 0.10, 0.105), (0.62, 0.44, 0.20)), dict(light=1.6, view="tq", turn=50)),
    ("magpm", (1, 1), lambda: proc_pistol_mag(0.024, (0.055, 0.057, 0.062), (0.45, 0.26, 0.15)), dict(light=1.6, view="tq", turn=50)),
    ("vssmag20", (1, 2), "part:VssMag20", dict(light=1.9, view="tq", turn=60)),
    ("railhandguard", (2, 1), "kit:handguard/lider", dict(light=1.9, view="tq", turn=-74)),
    ("foregrip", (1, 1), "kit:foregrip/rk1", dict(light=1.9, view="tq", turn=60)),
    ("siderail", (2, 1), "kit:mount/b13", dict(light=1.9, view="tq", turn=-74)),
    ("railcover", (2, 1), "part:RailCover", dict(light=1.9, view="tq", turn=-74)),
    ("slrmag30", (1, 2), "gun:slr", dict(light=1.9, view="tq", turn=60, keep="Magazine_30")),
    ("blackfurniture", (3, 1), "gun:slr", dict(light=1.9, view="side", up="z", keep="furniture/black")),
    ("rubbergrip", (1, 1), "kit:grip/rk3", dict(light=1.9, view="tq", turn=60)),
    ("foldingstock", (2, 1), "kit:stock/pt1", dict(light=1.9, view="tq", turn=-74)),
    ("polymermag", (1, 2), "kit:mag/uspalm", dict(light=1.9, view="tq", turn=60)),
    ("mag762x45", (1, 2), "kit:mag/steel", dict(light=1.9, view="tq", turn=60, stretch=(1, 1.15, 1.38))),
    ("mag545x45", (1, 2), "gun:ak74m", dict(light=1.9, view="tq", turn=60, keep="Magazine", stretch=(1, 1.15, 1.38))),
    ("cannedstew", (1, 1), ("long_life_food", "beans"), dict(view="tq")),
    ("crackers", (1, 1), proc_crackers, dict(view="tq")),
    ("water", (1, 2), lambda: proc_bottle((0.30, 0.52, 0.66), (0.10, 0.25, 0.55)), dict(view="tq")),
    ("emptybottle", (1, 2), lambda: proc_bottle(None, (0.10, 0.25, 0.55)), dict(view="tq")),
    ("lakewater", (1, 2), lambda: proc_bottle((0.20, 0.17, 0.06), (0.10, 0.25, 0.55)), dict(view="tq")),
    ("pinetea", (1, 2), lambda: proc_bottle((0.50, 0.36, 0.04), (0.12, 0.30, 0.14)), dict(view="tq")),
    ("hotstew", (1, 1), proc_hot_stew, dict(view="tq")),
    ("slingbag", (3, 3), lambda: proc_pack((0.6, 0.3, 0.7), (0.17, 0.19, 0.21), False, True), dict(view="tq")),
    # Backpacks and rigs from Sketchfab (CC-BY, see CREDITS.md), downloaded
    # to incoming/sketchfab/<name>/model.glb (or wherever SKETCHFAB_DIR says).
    ("hikingpack", (3, 4), "sketchfab:b1_soviet_pack", dict(view="tq")),
    ("assaultpack", (4, 4), "sketchfab:b4_military_pack", dict(view="tq")),
    ("raidpack", (4, 5), "sketchfab:b6_explorer_pack", dict(view="tq")),
    ("fieldrucksack", (5, 5), "sketchfab:b3_italian_pack", dict(view="tq", drop=("Object_64", "Object_79"))),
    ("duffelbag", (5, 3), "sketchfab:b5_duffel", dict(view="tq")),
    ("chestrig", (3, 2), "sketchfab:r4_chest_rig", dict(view="front")),
    ("tacticalvest", (3, 3), "sketchfab:r2_tactical_vest", dict(view="front")),
    ("platecarrier", (3, 3), "sketchfab:r5_vest_pack", dict(view="front", keep="Vest_Vest_0")),
    ("armorcarrier", (3, 3), "sketchfab:r6_carrier", dict(view="front")),
    ("steelhelmet", (2, 2), worn("steelhelmet"), dict(view="tq")),
    ("compositehelmet", (2, 2), worn("compositehelmet"), dict(view="tq")),
    ("assaulthelmet", (2, 2), worn("assaulthelmet"), dict(view="tq")),
    ("cash", (1, 1), proc_cash, dict(view="tq")),
    ("wristwatch", (1, 1), "digital_wrist_watch", dict(view="tq")),
    ("goldchain", (1, 1), proc_gold, dict(view="top")),
    ("fuelcan", (2, 2), "metal_jerrycan_green", dict(view="tq")),
    ("chemistkey", (1, 1), proc_key("key_ring", (0.05, 0.30, 0.14)), dict(view="front", turn=-35)),
    ("cratekey", (1, 1), proc_key("key_ring", (0.75, 0.46, 0.04)), dict(view="front", turn=-35)),
    ("safekey", (1, 1), proc_key("key_old", turn=-0.7), dict(view="side", up="z", light=1.5, tint=(2.6, 2.4, 2.2))),
    ("batteries", (1, 1), proc_batteries, dict(view="tq")),
    ("dogtag", (1, 1), proc_dogtag, dict(view="top")),
    ("circuitboard", (1, 1), "circuit_board", dict(view="tq")),
    ("intelfolder", (2, 1), ("binder_notebook", "closed"), dict(view="tq", turn=90)),
]

AK_CLASSIC = {"base/akm", "muzzle/slant", "grip/bakelite", "stock/wood", "handguard/wood", "dustcover/akm", "mag/steel"}

SKETCHFAB = os.environ.get("SKETCHFAB_DIR", "incoming/sketchfab")
GUNS_DIR = os.environ.get("GUNS_DIR", os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "assets", "guns"))

def load_source(src, opts=None):
    if callable(src):
        src()
        return
    if isinstance(src, str) and src.split(":")[0] in ("gun", "part", "kit"):
        kind, name = src.split(":", 1)
        want = {"gun": (opts or {}).get("keep"), "part": "part/" + name, "kit": name}[kind]
        path = {"gun": name, "part": "attachments", "kit": "ak_kit"}[kind] + ".glb"
        import_gltf(os.path.join(GUNS_DIR, path), keep=(lambda n: n.split(".")[0] == want or (kind == "gun" and n.startswith(want))) if want else None)
        for o in list(bpy.context.scene.objects):
            if o.name.split(".")[0] in (opts or {}).get("without", ()):
                bpy.data.objects.remove(o, do_unlink=True)
        if "stretch" in (opts or {}):
            for o in bpy.context.scene.objects:
                if o.type == "MESH":
                    o.data.transform(o.matrix_world)
                    o.matrix_world = Matrix.Identity(4)
                    o.data.transform(Matrix.Diagonal((*opts["stretch"], 1)))
        return
    if isinstance(src, str) and src.startswith("sketchfab:"):
        objs = import_gltf(os.path.join(SKETCHFAB, src.split(":", 1)[1], "model.glb"))
        plain(src, objs)
        for o in list(objs):
            # The importer's bone-shape sphere is hidden but would still be framed.
            keep = (opts or {}).get("keep")
            if o.type == "MESH" and (o.name in (opts or {}).get("drop", ()) or (keep and not o.name.startswith(keep)) or o.name.startswith("Icosphere") or not o.visible_get()):
                bpy.data.objects.remove(o, do_unlink=True)
        return
    node = None
    if isinstance(src, tuple):
        src, node = src
    if src == "ak_kit":
        objs = import_gltf(os.path.join(SRC, "ak_kit.glb"))
        for o in list(objs):
            if o.type == "MESH":
                top = o
                while top.parent:
                    top = top.parent
                names = {o.name.split(".")[0], top.name.split(".")[0], (o.parent.name.split(".")[0] if o.parent else "")}
                if not names & AK_CLASSIC:
                    bpy.data.objects.remove(o, do_unlink=True)
        return
    if src == "pistol":
        objs = import_gltf(os.path.join(SRC, "pistol.glb"))
        cols = {"Black": ((0.03, 0.03, 0.035), 0.1, 0.45), "Black2": ((0.05, 0.05, 0.055), 0.2, 0.4), "Metal": ((0.5, 0.5, 0.52), 1.0, 0.3),
                "DarkMetal": ((0.12, 0.12, 0.13), 1.0, 0.35), "DarkWood": ((0.12, 0.07, 0.04), 0.0, 0.5)}
        for o in objs:
            if o.type == "MESH":
                c = cols.get(o.name.split(".")[0], ((0.05, 0.05, 0.05), 0.2, 0.5))
                o.data.materials.clear()
                o.data.materials.append(mat(o.name, *c))
        return
    import_gltf(os.path.join(SRC, src, "model.gltf"), keep=(lambda n: node in n) if node else None)

def render(item_id, cells, src, opts):
    reset()
    load_source(src, opts)
    if "extra" in opts:
        opts["extra"]()
    meshes = [o for o in bpy.context.scene.objects if o.type in ("MESH", "CURVE")]
    if "tint" in opts:
        tint_all([o for o in meshes if o.type == "MESH"], opts["tint"])
    if "recolor" in opts:
        recolor_all([o for o in meshes if o.type == "MESH"], opts["recolor"])
    # Gather world-space points to frame the item.
    dg = bpy.context.evaluated_depsgraph_get()
    pts = []
    for o in meshes:
        e = o.evaluated_get(dg)
        try:
            me = e.to_mesh()
        except RuntimeError:
            continue
        mw = e.matrix_world
        pts += [mw @ v.co for v in me.vertices]
        e.to_mesh_clear()
    lo = Vector((min(p.x for p in pts), min(p.y for p in pts), min(p.z for p in pts)))
    hi = Vector((max(p.x for p in pts), max(p.y for p in pts), max(p.z for p in pts)))
    c = (lo + hi) / 2
    size = hi - lo
    # Put everything under an empty so it can be turned to suit the picture.
    bpy.ops.object.empty_add(location=c)
    root = bpy.context.object
    for o in list(bpy.context.scene.objects):
        if o.parent is None and o is not root:
            o.parent = root
            o.matrix_parent_inverse = root.matrix_world.inverted()
    root.location = (0, 0, 0)
    view = opts.get("view", "tq")
    aspect = cells[0] / cells[1]
    # Long axis of the model goes along the picture's long axis.
    ext = sorted([(size.x, "x"), (size.y, "y"), (size.z, "z")], reverse=True)
    if view == "side":
        # Profile: longest axis horizontal (camera X), second longest vertical.
        long_ax = ext[0][1]
        up_ax = opts.get("up") or next(a for _, a in ext if a != long_ax)
        axes = {"x": Vector((1, 0, 0)), "y": Vector((0, 1, 0)), "z": Vector((0, 0, 1))}
        a, b = axes[long_ax], axes[up_ax]
        n = a.cross(b)
        m = Matrix((a, b, n)).to_4x4()  # rows: model axes -> camera x, y, z
        root.matrix_world = m
        # Guns point muzzle-right in Tarkov icons; flip if the model's +long is the stock.
        if opts.get("flip"):
            root.matrix_world = Matrix.Rotation(math.pi, 4, "Y") @ root.matrix_world
        cam_rot = Euler((0, 0, 0))
        cam_dir = Vector((0, 0, 1))
        world_up = Vector((0, 1, 0))
    else:
        turn = math.radians(opts.get("turn", 0))
        root.rotation_euler = (0, math.radians(opts.get("roll", 0)), turn)
        if view == "top":
            cam_dir = Vector((0, -0.25, 1)).normalized()
        elif view == "front":
            cam_dir = Vector((0.25, -1, 0.35)).normalized()
        else:
            cam_dir = Vector((0.55, -0.9, 0.75)).normalized()
        world_up = Vector((0, 0, 1))
    bpy.context.view_layer.update()
    # Camera looking down -cam_dir at the origin, orthographic, framed to the item.
    cam_data = bpy.data.cameras.new("cam")
    cam_data.type = "ORTHO"
    cam = bpy.data.objects.new("cam", cam_data)
    bpy.context.scene.collection.objects.link(cam)
    z = cam_dir
    x = world_up.cross(z).normalized() if abs(world_up.dot(z)) < 0.99 else Vector((1, 0, 0))
    y = z.cross(x)
    R = Matrix((x, y, z)).transposed().to_4x4()
    # Project points to camera space to frame them.
    dg = bpy.context.evaluated_depsgraph_get()
    pts = []
    for o in meshes:
        e = o.evaluated_get(dg)
        try:
            me = e.to_mesh()
        except RuntimeError:
            continue
        mw = e.matrix_world
        pts += [mw @ v.co for v in me.vertices]
        e.to_mesh_clear()
    inv = R.inverted()
    q = [inv @ p for p in pts]
    qx = [p.x for p in q]; qy = [p.y for p in q]; qz = [p.z for p in q]
    cx, cy = (min(qx) + max(qx)) / 2, (min(qy) + max(qy)) / 2
    wx, wy = max(qx) - min(qx), max(qy) - min(qy)
    margin = 1.12
    # Blender's ortho scale spans the picture's longer side.
    scale = (max(wx, wy * aspect) if aspect >= 1 else max(wy, wx / aspect)) * margin
    cam_data.ortho_scale = scale
    centre = R @ Vector((cx, cy, max(qz) + 5.0))
    cam.matrix_world = Matrix.Translation(centre) @ R
    cam_data.clip_end = 100
    bpy.context.scene.camera = cam
    # Lights: soft key from top-left-front, fill, rim from behind.
    def light(name, kind, energy, direction, size=2.0, color=(1, 1, 1)):
        ld = bpy.data.lights.new(name, kind)
        ld.energy = energy
        ld.color = color
        if kind == "SUN":
            ld.angle = math.radians(size)
        lo_ = bpy.data.objects.new(name, ld)
        bpy.context.scene.collection.objects.link(lo_)
        d = Vector(direction).normalized()
        lo_.rotation_euler = d.to_track_quat("Z", "Y").to_euler()
        return lo_
    key_dir = R @ Vector((-0.6, 0.8, 0.9))
    lit = opts.get("light", 1.0)
    light("key", "SUN", 3.2 * lit, key_dir, 8, (1.0, 0.97, 0.92))
    light("rim", "SUN", 1.4 * lit, R @ Vector((0.7, 0.5, -0.8)), 10, (0.85, 0.9, 1.0))
    light("fill", "SUN", 0.6 * lit, R @ Vector((0.8, -0.3, 0.6)), 20)
    s = bpy.context.scene
    s.render.resolution_x = PX * cells[0]
    s.render.resolution_y = PX * cells[1]
    s.render.resolution_percentage = 100
    s.render.filepath = os.path.join(OUT, item_id + ".png")
    bpy.ops.render.render(write_still=True)
    print("ICON", item_id, s.render.resolution_x, s.render.resolution_y)

os.makedirs(OUT, exist_ok=True)
for item_id, cells, src, opts in ITEMS:
    if ONLY and item_id not in ONLY:
        continue
    try:
        render(item_id, cells, src, dict(opts))
    except Exception as e:
        import traceback
        traceback.print_exc()
        print("ICONFAIL", item_id, e)
