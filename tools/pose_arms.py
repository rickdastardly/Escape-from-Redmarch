"""Pose the Rocketbox soldier's arms onto a gun and export first-person arms as a static GLB.

blender -b -P tools/pose_arms.py -- <pose> <out.glb> [preview.png]

All positions below are in the game's view-model space for that gun (metres, Y up, -Z forward):
the same space the gun meshes are built in by src/models.rs, so the exported arms can be
spawned with an identity transform under the gun's ViewModel entity.
"""
import bpy, math, sys
from mathutils import Matrix, Vector

argv = sys.argv[sys.argv.index("--") + 1:]
POSE, OUT = argv[0], argv[1]
PREVIEW = argv[2] if len(argv) > 2 else None
ROOT = "/home/user/holdout"

# glTF (Y up) <-> Blender (Z up).
C = Matrix(((1, 0, 0, 0), (0, 0, -1, 0), (0, 1, 0, 0), (0, 0, 0, 1)))
def g2b(v): return Vector((v[0], -v[2], v[1]))

def ak_place(butt_z):
    s = 0.163
    return (Matrix.Translation((0, -0.009, 0)) @ Matrix.Rotation(0.035, 4, 'X')
            @ Matrix.Translation((0, -0.86 * s, butt_z - 1.56 * s)) @ Matrix.Rotation(math.pi / 2, 4, 'Y')
            @ Matrix.Diagonal((s, s, s, 1)))

def pistol_place(muzzle_z):
    s = 0.104
    return Matrix.Translation((0, -0.75 * s, muzzle_z + 1.48 * s)) @ Matrix.Rotation(math.pi / 2, 4, 'Y') @ Matrix.Diagonal((s, s, s, 1))

def hip_cam(off, yaw=0.0):
    """Camera position in gun space, from the gun's hip pose offset (src/weapons.rs hip_pose)."""
    return Matrix.Rotation(-yaw, 3, 'Y') @ (-Vector(off))

# Per pose: camera (eye) position, body yaw (blade), and for each hand the palm centre,
# finger direction (wrist -> knuckles), "across" (pinky -> index) and finger curl in degrees
# per segment (three segments), plus thumb curl.
POSES = {
    # Modular AKM kit (assets/guns/ak_kit.glb), placed with its rear sight notch 7 cm in front of
    # the view-model origin (src/guns.rs AK_NOTCH_Z).
    "rifle": dict(
        gun=("guns/ak_kit.glb", Matrix.Translation((0, 0, 0.07)), "base/akm,muzzle/slant,dustcover/akm,handguard/wood,grip/bakelite,stock/wood,mag/steel"),
        eye=hip_cam((0.13, -0.11, -0.32), 0.04), yaw=-28,
        R=dict(palm=(0.03, -0.112, 0.205), fd=(0.0, -0.60, -0.80), across=(0.0, 0.80, -0.60), curl=(70, 80, 50), thumb=(10, 25, 20)),
        L=dict(palm=(-0.008, -0.1, -0.115), fd=(0.72, 0.15, -0.68), across=(-0.68, 0.05, -0.73), curl=(55, 70, 45), thumb=(-10, 15, 10)),
    ),
    "pistol": dict(
        gun=("models/guns/pistol.glb", pistol_place(-0.30)),
        eye=hip_cam((0.11, -0.10, -0.22)), yaw=-5,
        R=dict(palm=(0.027, -0.078, -0.14), fd=(-0.05, -0.3, -0.95), across=(0.0, 0.95, -0.3), curl=(70, 80, 50), thumb=(10, 15, 10)),
        L=dict(palm=(-0.03, -0.1, -0.13), fd=(0.35, -0.55, -0.75), across=(-0.2, 0.75, -0.6), curl=(60, 70, 45), thumb=(0, 10, 10)),
    ),
    "tool": dict(
        gun=None,
        eye=-((Matrix.Rotation(0.25, 3, 'X') @ Matrix.Rotation(0.25, 3, 'Y') @ Matrix.Rotation(-0.35, 3, 'Z')).transposed() @ Vector((0.22, -0.32, -0.42))), yaw=0,
        # Right fist round a vertical handle at the origin, as in the hatchet/pickaxe view models.
        R=dict(palm=(0.03, 0.0, 0.0), fd=(-0.2, 0.0, -1.0), across=(0.0, 1.0, 0.0), curl=(80, 85, 55), thumb=(30, 30, 30)),
        L=None,
    ),
}
P = POSES[POSE]

bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=f"{ROOT}/assets/characters/soldier_01.glb")
arm = [o for o in bpy.data.objects if o.type == 'ARMATURE'][0]
body = [o for o in bpy.data.objects if o.type == 'MESH' and o.parent == arm][0]
for o in list(bpy.data.objects):
    if o.type == 'MESH' and o is not body:
        bpy.data.objects.remove(o)
arm.animation_data_clear()
# Swap in Rocketbox's full 2048 px body textures (the scav GLB carries 1024 px copies), since
# first-person hands are seen close up. Sparse-clone github.com/microsoft/Microsoft-Rocketbox,
# path Assets/Avatars/Professions/Military_Male_01/Textures, and point ROCKETBOX_TEX at it.
import os
tex_dir = os.environ.get("ROCKETBOX_TEX", "/tmp/rbx/Assets/Avatars/Professions/Military_Male_01/Textures")
for mat in bpy.data.materials:
    if not mat.use_nodes: continue
    for node in mat.node_tree.nodes:
        if node.type != 'TEX_IMAGE' or node.image is None: continue
        for kind in ("body_color_acu", "body_normal"):
            p = f"{tex_dir}/sm002_{kind}.tga"
            if node.image.name.startswith(f"sm002_{kind}") and os.path.exists(p):
                cs = node.image.colorspace_settings.name
                new = bpy.data.images.load(p); new.colorspace_settings.name = cs
                new.name = f"sm002_{kind}_2k"
                node.image = new
                print("TEX", new.name, new.size[:])
for pb in arm.pose.bones:
    pb.matrix_basis = Matrix.Identity(4)
bpy.context.view_layer.update()

def head(name): return arm.matrix_world @ arm.data.bones[name].head_local
# Eye position in the rest pose (between the eyes, just in front of the head bone).
eye_rest = head("Bip01 Head") + Vector((0, -0.095, 0.075))
place = (Matrix.Translation(g2b(P["eye"])) @ Matrix.Rotation(math.pi + math.radians(P["yaw"]), 4, 'Z')
         @ Matrix.Translation(-eye_rest))
arm.matrix_world = place @ arm.matrix_world
bpy.context.view_layer.update()

def world_mat(name):
    return arm.matrix_world @ arm.pose.bones[name].matrix
def set_world(name, M):
    arm.pose.bones[name].matrix = arm.matrix_world.inverted() @ M
    bpy.context.view_layer.update()
def rotate_about_head(name, R3):
    M = world_mat(name)
    h = M.to_translation()
    set_world(name, Matrix.Translation(h) @ R3.to_4x4() @ Matrix.Translation(-h) @ M)
def frame(a, b):
    """Orthonormal basis with first axis a and second axis b (made perpendicular)."""
    a = a.normalized(); b = (b - a * a.dot(b)).normalized()
    return Matrix((a, b, a.cross(b))).transposed()

