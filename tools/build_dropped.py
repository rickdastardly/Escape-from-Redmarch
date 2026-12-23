#!/usr/bin/env python3
"""The bags as they stand on the ground when they've been put down: assets/items/ground.glb.

  blender -b -P tools/build_dropped.py -- <sketchfab folder> <out.glb> [picture.png]

One node each, in metres, with its middle over the origin and its bottom on the ground. The two packs
that scavs wear are in characters/worn.glb already. Sources and licences: assets/textures/CREDITS.md.
"""
import math, os, sys
import bpy
from mathutils import Matrix, Vector

SRC, OUT, *SHOW = sys.argv[sys.argv.index("--") + 1:]
bpy.ops.wm.read_factory_settings(use_empty=True)

# name: (folder, longest side in metres, turn about x, y, z in degrees, triangles, parts to leave out)
BAGS = {
    "Duffel": ("b5_duffel", 0.72, (0, 0, 90), 5200, ()),
    "RaidPack": ("b6_explorer_pack", 0.62, (0, 0, 0), 6000, ()),
    "FieldRucksack": ("b3_italian_pack", 0.72, (0, 0, 0), 9000, ("Object_64", "Object_79")),
}
PICTURE = 1024


def bounds(o):
    c = [o.matrix_world @ v.co for v in o.data.vertices]
    return Vector(map(min, zip(*c))), Vector(map(max, zip(*c)))


for name, (folder, long, turn, tris, drop) in BAGS.items():
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=os.path.join(SRC, folder, "model.glb"))
    new = [o for o in bpy.data.objects if o not in before]
    parts = [o for o in new if o.type == "MESH" and o.name not in drop]
    for o in parts:
        o.data = o.data.copy()
        o.data.transform(o.matrix_world)
        o.parent, o.matrix_world = None, Matrix()
    for o in new:
        if o not in parts:
            bpy.data.objects.remove(o)
    bpy.ops.object.select_all(action="DESELECT")
    for o in parts:
        o.select_set(True)
    bpy.context.view_layer.objects.active = o = parts[0]
    if len(parts) > 1:
        bpy.ops.object.join()
    n = sum(len(p.vertices) - 2 for p in o.data.polygons)
    if n > tris:
        m = o.modifiers.new("less", "DECIMATE")
        m.ratio = tris / n
        bpy.ops.object.modifier_apply(modifier="less")
    x, y, z = map(math.radians, turn)
    o.data.transform(Matrix.Rotation(z, 4, "Z") @ Matrix.Rotation(y, 4, "Y") @ Matrix.Rotation(x, 4, "X"))
    lo, hi = bounds(o)
    k = long / max(hi - lo)
    o.data.transform(Matrix.Scale(k, 4) @ Matrix.Translation(-Vector(((lo.x + hi.x) / 2, (lo.y + hi.y) / 2, lo.z))))
    o.name = o.data.name = name
    lo, hi = bounds(o)
    print("BAG", name, n, "->", sum(len(p.vertices) - 2 for p in o.data.polygons), "triangles,", [round(v, 3) for v in hi - lo], "m,", len(o.data.materials), "materials")
    for m in o.data.materials:
        for t in [t for t in m.node_tree.nodes if t.type == "TEX_IMAGE" and t.image]:
            if max(t.image.size) > PICTURE:
                t.image.scale(PICTURE, PICTURE)
        m.use_backface_culling = False
        m.blend_method = "OPAQUE"

if SHOW:
    sc = bpy.context.scene
    for i, name in enumerate(BAGS):
        bpy.data.objects[name].location.x = (i - 1) * 0.95
    sc.world = bpy.data.worlds.new("w")
    sc.world.use_nodes = True
    sc.world.node_tree.nodes["Background"].inputs[0].default_value = (0.6, 0.62, 0.65, 1)
    s = bpy.data.objects.new("s", bpy.data.lights.new("s", "SUN"))
    s.data.energy, s.rotation_euler = 2.5, (0.7, 0.2, 0.5)
    sc.collection.objects.link(s)
    c = bpy.data.objects.new("c", bpy.data.cameras.new("c"))
    sc.collection.objects.link(c)
    c.location = (0, -3.1, 1.7)
    c.rotation_euler = (Vector((0, 0, 0.2)) - c.location).to_track_quat("-Z", "Y").to_euler()
    sc.camera, sc.render.engine, sc.cycles.samples, sc.cycles.use_denoising = c, "CYCLES", 12, False
    sc.render.resolution_x, sc.render.resolution_y, sc.view_settings.view_transform = 960, 420, "Standard"
    sc.render.filepath = SHOW[0]
    bpy.ops.render.render(write_still=True)
    for name in BAGS:
        bpy.data.objects[name].location.x = 0
    for o in (s, c):
        bpy.data.objects.remove(o)
bpy.ops.export_scene.gltf(filepath=OUT, export_format="GLB", export_image_format="JPEG", export_jpeg_quality=88, export_animations=False, export_tangents=True)
