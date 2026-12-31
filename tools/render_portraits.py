"""render_portraits.py: head and shoulders of everybody you can talk to or trade with, for the trade
screen, by lamplight against the dark.

    blender -b --python tools/render_portraits.py -- OUT_DIR [size] [names...]
"""
import json
import math
import os
import re
import struct
import sys
import tempfile

import bpy
import numpy as np
from mathutils import Matrix, Vector
from PIL import Image, ImageFilter

HERE = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "assets", "characters")
argv = sys.argv[sys.argv.index("--") + 1 :]
OUT, SIZE = argv[0], int((argv + ["640"])[1])
SRC = open(os.path.join(HERE, "..", "..", "src", "story.rs")).read()
# Who's who, and whose model they are. (The stallholders go by their model's name.)
MODEL = dict(re.findall(r'Person \{ id: "(\w+)".*?model: "characters/(\w+)\.glb"', SRC))
WEARS = {k: [w.strip().lower() for w in v.split(",") if w.strip()] for k, v in re.findall(r'\("(\w+)", &\[([\w, ]*)\]\)', open(os.path.join(HERE, "..", "..", "src", "attire.rs")).read())}
STALLS = ["folk_porter", "folk_townswoman", "folk_drover", "folk_nurse", "folk_wood", "folk_runner"]
NAMES = argv[2:] or [*MODEL, *STALLS]
SLIGHT = re.findall(r"\w+", re.search(r"SLIGHT: [^=]*= &?\[(.*?)\];", open(os.path.join(HERE, "..", "..", "src", "attire.rs")).read())[1])
# What's behind them: a wall, and what's stacked against it.
WALLS = ["weathered_planks", "box_profile_metal_sheet", "dark_brick_wall", "brushed_concrete_2", "painted_plaster_wall", "rustic_stone_wall_02"]
THINGS = ["wooden_military_crate", "old_military_crate", "cardboard_box_01", "metal_toolbox", "metal_jerrycan", "vintage_radio_transceiver", "plastic_crate_01", "medical_box", "vintage_suitcase", "small_lpg_tank"]
AT = {"mara": (0, [0, 8, 7, 4]), "corwin": (0, [4, 9, 0, 3]), "varley": (3, [0, 1, 5, 1]), "tallow": (1, [3, 9, 6, 2]), "hester": (1, [5, 0, 4, 2]), "lammas": (5, [8, 0, 8, 2]), "quill": (2, [5, 3, 6, 5]), "strand": (3, [1, 0, 5, 1]), "isolde": (4, [7, 2, 7, 8]), "wynn": (2, [5, 8, 2, 5]), "crispin": (1, [3, 6, 3, 4]), "posy": (4, [6, 2, 2, 8])}


def joint(path, name):
    """Where a bone was when the skin was hung on it, in the file's own space."""
    raw = open(path, "rb").read()
    n = struct.unpack("<I", raw[12:16])[0]
    g, blob = json.loads(raw[20 : 20 + n]), raw[28 + n :]
    for s in g["skins"]:
        for k, j in enumerate(s["joints"]):
            if g["nodes"][j].get("name") == name:
                a = g["accessors"][s["inverseBindMatrices"]]
                at = g["bufferViews"][a["bufferView"]].get("byteOffset", 0) + a.get("byteOffset", 0) + 64 * k
                m = struct.unpack("<16f", blob[at : at + 64])
                return Matrix([m[i::4] for i in range(4)]).inverted()


# glTF's Y is up and Blender's Z is.
UP = Matrix(((1, 0, 0, 0), (0, 0, -1, 0), (0, 1, 0, 0), (0, 0, 0, 1)))


