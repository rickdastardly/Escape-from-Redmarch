"""Render the character view's picture of you and a picture layer for every piece of gear you
can wear or carry, so the inventory can show what's equipped (Blender 4.0, Eevee).

    DISPLAY=:99 blender -b --python tools/render_loadout.py -- assets/characters/soldier_05.glb \
        incoming/sketchfab /tmp/icons/src assets/icons/loadout [names...]

Set WORN=<file.glb> to also write what scavs wear in the game, each piece in the space of the bone it
rides on (tools/dress_soldiers.py should have been run on the soldier first).

The base is the Rocketbox soldier in plain combat uniform (no vest of his own), in his idle pose.
Each layer is the same size, from the same camera, with the body as a holdout: whatever the body
hides is cut out, so the game just stacks the layers over the base. Backpacks and rigs come from
the Sketchfab downloads (credits in assets/textures/CREDITS.md; r6_carrier is made by tools/make_carrier.py); the rifle from the game's AK
kit, the pistol, hatchet and pickaxe from Poly Haven.
"""
import bpy, sys, os, math
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from plain_gear import plain
from mathutils import Vector, Matrix, Euler

argv = sys.argv[sys.argv.index("--") + 1:]
CHAR, SKETCHFAB, PH, OUT = argv[:4]
ONLY = set(argv[4:])
W, H = 320, 680
YAW = math.radians(-36)

AK_CLASSIC = {"base/akm", "muzzle/slant", "grip/bakelite", "stock/wood", "handguard/wood", "dustcover/akm", "mag/steel"}


def reset_scene():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    s = bpy.context.scene
    s.render.engine = "BLENDER_EEVEE"
    s.eevee.taa_render_samples = 64
    s.eevee.use_gtao = True
    s.eevee.gtao_distance = 0.3
    s.eevee.use_soft_shadows = True
    s.render.film_transparent = True
    s.render.resolution_x, s.render.resolution_y = W, H
    s.render.image_settings.file_format = "PNG"
    s.render.image_settings.color_mode = "RGBA"
    s.view_settings.view_transform = "Standard"
    world = bpy.data.worlds.new("w")
    world.use_nodes = True
    world.node_tree.nodes["Background"].inputs[0].default_value = (0.4, 0.42, 0.45, 1)
    world.node_tree.nodes["Background"].inputs[1].default_value = 0.8
    s.world = world
    return s


def import_new(path):
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=path)
    new = [o for o in bpy.data.objects if o not in before]
    # The importer's bone-shape sphere is hidden; it must not count towards sizes.
    for o in list(new):
        if o.type == "MESH" and (o.name.startswith("Icosphere") or not o.visible_get()):
            bpy.data.objects.remove(o, do_unlink=True)
    return [o for o in bpy.data.objects if o not in before]


def bounds(objs):
    dg = bpy.context.evaluated_depsgraph_get()
    lo, hi = Vector((1e9,) * 3), Vector((-1e9,) * 3)
    for o in objs:
        if o.type != "MESH":
            continue
        ev = o.evaluated_get(dg)
        me = ev.to_mesh()
        for v in me.vertices:
            p = ev.matrix_world @ v.co
            lo = Vector(map(min, lo, p))
            hi = Vector(map(max, hi, p))
        ev.to_mesh_clear()
    return lo, hi


def group(objs):
    """Parent the top-level objects to an empty sitting at the middle of their bounds."""
    bpy.context.view_layer.update()
    lo, hi = bounds(objs)
    c = (lo + hi) / 2
    e = bpy.data.objects.new("gear", None)
    bpy.context.scene.collection.objects.link(e)
    e.location = c
    bpy.context.view_layer.update()
    for o in objs:
        if o.parent is None:
            o.parent = e
            o.matrix_parent_inverse = e.matrix_world.inverted()
    return e, hi - lo


# ---- the body --------------------------------------------------------------------------
s = reset_scene()
bpy.ops.import_scene.gltf(filepath=CHAR)
arm = next(o for o in s.objects if o.type == "ARMATURE")
act = next((a for a in bpy.data.actions if "idle_neutral" in a.name), None) or next(iter(bpy.data.actions))
body = [o for o in s.objects if o.type == "MESH" and o.parent == arm]
for o in s.objects:
    if o.type == "MESH" and o not in body:
        o.hide_render = True
