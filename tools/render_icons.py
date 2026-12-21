"""Render inventory item pictures with Blender (Eevee: clean, no sampling noise).

    DISPLAY=:99 blender -b --python tools/render_icons.py -- SRC_DIR OUT_DIR [ids...]

SRC_DIR holds Poly Haven 1k glTF folders (`<id>/model.gltf` with textures) and the game's
`ak_kit.glb` / `pistol.glb`. Each picture is `cells` grid cells big at PX pixels per cell (the
game shows them at 46 px per cell, so they stay sharp up to about 2x UI scale). Items with no
free model are built here from simple shapes (cloth, parts, ammo cartons, packs, cash...).
"""
import bpy, bmesh, sys, os, math, json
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
    # Guns normalised by tools/build_gun.py (assets/guns/<name>.glb, muzzle along -Z).
    ("ak74m", (5, 2), "gun:ak74m", dict(view="side", up="z")),
    ("aks74u", (4, 2), "gun:aks74u", dict(view="side", up="z")),
    ("mr133", (5, 1), "gun:mr133", dict(view="side", up="z")),
    ("vss", (5, 2), "gun:vss", dict(view="side", up="z")),
    ("makarov", (2, 1), "gun:makarov", dict(view="side", up="z")),
    ("rifle", (5, 2), "ak_kit", dict(view="side")),
    ("pistol", (2, 1), ("service_pistol", "_a"), dict(view="side")),
    ("hatchet", (2, 1), "hatchet", dict(view="side")),
    ("pickaxe", (3, 1), "picke_dirty_01", dict(view="side")),
    ("bandage", (1, 1), "medical_tape", dict(view="tq")),
    ("medkit", (1, 2), "medical_box", dict(view="tq", turn=90)),
    ("cannedstew", (1, 1), ("long_life_food", "beans"), dict(view="tq")),
    ("crackers", (1, 1), proc_crackers, dict(view="tq")),
    ("water", (1, 2), "plastic_bottle_gallon", dict(view="tq")),
    ("slingbag", (3, 3), lambda: proc_pack((0.6, 0.3, 0.7), (0.17, 0.19, 0.21), False, True), dict(view="tq")),
    # Backpacks and rigs from Sketchfab (CC-BY / Free Standard, see CREDITS.md), downloaded
    # to Game Project/incoming/sketchfab/<name>/model.glb.
    ("hikingpack", (3, 4), "sketchfab:b1_soviet_pack", dict(view="tq")),
    ("assaultpack", (4, 4), "sketchfab:b4_military_pack", dict(view="tq")),
    ("raidpack", (4, 5), "sketchfab:b6_explorer_pack", dict(view="tq")),
    ("fieldrucksack", (5, 5), "sketchfab:b3_italian_pack", dict(view="tq", drop=("Object_64", "Object_79"))),
    ("duffelbag", (5, 3), "sketchfab:b5_duffel", dict(view="tq")),
    ("chestrig", (3, 2), "sketchfab:r4_chest_rig", dict(view="front")),
    ("tacticalvest", (3, 3), "sketchfab:r2_tactical_vest", dict(view="front")),
    ("platecarrier", (3, 3), "sketchfab:r5_vest_pack", dict(view="front", keep="Vest_Vest_0")),
    ("armorcarrier", (3, 3), "sketchfab:r3_armor_carrier", dict(view="front")),
    ("cash", (1, 1), proc_cash, dict(view="tq")),
    ("wristwatch", (1, 1), "digital_wrist_watch", dict(view="tq")),
    ("goldchain", (1, 1), proc_gold, dict(view="top")),
    ("batteries", (1, 1), proc_batteries, dict(view="tq")),
    ("circuitboard", (1, 1), "circuit_board", dict(view="tq")),
    ("intelfolder", (2, 1), ("binder_notebook", "closed"), dict(view="tq", turn=90)),
]

AK_CLASSIC = {"base/akm", "muzzle/slant", "grip/bakelite", "stock/wood", "handguard/wood", "dustcover/akm", "mag/steel"}

SKETCHFAB = os.environ.get("SKETCHFAB_DIR", "/mnt/project-files/Game Project/incoming/sketchfab")
GUNS_DIR = os.environ.get("GUNS_DIR", os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "assets", "guns"))

def load_source(src, opts=None):
    if callable(src):
        src()
        return
    if isinstance(src, str) and src.startswith("gun:"):
        import_gltf(os.path.join(GUNS_DIR, src.split(":", 1)[1] + ".glb"))
        return
    if isinstance(src, str) and src.startswith("sketchfab:"):
        objs = import_gltf(os.path.join(SKETCHFAB, src.split(":", 1)[1], "model.glb"))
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
        root.rotation_euler = (0, 0, turn)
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
    light("key", "SUN", 3.2, key_dir, 8, (1.0, 0.97, 0.92))
    light("rim", "SUN", 1.4, R @ Vector((0.7, 0.5, -0.8)), 10, (0.85, 0.9, 1.0))
    light("fill", "SUN", 0.6, R @ Vector((0.8, -0.3, 0.6)), 20)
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
