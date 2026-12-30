"""Fit guns other people made (free to use with credit, see assets/textures/CREDITS.md) to the hands.

    blender -b --python tools/found_guns.py -- survey SRC_DIR OUT_DIR [names...]
    blender -b --python tools/found_guns.py -- export SRC_DIR OUT_DIR [names...]

SRC_DIR holds `<first 8 of the model's id>.glb`. A gun comes out in the game's gun frame: metres, +Y
up, muzzle -Z, the bore on x = 0 and the top of the grip at the origin. `survey` lists the loose
pieces each is made of (in that frame, but `along` counts forward), and draws both its sides;
`export` sorts the pieces that move into the names `src/gun_anim.rs` looks for, by where they are.
"""
import json
import math
import os
import sys

import bpy
import numpy as np
from mathutils import Matrix, Vector

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from found_specs import GUNS  # noqa: E402

MODE, SRC, OUT, *ONLY = sys.argv[sys.argv.index("--") + 1:]
AX = {"+X": (1, 0, 0), "-X": (-1, 0, 0), "+Y": (0, 1, 0), "-Y": (0, -1, 0), "+Z": (0, 0, 1), "-Z": (0, 0, -1)}


def load(sp):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=os.path.join(SRC, sp["src"] + ".glb"))
    bpy.context.view_layer.update()
    keep = []
    for o in [o for o in bpy.data.objects if o.type == "MESH"]:
        if o.name.startswith("Icosphere") or any(d in o.name for d in sp.get("drop", [])) or sp.get("only") and not any(d in o.name for d in sp["only"]):
            bpy.data.objects.remove(o)
            continue
        if o.data.users > 1:
            o.data = o.data.copy()
        mw = o.matrix_world.copy()
        o.parent = None
        o.matrix_world = mw
        for m in list(o.modifiers):
            o.modifiers.remove(m)
        keep.append(o)
    for o in [o for o in bpy.data.objects if o.type != "MESH"]:
        bpy.data.objects.remove(o)
    return keep


def square(objs, r, how):
    """Straighten a gun that lies askew in its file: its flat sides face sideways ("sides"), and most
    of its long flat top and bottom faces up and down."""
    ns, ws = [], []
    for o in objs:
        n = np.empty(len(o.data.polygons) * 3)
        a = np.empty(len(o.data.polygons))
        o.data.polygons.foreach_get("normal", n)
        o.data.polygons.foreach_get("area", a)
        w = np.array(o.matrix_world)[:3, :3]
        n = n.reshape(-1, 3) @ np.linalg.inv(w)
        ns.append(n / (np.linalg.norm(n, axis=1, keepdims=True) + 1e-9))
        ws.append(a * abs(np.linalg.det(w)) ** (2 / 3))
    n, a = np.concatenate(ns) @ np.array(r).T, np.concatenate(ws)
    q = np.eye(3)
    if "sides" in how:
        x = np.array([1.0, 0, 0])
        for wide in (0.80, 0.90, 0.96, 0.985, 0.995, 0.998, 0.999):
            d = n @ x
            near = np.abs(d) > wide
            x = (n[near] * (a[near] * np.sign(d[near]))[:, None]).sum(0)
            x /= np.linalg.norm(x)
        y = np.array([0, 1.0, 0]) - x * x[1]
        y /= np.linalg.norm(y)
        q = np.array([x, y, np.cross(x, y)])
        n = n @ q.T
    m = np.abs(n[:, 0]) < 0.5
    hist = np.zeros(3600)
    np.add.at(hist, ((np.degrees(np.arctan2(n[m, 2], n[m, 1])) % 180) * 20).astype(int) % 3600, a[m])
    h = np.convolve(np.r_[hist[-5:], hist, hist[:5]], np.ones(11), "valid")
    best = max(range(60 * 20, 120 * 20), key=lambda i: h[i]) / 20 + 0.025 - 90
    print("  SQUARED by", np.round(np.degrees([q[0][1], q[0][2]]), 2), "level", round(best, 2))
    return Matrix.Rotation(-math.radians(best), 3, "X") @ Matrix(q) @ r