arm.animation_data_create()
arm.animation_data.action = act
s.frame_set(int(act.frame_range[0]) + 10)
bpy.context.view_layer.update()
# Freeze that frame of the idle and swing the upper arms a little away from the body, the way
# you stand in a vest and pack, so worn gear has room at the sides instead of covering the arms.
pose = {pb.name: pb.matrix_basis.copy() for pb in arm.pose.bones}
arm.animation_data.action = None
for pb in arm.pose.bones:
    pb.matrix_basis = pose[pb.name]
bpy.context.view_layer.update()
ARMS_OUT = math.radians(float(os.environ.get("ARMS_OUT", "11")))
fwd_axis = (arm.matrix_world.inverted().to_3x3() @ Vector((0, 1, 0))).normalized()
for side, sign in (("L", -1), ("R", 1)):
    pb = arm.pose.bones["Bip01 %s UpperArm" % side]
    head = pb.head.copy()
    turn = Matrix.Translation(head) @ Matrix.Rotation(sign * ARMS_OUT, 4, fwd_axis) @ Matrix.Translation(-head)
    pb.matrix = turn @ pb.matrix
    bpy.context.view_layer.update()


def bone(name):
    return arm.matrix_world @ arm.pose.bones[name].head


NECK, SPINE2, PELVIS = bone("Bip01 Neck"), bone("Bip01 Spine2"), bone("Bip01 Pelvis")
R_THIGH = bone("Bip01 R Thigh")
HEAD = bone("Bip01 Head")
# Torso surfaces at chest height (arms excluded): the character faces -y.
dg = bpy.context.evaluated_depsgraph_get()
chest = []
for o in body:
    ev = o.evaluated_get(dg)
    me = ev.to_mesh()
    chest += [ev.matrix_world @ v.co for v in me.vertices]
    ev.to_mesh_clear()
lo_all = Vector((min(p.x for p in chest), min(p.y for p in chest), min(p.z for p in chest)))
hi_all = Vector((max(p.x for p in chest), max(p.y for p in chest), max(p.z for p in chest)))
band = [p for p in chest if 1.22 < p.z < 1.42 and abs(p.x) < 0.14]
BACK = max(p.y for p in band)
FRONT = min(p.y for p in band)
# Height of the top of the shoulders, where straps cross them.
SHOULDER_Z = max(p.z for p in chest if 0.1 < abs(p.x) < 0.16 and FRONT - 0.02 < p.y < BACK + 0.02 and p.z < NECK.z + 0.02)
print("TORSO back", round(BACK, 3), "front", round(FRONT, 3), "neck", tuple(round(x, 3) for x in NECK), "shoulder", round(SHOULDER_Z, 3))

centre = (lo_all + hi_all) * 0.5
height = hi_all.z - lo_all.z
cam_data = bpy.data.cameras.new("cam")
cam_data.type = "ORTHO"
cam_data.ortho_scale = height * 1.1
cam = bpy.data.objects.new("cam", cam_data)
s.collection.objects.link(cam)
d = Vector((math.sin(YAW), -math.cos(YAW), 0.0))
cam.location = centre + Vector((0, 0, 0.02)) + d * 6.0
cam.rotation_euler = (math.radians(90), 0, YAW)
s.camera = cam


def light(name, energy, direction, size, color):
    ld = bpy.data.lights.new(name, "SUN")
    ld.energy = energy
    ld.angle = math.radians(size)
    ld.color = color
    lo_ = bpy.data.objects.new(name, ld)
    s.collection.objects.link(lo_)
    lo_.rotation_euler = Vector(direction).normalized().to_track_quat("-Z", "Y").to_euler()


light("key", 3.0, (-0.6, 0.9, -0.7), 8, (1.0, 0.97, 0.92))
light("rim", 2.2, (0.8, -0.9, -0.3), 10, (0.85, 0.9, 1.0))
light("fill", 0.7, (0.9, 0.6, -0.2), 20, (1, 1, 1))
os.makedirs(OUT, exist_ok=True)


def render(name):
    s.render.filepath = os.path.join(OUT, name + ".png")
    bpy.ops.render.render(write_still=True)
    print("LAYER", name)


if not ONLY or "base" in ONLY:
    render("base")


