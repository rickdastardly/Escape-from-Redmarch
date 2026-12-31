"""Inventory pictures of the guns, taken of the very files the game shows in your hands.

    blender -b --python tools/gun_icons.py -- GUNS_DIR OUT_DIR [names...]

Side on with the muzzle to the right, a big soft light over it, and a thin one behind to draw its
top edge. The P38 (`pistol`) isn't here: it's built in the game's code.
"""
import os
import sys

import bpy
import numpy as np
from mathutils import Vector
from PIL import Image

argv = sys.argv[sys.argv.index("--") + 1:]
SRC, OUT, ONLY = argv[0], argv[1], set(argv[2:])

# How big its picture is, and which of the parts in the file it leaves out.
KIT = ("stock/pt1", "grip/rk3", "mag/uspalm", "handguard/lider", "foregrip/", "mount/")
GUNS = {
    "ak74m": ((480, 192), ()), "aks74u": ((384, 192), ()), "l85": ((480, 192), ()), "m1911": ((192, 96), ()),
    "m4": ((480, 192), ()), "makarov": ((192, 96), ()), "mp5": ((384, 192), ()), "mr133": ((480, 96), ()),
    "no4": ((576, 192), ()), "rpk74": ((576, 192), ()), "saiga12": ((480, 192), ()),
    "slr": ((480, 192), ("furniture/black", "Magazine_30")), "stechkin": ((192, 96), ()),
    "sterling": ((384, 192), ()), "vityaz": ((384, 192), ()), "vss": ((480, 192), ()), "rifle": ((480, 192), KIT),
    # src/armoury.rs
    "tt33": ((192, 96), ()), "m9": ((192, 96), ()), "deagle": ((192, 96), ()), "skorpion": ((288, 192), ()), "mp40": ((384, 192), ()),
    "ppsh": ((480, 192), ()), "ump": ((384, 192), ()), "mp7": ((384, 192), ()), "thompson": ((480, 192), ()), "uzi": ((288, 192), ()),
    "mac10": ((288, 192), ()), "m870": ((480, 192), ()), "m1014": ((480, 192), ()), "coach": ((480, 96), ()), "mosin": ((576, 96), ()),
    "kar98": ((576, 96), ()), "sv98": ((576, 192), ()), "sks": ((576, 96), ()), "garand": ((576, 192), ()), "m14": ((576, 192), ()),
    "svd": ((576, 192), ()), "aug": ((384, 192), ()), "famas": ((384, 192), ()), "hk416": ((480, 192), ()), "m16": ((576, 192), ()),
    "ak15": ((480, 192), ()), "ak104": ((480, 192), ()), "m249": ((576, 288), ()), "mg3": ((576, 288), ()),
    # tools/more_guns.py and tools/build_modern.py
    "ak74": ((480, 192), ()), "ak101": ((480, 192), ()), "ak103": ((480, 192), ()), "ak105": ((384, 192), ()), "ak12": ((480, 192), ()), "rpk": ((576, 192), ()), "saiga12k": ((384, 192), ()), "m4cqb": ((384, 192), ()), "m16a2": ((576, 192), ()), "hk417": ((576, 192), ()), "thompsonm1": ((480, 192), ()), "m21": ((576, 192), ()), "m45": ((192, 96), ()), "mp5sd": ((480, 192), ()), "mp5k": ((288, 192), ()), "asval": ((480, 192), ()), "svds": ((576, 192), ()), "sawnoff": ((288, 96), ()), "obrez": ((288, 96), ()), "m9130": ((576, 96), ()), "m590": ((480, 192), ()), "m870short": ((384, 96), ()), "pb": ((288, 96), ()), "scar": ((576, 192), ()), "p17": ((192, 96), ()), "vector": ((384, 192), ()), "g36": ((480, 192), ()), "ax": ((576, 192), ()),
}
FILES = {"rifle": "ak_kit", "thompsonm1": "thompson_m1", "ak105": "ak105s", "ak12": "ak12b", "ak15": "ak12", "ak104": "ak105", "mac10": "mac11"}


def lamp(at, energy, size, mid):
    o = bpy.data.objects.new("l", bpy.data.lights.new("l", "AREA"))
    o.data.energy, o.data.size = energy, size
    o.location = mid + Vector(at)
    o.rotation_euler = (-Vector(at)).to_track_quat("-Z", "Y").to_euler()
    bpy.context.collection.objects.link(o)