def put_on(rig, path, wears):
    if not wears:
        return
    shift = {}
    for part, name in (("chest", "Bip01 Spine2"), ("head", "Bip01 Head")):
        b = rig.data.bones[name]
        shift[part] = rig.matrix_world @ rig.pose.bones[name].matrix @ b.matrix_local.inverted() @ rig.matrix_world.inverted() @ UP @ joint(path, name)
    for f in ("worn", "gear"):
        had = set(bpy.data.objects)
        bpy.ops.import_scene.gltf(filepath=os.path.join(HERE, f + ".glb"))
        for o in [o for o in bpy.data.objects if o not in had]:
            if o.type != "MESH" or o.name.split(".")[0] not in wears:
                bpy.data.objects.remove(o)
                continue
            o.data.transform(UP.inverted())
            if os.path.basename(path)[:-4] in SLIGHT and o.name.split(".")[0] not in ON_HEAD:
                # (KEEP IN STEP WITH attire.rs.)
                o.data.transform(Matrix.Translation((-1.0, 0, 0)) @ Matrix.Diagonal((0.88, 0.86, 0.84, 1)))
            o.parent = None
            kind = "head" if o.name.split(".")[0] in ON_HEAD else "chest"
            o.matrix_world = shift[kind]


ON_HEAD = "tankercap riothelmet airbornehelmet highcuthelmet bunkerhelmet furhat beanie boonie ballcap patrolheadset crewheadset raidheadset balaclava shemagh bandana respirator gasmask faceguard sunglasses shootingglasses ballisticgoggles weldgoggles nightgoggles steelhelmet compositehelmet assaulthelmet".split()


def prop(name, at, yaw, size=1.0):
    d = os.path.join(HERE, "..", "models", name)
    g = json.load(open(os.path.join(d, "model.gltf")))
    for im in g["images"]:
        im["uri"] = next(k for k in ("diff", "arm", "nor") if k in os.path.basename(im["uri"])) + ".jpg"
        im["mimeType"] = "image/jpeg"
    for b in g["buffers"]:
        b["uri"] = "model.bin"
    for t in g["textures"]:
        e = t.pop("extensions", {}).get("KHR_texture_basisu")
        if e:
            t["source"] = e["source"]
    for k in ("extensionsUsed", "extensionsRequired"):
        g[k] = [e for e in g.get(k, []) if e != "KHR_texture_basisu"]
        if not g[k]:
            del g[k]
    with tempfile.TemporaryDirectory() as t:
        for f in os.listdir(d):
            if not f.endswith((".gltf", ".ktx2")):
                os.symlink(os.path.join(os.path.abspath(d), f), os.path.join(t, f))
        json.dump(g, open(os.path.join(t, "model.gltf"), "w"))
        had = set(bpy.data.objects)
        bpy.ops.import_scene.gltf(filepath=os.path.join(t, "model.gltf"))
        for im in bpy.data.images:
            if im.source == "FILE" and not im.packed_file:
                im.pack()
    new = [o for o in bpy.data.objects if o not in had]
    bpy.context.view_layer.update()
    pts = [o.matrix_world @ Vector(c) for o in new if o.type == "MESH" for c in o.bound_box]
    lo = Vector([min(p[k] for p in pts) for k in range(3)])
    hi = Vector([max(p[k] for p in pts) for k in range(3)])
    mid = Vector(((lo.x + hi.x) / 2, (lo.y + hi.y) / 2, lo.z))
    m = Matrix.Translation(at) @ Matrix.Rotation(yaw, 4, "Z") @ Matrix.Scale(size, 4) @ Matrix.Translation(-mid)
    for o in new:
        if o.parent is None:
            o.matrix_world = m @ o.matrix_world
    return (hi.z - lo.z) * size