def drop_pieces(o, gone):
    """Delete the loose pieces of a mesh that `gone(vertices, lowest z, highest z)` picks out."""
    import bmesh
    bm = bmesh.new()
    bm.from_mesh(o.data)
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=max(o.dimensions) * 1e-5)
    seen, out = set(), []
    for v in bm.verts:
        if v in seen:
            continue
        seen.add(v)
        stack, piece = [v], []
        while stack:
            x = stack.pop()
            piece.append(x)
            for ed in x.link_edges:
                y = ed.other_vert(x)
                if y not in seen:
                    seen.add(y)
                    stack.append(y)
        zs = [(o.matrix_world @ p.co).z for p in piece]
        if gone(len(piece), min(zs), max(zs)):
            out += piece
    bmesh.ops.delete(bm, geom=out, context="VERTS")
    bm.to_mesh(o.data)
    bm.free()


def take_off_cap():
    """His cap is a loose piece sitting on a whole head."""
    for o in body:
        drop_pieces(o, lambda n, lo, hi: 120 < n < 400 and lo > 1.6)


# Helmets go on a bare head; the game shows `basebare` under them.
take_off_cap()
if not ONLY or "base" in ONLY:
    render("basebare")
for o in body:
    o.is_holdout = True


# ---- gear placement -------------------------------------------------------------------
def wear_back(objs, height, top, gap=0.012, turn=math.pi):
    """A backpack: turned so its straps face the body, `height` tall, top at `top`."""
    e, size = group(objs)
    e.rotation_euler = (0, 0, turn)
    k = height / size.z
    e.scale = (k, k, k)
    bpy.context.view_layer.update()
    lo, hi = bounds(objs)
    e.location += Vector((-(lo.x + hi.x) / 2, BACK + gap - lo.y, top - hi.z))


def cut_above(objs, z):
    """Delete the parts of the meshes above world height `z` (a high collar that stands up
    round the neck looks like a hoop from the side)."""
    import bmesh
    bpy.context.view_layer.update()
    for o in objs:
        if o.type != "MESH":
            continue
        mw = o.matrix_world
        bm = bmesh.new()
        bm.from_mesh(o.data)
        gone = [v for v in bm.verts if (mw @ v.co).z > z]
        bmesh.ops.delete(bm, geom=gone, context="VERTS")
        bm.to_mesh(o.data)
        bm.free()


_BVH = None


def body_bvh():
    """The posed body as a BVH tree, for laying straps onto it."""
    global _BVH
    if _BVH is None:
        from mathutils.bvhtree import BVHTree
        dg = bpy.context.evaluated_depsgraph_get()
        verts, polys = [], []
        for o in body:
            ev = o.evaluated_get(dg)
            me = ev.to_mesh()
            base = len(verts)
            verts += [ev.matrix_world @ v.co for v in me.vertices]
            polys += [tuple(base + i for i in p.vertices) for p in me.polygons]
            ev.to_mesh_clear()
        _BVH = BVHTree.FromPolygons(verts, polys)
    return _BVH


def strap_onto_shoulders(objs, from_z, gap=0.006, ramp=0.07):
    """Lay the top of a vest (its shoulder straps) onto the body: each strap column drops or
    lifts so its underside rests `gap` above the shoulder under it, blending in over `ramp`
    below `from_z`. Columns move as one, so the straps keep their thickness."""
    from mathutils.kdtree import KDTree
    bvh = body_bvh()
    bpy.context.view_layer.update()
    for o in objs:
        if o.type != "MESH":
            continue
        mw = o.matrix_world
        inv = mw.inverted()
        pts = [mw @ v.co for v in o.data.vertices]
        idx = [i for i, p in enumerate(pts) if p.z > from_z - ramp]
        if not idx:
            continue
        kd = KDTree(len(idx))
        for i in idx:
            kd.insert(Vector((pts[i].x, pts[i].y, 0.0)), i)
        kd.balance()
        moved = {}
        for i in idx:
            p = pts[i]
            # The lowest point of this strap column: its underside.
            near = kd.find_range(Vector((p.x, p.y, 0.0)), 0.012)
            low = min(pts[j].z for _, j, _ in near)
            hit, _, _, _ = bvh.ray_cast(Vector((p.x, p.y, p.z + 0.04)), Vector((0, 0, -1)), 0.2)
            if hit is None:
                continue
            dz = max(-0.08, min(0.08, hit.z + gap - low))
            w = max(0.0, min(1.0, (p.z - (from_z - ramp)) / ramp))
            moved[i] = p + Vector((0, 0, dz * w))
        for i, q in moved.items():
            o.data.vertices[i].co = inv @ q
        o.data.update()


