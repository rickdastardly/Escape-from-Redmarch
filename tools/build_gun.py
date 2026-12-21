"""Normalise a downloaded gun model into the game's gun frame and export it as a glb.

    DISPLAY=:99 blender -b --python tools/build_gun.py -- preview SRC_DIR OUT_DIR [names...]
    DISPLAY=:99 blender -b --python tools/build_gun.py -- export  SRC_DIR OUT_DIR [names...]

SRC_DIR holds the Sketchfab downloads as `<folder>/model.glb` (Game Project/incoming/sketchfab).

The game's gun frame (glTF): metres, +Y up, muzzle along -Z, origin at the shooting hand on the
pistol grip (the same "grip space" as the AKM kit, so the rifle arms fit every rifle). `preview`
renders a side view (muzzle to the right) on a 5 cm grid in a rough frame (origin at the middle
of the bounding box) so the hand and sight points can be read off; those go into GUNS as
`grip` and `sight` (rough-frame (along, up) metres). `export` then writes `<name>.glb` and
prints the sight and muzzle points in grip space for `src/arsenal.rs`.
"""
import bpy, sys, os, math, json
from mathutils import Vector, Matrix

argv = sys.argv[sys.argv.index("--") + 1:]
MODE, SRC, OUT = argv[0], argv[1], argv[2]
ONLY = set(argv[3:])

# name: source folder, real overall length (m), which source axes point to the muzzle and up
# (after Blender's import: Z up), parts to drop, and the landmarks read off the preview.
GUNS = {
    # The AKM kit itself, untouched (its frame is already muzzle -Z, origin at the rear sight
    # notch), to measure where its grip sits for the rifle arms.
    "akm_ref": dict(src="../holdout_ak/ak_kit.glb", raw=True, length=0, fwd="auto", up="auto", drop=["handguard/lider", "foregrip", "mount", "grip/rk3", "stock/pt1", "mag/uspalm"]),
    "service_pistol": dict(src="../holdout_ak/service_pistol.gltf", keep_origin=True, length=0, fwd="+X", up="+Z", drop=["_b", "_c", "magazine_empty", "bullet"]),
    "ak74m": dict(src="g4_ak74m", length=0.943, fwd="auto", up="auto", drop=["Round_", "Shell_"], grip=(-0.181, 0.044), sight=(0.012, 0.125), bore=0.079),
    "aks74u": dict(src="g5_aks74u", length=0.730, fwd="auto", up="auto", drop=["flashlight"], grip=(-0.121, 0.039), sight=(-0.035, 0.134), bore=0.073),
    "mr133": dict(src="g8_mr133", length=1.150, fwd="auto", up="auto", flip=True, drop=["Object001"], grip=(-0.265, 0.04), sight=(-0.1, 0.09), bore=0.078),
    "vss": dict(src="g7_vss", length=0.894, fwd="auto", up="auto", drop=[], grip=(-0.135, 0.025), sight=(0.14, 0.076), bore=0.05),
    "makarov": dict(src="p1_makarov", length=0.161, fwd="auto", up="auto", drop=[], grip=(-0.043, 0.032), sight=(-0.064, 0.0635), bore=0.045),
    # Not yet: the Saiga-9 is tilted about 5 degrees in its file and the M1911 is field-stripped.
    "saiga9": dict(src="g9_saiga9", length=0.885, fwd="auto", up="auto", drop=[]),
    "m1911": dict(src="p3_m1911", length=0.216, fwd="auto", up="auto", drop=[]),
}

AXES = {"+X": Vector((1, 0, 0)), "-X": Vector((-1, 0, 0)), "+Y": Vector((0, 1, 0)), "-Y": Vector((0, -1, 0)), "+Z": Vector((0, 0, 1)), "-Z": Vector((0, 0, -1))}


def reset():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    s = bpy.context.scene
    s.render.engine = "BLENDER_EEVEE"
    s.eevee.taa_render_samples = 16
    s.render.film_transparent = False
    s.render.image_settings.file_format = "PNG"
    s.view_settings.view_transform = "Standard"
    w = bpy.data.worlds.new("w")
    w.use_nodes = True
    w.node_tree.nodes["Background"].inputs[0].default_value = (0.9, 0.9, 0.9, 1)
    w.node_tree.nodes["Background"].inputs[1].default_value = 1.0
    s.world = w


def load(path, drop):
    bpy.ops.import_scene.gltf(filepath=path)
    bpy.context.view_layer.update()
    meshes = [o for o in bpy.data.objects if o.type == "MESH"]
    for o in meshes:
        mw = o.matrix_world.copy()
        o.parent = None
        o.matrix_world = mw
    for o in list(bpy.data.objects):
        if o.type != "MESH":
            bpy.data.objects.remove(o)
    for o in list(bpy.data.objects):
        hidden = o.hide_get() or o.hide_render or o.hide_viewport
        if hidden or o.name.startswith("Icosphere") or any(d.lower() in o.name.lower() for d in drop):
            bpy.data.objects.remove(o)
    bpy.context.view_layer.update()
    return [o for o in bpy.data.objects if o.type == "MESH"]


def bounds(objs):
    lo = Vector((1e9, 1e9, 1e9))
    hi = Vector((-1e9, -1e9, -1e9))
    for o in objs:
        for v in o.data.vertices:
            p = o.matrix_world @ v.co
            lo = Vector(map(min, lo, p))
            hi = Vector(map(max, hi, p))
    return lo, hi


