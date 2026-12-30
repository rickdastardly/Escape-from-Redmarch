"""Fit guns other people made (free to use with credit, see assets/textures/CREDITS.md) to the hands.

    blender -b --python tools/found_guns.py -- survey SRC_DIR OUT_DIR [names...]
    blender -b --python tools/found_guns.py -- export SRC_DIR OUT_DIR [names...]
    blender -b --python tools/found_guns.py -- parts SRC_DIR OUT_DIR

`parts` puts the pieces that fit other guns as well into one file, OUT_DIR/parts.glb.

SRC_DIR holds `<first 8 of the model's id>.glb`. A gun comes out in the game's gun frame: metres, +Y
up, muzzle -Z, the bore on x = 0 and the top of the grip at the origin. `survey` lists the loose
pieces each is made of (in that frame, but `along` counts forward), and draws both its sides;
`export` sorts the pieces that move into the names `src/gun_anim.rs` looks for, by where they are.
"""
import bmesh
import json
import math
import os
import struct
import sys

import bpy
import numpy as np
from mathutils import Matrix, Vector

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from found_specs import GUNS, PARTS, SEE_THROUGH  # noqa: E402

MODE, SRC, OUT, *ONLY = sys.argv[sys.argv.index("--") + 1:]
AX = {"+X": (1, 0, 0), "-X": (-1, 0, 0), "+Y": (0, 1, 0), "-Y": (0, -1, 0), "+Z": (0, 0, 1), "-Z": (0, 0, -1)}


def plain(path):
    """A file in the older way of describing a finish (which Blender no longer reads), put in the usual one."""
    b = open(path, "rb").read()
    n = struct.unpack("<I", b[12:16])[0]
    g = json.loads(b[20:20 + n])
    old = "KHR_materials_pbrSpecularGlossiness"
    if not any(old in m.get("extensions", {}) for m in g.get("materials", [])):
        return path
    for m in g["materials"]:
        x = m.get("extensions", {}).pop(old, None)
        if x and "baseColorTexture" not in m.get("pbrMetallicRoughness", {}):
            m["pbrMetallicRoughness"] = dict(metallicFactor=0.55, roughnessFactor=0.48, **({"baseColorTexture": x["diffuseTexture"]} if "diffuseTexture" in x else {}))
    for k in ("extensionsUsed", "extensionsRequired"):
        g[k] = [e for e in g.get(k, []) if e != old]
        if not g[k]:
            del g[k]
    j = json.dumps(g).encode()
    j += b" " * (-len(j) % 4)
    rest = b[20 + n:]
    out = os.path.join(OUT, "plain.glb")
    open(out, "wb").write(b"glTF" + struct.pack("<II", 2, 20 + len(j) + len(rest)) + struct.pack("<I", len(j)) + b"JSON" + j + rest)
    return out


def load(sp):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=plain(os.path.join(SRC, sp["src"] + ".glb")))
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
    m = Matrix.Translation(Vector((-bore - sp.get("side", 0), -along, -up))) @ m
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