def push_out_of_body(objs, gap=0.004):
    """Anything of the gear that ended up inside the body is pushed out to its surface."""
    for o in objs:
        if o.type != "MESH":
            continue
        m = o.modifiers.new("out", "SHRINKWRAP")
        m.target = body[0]
        m.wrap_method = "NEAREST_SURFACEPOINT"
        m.wrap_mode = "OUTSIDE"
        m.offset = gap


def close_front_window(objs, half_width=0.13):
    """Some carriers have a big window in the front panel under the collar, which shows the
    shirt through it like a hoop. Stretch the panel below the window up to meet the collar,
    fading out towards the shoulder straps, so the collar rings the neck."""
    bpy.context.view_layer.update()
    mid_y = (FRONT + BACK) / 2
    pts = [(o, i, o.matrix_world @ v.co) for o in objs if o.type == "MESH" for i, v in enumerate(o.data.vertices)]
    zs = sorted(p.z for _, _, p in pts if p.y < mid_y - 0.04 and abs(p.x) < 0.03)
    if len(zs) < 2:
        return
    # The window is the biggest vertical gap down the middle of the front.
    lo, hi = max(zip(zs, zs[1:]), key=lambda ab: ab[1] - ab[0])
    print("WINDOW", round(lo, 3), round(hi, 3))
    if hi - lo < 0.04:
        return
    base = lo - 0.16
    k = (hi - 0.01 - base) / (lo - base)
    for o, i, p in pts:
        if p.y >= mid_y or p.z <= base or p.z > lo + 0.005:
            continue
        w = max(0.0, 1.0 - abs(p.x) / half_width)
        w = w * w * (3 - 2 * w)
        z = base + (p.z - base) * (1 + (k - 1) * w)
        o.data.vertices[i].co = o.matrix_world.inverted() @ Vector((p.x, p.y, z))
    for o in objs:
        if o.type == "MESH":
            o.data.update()


def wear_chest(objs, width, top, depth_pad=0.035, fwd=0.0, cut=None, close_window=False):
    """A vest or rig: `width` across, top at `top`, deep enough to wrap the torso, then `fwd`
    further forward (for vests whose pouches stick out well past the front panel)."""
    e, size = group(objs)
    k = width / size.x
    torso = (BACK - FRONT) + 2 * depth_pad
    ky = max(k, torso / size.y)
    e.scale = (k, ky, k)
    bpy.context.view_layer.update()
    lo, hi = bounds(objs)
    e.location += Vector((-(lo.x + hi.x) / 2, (FRONT + BACK) / 2 - (lo.y + hi.y) / 2 - fwd, top - hi.z))
    if cut is not None:
        cut_above(objs, cut)
    if close_window:
        close_front_window(objs)
    # Shoulder straps go over the shoulders, and nothing sinks into the chest.
    strap_onto_shoulders(objs, SHOULDER_Z - 0.02)
    push_out_of_body(objs)


def cut_below(objs, z):
    import bmesh
    bpy.context.view_layer.update()
    for o in objs:
        if o.type == "MESH":
            bm = bmesh.new()
            bm.from_mesh(o.data)
            bmesh.ops.delete(bm, geom=[v for v in bm.verts if (o.matrix_world @ v.co).z < z], context="VERTS")
            bm.to_mesh(o.data)
            bm.free()


def place(objs, length, rot, at, axis="y"):
    """A long item: scale so its longest extent is `length`, turn by `rot` (XYZ euler, after
    lining its long axis up with z), and put its middle at `at`."""
    e, size = group(objs)
    k = length / max(size)
    e.scale = (k, k, k)
    align = {"x": Euler((0, math.radians(90), 0)), "y": Euler((math.radians(90), 0, 0)), "z": Euler((0, 0, 0))}[axis]
    m = Euler(rot).to_matrix() @ align.to_matrix()
    e.rotation_euler = m.to_euler()
    bpy.context.view_layer.update()
    lo, hi = bounds(objs)
    e.location += at - (lo + hi) / 2


def sketchfab(name, drop=()):
    objs = import_new(os.path.join(SKETCHFAB, name, "model.glb"))
    plain(name, objs)
    keep = [o for o in objs if not (o.type == "MESH" and o.name in drop)]
    for o in objs:
        if o not in keep:
            bpy.data.objects.remove(o, do_unlink=True)
    return keep