def den(who, at, turn):
    """The wall behind, and a shelf of what they have."""
    wall, things = AT.get(who, (sum(map(ord, who)) % len(WALLS), [(sum(map(ord, who)) * k + k) % len(THINGS) for k in (3, 5, 7, 11)]))
    back = Vector((-math.sin(turn), math.cos(turn), 0))
    across = Vector((math.cos(turn), math.sin(turn), 0))
    bpy.ops.mesh.primitive_plane_add(size=5)
    o = bpy.context.object
    o.matrix_world = Matrix.Translation(at + back * 1.55) @ Matrix.Rotation(turn, 4, "Z") @ Matrix.Rotation(math.pi / 2, 4, "X")
    m = bpy.data.materials.new("wall")
    m.use_nodes = True
    n, l = m.node_tree.nodes, m.node_tree.links
    im, co, mp = n.new("ShaderNodeTexImage"), n.new("ShaderNodeTexCoord"), n.new("ShaderNodeMapping")
    im.image = bpy.data.images.load(os.path.abspath(os.path.join(HERE, "..", "textures", WALLS[wall], "diff.jpg")))
    mp.inputs["Scale"].default_value = (2.6, 2.6, 1)
    l.new(co.outputs["UV"], mp.inputs[0])
    l.new(mp.outputs[0], im.inputs[0])
    l.new(im.outputs[0], n["Principled BSDF"].inputs["Base Color"])
    n["Principled BSDF"].inputs["Roughness"].default_value = 0.9
    o.data.materials.append(m)
    yaw = turn
    for row, z in enumerate((-0.42, 0.06)):
        bpy.ops.mesh.primitive_cube_add(size=1)
        b = bpy.context.object
        b.matrix_world = Matrix.Translation(at + back * 1.3 + Vector((0, 0, z - 0.02))) @ Matrix.Rotation(turn, 4, "Z") @ Matrix.Diagonal((3.4, 0.4, 0.035, 1))
        b.data.materials.append(m)
        for k in range(2):
            t = THINGS[things[row * 2 + k]]
            prop(t, at + back * 1.28 + across * ((-0.34, 0.36)[k] + 0.05 * row) + Vector((0, 0, z)), yaw + (0.25, -0.35)[k], 0.72)


def lamp(at, to, watts, size, colour):
    d = bpy.data.lights.new("l", "AREA")
    d.energy, d.size, d.color = watts, size, colour
    o = bpy.data.objects.new("l", d)
    o.location = at
    o.rotation_euler = (Vector(to) - Vector(at)).to_track_quat("-Z", "Y").to_euler()
    bpy.context.scene.collection.objects.link(o)


