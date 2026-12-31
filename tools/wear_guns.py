"""Give the guns that came with plain pictures the two things that make metal look like metal up
close: edges that catch the light, and somewhere for the wear to go.

    blender -b --python tools/wear_guns.py -- assets/guns OUT_DIR [names...]

Every sharp edge gets a rounding a fraction of a millimetre wide, added to the shape the normal
picture already draws. The colour picture's alpha, which nothing solid uses, says what sticks out
and what's tucked away: a half is plain, up to 0.9 is an edge that hands and slings rub, and down to
nothing is a corner dirt collects in. (All the way up at 1 is a picture that was never marked.) `shaders/finish.wesl` wears the gun by it, so a gun you've neglected
is bare along its edges and one you've looked after hardly is.

Only pictures change. Shapes, names and picture coordinates stay byte for byte as they were.
"""
import io
import json
import os
import struct
import sys

import bpy
import numpy as np
from PIL import Image, ImageFilter

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

argv = sys.argv[sys.argv.index("--") + 1:]
SRC, OUT, ONLY = argv[0], argv[1], argv[2:]
SIZE = 2048
# Guns whose maker left them in flat colours, and which of their pieces are plastic; and ones where
# only the wood wants drawing again. How dark and how light it is, and how many layers in 15 cm.
PLAIN = {"aks74u": ("pistol grip", "magazine"), "no4": (), "m1911": ()}
WOOD = {"aks74u": ((0.17, 0.080, 0.042), (0.42, 0.235, 0.125), 84), "no4": ((0.125, 0.068, 0.038), (0.36, 0.215, 0.12), 0), "m1911": ((0.10, 0.050, 0.030), (0.29, 0.155, 0.085), 0)}
# Wood its maker varnished nearly black: how much lighter to make it.
LIGHTER = {"slr": 3.0}
# The other choices of stock, grip and so on, in the files that hold more than one.
SPARE = {"slr": ("furniture/black", "Magazine_30"), "ak_kit": ("stock/pt1", "grip/rk3", "mag/uspalm", "handguard/lider", "foregrip/", "mount/")}
# How wide the rounding on an edge is, and how far in from it the wear can reach, in metres.
ROUND, REACH = 0.00055, 0.0030


def node(nt, kind, **inputs):
    n = nt.nodes.new(kind)
    for k, v in inputs.items():
        n.inputs[k].default_value = v
    return n


def bench(mat):
    """Turn a material into one that bakes its edges, and give back the way to swap what's baked."""
    nt = mat.node_tree
    old = next((n for n in nt.nodes if n.type == "NORMAL_MAP"), None)
    out = next(n for n in nt.nodes if n.type == "OUTPUT_MATERIAL")
    bev = node(nt, "ShaderNodeBevel", Radius=ROUND)
    bev.samples = 8
    if old:
        nt.links.new(old.outputs[0], bev.inputs["Normal"])
    skin = node(nt, "ShaderNodeBsdfDiffuse")
    nt.links.new(bev.outputs[0], skin.inputs["Normal"])

    # An edge that sticks out has little behind it; one that goes in has something in front.
    wide = node(nt, "ShaderNodeBevel", Radius=REACH)
    wide.samples = 8
    geo = node(nt, "ShaderNodeNewGeometry")
    dot = node(nt, "ShaderNodeVectorMath")
    dot.operation = "DOT_PRODUCT"
    nt.links.new(wide.outputs[0], dot.inputs[0])
    nt.links.new(geo.outputs["Normal"], dot.inputs[1])
    near = node(nt, "ShaderNodeAmbientOcclusion", Distance=0.004)
    far = node(nt, "ShaderNodeAmbientOcclusion", Distance=0.022)
    near.samples = far.samples = 16
    rgb = node(nt, "ShaderNodeCombineColor")
    nt.links.new(dot.outputs["Value"], rgb.inputs[0])
    nt.links.new(near.outputs["AO"], rgb.inputs[1])
    nt.links.new(far.outputs["AO"], rgb.inputs[2])
    glow = node(nt, "ShaderNodeEmission")
    nt.links.new(rgb.outputs[0], glow.inputs[0])
    target = nt.nodes.new("ShaderNodeTexImage")
    nt.nodes.active = target
    return nt, out, skin, glow, target