def scene(name, drop=()):
    """A download left as it came: scene.gltf with its textures beside it."""
    objs = import_new(os.path.join(SKETCHFAB, name, "scene.gltf"))
    for o in [o for o in objs if o.type == "MESH" and o.name in drop]:
        objs.remove(o)
        bpy.data.objects.remove(o, do_unlink=True)
    return objs


def wear_helmet(objs, width, faces, top, fwd, tilt=0.0, cut=None, straps=None):
    """A helmet: `width` across the ears, its crown at `top`, its middle `fwd` in front of the head
    joint. `faces` is the way its front points in the file, in degrees from -y."""
    for m in {m for o in objs if o.type == "MESH" for m in o.data.materials if m}:
        # Solid all through: see-through parts would be drawn in the wrong order.
        m.use_backface_culling = False
        m.blend_method = "OPAQUE"
        for n in m.node_tree.nodes:
            if n.type == "BSDF_PRINCIPLED":
                for link in list(n.inputs["Alpha"].links):
                    m.node_tree.links.remove(link)
                n.inputs["Alpha"].default_value = 1.0
    if straps is not None:
        # Chin straps are shaped for a different head: they'd go through his face.
        lo, hi = bounds(objs)
        for o in [o for o in objs if o.type == "MESH"]:
            drop_pieces(o, lambda n, _, top: n > 25 and top < lo.z + (hi.z - lo.z) * straps)
    if cut is not None:
        lo, hi = bounds(objs)
        cut_below(objs, lo.z + (hi.z - lo.z) * cut)
    e, _ = group(objs)
    e.rotation_euler = (math.radians(tilt), 0, math.radians(-faces))
    bpy.context.view_layer.update()
    lo, hi = bounds(objs)
    k = width / (hi.x - lo.x)
    e.scale = (k, k, k)
    bpy.context.view_layer.update()
    lo, hi = bounds(objs)
    e.location += Vector((HEAD.x - (lo.x + hi.x) / 2, HEAD.y - fwd - (lo.y + hi.y) / 2, top - hi.z))


def ak():
    objs = import_new(os.path.join(PH, "ak_kit.glb"))
    for o in list(objs):
        if o.type == "MESH":
            top = o
            while top.parent:
                top = top.parent
            names = {o.name.split(".")[0], top.name.split(".")[0], (o.parent.name.split(".")[0] if o.parent else "")}
            if not names & AK_CLASSIC:
                objs.remove(o)
                bpy.data.objects.remove(o, do_unlink=True)
    return objs


def polyhaven(name, keep=lambda n: True):
    objs = import_new(os.path.join(PH, name, "model.gltf"))
    for o in list(objs):
        if o.type == "MESH" and not keep(o.name):
            objs.remove(o)
            bpy.data.objects.remove(o, do_unlink=True)
    return objs


def holster_box(at, size, rot):
    me = bpy.data.meshes.new("holster")
    o = bpy.data.objects.new("holster", me)
    s.collection.objects.link(o)
    import bmesh
    bm = bmesh.new()
    bmesh.ops.create_cube(bm, size=1.0)
    bmesh.ops.bevel(bm, geom=bm.edges[:], offset=0.12, segments=3, affect="EDGES")
    bm.to_mesh(me)
    bm.free()
    for p in me.polygons:
        p.use_smooth = True
    o.scale = size
    o.rotation_euler = rot
    o.location = at
    m = bpy.data.materials.new("leather")
    m.use_nodes = True
    b = m.node_tree.nodes["Principled BSDF"]
    b.inputs["Base Color"].default_value = (0.045, 0.042, 0.038, 1)
    b.inputs["Roughness"].default_value = 0.55
    me.materials.append(m)
    return o


