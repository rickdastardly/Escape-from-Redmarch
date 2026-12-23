"""Makes the armour carrier's model from the plate carrier in "Military Character Kit 1.1" (CC-BY,
credits in assets/textures/CREDITS.md): coyote cloth, and one light mesh with a single set of
textures, so it costs the game one draw.

    blender -b --python tools/make_carrier.py -- <the kit's model.glb> <out.glb>
"""
import bpy, sys, math
import numpy as np
from mathutils import Vector
from mathutils.bvhtree import BVHTree

src, out = sys.argv[sys.argv.index("--") + 1:]
PIECES = {"Object_%d" % n for n in (228, 230, 232, 234, 236, 238, 310)}
# Cloth, webbing, lining, hook-and-loop and buckles: colour (linear) and roughness.
CLOTH = {"camoarmour": ((0.200, 0.138, 0.078), 0.92), "stapping1": ((0.150, 0.102, 0.058), 0.9),
         "mesh_padding.001": ((0.060, 0.052, 0.042), 0.95), "ziptan": ((0.130, 0.090, 0.052), 0.9),
         "velcrogreen": ((0.150, 0.106, 0.062), 0.97), "plastictan": ((0.050, 0.042, 0.032), 0.5)}
TRIS, SIZE = 16000, 256

bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=src)
s = bpy.context.scene
for o in list(s.objects):
    if o.type == "MESH" and o.name in PIECES:
        o.data.transform(o.matrix_world)
        o.parent = None
        o.matrix_world.identity()
for o in list(s.objects):
    if o.name not in PIECES:
        bpy.data.objects.remove(o, do_unlink=True)
full = list(s.objects)
assert len(full) == len(PIECES), [o.name for o in full]
for m in {m for o in full for m in o.data.materials}:
    colour, rough = CLOTH[m.name]
    b = m.node_tree.nodes["Principled BSDF"]
    b.inputs["Base Color"].default_value = (*colour, 1)
    b.inputs["Roughness"].default_value = rough
    b.inputs["Metallic"].default_value = 0.0
    b.inputs["Emission Strength"].default_value = 0.0


def pick(objs, active):
    bpy.ops.object.select_all(action="DESELECT")
    for o in objs:
        o.select_set(True)
    bpy.context.view_layer.objects.active = active


# The light one: everything in one mesh, with fewer triangles and a layout of its own.
light = []
for o in full:
    c = o.copy()
    c.data = o.data.copy()
    s.collection.objects.link(c)
    light.append(c)
pick(light, light[0])
bpy.ops.object.join()
low = bpy.context.view_layer.objects.active
low.name = low.data.name = "carrier"
bpy.ops.object.mode_set(mode="EDIT")
bpy.ops.mesh.select_all(action="SELECT")
bpy.ops.mesh.remove_doubles(threshold=0.0005)
bpy.ops.object.mode_set(mode="OBJECT")
n = sum(len(p.vertices) - 2 for p in low.data.polygons)
d = low.modifiers.new("less", "DECIMATE")
d.ratio = min(1.0, TRIS / n)
bpy.ops.object.modifier_apply(modifier="less")
while low.data.uv_layers:
    low.data.uv_layers.remove(low.data.uv_layers[0])
for p in low.data.polygons:
    p.use_smooth = True
low.data.use_auto_smooth = True

cloths = [m.name for m in low.data.materials]
for o in full:
    bpy.data.objects.remove(o, do_unlink=True)

# The picture is a chart: a column for each cloth, darker towards the bottom. Every corner points at
# its own cloth, as far down as it's tucked away from the light (folds, and the backs of straps).
me = low.data
me.calc_normals_split()
tree = BVHTree.FromPolygons([v.co for v in me.vertices], [tuple(p.vertices) for p in me.polygons])
N, REACH = 96, 0.45
golden = math.pi * (3 - math.sqrt(5))
around = [Vector((math.cos(i * golden) * math.sqrt(1 - z * z), math.sin(i * golden) * math.sqrt(1 - z * z), z))
          for i in range(N) for z in [1 - (i + 0.5) / N]]
open_ = {}


def openness(at, n):
    key = (*(round(x, 4) for x in at), *(round(x, 1) for x in n))
    if key not in open_:
        turn = n.to_track_quat("Z", "Y")
        lit = total = 0.0
        for d in around:
            hit = tree.ray_cast(at + n * 0.004, turn @ d, REACH)[3]
            total += d.z
            lit += d.z * (1.0 if hit is None else 0.6 * hit / REACH)
        open_[key] = lit / total
    return open_[key]


uv = me.uv_layers.new(name="UVMap")
for p in me.polygons:
    for i in p.loop_indices:
        lit = openness(me.vertices[me.loops[i].vertex_index].co, me.loops[i].normal)
        uv.data[i].uv = ((p.material_index + 0.5) / len(cloths), 0.04 + 0.92 * lit)
    p.material_index = 0
me.free_normals_split()

column = np.arange(SIZE) * len(cloths) // SIZE
colour = np.float32([CLOTH[c][0] for c in cloths])[column][None] * np.linspace(0.42, 1.0, SIZE, dtype=np.float32)[:, None, None]
rough = np.float32([CLOTH[c][1] for c in cloths])[column][None].repeat(SIZE, 0)


def picture(name, rgb, is_data):
    a = np.ones((SIZE, SIZE, 4), np.float32)
    a[..., :3] = rgb if is_data else np.where(rgb < 0.0031308, rgb * 12.92, 1.055 * rgb ** (1 / 2.4) - 0.055)
    im = bpy.data.images.new(name, SIZE, SIZE, is_data=is_data)
    im.pixels.foreach_set(a.ravel())
    im.update()
    im.pack()
    t = nodes.new("ShaderNodeTexImage")
    t.image = im
    return t.outputs[0]


m = bpy.data.materials.new("carrier")
m.use_nodes = True
me.materials.clear()
me.materials.append(m)
nodes, links = m.node_tree.nodes, m.node_tree.links
bsdf = nodes["Principled BSDF"]
links.new(picture("carrier_colour", colour, False), bsdf.inputs["Base Color"])
split = nodes.new("ShaderNodeSeparateColor")
links.new(picture("carrier_rough", np.stack([np.ones_like(rough), rough, np.zeros_like(rough)], -1), True), split.inputs[0])
links.new(split.outputs[1], bsdf.inputs["Roughness"])
links.new(split.outputs[2], bsdf.inputs["Metallic"])
pick([low], low)
bpy.ops.export_scene.gltf(filepath=out, use_selection=True, export_format="GLB", export_image_format="JPEG", export_jpeg_quality=95, export_animations=False)
print("CARRIER", n, "->", sum(len(p.vertices) - 2 for p in me.polygons), "open", round(min(open_.values()), 2), round(max(open_.values()), 2))
