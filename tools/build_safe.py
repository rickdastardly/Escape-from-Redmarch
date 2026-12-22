"""The iron safe ("Antique Iron Safe" by pixelgrapher, CC-BY) as one of the game's props.

    blender -b --python tools/build_safe.py -- incoming/safe/model.glb assets/models/iron_safe

Stands it on y = 0 facing +Z, 86 cm tall, and writes model.gltf + model.bin and the three textures.
"""
import bpy, json, os, sys
from mathutils import Matrix, Vector

SRC, OUT = sys.argv[sys.argv.index("--") + 1:][:2]
TALL = 0.86
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=SRC)
o = next(o for o in bpy.context.scene.objects if o.type == "MESH")
me = o.data
me.transform(o.matrix_world)
o.parent = None
o.matrix_world = Matrix.Identity(4)
lo = Vector([min(v.co[i] for v in me.vertices) for i in range(3)])
hi = Vector([max(v.co[i] for v in me.vertices) for i in range(3)])
k = TALL / (hi.z - lo.z)
me.transform(Matrix.Scale(k, 4) @ Matrix.Translation((-(lo.x + hi.x) / 2, -(lo.y + hi.y) / 2, -lo.z)))
for x in [x for x in bpy.context.scene.objects if x is not o]:
    bpy.data.objects.remove(x, do_unlink=True)

m = me.materials[0]
b = next(n for n in m.node_tree.nodes if n.type == "BSDF_PRINCIPLED")

def image(sock):
    """The picture behind a socket, and which of its channels feeds it."""
    seen, todo, via = set(), [l for l in b.inputs[sock].links], None
    while todo:
        l = todo.pop(0)
        n = l.from_node
        if n.type in ("SEPRGB", "SEPARATE_COLOR"):
            via = l.from_socket.name
        if n.type == "TEX_IMAGE":
            return n.image, via
        if n not in seen:
            seen.add(n)
            todo += [l for i in n.inputs for l in i.links]
    return None, None

os.makedirs(OUT, exist_ok=True)
found = {s: image(s) for s in ("Base Color", "Metallic", "Roughness", "Normal")}
print("maps", {s: (i.name, tuple(i.size), v) if i else None for s, (i, v) in found.items()})
sc = bpy.context.scene
sc.render.image_settings.file_format = "PNG"
for s, name in (("Base Color", "diff"), ("Roughness", "arm"), ("Normal", "nor")):
    i = found[s][0]
    i.filepath_raw = os.path.join(OUT, name + ".png")
    i.file_format = "PNG"
    i.save()
me.materials.clear()
bpy.ops.object.select_all(action="SELECT")
bpy.ops.export_scene.gltf(filepath=os.path.join(OUT, "model.gltf"), export_format="GLTF_SEPARATE", export_materials="NONE", export_yup=True)
print("SIZE", [round(v * k, 3) for v in (hi - lo)])