def wipe(objs, spots):
    """Paint out lettering: each spot is the side it's on (-1 left, 1 right) and its bounds along and
    up. What goes over it is the finish next to it, mirrored in from the nearest edge."""
    STEP = 0.00015
    for side, (a0, a1), (u0, u1) in spots:
        pad = max(a1 - a0, u1 - u0) * 0.5 + 0.004
        lo, hi = np.array([a0 - pad, u0 - pad]), np.array([a1 + pad, u1 + pad])
        size = np.ceil((hi - lo) / STEP).astype(int) + 1
        # The side of the gun as a map: how far out it is there, and where that is in its pictures.
        out, tex, mat = np.full(size, -1.0), np.zeros((*size, 2)), np.full(size, -1)
        mats = []
        for o in objs:
            me = o.data
            me.calc_loop_triangles()
            uv = me.uv_layers.active
            if not uv:
                continue
            for t in me.loop_triangles:
                if t.normal.x * side < 0.55:
                    continue
                p = np.array([me.vertices[v].co for v in t.vertices])
                if (p[:, 1:].max(0) < lo).any() or (p[:, 1:].min(0) > hi).any():
                    continue
                q = (p[:, 1:] - lo) / STEP
                b0, b1 = np.maximum(np.floor(q.min(0)), 0).astype(int), np.minimum(np.ceil(q.max(0)) + 1, size).astype(int)
                if (b1 <= b0).any():
                    continue
                gx, gy = np.meshgrid(np.arange(b0[0], b1[0]), np.arange(b0[1], b1[1]), indexing="ij")
                (x0, y0), (x1, y1), (x2, y2) = q
                det = (y1 - y2) * (x0 - x2) + (x2 - x1) * (y0 - y2)
                if abs(det) < 1e-9:
                    continue
                w0 = ((y1 - y2) * (gx - x2) + (x2 - x1) * (gy - y2)) / det
                w1 = ((y2 - y0) * (gx - x2) + (x0 - x2) * (gy - y2)) / det
                w = np.stack([w0, w1, 1 - w0 - w1], -1)
                d = (w @ p[:, 0]) * side
                on = (w > -0.02).all(-1) & (d > out[b0[0]:b1[0], b0[1]:b1[1]])
                m = me.materials[t.material_index]
                if m not in mats:
                    mats.append(m)
                c = np.array([uv.data[l].uv for l in t.loops])
                box = np.s_[b0[0]:b1[0], b0[1]:b1[1]]
                out[box] = np.where(on, d, out[box])
                mat[box] = np.where(on, mats.index(m), mat[box])
                tex[box] = np.where(on[..., None], w @ c, tex[box])
        i0, i1 = np.round((np.array([a0, u0]) - lo) / STEP).astype(int), np.round((np.array([a1, u1]) - lo) / STEP).astype(int)
        I, J = np.meshgrid(np.arange(i0[0], i1[0]), np.arange(i0[1], i1[1]), indexing="ij")
        ways = [(2 * i0[0] - I - 1, J, I - i0[0]), (2 * i1[0] - I, J, i1[0] - I), (I, 2 * i0[1] - J - 1, J - i0[1]), (I, 2 * i1[1] - J, i1[1] - J)]
        best, FI, FJ = np.full(I.shape, 1e9), I * 0, J * 0
        for A, B, far in ways:
            ok = (A >= 0) & (B >= 0) & (A < size[0]) & (B < size[1])
            A, B = np.clip(A, 0, size[0] - 1), np.clip(B, 0, size[1] - 1)
            ok &= (mat[A, B] == mat[I, J]) & (np.abs(out[A, B] - out[I, J]) < 0.0012) & (far < best)
            best, FI, FJ = np.where(ok, far, best), np.where(ok, A, FI), np.where(ok, B, FJ)
        for k, m in enumerate(mats):
            use = (best < 1e8) & (mat[I, J] == k)
            if not use.any():
                continue
            to, frm = tex[I[use], J[use]], tex[FI[use], FJ[use]]
            for n in m.node_tree.nodes:
                if n.type != "TEX_IMAGE" or not n.image or not n.image.size[0]:
                    continue
                w, h = n.image.size
                px = np.empty(w * h * 4, np.float32)
                n.image.pixels.foreach_get(px)
                px = px.reshape(h, w, 4)
                at = lambda c: ((c[:, 1] % 1 * h).astype(int) % h, (c[:, 0] % 1 * w).astype(int) % w)
                (ty, tx), (sy, sx) = at(to), at(frm)
                new = px[sy, sx].copy()
                for dy in (0, 1, -1):
                    for dx in (0, 1, -1):
                        px[(ty + dy) % h, (tx + dx) % w] = new
                n.image.pixels.foreach_set(px.ravel())
                n.image.update()
        # Where nothing alike is near, the darker half's own middle tone.
        for k, m in enumerate(mats):
            use = (best > 1e8) & (mat[I, J] == k)
            n = next((n for n in m.node_tree.nodes if n.type == "TEX_IMAGE" and n.image and any(l.to_socket.name == "Base Color" for o in n.outputs for l in o.links)), None)
            if not use.any() or not n:
                continue
            w, h = n.image.size
            px = np.empty(w * h * 4, np.float32)
            n.image.pixels.foreach_get(px)
            px = px.reshape(h, w, 4)
            c = tex[I[use], J[use]]
            ty, tx = (c[:, 1] % 1 * h).astype(int) % h, (c[:, 0] % 1 * w).astype(int) % w
            v = px[ty, tx]
            tone = np.median(v[v[:, 0] <= np.median(v[:, 0])], 0)
            bright = v[:, 0] > tone[0] * 1.25
            px[ty[bright], tx[bright]] = tone
            n.image.pixels.foreach_set(px.ravel())
            n.image.update()
        print("  WIPED", side, a0, u0, "missed", round(float((best > 1e8).mean()), 2))


