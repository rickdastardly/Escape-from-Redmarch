"""The pickup you can drive, in the parts that move.

blender -b -P tools/build_truck.py -- <folder of downloads> <assets/vehicles>

From the same scan as the wrecked pickup (credited in assets/textures/CREDITS.md), so it shares its
textures (`vehicles/pickup`). Everything is in metres with the truck's own origin on the ground in
the middle of it, front towards -Z, except for parts that turn, whose origin is what they turn
about: truck_wheel (axle along X, its outside towards +X), truck_steer (axle along Y, towards the
driver) and truck_door (hinge). Prints where each of those goes: they're the numbers in drive.rs.

In the scan's own textures the inside of the cab is all but black, so what can be seen from the
seats gets materials of its own: bare painted metal, the seat's leather and the dashboard's vinyl
(truck_cab's three primitives, and the second one of each door). They're laid out in metres, and how
much daylight reaches each corner is in the vertex colours.
"""
import bpy, bmesh, sys, math
import numpy as np
from mathutils import Matrix, Vector

SRC, OUT = sys.argv[sys.argv.index("--") + 1:][:2]
LENGTH = 5.3
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=f"{SRC}/truck/scene.gltf")
bpy.context.view_layer.update()
# Every mesh under the empty it's named after.
parts = {o.parent.name: o for o in bpy.data.objects if o.type == "MESH" and o.parent}
print("PARTS", sorted(parts))

def world(o):
    v = np.empty(len(o.data.vertices) * 3); o.data.vertices.foreach_get("co", v)
    return (np.c_[v.reshape(-1, 3), np.ones(len(o.data.vertices))] @ np.array(o.matrix_world).T)[:, :3]

# The same place and size as the wreck (build_vehicles.py), so that they're one kind of truck.
every = np.concatenate([world(o) for o in parts.values()])
turn = np.array(Matrix.Rotation(math.pi, 3, "Z"))
every = every @ turn.T
lo, hi = every.min(0), every.max(0)
s = LENGTH / (hi[1] - lo[1])
c = (lo + hi) / 2
ground = np.percentile(every[:, 2], 0.3)
place = Matrix.Scale(s, 4) @ Matrix.Translation((-c[0], -c[1], -ground)) @ Matrix.Rotation(math.pi, 4, "Z")

def weld(o):
    """One surface again: the file has every vertex split along its seams."""
    bm = bmesh.new(); bm.from_mesh(o.data); bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-4); bm.to_mesh(o.data); bm.free()

def rounder(o, levels, keep=38):
    """Round it off where it's meant to be round: edges sharper than `keep` degrees stay as they are."""
    weld(o)
    bm = bmesh.new(); bm.from_mesh(o.data)
    crease = bm.edges.layers.float.get("crease_edge") or bm.edges.layers.float.new("crease_edge")
    for e in bm.edges:
        if len(e.link_faces) != 2 or math.degrees(e.calc_face_angle(0)) > keep: e[crease] = 1.0
    bm.to_mesh(o.data); bm.free()
    m = o.modifiers.new("round", "SUBSURF"); m.levels = m.render_levels = levels; m.boundary_smooth = "PRESERVE_CORNERS"
    bpy.context.view_layer.objects.active = o
    with bpy.context.temp_override(object=o, active_object=o): bpy.ops.object.modifier_apply(modifier="round")
    for f in o.data.polygons: f.use_smooth = True

SEATS = [Vector(p) for p in ((-0.49, 0.2, 1.65), (0.49, 0.2, 1.6), (0, 0.3, 1.15), (-0.49, 0.6, 0.95), (0.49, 0.6, 0.95))]
INSIDE = (Vector((-1.0, -0.42, 0.45)), Vector((1.0, 1.27, 2.0)))
METAL, SEAT, TRIM = range(3)

def seen_from_inside(o, tree):
    """Which of its faces somebody in the cab looks at."""
    out = np.zeros(len(o.data.polygons), bool)
    for f in o.data.polygons:
        c = f.center
        if not all(INSIDE[0][i] <= c[i] <= INSIDE[1][i] for i in range(3)): continue
        for e in SEATS:
            d = e - c
            if d.dot(f.normal) <= 1e-4 * d.length: continue
            hit = tree.ray_cast(c + f.normal * 0.004, d.normalized(), d.length - 0.01)
            if hit[0] is None: out[f.index] = True; break
    return out