for i, who in enumerate(NAMES):
    name = MODEL.get(who, who)
    path = os.path.join(HERE, name + ".glb")
    bpy.ops.wm.read_factory_settings(use_empty=True)
    sc = bpy.context.scene
    sc.render.engine = "CYCLES"
    sc.cycles.samples, sc.cycles.max_bounces, sc.cycles.use_denoising = 200, 4, False
    sc.cycles.sample_clamp_indirect, sc.cycles.sample_clamp_direct = 0.4, 3.0
    sc.render.resolution_x, sc.render.resolution_y = SIZE * 4 // 5, SIZE
    sc.view_settings.view_transform, sc.view_settings.look = "Filmic", "Medium High Contrast"
    sc.render.film_transparent = False
    bpy.ops.import_scene.gltf(filepath=path)
    for o in list(bpy.data.objects):
        if o.type == "MESH" and not o.data.materials:
            bpy.data.objects.remove(o)
    rig = next((o for o in bpy.data.objects if o.type == "ARMATURE"), None)
    if rig:
        bones = rig.pose.bones
        # (The soldiers' clips have them holding a rifle there isn't.)
        if name.startswith(("soldier", "scav")) and rig.animation_data:
            rig.animation_data_clear()
            for b in bones:
                b.matrix_basis.identity()
            bpy.context.view_layer.update()
        # Arms down out of the way, where the file only has them held out.
        if not rig.animation_data or not rig.animation_data.action:
            for side, s in (("L", 1), ("R", -1)):
                b = next((b for b in bones if b.name.endswith(f"{side} UpperArm")), None)
                if b:
                    world = rig.matrix_world @ b.matrix
                    head = world.translation.copy()
                    tail = (rig.matrix_world @ next(k for k in bones if k.name.endswith(f"{side} Forearm")).matrix).translation
                    d = (tail - head).normalized()
                    want = Vector((d.x * 0.22, 0.02, -1)).normalized()
                    q = d.rotation_difference(want).to_matrix().to_4x4()
                    b.matrix = rig.matrix_world.inverted() @ Matrix.Translation(head) @ q @ Matrix.Translation(-head) @ world
                    bpy.context.view_layer.update()
        head = next((b for b in bones if b.name.endswith("Head")), None)
        at = rig.matrix_world @ head.matrix.translation if head else Vector((0, 0, 1.6))
        put_on(rig, path, WEARS.get(who, []))
    for m in bpy.data.materials:
        b = m.node_tree and m.node_tree.nodes.get("Principled BSDF")
        if b:
            b.inputs["Roughness"].default_value = 0.62 if "head" in m.name else 0.85
            if "head" in m.name:
                b.inputs["Subsurface Weight"].default_value = 0.08
                b.inputs["Subsurface Radius"].default_value = (0.012, 0.004, 0.002)
    at.z += 0.075
    turn = -0.42 if i % 2 else 0.38
    eye = at + Vector((math.sin(turn) * 1.75, -math.cos(turn) * 1.75, 0.03))
    c = bpy.data.cameras.new("c")
    c.lens, c.sensor_width, c.sensor_fit = 62, 36, "VERTICAL"
    c.sensor_height = 24
    c.dof.use_dof, c.dof.focus_distance, c.dof.aperture_fstop = True, 1.68, 2.2
    o = bpy.data.objects.new("c", c)
    o.location = eye
    o.rotation_euler = (at + Vector((0, 0, -0.13)) - eye).to_track_quat("-Z", "Y").to_euler()
    sc.collection.objects.link(o)
    sc.camera = o
    side = 1 if turn > 0 else -1
    lamp(at + Vector((-side * 1.1, -1.1, 0.7)), at, 26, 0.55, (1.0, 0.80, 0.58))
    lamp(at + Vector((side * 1.0, 0.9, 0.6)), at, 46, 0.4, (0.62, 0.76, 1.0))
    lamp(at + Vector((side * 1.2, -1.2, -0.3)), at, 3.5, 0.9, (0.75, 0.82, 0.9))
    den(who, Vector(at), turn)
    lamp(at + Vector((math.sin(-turn) * 0.9 + side * 0.9, 0.95 * math.cos(turn), 0.75)), at + Vector((-math.sin(turn) * 1.5, math.cos(turn) * 1.5, -0.1)), 9, 0.3, (1.0, 0.72, 0.42))
    # And the dark round it.
    w = bpy.data.worlds.new("w")
    sc.world = w
    w.use_nodes = True
    n, l = w.node_tree.nodes, w.node_tree.links
    t, r, v = n.new("ShaderNodeTexCoord"), n.new("ShaderNodeValToRGB"), n.new("ShaderNodeVectorMath")
    v.operation = "DISTANCE"
    v.inputs[1].default_value = (0.42, 0.58, 0)
    l.new(t.outputs["Window"], v.inputs[0])
    l.new(v.outputs["Value"], r.inputs[0])
    r.color_ramp.elements[0].color, r.color_ramp.elements[1].color = (0.060, 0.056, 0.046, 1), (0.007, 0.0075, 0.007, 1)
    r.color_ramp.elements[1].position = 0.62
    l.new(r.outputs[0], n["Background"].inputs[0])
    sc.render.image_settings.file_format, sc.render.image_settings.quality = "JPEG", 92
    sc.render.filepath = os.path.abspath(os.path.join(OUT, who + ".jpg"))
    bpy.ops.render.render(write_still=True)
    # Take out what few bright specks are left.
    px = Image.open(sc.render.filepath).convert("RGB")
    a, calm = np.asarray(px).astype(int), np.asarray(px.filter(ImageFilter.MedianFilter(5))).astype(int)
    odd = np.abs(a - calm).max(2) > 22
    a[odd] = calm[odd]
    Image.fromarray(a.astype(np.uint8)).save(sc.render.filepath, quality=91)