def pose_hand(side, H):
    S = "R" if side == "R" else "L"
    up, fo, ha = f"Bip01 {S} UpperArm", f"Bip01 {S} Forearm", f"Bip01 {S} Hand"
    fd, across = g2b(H["fd"]).normalized(), g2b(H["across"]).normalized()
    across = (across - fd * fd.dot(across)).normalized()
    palm = across.cross(fd) if side == "R" else fd.cross(across)
    wrist = g2b(H["palm"]) - fd * 0.045 - palm * 0.0
    s, e, w = world_mat(up).to_translation(), world_mat(fo).to_translation(), world_mat(ha).to_translation()
    a, b = (e - s).length, (w - e).length
    # Two-bone IK. The elbow points down and out.
    t = wrist - s
    d = min(t.length, a + b - 1e-4)
    t = t.normalized() * d
    out = Vector((1 if side == "R" else -1, 0, 0))
    out = (Matrix.Rotation(math.radians(P["yaw"]), 3, 'Z') @ out)
    pole = (Vector((0, 0, -1)) + out * 0.7).normalized()
    cosA = (a * a + d * d - b * b) / (2 * a * d)
    A = math.acos(max(-1, min(1, cosA)))
    n = t.normalized()
    pp = (pole - n * n.dot(pole)).normalized()
    e_new = s + n * (a * math.cos(A)) + pp * (a * math.sin(A))
    # Rotate the upper arm, then the forearm, with a frame built from the limb and the bend plane.
    rest_bend = Vector((0, -1, 0)) if True else None  # rest arms bend forward (character faces -Y before placement)
    rest_bend = arm.matrix_world.to_3x3().normalized() @ Matrix.Rotation(0, 3, 'Z') @ Vector((0, 0, 0)) if False else None
    fwd_char = (Matrix.Rotation(math.pi + math.radians(P["yaw"]), 3, 'Z') @ Vector((0, -1, 0)))
    def seg(name, p0, p1_old, p1_new, bend_new):
        R_old = frame(p1_old - p0, fwd_char)
        R_new = frame(p1_new - p0, bend_new)
        rotate_about_head(name, R_new @ R_old.inverted())
    seg(up, s, e, e_new, (wrist - e_new))
    e2, w2 = world_mat(fo).to_translation(), world_mat(ha).to_translation()
    seg(fo, e2, w2, wrist, -(e2 - s))
    # Hand: map rest (finger dir, across) onto the target.
    hd = world_mat(ha).to_translation()
    f_rest = (world_mat(f"Bip01 {S} Finger2").to_translation() - hd)
    x_rest = (world_mat(f"Bip01 {S} Finger1").to_translation() - world_mat(f"Bip01 {S} Finger4").to_translation())
    rotate_about_head(ha, frame(fd, across) @ frame(f_rest, x_rest).inverted())
    # Fingers curl about the knuckle line, towards the palm.
    axis = fd.cross(palm).normalized()
    for f in range(1, 5):
        for k, ang in enumerate(H["curl"]):
            name = f"Bip01 {S} Finger{f}" + ("" if k == 0 else str(f) + "" if False else ("" if k == 0 else f"{k}"))
            name = f"Bip01 {S} Finger{f}{'' if k == 0 else k}"
            spread = (f - 2.5) * 0.03
            rotate_about_head(name, Matrix.Rotation(math.radians(ang * (1 + spread)), 3, axis))
    for k, ang in enumerate(H["thumb"]):
        name = f"Bip01 {S} Finger0{'' if k == 0 else k}"
        rotate_about_head(name, Matrix.Rotation(math.radians(ang), 3, axis.lerp(fd, 0.5).normalized()))
    return palm

for side in ("R", "L"):
    if P[side]:
        pose_hand(side, P[side])
        S = side
        w = world_mat(f"Bip01 {S} Hand").to_translation(); k = world_mat(f"Bip01 {S} Finger2").to_translation()
        print("CHECK", side, "wrist game", [round(v, 3) for v in (w.x, w.z, -w.y)], "knuckle", [round(v, 3) for v in (k.x, k.z, -k.y)], "eye", [round(v,3) for v in P["eye"]])

# Keep only arm vertices (largest weight on an arm, hand or finger bone, of a posed side).
sides = [s for s in ("R", "L") if P[s]]
keep_groups = {i for i, g in enumerate(body.vertex_groups)
               if any(g.name.startswith(f"Bip01 {s} ") and any(k in g.name for k in ("UpperArm", "Forearm", "Hand", "Finger")) for s in sides)}
import bmesh
bm = bmesh.new(); bm.from_mesh(body.data)
dl = bm.verts.layers.deform.verify()
kill = []
for v in bm.verts:
    w = v[dl]
    if not w: kill.append(v); continue
    best = max(w.items(), key=lambda kv: kv[1])[0]
    if best not in keep_groups: kill.append(v)