def fit(objs, sp):
    """Into Blender's version of the gun frame (muzzle +Y, up +Z), at its real length."""
    f, u = Vector(AX[sp["fwd"]]), Vector(AX[sp.get("up", "+Z")])
    r = Matrix((f.cross(u), f, u))
    for axis, key in (("Y", "roll"), ("X", "pitch"), ("Z", "yaw")):
        if key in sp:
            r = Matrix.Rotation(math.radians(sp[key]), 3, axis) @ r
    if sp.get("square"):
        r = square(objs, r, sp["square"])
    p = np.concatenate([np.array([o.matrix_world @ v.co for v in o.data.vertices]) for o in objs]) @ np.array(r).T
    lo, hi = p.min(0), p.max(0)
    k = sp["len"] / (hi[1] - lo[1])
    m = Matrix.Scale(k, 4) @ Matrix.Translation(Vector(-(lo + hi) / 2)) @ r.to_4x4()
    along, up = sp["grip"]
    q = (p - (lo + hi) / 2) * k
    tip = q[(q[:, 1] > q[:, 1].max() - sp.get("tip", 0.02))]
    bore = (tip[:, 0].min() + tip[:, 0].max()) / 2
    m = Matrix.Translation(Vector((-bore, -along, -up))) @ m
    for o in objs:
        o.data.transform(m @ o.matrix_world)
        if (m @ o.matrix_world).determinant() < 0:
            o.data.flip_normals()
        o.matrix_world = Matrix.Identity(4)
    return bore


def islands(me):
    """Which loose piece each vertex is in, with the splits in the picture's seams closed."""
    co = np.empty(len(me.vertices) * 3)
    me.vertices.foreach_get("co", co)
    co = co.reshape(-1, 3)
    _, same = np.unique((co * 20000).round().astype(np.int64), axis=0, return_inverse=True)
    same = same.ravel()
    ed = np.empty(len(me.edges) * 2, int)
    me.edges.foreach_get("vertices", ed)
    e = same[ed.reshape(-1, 2)]
    lab = np.arange(same.max() + 1)
    while True:
        low = lab.copy()
        np.minimum.at(low, e[:, 0], lab[e[:, 1]])
        np.minimum.at(low, e[:, 1], lab[e[:, 0]])
        low = low[low]
        if (low == lab).all():
            break
        lab = low
    lab = lab[same]
    # Numbered by the first corner of each in the file, so a number means the same piece however
    # the gun is turned or moved.
    ids, first, back = np.unique(lab, return_index=True, return_inverse=True)
    rank = np.empty(len(ids), int)
    rank[np.argsort(first)] = np.arange(len(ids))
    return co, rank[back.ravel()]


def boxes(o):
    co, lab = islands(o.data)
    out = []
    for i in range(lab.max() + 1):
        p = co[lab == i]
        out.append((i, p.min(0), p.max(0), len(p)))
    return co, lab, out


def draw(objs, path, w, flip):
    sc = bpy.context.scene
    sc.render.engine = "CYCLES"
    sc.cycles.samples = 8
    sc.cycles.max_bounces = 2
    sc.cycles.use_denoising = False
    sc.render.threads_mode, sc.render.threads = "FIXED", 2
    sc.view_settings.view_transform = "Standard"
    if not sc.camera:
        wd = bpy.data.worlds.new("w")
        sc.world = wd
        wd.use_nodes = True
        wd.node_tree.nodes["Background"].inputs[0].default_value = (0.6, 0.62, 0.65, 1)
        sun = bpy.data.objects.new("l", bpy.data.lights.new("l", "SUN"))
        sun.data.energy = 3
        sun.rotation_euler = (0.5, 0.6, 0.3)
        bpy.context.collection.objects.link(sun)
        sc.camera = bpy.data.objects.new("c", bpy.data.cameras.new("c"))
        bpy.context.collection.objects.link(sc.camera)
        sc.camera.data.type = "ORTHO"
    lo = np.min([np.array(b[1]) for o in objs for b in [boxes_of(o)]], 0)
    hi = np.max([np.array(b[2]) for o in objs for b in [boxes_of(o)]], 0)
    w = (hi[1] - lo[1]) * 1.04
    h = (hi[2] - lo[2]) * 1.06
    sc.camera.data.ortho_scale = w
    sc.render.resolution_x, sc.render.resolution_y = 1800, int(1800 * h / w)
    s = 1 if flip else -1
    sc.camera.location = (3 * s, (lo[1] + hi[1]) / 2, (lo[2] + hi[2]) / 2)
    sc.camera.rotation_euler = (math.pi / 2, 0, s * math.pi / 2)
    sc.render.filepath = path
    bpy.ops.render.render(write_still=True)
    json.dump(dict(lo=list(lo), hi=list(hi), w=w, h=h, flip=flip), open(path[:-4] + ".json", "w"))


def boxes_of(o):
    co = np.empty(len(o.data.vertices) * 3)
    o.data.vertices.foreach_get("co", co)
    co = co.reshape(-1, 3)
    return o.name, co.min(0), co.max(0)


