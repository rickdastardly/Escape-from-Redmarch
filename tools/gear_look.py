"""Pictures of what make_gear.py makes: on somebody, to look it over, and for the inventory."""
import bpy, math, os
import numpy as np
from mathutils import Matrix, Vector
from fit_packs import CHARS, load, read


def studio(w, h, samples=24):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    s = bpy.context.scene
    s.render.engine = "CYCLES"
    s.cycles.device, s.cycles.samples, s.cycles.use_denoising = "CPU", samples, False
    try:
        s.cycles.use_denoising = True
        s.cycles.denoiser = "OPENIMAGEDENOISE"
    except Exception:
        s.cycles.use_denoising, s.cycles.samples = False, samples * 4
    s.cycles.max_bounces = 4
    s.render.resolution_x, s.render.resolution_y, s.render.film_transparent = w, h, True
    s.render.image_settings.color_mode = "RGBA"
    s.view_settings.view_transform = "Standard"
    w = bpy.data.worlds.new("w")
    w.use_nodes = True
    w.node_tree.nodes["Background"].inputs[0].default_value = (0.50, 0.53, 0.58, 1)
    w.node_tree.nodes["Background"].inputs[1].default_value = 0.55
    s.world = w
    for at, power, size in (((-1.6, -2.2, 2.4), 95, 1.2), ((2.2, -0.8, 1.2), 32, 1.5), ((0.6, 2.4, 1.8), 60, 1.0)):
        d = bpy.data.lights.new("l", "AREA")
        d.energy, d.size = power, size
        o = bpy.data.objects.new("l", d)
        o.location = at
        o.rotation_euler = (-Vector(at)).to_track_quat("-Z", "Y").to_euler()
        s.collection.objects.link(o)
    return s


def cloth(sheets, print_):
    m = bpy.data.materials.get(print_)
    if m:
        return m
    m = bpy.data.materials.new(print_)
    m.use_nodes = True
    t = m.node_tree
    b = t.nodes["Principled BSDF"]

    def picture(name, data):
        n = t.nodes.new("ShaderNodeTexImage")
        n.image = bpy.data.images.load(f"{sheets}/gear_{name}.png", check_existing=True)
        n.image.colorspace_settings.name = "Non-Color" if data else "sRGB"
        return n
    colour, bump, rough = picture(print_, False), picture("normal", True), picture("rough", True)
    v = t.nodes.new("ShaderNodeVertexColor")
    v.layer_name = "dye"
    x = t.nodes.new("ShaderNodeMixRGB")
    x.blend_type, x.inputs[0].default_value = "MULTIPLY", 1.0
    t.links.new(colour.outputs[0], x.inputs[1]), t.links.new(v.outputs[0], x.inputs[2]), t.links.new(x.outputs[0], b.inputs["Base Color"])
    n = t.nodes.new("ShaderNodeNormalMap")
    t.links.new(bump.outputs[0], n.inputs["Color"]), t.links.new(n.outputs[0], b.inputs["Normal"])
    r = t.nodes.new("ShaderNodeSeparateColor")
    t.links.new(rough.outputs[0], r.inputs[0]), t.links.new(r.outputs[1], b.inputs["Roughness"]), t.links.new(r.outputs[2], b.inputs["Metallic"])
    return m


# Up the spine is up, and forward is towards the camera.
STAND = Matrix(((0, 0, 0.01, 0), (0, -0.01, 0, 0), (0.01, 0, 0, 0), (0, 0, 0, 1)))


def put(name, v, n, uv, c, t, mat, turn=0.0):
    me = bpy.data.meshes.new(name)
    me.from_pydata(v.tolist(), [], t.tolist())
    me.polygons.foreach_set("use_smooth", np.ones(len(t), bool))
    if uv is not None:
        l = me.uv_layers.new(name="uv")
        flat = uv[t.ravel()].copy()
        flat[:, 1] = 1 - flat[:, 1]
        l.data.foreach_set("uv", flat.astype("f4").ravel())
        a = me.color_attributes.new("dye", "FLOAT_COLOR", "POINT")
        a.data.foreach_set("color", np.c_[c, np.ones(len(c))].astype("f4").ravel())
    me.use_auto_smooth = True
    me.normals_split_custom_set_from_vertices(n.tolist())
    me.materials.append(mat)
    o = bpy.data.objects.new(name, me)
    o.matrix_world = Matrix.Rotation(turn, 4, "Z") @ STAND
    bpy.context.scene.collection.objects.link(o)
    return o


