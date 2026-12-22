"""Shared by render_icons.py and render_loadout.py: takes flags off the vests' textures and dyes
the assault pack one colour (the downloads themselves are left alone)."""
import bpy
import numpy as np

# Download: material, the patch (left, top, right, bottom, in shares of the texture) and where to
# copy plain cloth from (left, top).
PATCHES = {
    "r2_tactical_vest": ("armor", (0.199, 0.151, 0.257, 0.238), (0.30, 0.27)),
    "r3_armor_carrier": ("Plate_Carrier", (0.415, 0.582, 0.443, 0.614), (0.160, 0.690)),
}

# Download: what each material is dyed (linear RGB for its average colour, and how much of the
# pattern's contrast is kept). The pack comes in grey digital camouflage.
DYES = {
    "b4_military_pack": {"main": ((0.056, 0.057, 0.035), 0.13), "plate": ((0.060, 0.052, 0.033), 0.7), "strap": ((0.060, 0.052, 0.033), 0.7), "slider": ((0.02, 0.02, 0.016), 0.6), "buckle": ((0.02, 0.02, 0.016), 0.6), "zipper": ((0.02, 0.02, 0.016), 0.6)},
}


def picture(m):
    """The material's colour texture."""
    link = m.node_tree.nodes["Principled BSDF"].inputs["Base Color"].links
    node = link[0].from_node if link else None
    while node and node.type != "TEX_IMAGE":
        node = next((i.links[0].from_node for i in node.inputs if i.links), None)
    return node and node.image


def dye(name, objs):
    job = next((v for k, v in DYES.items() if k in name), {})
    for m in {m for o in objs if o.type == "MESH" for m in o.data.materials if m}:
        want = next((v for k, v in job.items() if m.name.startswith(k)), None)
        im = want and picture(m)
        if not im:
            continue
        colour, keep = want
        px = np.empty(im.size[0] * im.size[1] * 4, np.float32)
        im.pixels.foreach_get(px)
        px = px.reshape(-1, 4)
        # (The pixels are as stored, in sRGB: close enough to an even scale for contrast.)
        light = px[:, :3] @ np.float32([0.3, 0.59, 0.11])
        k = 1.0 + keep * (light / max(light.mean(), 1e-3) - 1.0)
        srgb = np.float32([1.055 * c ** (1 / 2.4) - 0.055 for c in colour])
        px[:, :3] = np.clip(k[:, None] * srgb, 0.0, 1.0)
        im.pixels.foreach_set(px.ravel())
        im.update()
        im.pack()
        print("DYED", name, m.name, im.name)


def plain(name, objs):
    dye(name, objs)
    job = next((v for k, v in PATCHES.items() if k in name), None)
    if not job:
        return
    material, (l, t, r, b), (cl, ct) = job
    for m in {m for o in objs if o.type == "MESH" for m in o.data.materials if m}:
        if not m.name.startswith(material):
            continue
        im = picture(m)
        if not im:
            continue
        w, h = im.size
        px = np.empty(w * h * 4, np.float32)
        im.pixels.foreach_get(px)
        px = px.reshape(h, w, 4)[::-1]
        x0, x1, y0, y1 = int(l * w), int(r * w), int(t * h), int(b * h)
        cx, cy = int(cl * w), int(ct * h)
        px[y0:y1, x0:x1, :3] = px[cy:cy + y1 - y0, cx:cx + x1 - x0, :3]
        im.pixels.foreach_set(px[::-1].ravel())
        im.update()
        im.pack()
        print("PLAIN", name, im.name)