def repaint(name, old, place, moulded, orm, pbr, replace):
    """A gun whose maker only gave it flat colours: laminated birch where it's brown, black plastic
    where it's moulded, and steel for the rest."""
    from make_wood import wood

    c = np.asarray(old, np.float32) / 255
    flat = bool(PLAIN[name])
    brown = smooth(c[..., 0] - c[..., 2], *((0.014, 0.034) if flat else (0.06, 0.12)))[..., None] * ~moulded[..., None]
    ply, ply_rough = wood(*WOOD[name])
    h, w = ply.shape[:2]
    # Wrapped round from the sides, its layers level.
    x, y, z = place[..., 0], place[..., 1], place[..., 2]
    at = (np.int32(np.floor((z + 0.35 * np.abs(x)) / 0.15 * h)) % h, np.int32(np.floor(y / 0.30 * w)) % w)
    tone = c / np.maximum(c.reshape(-1, 3)[brown.ravel() > 0.9].mean(0), 0.05)
    planks = ply[at] * np.clip(tone, 0.6, 1.25)
    b = brown[..., 0]
    if not flat:
        # The steel's good as it is, and so are its scuffs.
        orm = np.asarray(orm, np.float32) / 255
        orm = np.dstack([orm[..., 0], orm[..., 1] * (1 - b) + ply_rough[at] * b, orm[..., 2]])
        replace(pbr["metallicRoughnessTexture"]["index"], Image.fromarray(np.uint8(np.clip(orm, 0, 1) * 255)), "JPEG", quality=94, subsampling=0)
        return Image.fromarray(np.uint8(np.clip(c * (1 - brown) + ply[at] * np.clip(tone, 0.8, 1.12) * brown, 0, 1) * 255))
    black = np.where(moulded[..., None], 0.13, 0.25) * np.clip(c.mean(2, keepdims=True) / 0.22, 0.88, 1.35)
    out = black * (1 - brown) + planks * brown
    grain = np.clip(0.5 + (c.mean(2) - 0.22) * 1.2, 0, 1)
    rough = (0.40 + 0.16 * grain + 0.16 * moulded) * (1 - b) + ply_rough[at] * b
    orm = np.dstack([np.ones_like(rough), rough, (1 - b) * ~moulded])
    replace(pbr["metallicRoughnessTexture"]["index"], Image.fromarray(np.uint8(np.clip(orm, 0, 1) * 255)), "JPEG", quality=94, subsampling=0)
    pbr.pop("metallicFactor", None)
    pbr.pop("roughnessFactor", None)
    pbr.pop("baseColorFactor", None)
    return Image.fromarray(np.uint8(np.clip(out, 0, 1) * 255))


def lighter(picture, k):
    """The same picture with its wood `k` times as light, and brown instead of red."""
    p = (np.asarray(picture, np.float32) / 255) ** 2.2
    r = p[..., 0]
    wood = smooth((r - p[..., 2]) / np.maximum(r, 0.002), 0.40, 0.70) * smooth(r, 0.003, 0.012)
    new = np.minimum(np.dstack([r, np.maximum(p[..., 1], r * 0.50), np.maximum(p[..., 2], r * 0.24)]) * k, 0.45)
    p += (new - p) * wood[..., None]
    return Image.fromarray(np.uint8(np.clip(p, 0, 1) ** (1 / 2.2) * 255 + 0.5))


def smooth(x, lo, hi):
    t = np.clip((x - lo) / (hi - lo), 0, 1)
    return t * t * (3 - 2 * t)


def read(path):
    d = open(path, "rb").read()
    n = struct.unpack("<I", d[12:16])[0]
    j, b = json.loads(d[20:20 + n]), d[28 + n:]
    return j, b


def view(j, b, i):
    v = j["bufferViews"][i]
    return b[v.get("byteOffset", 0):][:v["byteLength"]]


def write(path, j, views):
    data = bytearray()
    for v, d in zip(j["bufferViews"], views):
        data += b"\0" * (-len(data) % 4)
        v["byteOffset"], v["byteLength"] = len(data), len(d)
        data += d
    data += b"\0" * (-len(data) % 4)
    j["buffers"] = [{"byteLength": len(data)}]
    t = json.dumps(j, separators=(",", ":")).encode()
    t += b" " * (-len(t) % 4)
    open(path, "wb").write(struct.pack("<4sII", b"glTF", 2, 28 + len(t) + len(data)) + struct.pack("<I4s", len(t), b"JSON") + t + struct.pack("<I4s", len(data), b"BIN\0") + data)