GEAR = {
    # Backpacks: height and where the top sits (shoulders are at about NECK.z - 0.06).
    "hikingpack": lambda: wear_back(sketchfab("b1_soviet_pack"), 0.52, NECK.z - 0.08),
    "assaultpack": lambda: wear_back(sketchfab("b4_military_pack"), 0.52, NECK.z - 0.04),
    "raidpack": lambda: wear_back(sketchfab("b6_explorer_pack"), 0.6, NECK.z - 0.02),
    "fieldrucksack": lambda: wear_back(sketchfab("b3_italian_pack", ("Object_64", "Object_79")), 0.74, NECK.z + 0.08),
    # A duffel rides across the lower back.
    "duffelbag": lambda: wear_back(sketchfab("b5_duffel"), 0.34, SPINE2.z + 0.02, turn=0.0),
    # Rigs: width across the chest, top at the shoulders.
    "chestrig": lambda: wear_chest(sketchfab("r4_chest_rig"), 0.47, NECK.z + 0.0),
    "steelhelmet": lambda: wear_helmet(scene("h1_steel_helmet", ("Object_3", "Object_4")), 0.25, 90, HEAD.z + 0.264, 0.024, 3),
    "compositehelmet": lambda: wear_helmet(scene("h2_composite_helmet"), 0.243, 0, HEAD.z + 0.254, 0.018, cut=0.42),
    "assaulthelmet": lambda: wear_helmet(scene("h3_assault_helmet"), 0.262, 180, HEAD.z + 0.283, 0.045, straps=0.27),
    "tacticalvest": lambda: wear_chest(sketchfab("r2_tactical_vest"), 0.5, NECK.z + 0.03),
    # This one has a tall padded collar; cut it off at the shoulders.
    "platecarrier": lambda: platecarrier(),
    "armorcarrier": lambda: wear_chest(sketchfab("r6_carrier"), float(os.environ.get("AC_W", "0.49")), NECK.z + float(os.environ.get("AC_TOP", "0.02")), 0.03, float(os.environ.get("AC_FWD", "0.0"))),
    # Rifles slung across the back: primary muzzle-up over the right shoulder, secondary over
    # the left, a little further out.
    "primary": lambda: place(ak(), 0.9, (0, math.radians(-28), 0), Vector((-0.03, BACK + 0.05, SPINE2.z - 0.02))),
    "secondary": lambda: place(ak(), 0.9, (0, math.radians(36), 0), Vector((0.06, BACK + 0.085, SPINE2.z - 0.02))),
    # Sidearm in a thigh holster on the right leg, muzzle down.
    "sidearm": lambda: sidearm(),
    # Hatchet tucked in the belt on the right hip, head up.
    "hatchet": lambda: place(polyhaven("hatchet"), 0.39, (0, math.radians(-24), math.radians(90)), Vector((-0.24, 0.07, PELVIS.z - 0.02)), axis="z"),
    # Pickaxe strapped head-down on the back; the end of the handle shows over the left shoulder.
    "pickaxe": lambda: place(polyhaven("picke_dirty_01"), 0.78, (0, math.radians(180 + 30), 0), Vector((0.08, BACK + 0.04, SPINE2.z - 0.06)), axis="z"),
}


def platecarrier():
    # 00amza's plate carrier (one of the vests in the pack): padded shoulder straps and a
    # collar that rings the neck. The pack has several vests side by side; keep this one.
    objs = sketchfab("r5_vest_pack")
    for o in list(objs):
        if o.type == "MESH" and not o.name.startswith("Vest_Vest_0"):
            objs.remove(o)
            bpy.data.objects.remove(o, do_unlink=True)
    wear_chest(objs, float(os.environ.get("PC_W", "0.43")), NECK.z + float(os.environ.get("PC_TOP", "0.03")), 0.03, float(os.environ.get("PC_FWD", "0.0")))


def sidearm():
    objs = polyhaven("service_pistol", lambda n: n.endswith("_a") or n.endswith("magazine_loaded"))
    for o in objs:
        if o.name.endswith("magazine_loaded"):
            o.location.x += 0.1
    # Muzzle down, grip towards the back, on the outside of the right thigh.
    at = Vector((R_THIGH.x - 0.125, R_THIGH.y + 0.01, PELVIS.z - 0.22))
    place(objs, 0.21, (0, 0, math.radians(90)), at, axis="x")
    # A leather holster over the slide and barrel, and a strap round the thigh.
    holster_box(at + Vector((0.0, -0.015, -0.035)), (0.045, 0.06, 0.155), (0, 0, 0))
    holster_box(Vector((R_THIGH.x - 0.02, R_THIGH.y, at.z - 0.04)), (0.2, 0.19, 0.035), (0, 0, 0))