def fine(o, longest=0.11):
    """Cut up into pieces small enough for the light on them to change across."""
    bm = bmesh.new(); bm.from_mesh(o.data)
    for _ in range(6):
        long = [e for e in bm.edges if e.calc_length() > longest]
        if not long: break
        bmesh.ops.triangulate(bm, faces=[f for f in bm.faces if len(f.verts) > 4])
        bmesh.ops.subdivide_edges(bm, edges=[e for e in bm.edges if e.calc_length() > longest], cuts=1, use_grid_fill=True)
    bmesh.ops.triangulate(bm, faces=[f for f in bm.faces if len(f.verts) > 3])
    bm.to_mesh(o.data); bm.free()

RAYS = [(lambda r, a, u: Vector((r * math.cos(a), r * math.sin(a), u)))(math.sqrt((i + 0.5) / 80), i * 2.39996, math.sqrt(1 - (i + 0.5) / 80)) for i in range(80)]

def dress(o, tree):
    """UVs in metres, sharp corners where there are any, and the daylight that gets there."""
    me = o.data
    for f in me.polygons: f.use_smooth = True
    me.use_auto_smooth, me.auto_smooth_angle = True, math.radians(38)
    if me.has_custom_normals:
        bpy.context.view_layer.objects.active = o; o.select_set(True)
        with bpy.context.temp_override(object=o, active_object=o): bpy.ops.mesh.customdata_custom_splitnormals_clear()
    me.calc_normals_split()
    while me.uv_layers: me.uv_layers.remove(me.uv_layers[0])
    uv = me.uv_layers.new(name="UVMap").data
    for f in me.polygons:
        a = max(range(3), key=lambda i: abs(f.normal[i]))
        for l in f.loop_indices:
            p = me.vertices[me.loops[l].vertex_index].co
            uv[l].uv = (p.y, p.z) if a == 0 else (p.x, p.z) if a == 1 else (p.x, p.y)
    lit = me.color_attributes.new("Light", "FLOAT_COLOR", "CORNER").data
    known = {}
    for l in me.loops:
        n = l.normal.copy(); key = (l.vertex_index, tuple(round(x, 1) for x in n))
        if key not in known:
            p = me.vertices[l.vertex_index].co + n * 0.006
            t = n.orthogonal().normalized(); b = n.cross(t)
            known[key] = sum(tree.ray_cast(p, t * r.x + b * r.y + n * r.z, 3.0)[0] is None for r in RAYS) / len(RAYS)
        k = 0.34 + 0.66 * known[key] ** 0.6
        lit[l.index].color = (k, k, k, 1)
    me.color_attributes.active_color_index = 0; me.color_attributes.render_color_index = 0

def write(name, o):
    bpy.ops.object.select_all(action="DESELECT"); o.select_set(True); bpy.context.view_layer.objects.active = o
    o.name = o.data.name = name
    bpy.ops.export_scene.gltf(filepath=f"{OUT}/{name}.glb", export_format="GLB", use_selection=True, export_image_format="NONE", export_animations=False, export_tangents=True, export_yup=True, export_colors=True)
    print("PROP", name, "tris", sum(len(p.vertices) - 2 for p in o.data.polygons), "materials", [m.name for m in o.data.materials])

def put(o):
    """A copy of one part where it goes, its corners pointing as they did. The file is drawn from both
    sides, so some of it is wound inside out (all of the right-hand door is): what the corners say goes."""
    n = o.copy(); n.data = o.data.copy(); n.parent = None
    m = place @ o.matrix_world; turn = m.to_3x3().inverted().transposed()
    me = n.data; me.use_auto_smooth = True; me.calc_normals_split()
    was = [(turn @ l.normal).normalized() for l in me.loops]
    n.matrix_world = Matrix(); me.transform(m)
    bm = bmesh.new(); bm.from_mesh(me); bm.normal_update()
    way = bm.loops.layers.float_vector.new("way")
    for f in bm.faces:
        for l in f.loops: l[way] = was[l.index]
    wrong = [f for f in bm.faces if f.normal.dot(sum((l[way] for l in f.loops), Vector())) < 0]
    bmesh.ops.reverse_faces(bm, faces=wrong)
    way = bm.loops.layers.float_vector["way"]
    now = [l[way].copy() for f in bm.faces for l in f.loops]
    bm.loops.layers.float_vector.remove(way)
    bm.to_mesh(me); bm.free()
    me.normals_split_custom_set(now)
    if wrong: print("TURNED OVER", o.parent.name if o.parent else o.name, len(wrong), "of", len(me.polygons))
    bpy.context.scene.collection.objects.link(n)
    return n