def bake(name):
    path = os.path.join(SRC, name + ".glb")
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=path)
    # A piece made of several things becomes a piece of each.
    for o in [o for o in bpy.data.objects if o.type == "MESH" and len(o.data.materials) > 1]:
        bpy.ops.object.select_all(action="DESELECT")
        o.select_set(True)
        bpy.context.view_layer.objects.active = o
        bpy.ops.object.mode_set(mode="EDIT")
        bpy.ops.mesh.separate(type="MATERIAL")
        bpy.ops.object.mode_set(mode="OBJECT")
    for o in [o for o in bpy.data.objects if o.type == "MESH" and len(o.data.materials) > 1]:
        only = o.data.materials[o.data.polygons[0].material_index]
        o.data.materials.clear()
        o.data.materials.append(only)
    # A choice of stocks or magazines all lie in the same place, each inside the other, and would mark
    # each other as corners and dirt. Do the spare ones off to the side.
    for o in bpy.data.objects:
        if o.type == "MESH" and o.name.startswith(SPARE.get(name, ("-",))):
            o.location.x += 1.0
    bpy.context.view_layer.update()
    s = bpy.context.scene
    s.render.engine, s.cycles.device, s.cycles.samples = "CYCLES", "CPU", 8
    s.cycles.use_denoising = False
    s.render.bake.margin = 8
    s.render.bake.use_clear = False
    j, b = read(path)
    views = [view(j, b, i) for i in range(len(j["bufferViews"]))]
    for n, m in enumerate(j["materials"]):
        pbr = m.get("pbrMetallicRoughness", {})
        if m.get("alphaMode", "OPAQUE") != "OPAQUE" or "baseColorTexture" not in pbr:
            continue
        # The kit is a dozen small parts, and at full size they'd take more room than all the guns.
        global SIZE
        first = Image.open(io.BytesIO(view(j, b, j["images"][j["textures"][pbr["baseColorTexture"]["index"]]["source"]]["bufferView"])))
        SIZE = max(first.size) if name == "ak_kit" else 2048
        mat = bpy.data.materials[m["name"]]
        parts = [o for o in bpy.data.objects if o.type == "MESH" and mat.name in o.data.materials]
        assert all(len(o.data.materials) == 1 for o in parts), "a piece of two materials"
        if not parts:
            continue
        bpy.ops.object.select_all(action="DESELECT")
        for o in parts:
            o.select_set(True)
        for o in parts:
            a = o.data.attributes.new("moulded", "FLOAT", "POINT")
            a.data.foreach_set("value", np.full(len(o.data.vertices), float(any(w in o.name for w in PLAIN.get(name, ()))), np.float32))
        # (As one, or it's the whole gun over again for every pin.)
        bpy.context.view_layer.objects.active = parts[0]
        if len(parts) > 1:
            bpy.ops.object.join()
        nt, out, skin, glow, target = bench(mat)

        def shot(kind, socket, start, **more):
            im = bpy.data.images.new(kind, SIZE, SIZE, float_buffer=True, alpha=False)
            im.colorspace_settings.name = "Non-Color"
            im.pixels.foreach_set(np.tile(np.array(start, np.float32), SIZE * SIZE))
            target.image = im
            nt.links.new(socket, out.inputs[0])
            bpy.ops.object.bake(type=kind, **more)
            px = np.empty(SIZE * SIZE * 4, np.float32)
            im.pixels.foreach_get(px)
            bpy.data.images.remove(im)
            return px.reshape(SIZE, SIZE, 4)[::-1, :, :3]

        if name in PLAIN:
            # Which way the wood runs, and what's moulded, before the pieces become one.
            where = node(nt, "ShaderNodeNewGeometry")
            shift = node(nt, "ShaderNodeVectorMath")
            shift.operation = "MULTIPLY_ADD"
            shift.inputs[1].default_value = shift.inputs[2].default_value = (0.5, 0.5, 0.5)
            kind = node(nt, "ShaderNodeAttribute")
            kind.attribute_name = "moulded"
            glow2 = node(nt, "ShaderNodeEmission")
            nt.links.new(where.outputs["Position"], shift.inputs[0])
            nt.links.new(shift.outputs[0], glow2.inputs[0])
            place = shot("EMIT", glow2.outputs[0], (0.5, 0.5, 0.5, 1)) * 2 - 1
            nt.links.new(kind.outputs["Fac"], glow2.inputs[0])
            moulded = shot("EMIT", glow2.outputs[0], (0, 0, 0, 1))[..., 0] > 0.5
        shape = shot("NORMAL", skin.outputs[0], (0.5, 0.5, 1, 1), normal_space="TANGENT")
        # Half of a square corner is 45 degrees: anything turned further is two pieces lying face to
        # face, each taking the other for its own edge. Those keep the shape they had.
        was = np.full((SIZE, SIZE, 3), (0.5, 0.5, 1.0), np.float32)
        if "normalTexture" in m:
            was = np.asarray(Image.open(io.BytesIO(view(j, b, j["images"][j["textures"][m["normalTexture"]["index"]]["source"]]["bufferView"]))).convert("RGB").resize((SIZE, SIZE), Image.BICUBIC), np.float32) / 255
        wrong = np.uint8((((shape * 2 - 1) * (was * 2 - 1)).sum(2) < 0.60) * 255)
        wrong = np.asarray(Image.fromarray(wrong).filter(ImageFilter.BoxBlur(3)), np.float32)[..., None] / 255
        shape += (was - shape) * smooth(wrong, 0.05, 0.35)
        turned, near, far = np.moveaxis(shot("EMIT", glow.outputs[0], (1, 1, 1, 1)), 2, 0)
        edge = smooth(1 - turned, 0.003, 0.17) * smooth(near, 0.80, 0.97)
        tucked = 1 - smooth(np.minimum(near + 0.12, far), 0.30, 0.86)
        mask = 0.5 + 0.4 * edge * (1 - tucked) - 0.5 * tucked

        def replace(t, picture, kind="PNG", **how):
            k = j["textures"][t]["source"]
            f = io.BytesIO()
            picture.save(f, kind, **how)
            views[j["images"][k]["bufferView"]] = f.getvalue()
            j["images"][k]["mimeType"] = "image/" + kind.lower()

        k = pbr["baseColorTexture"]["index"]
        old = Image.open(io.BytesIO(view(j, b, j["images"][j["textures"][k]["source"]]["bufferView"])))
        assert old.mode == "RGB", f"{name} has been over the bench already: start from the one before"
        old = old.convert("RGB").resize((SIZE, SIZE), Image.LANCZOS)
        if name in LIGHTER:
            old = lighter(old, LIGHTER[name])
        if name in PLAIN:
            k2 = pbr["metallicRoughnessTexture"]["index"]
            orm = Image.open(io.BytesIO(view(j, b, j["images"][j["textures"][k2]["source"]]["bufferView"]))).convert("RGB").resize((SIZE, SIZE), Image.LANCZOS)
            old = repaint(name, old, place, moulded, orm, pbr, replace)
        replace(k, Image.fromarray(np.dstack([np.asarray(old), np.uint8(np.clip(mask, 0, 1) * 255 + 0.5)])))
        flat = Image.fromarray(np.uint8(np.clip(shape, 0, 1) * 255 + 0.5))
        if "normalTexture" in m:
            replace(m["normalTexture"]["index"], flat, "JPEG", quality=95, subsampling=0)
            m["normalTexture"].pop("scale", None)
        else:
            f = io.BytesIO()
            flat.save(f, "JPEG", quality=95, subsampling=0)
            views.append(f.getvalue())
            j["bufferViews"].append({"buffer": 0})
            j["images"].append({"name": m["name"] + "_edges", "mimeType": "image/jpeg", "bufferView": len(views) - 1})
            j["textures"].append({"sampler": 0, "source": len(j["images"]) - 1})
            m["normalTexture"] = {"index": len(j["textures"]) - 1}
        print(name, m["name"], "edges", round(float(edge.mean()), 3), "corners", round(float(tucked.mean()), 3), flush=True)
    write(os.path.join(OUT, name + ".glb"), j, views)


for name in ONLY or ["ak74m", "aks74u", "mr133", "vss", "slr", "makarov", "rpk74", "saiga12", "vityaz", "stechkin", "ak_kit"]:
    bake(name)