# What scavs wear in the game: the bone each piece rides on, and how many triangles it keeps.
WORN = os.environ.get("WORN")
RIDES = {"steelhelmet": ("Head", 3000), "compositehelmet": ("Head", 4500), "assaulthelmet": ("Head", 4200), "tacticalvest": ("Spine2", 6000), "platecarrier": ("Spine2", 6000), "armorcarrier": ("Spine2", 8000), "hikingpack": ("Spine2", 4000), "assaultpack": ("Spine2", 5000)}
THICKER = {"armorcarrier": 0.02, "platecarrier": 0.012, "tacticalvest": 0.012, "hikingpack": 0.02, "assaultpack": 0.02}
worn_objs = []


def bone_space(name):
    """World to the space of a joint as the game sees it. Blender turns bones its own way, so the
    joint is worked out from the file's own bind matrix and how far the bone has moved since."""
    import json, struct
    import numpy as np
    raw = open(CHAR, "rb").read()
    n = struct.unpack("<I", raw[12:16])[0]
    g = json.loads(raw[20:20 + n])
    sk = g["skins"][0]
    i = [g["nodes"][j]["name"] for j in sk["joints"]].index(name)
    a = g["accessors"][sk["inverseBindMatrices"]]
    v = g["bufferViews"][a["bufferView"]]
    ibm = np.frombuffer(raw[28 + n:], np.float32, 16, v.get("byteOffset", 0) + a.get("byteOffset", 0) + i * 64).reshape(4, 4).T
    up = Matrix(((1, 0, 0, 0), (0, 0, -1, 0), (0, 1, 0, 0), (0, 0, 0, 1)))
    rest = up @ Matrix(ibm.tolist()).inverted()
    mw = arm.matrix_world
    moved = (mw @ arm.pose.bones[name].matrix) @ (mw @ arm.data.bones[name].matrix_local).inverted()
    # Out again as the exporter will turn it: y up.
    return up @ (moved @ rest).inverted()


def keep_worn(name, new):
    rides, tris = RIDES[name]
    m = bone_space("Bip01 " + rides)
    dg = bpy.context.evaluated_depsgraph_get()
    meshes = []
    for o in [o for o in new if o.type == "MESH"]:
        ev = o.evaluated_get(dg)
        me = bpy.data.meshes.new_from_object(ev)
        me.transform(ev.matrix_world)
        if name in THICKER:
            # Some of them wear a heavy coat, and the picture doesn't show the back: let it out.
            mid = (FRONT + BACK) / 2
            for v in me.vertices:
                u = max(0.0, min(1.0, (v.co.y - mid) / (BACK - mid)))
                v.co.y += THICKER[name] * u * u * (3 - 2 * u)
        c = bpy.data.objects.new(name, me)
        s.collection.objects.link(c)
        meshes.append(c)
    bpy.ops.object.select_all(action="DESELECT")
    for c in meshes:
        c.select_set(True)
    bpy.context.view_layer.objects.active = meshes[0]
    if len(meshes) > 1:
        bpy.ops.object.join()
    c = bpy.context.view_layer.objects.active
    n = sum(len(p.vertices) - 2 for p in c.data.polygons)
    if n > tris:
        d = c.modifiers.new("less", "DECIMATE")
        d.ratio = tris / n
        bpy.ops.object.modifier_apply(modifier="less")
    c.data.transform(m)
    c.name = c.data.name = name
    c.hide_render = True
    c.animation_data_clear()
    worn_objs.append(c)
    print("WORN", name, n, "->", len(c.data.polygons), [round(x, 1) for x in c.dimensions])


for name, make in GEAR.items():
    if ONLY and name not in ONLY:
        continue
    keep = set(bpy.data.objects)
    make()
    render(name)
    if WORN and name in RIDES:
        keep_worn(name, [o for o in bpy.data.objects if o not in keep])
    for o in list(bpy.data.objects):
        if o not in keep and o not in worn_objs:
            bpy.data.objects.remove(o, do_unlink=True)

if WORN and worn_objs:
    for im in bpy.data.images:
        if im.size[0] > 1024:
            im.scale(1024, 1024)
    bpy.ops.object.select_all(action="DESELECT")
    for o in worn_objs:
        o.select_set(True)
    bpy.ops.export_scene.gltf(filepath=WORN, use_selection=True, export_format="GLB", export_image_format="JPEG", export_jpeg_quality=88, export_yup=True, export_animations=False, export_skins=False)
    print("WROTE", WORN, os.path.getsize(WORN))
