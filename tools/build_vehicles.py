"""Turn the downloaded wrecks, street poles and bin into game props.

blender -b -P tools/build_vehicles.py -- <folder of downloads> <assets/vehicles> [name ...]

Every download is a Sketchfab glTF folder (all CC-BY-4.0, credited in assets/textures/CREDITS.md).
Each comes out as <name>.glb: one mesh in metres, standing on y = 0, front towards -Z, with a
"body" primitive and, where the car still has windows, a "glass" one. Textures are left out of the
.glb; `tex_pipeline local` packs them to mipmapped .ktx2 beside it (see the TEX lines printed).
"""
import bpy, sys, math, json, os
import numpy as np
from mathutils import Matrix, Vector

argv = sys.argv[sys.argv.index("--") + 1:]
SRC, OUT = argv[:2]
# folder, object prefix, real length (metres, along the car) or height (poles), turn (degrees)
CARS = {
    "sedan_a": ("sedan1", "", 4.55, 0), "sedan_b": ("sedan2", "", 4.6, 90), "crashed": ("crashed", "", 4.35, 180),
    "bmw": ("bmw", "", 4.33, 90), "fiat": ("fiat", "", 4.39, 0), "pirozhok": ("izh", "", 4.13, 90), "pickup": ("truck", "", 5.3, 180),
    "van": ("van", "", 5.2, -90), "burned_a": ("burned", "default001", 4.6, 0), "burned_b": ("burned", "default002", 4.5, 0),
}
POLES = {"pole_lamp": "pillar_01", "pole": "pillar_02", "pole_lamp_braced": "pillar_03", "pole_braced": "pillar_06", "pole_frame": "pillar_04"}
only = set(argv[2:])

def load(folder, prefix):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=f"{SRC}/{folder}/scene.gltf")
    bpy.context.view_layer.update()
    objs = [o for o in bpy.data.objects if o.type == "MESH" and o.name.startswith(prefix) and not o.name.startswith("Icosphere")]
    for o in objs:
        m = o.matrix_world.copy(); o.parent = None; o.matrix_world = Matrix(); o.data.transform(m)
        if m.determinant() < 0: o.data.flip_normals()
    for o in list(bpy.data.objects):
        if o not in objs: bpy.data.objects.remove(o)
    bpy.ops.object.select_all(action="DESELECT")
    for o in objs: o.select_set(True)
    bpy.context.view_layer.objects.active = objs[0]
    if len(objs) > 1: bpy.ops.object.join()
    return objs[0]

def coords(o):
    v = np.empty(len(o.data.vertices) * 3); o.data.vertices.foreach_get("co", v); return v.reshape(-1, 3)

def textures(folder, mat):
    g = json.load(open(f"{SRC}/{folder}/scene.gltf"))
    m = next(m for m in g["materials"] if m["name"] == mat)
    uri = lambda t: f"{SRC}/{folder}/" + g["images"][g["textures"][t["index"]]["source"]]["uri"] if t else None
    p = m["pbrMetallicRoughness"]
    return uri(p.get("baseColorTexture")), uri(m.get("normalTexture")), uri(p.get("metallicRoughnessTexture")), "occlusionTexture" in m

def save(name, o):
    for x in bpy.data.objects: x.select_set(x is o)
    o.name = o.data.name = name
    bpy.ops.export_scene.gltf(filepath=f"{OUT}/{name}.glb", export_format="GLB", use_selection=True, export_image_format="NONE", export_animations=False, export_tangents=True, export_yup=True)
    v = coords(o); lo, hi = v.min(0), v.max(0)
    print("PROP", name, "size", [round(float(x), 3) for x in (hi[0] - lo[0], hi[2], hi[1] - lo[1])], "tris", sum(len(p.vertices) - 2 for p in o.data.polygons), "prims", [m.name for m in o.data.materials])

for name, (folder, prefix, length, turn) in CARS.items():
    if only and name not in only: continue
    o = load(folder, prefix)
    mat = o.data.materials[0].name.split(".")[0]
    alb, nor, orm, ao = textures(folder, mat)
    o.data.transform(Matrix.Rotation(math.radians(turn), 4, "Z"))
    v = coords(o); lo, hi = v.min(0), v.max(0); s = length / (hi[1] - lo[1])
    c = (lo + hi) / 2
    # Stand it on its lowest tyre, not on a stray vertex.
    ground = np.percentile(v[:, 2], 0.3)
    o.data.transform(Matrix.Scale(s, 4) @ Matrix.Translation((-c[0], -c[1], -ground)))
    me = o.data
    body = bpy.data.materials.new("body"); glass = bpy.data.materials.new("glass")
    # Split out the windows: faces whose texture is see-through.
    im = bpy.data.images.load(alb); W, H = im.size
    see = None
    if im.channels == 4:
        px = np.empty(W * H * 4, np.float32); im.pixels.foreach_get(px); al = px.reshape(H, W, 4)[..., 3]
        if al.min() < 0.9:
            uv = np.empty(len(me.loops) * 2); me.uv_layers[0].data.foreach_get("uv", uv); uv = uv.reshape(-1, 2)
            see = np.zeros(len(me.polygons), bool)
            for i, p in enumerate(me.polygons):
                q = uv[list(p.loop_indices)]; c = q.mean(0)
                pts = np.concatenate([[c], q * 0.6 + c * 0.4])
                a = al[(np.floor(pts[:, 1] % 1 * H).astype(int)) % H, (np.floor(pts[:, 0] % 1 * W).astype(int)) % W]
                see[i] = np.median(a) < 0.85
            print("GLASS", name, int(see.sum()), "of", len(see), "alpha", float(al.min()))
    me.materials.clear(); me.materials.append(body)
    if see is not None and see.any():
        me.materials.append(glass); me.polygons.foreach_set("material_index", see.astype(np.int32))
    else: me.polygons.foreach_set("material_index", np.zeros(len(me.polygons), np.int32))
    me.update(); save(name, o)
    print("TEX", name, W, alb, nor, orm, ao)

for name, prefix in POLES.items():
    if only and name not in only: continue
    o = load("lights", prefix)
    v = coords(o)
    foot = v[v[:, 2] < v[:, 2].min() + 0.5]
    # The upright is the tallest thing standing there: centre on what's directly under the top.
    top = v[v[:, 2] > v[:, 2].max() - 0.4]; c = top.mean(0) if "frame" not in name else v.mean(0)
    o.data.transform(Matrix.Translation((-c[0], -c[1], 0.0)))
    o.data.materials.clear(); o.data.materials.append(bpy.data.materials.new("body"))
    o.data.polygons.foreach_set("material_index", np.zeros(len(o.data.polygons), np.int32))
    save(name, o)
    w = coords(o); high = w[w[:, 2] > 4.0]
    print("REACH", name, w.min(0).round(2), w.max(0).round(2))
if not only or "pole" in only: print("TEX", "poles", *textures("lights", "pillars"))
if not only or "dumpster" in only:
    o = load("dumpster", ""); v = coords(o); c = (v.min(0) + v.max(0)) / 2
    o.data.transform(Matrix.Rotation(math.pi / 2, 4, "Z") @ Matrix.Translation((-c[0], -c[1], -v[:, 2].min())))
    o.data.materials.clear(); o.data.materials.append(bpy.data.materials.new("body"))
    o.data.polygons.foreach_set("material_index", np.zeros(len(o.data.polygons), np.int32))
    save("dumpster", o); print("TEX", "dumpster", *textures("dumpster", "lambert1"))