def only(o, mask):
    """Keep just those corners of a mesh, and the faces on them."""
    import bmesh
    bm = bmesh.new()
    bm.from_mesh(o.data)
    bm.verts.ensure_lookup_table()
    bmesh.ops.delete(bm, geom=[bm.verts[i] for i in np.nonzero(~mask)[0]], context="VERTS")
    bm.to_mesh(o.data)
    bm.free()


def slice_off(o, at, way):
    """Cut a mesh through at a plane, so that what's fused can still come apart."""
    import bmesh
    bm = bmesh.new()
    bm.from_mesh(o.data)
    r = bmesh.ops.bisect_plane(bm, geom=bm.verts[:] + bm.edges[:] + bm.faces[:], plane_co=at, plane_no=way, dist=1e-6)
    bmesh.ops.split_edges(bm, edges=[e for e in r["geom_cut"] if isinstance(e, bmesh.types.BMEdge)])
    bm.to_mesh(o.data)
    bm.free()


def join(objs, name):
    if not objs:
        return None
    bpy.ops.object.select_all(action="DESELECT")
    for o in objs:
        o.select_set(True)
    bpy.context.view_layer.objects.active = objs[0]
    if len(objs) > 1:
        bpy.ops.object.join()
    objs[0].name = name
    objs[0].data.name = name
    return objs[0]


os.makedirs(OUT, exist_ok=True)
for name, sp in GUNS.items():
    if ONLY and name not in ONLY:
        continue
    objs = load(sp)
    bore = fit(objs, sp)
    print("GUN", name, "bore was", round(bore, 4), "pictures", [(i.name[:28], *i.size) for i in bpy.data.images if i.size[0]])
    if MODE == "survey":
        for o in objs:
            _, _, bs = boxes(o)
            print(" OBJ", o.name[:40], len(o.data.polygons), [m.name[:20] for m in o.data.materials], "pieces", len(bs))
            for i, lo, hi, n in sorted(bs, key=lambda b: -b[3])[:sp.get("show", 60)]:
                print("   %4d n%6d  x %.3f %.3f  along %.3f %.3f  up %.3f %.3f" % (i, n, lo[0], hi[0], lo[1], hi[1], lo[2], hi[2]))
        if os.environ.get("NODRAW"):
            continue
        draw(objs, os.path.join(OUT, name + "_l.png"), 0, False)
        if "LEFT" not in os.environ:
            draw(objs, os.path.join(OUT, name + "_r.png"), 0, True)
        continue
    for at, way in sp.get("cuts", []):
        for o in objs:
            slice_off(o, Vector(at), Vector(way))
    made = {}
    # A part is whole objects by name, or (part of an object's name, the numbers of its pieces).
    # Several picks can come out of one object, so what's what is worked out before it's cut up.
    where = {o.name: islands(o.data)[1] for o in objs}
    want = {}
    for part, picks in sp["parts"].items():
        for pick in picks:
            n, ids = pick if isinstance(pick, tuple) else (pick, None)
            hit = [o for o in objs if n in o.name]
            assert hit, f"{name}: no object like {n}"
            for o in hit:
                mask = np.isin(where[o.name], ids) if ids is not None else np.ones(len(where[o.name]), bool)
                want.setdefault(o.name, []).append((part, mask))
    for o in list(objs):
        left = np.ones(len(o.data.vertices), bool)
        keep = o.data.copy()
        for part, mask in want.get(o.name, []):
            assert mask.any() and left[mask].all(), f"{name}: {part} picks nothing, or what's gone"
            left &= ~mask
            new = o.copy()
            new.data = keep.copy()
            bpy.context.collection.objects.link(new)
            only(new, mask)
            made.setdefault(part, []).append(new)
        if not left.any():
            objs.remove(o)
            bpy.data.objects.remove(o)
        elif not left.all():
            only(o, left)
    for o in made.pop("gone", []):
        bpy.data.objects.remove(o)
    made["body"] = objs
    objs = [join(v, k) for k, v in made.items()]
    for i in bpy.data.images:
        if i.size[0] > sp.get("size", 2048):
            i.scale(sp.get("size", 2048), i.size[1] * sp.get("size", 2048) // i.size[0])
    for m in bpy.data.materials:
        m.use_backface_culling = False
        m.name = f"{name} {m.name}"
    bpy.ops.object.select_all(action="SELECT")
    path = os.path.join(OUT, name + ".glb")
    bpy.ops.export_scene.gltf(filepath=path, export_format="GLB", export_yup=True, export_image_format="JPEG", export_jpeg_quality=92, export_apply=True, export_animations=False)
    print("WROTE", name, os.path.getsize(path), [(o.name, *[tuple(np.round(b, 4)) for b in boxes_of(o)[1:]]) for o in objs])
