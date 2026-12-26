"""render_portraits.py: head and shoulders of everybody you can talk to or trade with, for the trade
screen, by lamplight against the dark.

    blender -b --python tools/render_portraits.py -- OUT_DIR [size] [names...]
"""
import math
import os
import sys

import bpy
from mathutils import Vector

HERE = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "assets", "characters")
argv = sys.argv[sys.argv.index("--") + 1 :]
OUT, SIZE = argv[0], int((argv + ["320"])[1])
SKIP = {"scav_clips", "worn", "own_body"}
NAMES = argv[2:] or sorted(f[:-4] for f in os.listdir(HERE) if f.endswith(".glb") and f[:-4] not in SKIP)


def lamp(at, to, watts, size, colour):
    d = bpy.data.lights.new("l", "AREA")
    d.energy, d.size, d.color = watts, size, colour
    o = bpy.data.objects.new("l", d)
    o.location = at
    o.rotation_euler = (Vector(to) - Vector(at)).to_track_quat("-Z", "Y").to_euler()
    bpy.context.scene.collection.objects.link(o)


for i, name in enumerate(NAMES):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    sc = bpy.context.scene
    sc.render.engine = "CYCLES"
    sc.cycles.samples, sc.cycles.max_bounces, sc.cycles.use_denoising = 144, 4, False
    sc.cycles.sample_clamp_indirect, sc.cycles.sample_clamp_direct = 1.0, 6.0
    sc.render.resolution_x, sc.render.resolution_y = SIZE * 4 // 5, SIZE
    sc.view_settings.view_transform, sc.view_settings.look = "Filmic", "Medium High Contrast"
    sc.render.film_transparent = False
    bpy.ops.import_scene.gltf(filepath=os.path.join(HERE, name + ".glb"))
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
                    tail = rig.matrix_world @ b.tail
                    d = (tail - head).normalized()
                    want = Vector((d.x * 0.22, 0.02, -1)).normalized()
                    from mathutils import Matrix

                    q = d.rotation_difference(want).to_matrix().to_4x4()
                    b.matrix = rig.matrix_world.inverted() @ Matrix.Translation(head) @ q @ Matrix.Translation(-head) @ world
                    bpy.context.view_layer.update()
        head = next((b for b in bones if b.name.endswith("Head")), None)
        at = rig.matrix_world @ head.matrix.translation if head else Vector((0, 0, 1.6))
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
    c.lens, c.sensor_width, c.sensor_fit = 92, 36, "VERTICAL"
    c.sensor_height = 24
    c.dof.use_dof, c.dof.focus_distance, c.dof.aperture_fstop = True, 1.68, 2.2
    o = bpy.data.objects.new("c", c)
    o.location = eye
    o.rotation_euler = (at + Vector((0, 0, -0.045)) - eye).to_track_quat("-Z", "Y").to_euler()
    sc.collection.objects.link(o)
    sc.camera = o
    side = 1 if turn > 0 else -1
    lamp(at + Vector((-side * 1.1, -1.1, 0.7)), at, 26, 0.55, (1.0, 0.80, 0.58))
    lamp(at + Vector((side * 1.0, 0.9, 0.6)), at, 46, 0.4, (0.62, 0.76, 1.0))
    lamp(at + Vector((side * 1.2, -1.2, -0.3)), at, 3.5, 0.9, (0.75, 0.82, 0.9))
    # A wall a long way behind, with a pool of light on it.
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
    sc.render.filepath = os.path.abspath(os.path.join(OUT, name + ".jpg"))
    bpy.ops.render.render(write_still=True)