def orient(objs, spec):
    """Rotate so the muzzle points +Y and up is +Z (Blender), scale to the real length, and centre
    the bounding box on the origin. Returns the rough-frame size."""
    lo, hi = bounds(objs)
    size = hi - lo
    order = sorted(range(3), key=lambda i: -size[i])
    names = ["X", "Y", "Z"]
    fwd = AXES[spec["fwd"]] if spec["fwd"] != "auto" else AXES["+" + names[order[0]]]
    if spec.get("flip"):
        fwd = -fwd
    up = AXES[spec["up"]] if spec["up"] != "auto" else AXES["+" + names[order[1]]]
    side = fwd.cross(up)
    # Columns: where source x/y/z go. Build the matrix mapping fwd->+Y, up->+Z, side->+X... in
    # Blender, X = Y cross Z, so side must equal fwd x up.
    m = Matrix((side, fwd, up))  # rows: new X, new Y, new Z expressed in source axes
    rot = m.to_4x4()
    centre = (lo + hi) / 2
    length = size[order[0]]
    k = spec["length"] / length
    if spec.get("keep_origin"):
        centre, k = Vector((0, 0, 0)), 1.0
    xf = Matrix.Scale(k, 4) @ rot @ Matrix.Translation(-centre)
    for o in objs:
        o.matrix_world = xf @ o.matrix_world
    bpy.context.view_layer.update()
    lo, hi = bounds(objs)
    return lo, hi, k


def side_view(objs, lo, hi, path):
    s = bpy.context.scene
    pad = 0.04
    w = (hi.y - lo.y) + 2 * pad
    h = (hi.z - lo.z) + 2 * pad
    px_per_m = 1600 / w
    s.render.resolution_x = 1600
    s.render.resolution_y = max(64, int(h * px_per_m))
    cam_d = bpy.data.cameras.new("cam")
    cam_d.type = "ORTHO"
    cam_d.ortho_scale = max(w, h)
    cam = bpy.data.objects.new("cam", cam_d)
    bpy.context.collection.objects.link(cam)
    cy, cz = (hi.y + lo.y) / 2, (hi.z + lo.z) / 2
    cam.location = (5, cy, cz)
    cam.rotation_euler = (math.pi / 2, 0, math.pi / 2)
    s.camera = cam
    sun = bpy.data.lights.new("sun", "SUN")
    sun.energy = 3
    so = bpy.data.objects.new("sun", sun)
    so.rotation_euler = (0.6, 0.3, 1.2)
    bpy.context.collection.objects.link(so)
    s.render.filepath = path
    bpy.ops.render.render(write_still=True)
    return dict(lo=list(lo), hi=list(hi), cy=cy, cz=cz, w=w, h=h, px_per_m=px_per_m, res=(s.render.resolution_x, s.render.resolution_y))


os.makedirs(OUT, exist_ok=True)
for name, spec in GUNS.items():
    if ONLY and name not in ONLY:
        continue
    reset()
    src = spec["src"] if spec["src"].endswith((".glb", ".gltf")) else os.path.join(spec["src"], "model.glb")
    objs = load(os.path.join(SRC, src), spec["drop"])
    if spec.get("raw"):
        lo, hi = bounds(objs)
        k = 1.0
    else:
        lo, hi, k = orient(objs, spec)
    if MODE == "preview":
        info = side_view(objs, lo, hi, os.path.join(OUT, name + ".png"))
        info["parts"] = sorted(o.name for o in objs)
        info["part_bounds"] = {o.name: [list(b) for b in bounds([o])] for o in objs}
        json.dump(info, open(os.path.join(OUT, name + ".json"), "w"), indent=1)
        print("PREVIEW", name, json.dumps({k2: info[k2] for k2 in ("lo", "hi", "res")}))
        continue
    if "grip" not in spec:
        continue
    # export: centre the bore (the last 3 cm at the muzzle) on x = 0, since side rails and
    # charging handles pull the bounding box off it, then move the grip point to the origin.
    tip = [o.matrix_world @ v.co for o in objs for v in o.data.vertices]
    tip = [p for p in tip if p.y > hi.y - 0.03]
    bore_x = (min(p.x for p in tip) + max(p.x for p in tip)) / 2
    g_along, g_up = spec["grip"]
    shift = Matrix.Translation(Vector((-bore_x, -g_along, -g_up)))
    print("BORE_X", name, round(bore_x, 4))
    for o in objs:
        o.matrix_world = shift @ o.matrix_world
    bpy.context.view_layer.update()
    for o in objs:
        o.select_set(True)
    bpy.context.view_layer.objects.active = objs[0]
    bpy.ops.object.transform_apply(location=True, rotation=True, scale=True)
    for img in bpy.data.images:
        if img.size[0] > 2048:
            img.scale(2048, int(img.size[1] * 2048 / img.size[0]))
    lo, hi = bounds(objs)
    path = os.path.join(OUT, name + ".glb")
    bpy.ops.export_scene.gltf(filepath=path, export_format="GLB", export_yup=True, export_image_format="AUTO", export_apply=True)
    s_along, s_up = spec["sight"]
    # glTF: x = Blender x, y = Blender z, z = -Blender y.
    sight = (0.0, s_up - g_up, -(s_along - g_along))
    muzzle = (0.0, spec.get("bore", s_up) - g_up, -(hi.y))
    print("EXPORT", name, json.dumps(dict(sight=sight, muzzle=muzzle, size=os.path.getsize(path))))