def placed(objs):
    """Copies of these, joined, where they go."""
    made = [put(o) for o in objs]
    bpy.ops.object.select_all(action="DESELECT")
    for o in made: o.select_set(True)
    bpy.context.view_layer.objects.active = made[0]
    if len(made) > 1: bpy.ops.object.join()
    return made[0]

def only(o, keep, own=False):
    """A copy of it with just these faces, whose corners still point the way they did (`own`: worked out afresh)."""
    n = o.copy(); n.data = o.data.copy(); bpy.context.scene.collection.objects.link(n)
    me = n.data; me.use_auto_smooth = True; me.calc_normals_split()
    was = [l.normal.copy() for l in me.loops]
    bm = bmesh.new(); bm.from_mesh(me); bm.faces.ensure_lookup_table()
    way = bm.loops.layers.float_vector.new("way")
    for f in bm.faces:
        for l in f.loops: l[way] = was[l.index]
    bmesh.ops.delete(bm, geom=[f for f in bm.faces if not keep[f.index]], context="FACES")
    kept = [l[way].copy() for f in bm.faces for l in f.loops]
    bm.loops.layers.float_vector.remove(bm.loops.layers.float_vector["way"])
    bm.to_mesh(me); bm.free()
    if own: weld(n)
    else: me.use_auto_smooth = True; me.normals_split_custom_set(kept)
    return n

def pieces(o):
    """Which loose piece each face belongs to, joined across the seams the file split it along."""
    ids = {}; at = [ids.setdefault(tuple(round(x, 4) for x in v.co), len(ids)) for v in o.data.vertices]
    up = list(range(len(ids)))
    def top(i):
        while up[i] != i: up[i] = up[up[i]]; i = up[i]
        return i
    for f in o.data.polygons:
        r = top(at[f.vertices[0]])
        for v in f.vertices[1:]: up[top(at[v])] = r
    return np.array([top(at[f.vertices[0]]) for f in o.data.polygons])

def material(o, which):
    names = ["metal", "seat", "trim"]
    o.data.materials.clear()
    for n in names: o.data.materials.append(bpy.data.materials.get(n) or bpy.data.materials.new(n))
    o.data.polygons.foreach_set("material_index", np.full(len(o.data.polygons), which, np.int32)); o.data.update()

def plain(o):
    o.data.materials.clear(); o.data.materials.append(bpy.data.materials.get("body") or bpy.data.materials.new("body"))
    o.data.polygons.foreach_set("material_index", np.zeros(len(o.data.polygons), np.int32))

def save(name, objs, origin=None, levels=0, keep=38):
    """Join copies of these, put them where they go, and write them out about `origin`."""
    o = placed(objs)
    if origin is not None: o.data.transform(origin.inverted())
    if levels: rounder(o, levels, keep)
    o.data.materials.clear(); o.data.materials.append(bpy.data.materials.get("body") or bpy.data.materials.new("body"))
    o.data.polygons.foreach_set("material_index", np.zeros(len(o.data.polygons), np.int32))
    o.name = o.data.name = name
    bpy.ops.export_scene.gltf(filepath=f"{OUT}/{name}.glb", export_format="GLB", use_selection=True, export_image_format="NONE", export_animations=False, export_tangents=True, export_yup=True)
    v = world(o); g = lambda p: [round(float(x), 3) for x in (p[0], p[2], -p[1])]
    print("PROP", name, "from", g(v.min(0)), "to", g(v.max(0)), "tris", sum(len(p.vertices) - 2 for p in o.data.polygons))
    bpy.data.objects.remove(o)

find = lambda key: [o for n, o in parts.items() if n.startswith(key)]
wheels, steer, doors = find("TEKER"), find("ROL"), find("QAPI")
game = lambda p: [round(float(x), 3) for x in (p[0], p[2], -p[1])]
# The steering wheel comes with the stalks behind it, which don't turn: its rim is the biggest piece,
# and the boss with its two spokes the next.
bpy.ops.object.select_all(action="DESELECT")
steer[0].select_set(True); bpy.context.view_layer.objects.active = steer[0]
weld(steer[0]); parent, frame = steer[0].parent, steer[0].matrix_world.copy()
bpy.ops.object.mode_set(mode="EDIT"); bpy.ops.mesh.select_all(action="SELECT"); bpy.ops.mesh.separate(type="LOOSE"); bpy.ops.object.mode_set(mode="OBJECT")
bits = sorted([o for o in bpy.context.selected_objects if o.type == "MESH"], key=lambda o: -len(o.data.vertices))
rim, boss, stalks = bits[0], bits[1], bits[2:]
moving = {o.name for o in wheels + doors + [rim, boss]}
# The shell, its inside, and what's bolted into it.
shell = placed([o for o in parts.values() if o.name not in moving and o not in bits and not o.parent.name.startswith("SALON")])
fittings = placed([o for n, o in parts.items() if n.startswith("SALON")] + stalks)
doors_in = [placed([d]) for d in doors]
from mathutils.bvhtree import BVHTree
def tree_of(objs):
    v, f, at = [], [], 0
    for o in objs:
        v += [x.co.copy() for x in o.data.vertices]; f += [[at + i for i in p.vertices] for p in o.data.polygons]; at = len(v)
    return BVHTree.FromPolygons(v, f)