def person(bone, who="scav_worker"):
    """Somebody to try it on, plain grey."""
    j, b, _, _ = load(CHARS + who + ".glb")
    skin = j["skins"][0]
    names = [j["nodes"][i].get("name") for i in skin["joints"]]
    to = read(j, b, skin["inverseBindMatrices"])[0][names.index(bone)].reshape(4, 4).T
    vs, ts, base = [], [], 0
    for m in j["meshes"]:
        for p in m["primitives"]:
            v = read(j, b, p["attributes"]["POSITION"])[0].astype("f4")
            vs.append((np.c_[v, np.ones(len(v))] @ to.T)[:, :3])
            ts.append(read(j, b, p["indices"])[0].reshape(-1, 3).astype(int) + base)
            base += len(v)
    v, t = np.concatenate(vs), np.concatenate(ts)
    if "Head" in bone:
        t = t[(v[t][:, :, 0] > -11).all(1)]
    fn = np.cross(v[t[:, 1]] - v[t[:, 0]], v[t[:, 2]] - v[t[:, 0]])
    key = np.unique(np.round(v, 2), axis=0, return_inverse=True)[1].ravel()
    n = np.zeros((key.max() + 1, 3))
    for k in range(3):
        np.add.at(n, key[t[:, k]], fn)
    n = n[key]
    n /= np.linalg.norm(n, axis=1, keepdims=True) + 1e-9
    return v, n, t


def camera(s, at, look, wide):
    d = bpy.data.cameras.new("c")
    d.type, d.ortho_scale = "ORTHO", wide
    o = bpy.data.objects.new("c", d)
    o.location = at
    o.rotation_euler = (Vector(look) - Vector(at)).to_track_quat("-Z", "Y").to_euler()
    s.collection.objects.link(o)
    s.camera = o


BONE = {"chest": "Bip01 Spine2", "pack": "Bip01 Spine2", "head": "Bip01 Head"}


def look(made, sheets, path):
    """Each on somebody, from the front and from behind."""
    names = list(made)
    across = min(6, len(names) * 2)
    rows = math.ceil(len(names) * 2 / across)
    on = made[names[0]][6]
    cell = 0.80 if on == "pack" else 0.68 if on == "chest" else 0.46
    px = 400
    s = studio(px * across, px * rows, 6)
    s.render.film_transparent = False
    skin = bpy.data.materials.new("skin")
    skin.use_nodes = True
    skin.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (0.20, 0.19, 0.18, 1)
    who = person(BONE[on])
    for i, name in enumerate(names):
        v, n, uv, c, t, print_, _ = made[name]
        for side in (0, 1):
            k = i * 2 + side
            at = Vector(((k % across - (across - 1) / 2) * cell, 0, ((rows - 1) / 2 - k // across) * cell + (-0.13 if on == "head" else 0.08)))
            turn = [0.42, math.pi + 0.42][side] if on != "pack" else [0.42, math.pi + 0.7][side]
            for o in (put(name, v, n, uv, c, t, cloth(sheets, print_), turn), put("man", who[0], who[1], None, None, who[2], skin, turn)):
                o.matrix_world = Matrix.Translation(at) @ o.matrix_world
    camera(s, (0, -6, 0.5), (0, 0, 0), cell * max(across, rows))
    s.render.filepath = path
    bpy.ops.render.render(write_still=True)


def icons(made, sheets, where):
    """A picture of each for the inventory, 96 pixels to a cell."""
    import re
    import tempfile
    here = os.path.dirname(os.path.abspath(__file__))
    table = open(here + "/../src/gear.rs").read()
    size = {n.lower(): (int(w), int(h)) for n, w, h in re.findall(r"^    w\((\w+), .*?, \((\d), (\d)\)", table, re.M)}
    for name, (v, n, uv, c, t, print_, on) in made.items():
        w, h = size[name]
        s = studio(w * 192, h * 192, 14)
        turn = {"chest": 0.34, "pack": math.pi + 0.55, "head": 0.62}[on]
        o = put(name, v, n, uv, c * 1.25, t, cloth(sheets, print_), turn)
        p = np.c_[v, np.ones(len(v))] @ np.array(o.matrix_world).T
        tilt = {"chest": 0.10, "pack": 0.16, "head": 0.16}[on]
        look = np.array([0, math.cos(tilt), -math.sin(tilt)])
        up = np.array([0, math.sin(tilt), math.cos(tilt)])
        x, y = p[:, 0], p[:, :3] @ up
        mid = np.array([(x.min() + x.max()) / 2, 0, 0]) + up * (y.min() + y.max()) / 2
        # (An orthographic camera's scale is across its longer side.)
        fit = max(np.ptp(x) / w, np.ptp(y) / h) * max(w, h) * 1.05
        camera(s, mid - look * 4, mid, fit)
        s.world.node_tree.nodes["Background"].inputs[1].default_value = 0.8
        tmp = tempfile.mktemp(suffix=".png")
        s.render.filepath = tmp
        bpy.ops.render.render(write_still=True)
        img = bpy.data.images.load(tmp)
        img.scale(w * 96, h * 96)
        img.filepath_raw, img.file_format = f"{where}/{name}.png", "PNG"
        img.save()
        os.remove(tmp)
        print("ICON", name, flush=True)