for name, ((w, h), without) in GUNS.items():
    if ONLY and name not in ONLY:
        continue
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=os.path.join(SRC, FILES.get(name, name) + ".glb"))
    objs = []
    for o in [o for o in bpy.data.objects if o.type == "MESH"]:
        on, up = False, o
        while up:
            on, up = on or up.name.startswith(without or ("-",)), up.parent
        if on:
            bpy.data.objects.remove(o, do_unlink=True)
        else:
            objs.append(o)
    # (Its alpha says how worn it is, not how solid: see tools/wear_guns.py.)
    for i in bpy.data.images:
        i.alpha_mode = "CHANNEL_PACKED"
    # The game works dirt and grain into the finish; here it's enough that blacked steel isn't black.
    for m in bpy.data.materials:
        b = next((n for n in m.node_tree.nodes if n.type == "BSDF_PRINCIPLED"), None) if m.use_nodes else None
        if b and b.inputs["Base Color"].links:
            nt = m.node_tree
            add = nt.nodes.new("ShaderNodeMixRGB")
            add.blend_type, add.inputs[0].default_value, add.inputs[2].default_value = "ADD", 1.0, (0.012, 0.012, 0.0125, 1)
            nt.links.new(b.inputs["Base Color"].links[0].from_socket, add.inputs[1])
            nt.links.new(add.outputs[0], b.inputs["Base Color"])
    co = []
    for o in objs:
        a = np.empty(len(o.data.vertices) * 3, np.float32)
        o.data.vertices.foreach_get("co", a)
        mw = np.array(o.matrix_world)
        co.append(a.reshape(-1, 3) @ mw[:3, :3].T + mw[:3, 3])
    co = np.concatenate(co)
    lo, hi = co.min(0), co.max(0)
    mid = Vector(((lo + hi) / 2).tolist())
    # Fit it with a little air round it, whichever way it's longer.
    across = max((hi[1] - lo[1]) / 0.905, (hi[2] - lo[2]) / (0.95 * h / w))
    s = bpy.context.scene
    s.render.engine = "CYCLES"
    s.cycles.device, s.cycles.samples, s.cycles.use_denoising, s.cycles.max_bounces = "CPU", 48, False, 4
    s.render.film_transparent = True
    s.render.resolution_x, s.render.resolution_y = w * 3, h * 3
    s.render.image_settings.file_format, s.render.image_settings.color_mode = "PNG", "RGBA"
    s.view_settings.view_transform, s.view_settings.look, s.view_settings.exposure = "Standard", "None", 0.75
    cam = bpy.data.objects.new("cam", bpy.data.cameras.new("cam"))
    bpy.context.collection.objects.link(cam)
    cam.data.type, cam.data.ortho_scale, cam.data.clip_start = "ORTHO", across, 0.01
    cam.location = mid + Vector((2, 0, 0))
    cam.rotation_euler = Vector((-1, 0, 0)).to_track_quat("-Z", "Y").to_euler()
    s.camera = cam
    s.world = bpy.data.worlds.new("w")
    s.world.use_nodes = True
    s.world.node_tree.nodes["Background"].inputs[0].default_value = (0.42, 0.45, 0.50, 1)
    s.world.node_tree.nodes["Background"].inputs[1].default_value = 0.75
    lamp((1.3, -0.4, 1.4), 24, 1.0, mid)
    lamp((1.2, 0.9, -0.5), 6, 0.9, mid)
    lamp((-0.7, 0.2, 1.5), 22, 0.35, mid)
    big = os.path.join(OUT, name + "_big.png")
    s.render.filepath = big
    bpy.ops.render.render(write_still=True)
    i = Image.open(big).convert("RGBA")
    # (Shrunk with its colour multiplied by its alpha, or the edges go dark.)
    p = np.asarray(i, np.float32) / 255
    p = np.dstack([p[..., :3] * p[..., 3:], p[..., 3:]]).reshape(h, 3, w, 3, 4).mean((1, 3))
    a = np.maximum(p[..., 3:], 1e-4)
    Image.fromarray(np.uint8(np.clip(np.dstack([p[..., :3] / a, p[..., 3:]]), 0, 1) * 255 + 0.5)).save(os.path.join(OUT, name + ".png"))
    os.remove(big)
    print("drawn", name, flush=True)