bmesh.ops.delete(bm, geom=kill, context='VERTS')
bm.to_mesh(body.data); bm.free()
# Freeze the pose into the mesh.
bpy.context.view_layer.objects.active = body
for m in body.modifiers:
    if m.type == 'ARMATURE':
        bpy.ops.object.modifier_apply(modifier=m.name)
mw = body.matrix_world.copy()
body.parent = None
body.matrix_world = mw
bpy.ops.object.select_all(action='DESELECT')
body.select_set(True)
bpy.ops.object.transform_apply(location=True, rotation=True, scale=True)
body.vertex_groups.clear()
# One level of subdivision rounds off the low-poly knuckles and sleeves for close-up viewing.
sub = body.modifiers.new("sub", 'SUBSURF'); sub.levels = 1; sub.render_levels = 1
bpy.ops.object.modifier_apply(modifier=sub.name)
bpy.ops.object.shade_smooth()
bpy.data.objects.remove(arm)
for o in list(bpy.data.objects):
    if o.type == 'EMPTY': bpy.data.objects.remove(o)
# Drop now-unused material slots (head, helmet, equipment).
bpy.ops.object.mode_set(mode='OBJECT')
used = {p.material_index for p in body.data.polygons}
for i in reversed(range(len(body.material_slots))):
    if i not in used:
        body.active_material_index = i
        bpy.ops.object.material_slot_remove()
body.name = f"arms_{POSE}"
print("ARMS", POSE, len(body.data.vertices), "verts", [s.material.name for s in body.material_slots])
bpy.ops.export_scene.gltf(filepath=OUT, export_format='GLB', use_selection=True, export_image_format='JPEG', export_jpeg_quality=92, export_apply=True)

if PREVIEW:
    if P["gun"]:
        bpy.ops.import_scene.gltf(filepath=f"{ROOT}/assets/{P['gun'][0]}")
        M = C @ P["gun"][1] @ C.inverted()
        keep = set(P["gun"][2].split(",")) if len(P["gun"]) > 2 else None
        for o in list(bpy.data.objects):
            if o is body: continue
            if keep is not None and o.type == 'MESH' and o.name.split(".")[0] not in keep:
                bpy.data.objects.remove(o); continue
            if o.parent is None: o.matrix_world = M @ o.matrix_world
    sc = bpy.context.scene
    cam = bpy.data.objects.new("cam", bpy.data.cameras.new("cam"))
    sc.collection.objects.link(cam); sc.camera = cam
    cam.data.sensor_fit = 'VERTICAL'; cam.data.angle = math.radians(72); cam.data.clip_start = 0.01
    view = sys.argv[-1] if sys.argv[-1] in ("side", "front") else "eye"
    if view == "eye":
        cam.location = g2b(P["eye"]); cam.rotation_euler = (math.pi / 2, 0, 0)
    else:
        # Debug views: aim at the gun's middle from the right, or from below-front-right.
        tgt = g2b((0.0, -0.1, 0.0))
        cam.location = tgt + (Vector((0.45, 0.0, 0.0)) if view == "side" else Vector((0.3, 0.35, -0.15)))
        d = tgt - cam.location
        cam.rotation_euler = d.to_track_quat('-Z', 'Z').to_euler()
    sun = bpy.data.objects.new("sun", bpy.data.lights.new("sun", 'SUN'))
    sun.data.energy = 4; sun.rotation_euler = (0.7, 0.3, 0.4); sc.collection.objects.link(sun)
    w = bpy.data.worlds.new("w"); w.use_nodes = True
    w.node_tree.nodes["Background"].inputs[0].default_value = (0.35, 0.4, 0.45, 1); sc.world = w
    sc.render.engine = 'CYCLES'; sc.cycles.samples = 16; sc.cycles.use_denoising = False
    sc.render.resolution_x, sc.render.resolution_y = 960, 540
    sc.render.filepath = PREVIEW
    bpy.ops.render.render(write_still=True)
