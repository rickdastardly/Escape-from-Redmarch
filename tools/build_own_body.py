#!/usr/bin/env python3
"""Your own body, as you see it looking down: the plain jacket, trousers and boots of a Rocketbox soldier,
printed with the same cloth as your sleeves, without the head and the arms (those are the ones holding
your gun).

  python3 tools/build_own_body.py cloth <hands_baseColor.png> <folder>      the picture of the clothes
  blender -b --python tools/build_own_body.py -- <folder> assets/characters/own_body.glb

hands_baseColor.png is the scan the sleeves come from (see assets/textures/CREDITS.md).
"""
import json, math, struct, sys

SOLDIER = "assets/characters/soldier_05.glb"
# The print on the sleeves is a square that repeats, turned by this much; in a picture 1600 across.
PRINT = (325.0, 234.0)
# How many dots of a picture a metre of cloth takes up, on the sleeves' scan and on the body. (The body's
# further off: half as big again, it still looks like the same cloth, and you don't see it repeat.)
SLEEVE, BODY = 5850 * 1600 / 4096, 1140 * 1.5


def cloth(scan, out):
    import numpy as np
    from PIL import Image, ImageFilter

    b = open(SOLDIER, "rb").read()
    n = struct.unpack("<I", b[12:16])[0]
    j, data = json.loads(b[20 : 20 + n]), b[28 + n :]
    for im in j["images"][:2]:
        v = j["bufferViews"][im["bufferView"]]
        at = v.get("byteOffset", 0)
        open(f"{out}/{'normal' if 'normal' in im['name'] else 'was'}.jpg", "wb").write(data[at : at + v["byteLength"]])

    # One square of the print, from all the whole ones on the scan: the middle of them, so that the
    # seam and the dirt on any one doesn't show.
    side = math.hypot(*PRINT)
    size = round(side * BODY / SLEEVE)
    src = np.asarray(Image.open(scan).convert("RGB").resize((1600, 1600), Image.LANCZOS).filter(ImageFilter.GaussianBlur(0.8)), np.float32)
    u, v = np.meshgrid((np.arange(size) + 0.5) / size, (np.arange(size) + 0.5) / size)
    copies = []
    for a in range(-4, 5):
        for c in range(-4, 5):
            x = 860 + (u + a) * PRINT[0] - (v + c) * PRINT[1]
            y = 1160 + (u + a) * PRINT[1] + (v + c) * PRINT[0]
            ok = (x > 395) & (x < 1300) & (((y > 765) & (y < 1135)) | ((y > 1192) & (y < 1580)))
            got = src[np.clip(y, 0, 1599).astype(int), np.clip(x, 0, 1599).astype(int)].copy()
            got[~ok] = np.nan
            copies.append(got)
    tile = np.nanmedian(np.stack(copies), axis=0)
    Image.fromarray(tile.clip(0, 255).astype(np.uint8)).save(f"{out}/print.png")

    was = Image.open(f"{out}/was.jpg").convert("RGB")
    w, h = was.size
    old = np.asarray(was, np.float32)
    light = old.mean(2)
    reps = (h // size + 1, w // size + 1, 1)
    new = np.tile(tile, reps)[:h, :w]
    # The broad light and shade that was painted in, and the lines along the seams and pockets.
    broad = np.asarray(Image.fromarray(light.clip(0, 255).astype(np.uint8)).filter(ImageFilter.GaussianBlur(34)), np.float32)
    near = np.asarray(Image.fromarray(light.clip(0, 255).astype(np.uint8)).filter(ImageFilter.GaussianBlur(1.2)), np.float32)
    lines = np.clip((near - 0.42 * broad) / (0.30 * broad + 1), 0, 1)
    # The folds, from how the bumps bend: hollows are darker.
    bumps = np.asarray(Image.open(f"{out}/normal.jpg").convert("RGB").resize((w, h)).filter(ImageFilter.GaussianBlur(3)), np.float32) / 127.5 - 1
    bend = np.gradient(bumps[..., 0], axis=1) - np.gradient(bumps[..., 1], axis=0)
    bend = np.asarray(Image.fromarray((bend * 1200 + 128).clip(0, 255).astype(np.uint8)).filter(ImageFilter.GaussianBlur(4)), np.float32) - 128
    shade = np.clip(broad / np.median(broad[light > 20]), 0.55, 1.12) ** 0.7 * (0.45 + 0.55 * lines) * np.clip(1 - bend / 160, 0.75, 1.15)
    new = new * shade[..., None]
    # The boots stay as they were: they're redder than any of the cloth.
    red = np.asarray(Image.fromarray(((old[..., 0] - old[..., 1]) * 12).clip(0, 255).astype(np.uint8)).filter(ImageFilter.GaussianBlur(6)), np.float32) / 255
    yy, xx = np.mgrid[0:h, 0:w] / w
    side = np.abs(xx - 0.5)
    k = np.clip((red - 0.25) * 4, 0, 1) * ((yy > 0.69) & (side > 0.07) & (side < 0.30))
    k = np.maximum(k, (yy > 0.88) & (side > 0.09) & (side < 0.27))
    new = new * (1 - k[..., None]) + old * k[..., None]
    Image.fromarray(new.clip(0, 255).astype(np.uint8)).save(f"{out}/cloth.png")


def body(pictures, out):
    import bmesh, bpy
    from mathutils import Vector

    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=SOLDIER)
    bpy.context.view_layer.update()
    rig = next(o for o in bpy.data.objects if o.type == "ARMATURE")
    me = next(o for o in bpy.data.objects if o.type == "MESH" and len(o.data.vertices) > 1000)
    for a in list(bpy.data.actions):
        bpy.data.actions.remove(a)
    groups = {g.index: g.name for g in me.vertex_groups}
    bone = lambda n: me.matrix_world.inverted() @ (rig.matrix_world @ rig.data.bones[n].head_local)

    bm = bmesh.new()
    bm.from_mesh(me.data)
    layer = bm.verts.layers.deform.active
    uv = bm.loops.layers.uv.active
    # Only the clothes, and of those not the hands, nor the sleeves from a little below the shoulder.
    bmesh.ops.delete(bm, geom=[f for f in bm.faces if f.material_index != 0], context="FACES")
    # (Every seam in the picture splits the surface: joined up, the holes have one edge each.)
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-5 / me.matrix_world.median_scale)
    unit = 1 / me.matrix_world.median_scale
    cuts = {}
    for s in "LR":
        a, b = bone(f"Bip01 {s} UpperArm"), bone(f"Bip01 {s} Forearm")
        cuts[s] = (a.lerp(b, 0.36), (b - a).normalized())
    arm = lambda s: {i for i, n in groups.items() if n.startswith(f"Bip01 {s} ") and any(p in n for p in ("UpperArm", "Forearm", "Hand", "Finger", "ForeTwist", "UpArmTwist"))}
    for s, (at, way) in cuts.items():
        mine = arm(s)
        part = [v for v in bm.verts if sum(w for g, w in v[layer].items() if g in mine) > 0.35]
        geom = set(part) | {e for v in part for e in v.link_edges} | {f for v in part for f in v.link_faces}
        cut = bmesh.ops.bisect_plane(bm, geom=list(geom), plane_co=at, plane_no=way, clear_outer=True)
        print(s, "arm cut:", len([g for g in cut["geom_cut"] if isinstance(g, bmesh.types.BMEdge)]), "edges")

    # The collar, which would be right under your eyes.
    top = me.matrix_world.inverted() @ Vector((0, 0, 1.475))
    up = (me.matrix_world.inverted().to_3x3() @ Vector((0, -0.25, 1))).normalized()
    near = [v for v in bm.verts if abs((me.matrix_world @ v.co).x) < 0.13 and (me.matrix_world @ v.co).z > 1.38]
    geom = set(near) | {e for v in near for e in v.link_edges} | {f for v in near for f in v.link_faces}
    bmesh.ops.bisect_plane(bm, geom=list(geom), plane_co=top, plane_no=up, clear_outer=True)

    # Round off the open ends: what's left of the sleeves, the collar, and the bottoms of the trousers if
    # they're open. Rings of the same cloth, drawn in to a point.
    loops, left = [], {e for e in bm.edges if e.is_boundary}
    while left:
        ring, todo = [], [left.pop()]
        while todo:
            e = todo.pop()
            ring.append(e)
            for v in e.verts:
                for o in v.link_edges:
                    if o in left:
                        left.remove(o)
                        todo.append(o)
        loops.append(ring)
    for ring in loops:
        verts = {v for e in ring for v in e.verts}
        mid = sum((v.co for v in verts), Vector()) / len(verts)
        far = sum((v.co - mid).length for v in verts) / len(verts)
        w = me.matrix_world @ mid
        print("open end: %d edges at (%.2f, %.2f, %.2f), %.3f m across" % (len(ring), *w, 2 * far / unit))
        s = next((s for s, (at, _) in cuts.items() if (mid - at).length < 0.08 * unit), None)
        if not s and not (w.z > 1.35 and abs(w.x) < 0.1):
            continue
        out_way = cuts[s][1] if s else Vector((0, 0, 0))
        prev = {v: v for v in verts}
        edges = [(e.verts[0], e.verts[1], next(iter(e.link_faces), None)) for e in ring]
        rows = 5
        for k in range(1, rows + 1):
            a = k / rows * math.pi / 2
            row = {}
            for v in verts:
                p = mid + (v.co - mid) * max(math.cos(a), 0.02) + out_way * far * 0.75 * math.sin(a) + (Vector() if s else Vector((0, 0, -1)) * 0.05 * unit * math.sin(a))
                n = bm.verts.new(p)
                for g, x in v[layer].items():
                    n[layer][g] = x
                row[v] = n
            for a_, b_, f in edges:
                l = {lo.vert: lo[uv].uv.copy() for lo in f.loops} if f else {}
                q = [prev[a_], prev[b_], row[b_], row[a_]]
                nf = bm.faces.new(q)
                nf.smooth = True
                nf.material_index = 0
                for lo, src, d in zip(nf.loops, (a_, b_, b_, a_), (k - 1, k - 1, k, k)):
                    lo[uv].uv = l.get(src, Vector((0.5, 0.2))) + Vector((0, 0.012 * d))
            prev = row
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    bm.to_mesh(me.data)
    bm.free()
    me.data.materials.clear()
    m = bpy.data.materials.new("own")
    m.use_nodes = True
    nt = m.node_tree
    b = nt.nodes["Principled BSDF"]
    b.inputs["Roughness"].default_value = 0.92
    b.inputs["Metallic"].default_value = 0.0
    t = nt.nodes.new("ShaderNodeTexImage")
    t.image = bpy.data.images.load(f"{pictures}/cloth.png")
    nt.links.new(t.outputs[0], b.inputs["Base Color"])
    t = nt.nodes.new("ShaderNodeTexImage")
    t.image = bpy.data.images.load(f"{pictures}/normal.jpg")
    t.image.colorspace_settings.name = "Non-Color"
    n = nt.nodes.new("ShaderNodeNormalMap")
    nt.links.new(t.outputs[0], n.inputs[1])
    nt.links.new(n.outputs[0], b.inputs["Normal"])
    me.data.materials.append(m)
    me.name = me.data.name = "own"
    for o in list(bpy.data.objects):
        if o not in (me, rig) and o.type == "MESH":
            bpy.data.objects.remove(o)
    bpy.ops.export_scene.gltf(filepath=out, export_image_format="JPEG", export_image_quality=92, export_animations=False, export_tangents=False)
    print("verts", len(me.data.vertices))


if __name__ == "__main__":
    if len(sys.argv) > 1 and sys.argv[1] == "cloth":
        cloth(*sys.argv[2:4])
    elif "--" in sys.argv:
        body(*sys.argv[sys.argv.index("--") + 1 :][:2])