tree = tree_of([shell, fittings] + doors_in)
of = pieces(shell); at = np.array([f.center[:] for f in shell.data.polygons])
bench = next(of == p for p in np.unique(of) if (np.abs(at[of == p].max(0) - (0.9, 0.74, 1.47)) < 0.12).all() and (np.abs(at[of == p].min(0) - (-0.9, -0.04, 0.57)) < 0.12).all())
seen = seen_from_inside(shell, tree) & ~bench
print("CAB", bench.sum(), "of the bench,", seen.sum(), "round it")
outside, seat, walls = only(shell, ~seen & ~bench), only(shell, bench, True), only(shell, seen, True)
weld(fittings); rounder(seat, 1, 40)
def joined(objs):
    bpy.ops.object.select_all(action="DESELECT")
    for o in objs: o.select_set(True)
    bpy.context.view_layer.objects.active = objs[0]; bpy.ops.object.join(); return objs[0]
plain(outside); write("truck", outside)
for o, m in ((walls, METAL), (seat, SEAT), (fittings, TRIM)): material(o, m); fine(o); dress(o, tree)
write("truck_cab", joined([walls, seat, fittings]))
for o in wheels: print("WHEEL", o.parent.name, game(place @ o.matrix_world.translation))
# One wheel for all four, from the left at the back, where it stands straight: outside to +X.
left = next(o for o in wheels if o.parent.name.startswith("TEKER.002"))
at = place @ left.matrix_world.translation
side = 1 if at.x > 0 else -1
save("truck_wheel", [left], Matrix.Translation(at) @ (Matrix() if side > 0 else Matrix.Rotation(math.pi, 4, "Z")), 1, 45)
# The steering wheel's axis is the way its rim is thinnest.
there = lambda o: (np.c_[world(o), np.ones(len(o.data.vertices))] @ np.array(place).T)[:, :3]
v = there(rim); mid = v.mean(0); _, _, axes = np.linalg.svd(v - mid, full_matrices=False)
up = Vector(axes[2]); up = up if up.z > 0 else -up
x = Vector((1, 0, 0)); fwd = up.cross(x).normalized(); x = fwd.cross(up).normalized()
# It was left turned: straight ahead, the spokes hang evenly either side of the bottom.
b = there(boss) - mid; flat = np.c_[b @ np.array(x), b @ np.array(fwd)]
far = flat[np.linalg.norm(flat, axis=1) > 0.15]
tips = np.arctan2(far[:, 1], far[:, 0]); one = np.cos(tips - tips[0]) > 0.5
ends = [np.arctan2(np.sin(q).mean(), np.cos(q).mean()) for q in (tips[one], tips[~one])]
low = math.atan2(sum(math.sin(q) for q in ends), sum(math.cos(q) for q in ends))
turned = low + math.pi / 2
print("TURNED", round(math.degrees(turned), 1), "spokes at", [round(math.degrees(q)) for q in ends])
m = Matrix((x, fwd, up)).transposed().to_4x4() @ Matrix.Rotation(turned, 4, "Z"); m.translation = Vector(mid)
save("truck_steer", [rim, boss], m, 2, 60)
print("STEER", game(mid), "axis", game(up), "rim", round(float(np.linalg.norm(v - mid, axis=1).mean()), 3))
for d, o in zip(doors, doors_in):
    h = place @ d.matrix_world.translation
    print("DOOR", d.parent.name, game(h))
    seen = seen_from_inside(o, tree)
    out, ins = only(o, ~seen), only(o, seen, True)
    plain(out); material(ins, METAL); fine(ins); dress(ins, tree)
    o = joined([out, ins]); o.data.transform(Matrix.Translation(-h))
    write("truck_door_l" if h.x < 0 else "truck_door_r", o)