os.makedirs(OUT, exist_ok=True)
for name, sp in GUNS.items():
    if ONLY and name not in ONLY or MODE == "parts" and not any(p[0] == name for p in PARTS.values()) or MODE == "export" and not sp["parts"]:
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
    if "wipe" in sp:
        wipe(objs, sp["wipe"])
    for at, way in sp.get("cuts", []):
        for o in objs:
            slice_off(o, Vector(at), Vector(way))
    made = {}
    # A part is whole objects by name, or (part of an object's name, the numbers of its pieces).
    # Several picks can come out of one object, so what's what is worked out before it's cut up.
    where, sizes = {}, {}
    for o in objs:
        _, where[o.name], sizes[o.name] = boxes(o)
    want = {}
    for part, picks in sp["parts"].items():
        for pick in picks:
            n, ids = pick if isinstance(pick, tuple) else (pick, None)
            room = ids if isinstance(ids, dict) else None
            hit = [o for o in objs if n in o.name]
            assert hit, f"{name}: no object like {n}"
            for o in hit:
                if room is not None:
                    # Every piece that's wholly within these bounds.
                    lo, hi = (np.array([room.get(k, (-9, 9))[e] for k in ("x", "along", "up")]) for e in (0, 1))
                    ids = [i for i, a, b, c in sizes[o.name] if (a >= lo).all() and (b <= hi).all() and c >= room.get("least", 0)]
                    if not ids:
                        continue
                mask = np.isin(where[o.name], ids) if ids is not None else np.ones(len(where[o.name]), bool)
                want.setdefault(o.name, []).append((part, mask))
    for o in list(objs):
        left = np.ones(len(o.data.vertices), bool)
        keep = o.data.copy()
        for part, mask in want.get(o.name, []):
            assert mask.any(), f"{name}: {part} picks nothing"
            mask = mask & left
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
    if MODE == "parts":
        # What's wanted off this one, with the spot it's fixed by at the origin.
        got = []
        for part, (_, nodes, (along, up)) in ((k, v) for k, v in PARTS.items() if v[0] == name):
            o = join([c for n in nodes for c in made[n]], "part/" + part)
            o.data.transform(Matrix.Translation((0, -along, -up)))
            if part in SEE_THROUGH:
                # Its lenses are solid discs: out they come, or there's nothing to look through.
                y, r = SEE_THROUGH[part]
                bm = bmesh.new()
                bm.from_mesh(o.data)
                lens = [f for f in bm.faces if abs(f.normal.y) > 0.6 and all((c.co.x**2 + (c.co.z - y) ** 2) ** 0.5 < r for c in f.verts)]
                bmesh.ops.delete(bm, geom=lens, context="FACES")
                bm.to_mesh(o.data)
            got.append(o)
        for o in [o for o in bpy.data.objects if o not in got]:
            bpy.data.objects.remove(o)
        objs = got
    else:
        objs = [join(v, k) for k, v in made.items() if not k.startswith("part/")]
        for k, v in made.items():
            for o in v if k.startswith("part/") else ():
                bpy.data.objects.remove(o)
    for part, by in sp.get("move", {}).items() if MODE != "parts" else ():
        next(o for o in objs if o.name == part).data.transform(Matrix.Translation(Vector(by)))
    # A plain moulded box, for the one whose belt box wasn't in its file.
    for part, lo, hi in sp.get("add", []) if MODE != "parts" else ():
        bpy.ops.mesh.primitive_cube_add(size=1)
        o = bpy.context.object
        o.name = o.data.name = part
        o.data.transform(Matrix.Translation((Vector(lo) + Vector(hi)) / 2) @ Matrix.Diagonal(Vector([b - a for a, b in zip(lo, hi)] + [1])))
        import bmesh
        bm = bmesh.new()
        bm.from_mesh(o.data)
        for i in (0.25, 0.5, 0.75):
            at = [a + (b - a) * i for a, b in zip(lo, hi)]
            for d in (-0.004, 0.004):
                bmesh.ops.bisect_plane(bm, geom=bm.verts[:] + bm.edges[:] + bm.faces[:], plane_co=(at[0], at[1] + d, at[2]), plane_no=(0, 1, 0))
        ribs = [f for f in bm.faces if abs(f.normal.x) > 0.9 and max(v.co.y for v in f.verts) - min(v.co.y for v in f.verts) < 0.012]
        for f in bmesh.ops.inset_individual(bm, faces=ribs, thickness=0.0015, depth=0.0025)["faces"]:
            pass
        bm.to_mesh(o.data)
        bm.free()
        b = o.modifiers.new("b", "BEVEL")
        b.width, b.segments, b.limit_method = 0.004, 3, "ANGLE"
        bpy.ops.object.modifier_apply(modifier="b")
        bpy.ops.object.shade_smooth()
        m = bpy.data.materials.new("moulded")
        m.use_nodes = True
        q = m.node_tree.nodes["Principled BSDF"].inputs
        q["Base Color"].default_value, q["Roughness"].default_value = (0.045, 0.048, 0.028, 1), 0.62
        o.data.materials.append(m)
        objs.append(o)
    most = 1024 if MODE == "parts" else sp.get("size", 2048)
    for i in bpy.data.images:
        if i.size[0] > most:
            i.scale(most, i.size[1] * most // i.size[0])
    for m in bpy.data.materials:
        m.use_backface_culling = False
        m.name = f"{name} {m.name}"
    bpy.ops.object.select_all(action="SELECT")
    path = os.path.join(OUT, ("part_" if MODE == "parts" else "") + name + ".glb")
    bpy.ops.export_scene.gltf(filepath=path, export_format="GLB", export_yup=True, export_image_format="JPEG", export_jpeg_quality=92, export_apply=True, export_animations=False)
    print("WROTE", name, os.path.getsize(path), [(o.name, *[tuple(np.round(b, 4)) for b in boxes_of(o)[1:]]) for o in objs])

if MODE == "parts" and not ONLY:
    bpy.ops.wm.read_factory_settings(use_empty=True)
    for n in sorted({p[0] for p in PARTS.values()}):
        bpy.ops.import_scene.gltf(filepath=os.path.join(OUT, f"part_{n}.glb"))
        os.remove(os.path.join(OUT, f"part_{n}.glb"))
    path = os.path.join(OUT, "parts.glb")
    bpy.ops.export_scene.gltf(filepath=path, export_format="GLB", export_yup=True, export_image_format="JPEG", export_jpeg_quality=90, export_apply=True, export_animations=False)
    print("WROTE parts", os.path.getsize(path), sorted(o.name for o in bpy.data.objects))
