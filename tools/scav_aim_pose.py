"""Add rifle-aiming clips ("aim" standing, "aim_crouch") to a Rocketbox soldier GLB.

blender -b -P tools/scav_aim_pose.py -- <soldier.glb> <out.glb>

Rocketbox has no weapon animations, so this builds static shouldered-rifle poses: the torso is
bladed 30 degrees (left shoulder forward), the head turned back to face the target, and both
arms solved with two-bone IK onto the AKM kit's pistol grip and handguard, placed with the rear
sight just in front of the face. It prints the rear sight notch's offset from the head bone,
which src/ai.rs uses to put the gun in the scav's hands (AIM_NOTCH_FROM_HEAD).
"""
import bpy, math, sys
from mathutils import Matrix, Vector

argv = sys.argv[sys.argv.index("--") + 1:]
SRC, OUT = argv[0], argv[1]
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=SRC)
arm = [o for o in bpy.data.objects if o.type == 'ARMATURE'][0]
actions = {a.name: a for a in bpy.data.actions}
# The importer leaves every clip on an NLA track, which would override the action we evaluate.
if arm.animation_data:
    for t in list(arm.animation_data.nla_tracks):
        arm.animation_data.nla_tracks.remove(t)
print("ACTIONS", list(actions))

def pick(name):
    for k, a in actions.items():
        if name in k.lower():
            return a
    raise SystemExit(f"no {name} action in {list(actions)}")

def wm(name): return arm.matrix_world @ arm.pose.bones[name].matrix
def set_wm(name, M):
    arm.pose.bones[name].matrix = arm.matrix_world.inverted() @ M
    bpy.context.view_layer.update()
def rot_about_head(name, R3):
    M = wm(name); h = M.to_translation()
    set_wm(name, Matrix.Translation(h) @ R3.to_4x4() @ Matrix.Translation(-h) @ M)
def frame(a, b):
    a = a.normalized(); b = (b - a * a.dot(b)).normalized()
    return Matrix((a, b, a.cross(b))).transposed()

# Kit space (x right, y up, z back, origin at the rear sight notch) to character space
# (the soldier faces -Y, Z up, its right is -X), given the notch's position.
def kit(p, notch): return Vector((-p[0], p[2], p[1])) + notch

GRIP = (0.0, -0.117, 0.128)
GUARD = (0.0, -0.072, -0.171)
FWD = Vector((0, -1, 0))

def two_bone(side, palm_pt, fd, across, curl, thumb):
    S = side
    up, fo, ha = f"Bip01 {S} UpperArm", f"Bip01 {S} Forearm", f"Bip01 {S} Hand"
    fd = fd.normalized(); across = (across - fd * fd.dot(across)).normalized()
    palm = across.cross(fd) if S == "R" else fd.cross(across)
    wrist = palm_pt - fd * 0.045
    s, e, w = wm(up).to_translation(), wm(fo).to_translation(), wm(ha).to_translation()
    a, b = (e - s).length, (w - e).length
    t = wrist - s; d = min(t.length, a + b - 1e-4); n = t.normalized()
    out = Vector((-1 if S == "R" else 1, 0, 0))
    pole = (Vector((0, 0, -1)) + out * 0.8).normalized()
    A = math.acos(max(-1, min(1, (a * a + d * d - b * b) / (2 * a * d))))
    pp = (pole - n * n.dot(pole)).normalized()
    e_new = s + n * (a * math.cos(A)) + pp * (a * math.sin(A))
    def seg(name, p0, p1_old, p1_new, bend_old, bend_new):
        rot_about_head(name, frame(p1_new - p0, bend_new) @ frame(p1_old - p0, bend_old).inverted())
    seg(up, s, e, e_new, (w - e), (wrist - e_new))
    e2, w2 = wm(fo).to_translation(), wm(ha).to_translation()
    seg(fo, e2, w2, wrist, -(e2 - s), -(e2 - s))
    hd = wm(ha).to_translation()
    f_rest = wm(f"Bip01 {S} Finger2").to_translation() - hd
    x_rest = wm(f"Bip01 {S} Finger1").to_translation() - wm(f"Bip01 {S} Finger4").to_translation()
    rot_about_head(ha, frame(fd, across) @ frame(f_rest, x_rest).inverted())
    axis = fd.cross(palm).normalized()
    for f in range(1, 5):
        for k, ang in enumerate(curl):
            rot_about_head(f"Bip01 {S} Finger{f}{'' if k == 0 else k}", Matrix.Rotation(math.radians(ang), 3, axis))
    for k, ang in enumerate(thumb):
        rot_about_head(f"Bip01 {S} Finger0{'' if k == 0 else k}", Matrix.Rotation(math.radians(ang), 3, axis.lerp(fd, 0.5).normalized()))
    got = wm(ha).to_translation()
    print("IK", S, "miss", round((got - wrist).length, 3))

def build(name, base, blade):
    arm.animation_data_create()
    arm.animation_data.action = base
    bpy.context.scene.frame_set(int(base.frame_range[0]))
    bpy.context.view_layer.update()
    # Freeze the base pose, then edit it.
    mats = {pb.name: pb.matrix.copy() for pb in arm.pose.bones}
    arm.animation_data.action = None
    for pb in arm.pose.bones:
        pb.matrix_basis = Matrix.Identity(4)
    bpy.context.view_layer.update()
    for pb in arm.pose.bones:  # parents first (bones are listed in hierarchy order)
        pb.matrix = mats[pb.name]
        bpy.context.view_layer.update()
    # Blade the torso, keep the head on target.
    rot_about_head("Bip01 Spine1", Matrix.Rotation(math.radians(-blade), 3, 'Z'))
    rot_about_head("Bip01 Neck", Matrix.Rotation(math.radians(blade * 0.85), 3, 'Z'))
    head = wm("Bip01 Head").to_translation()
    notch = head + Vector((-0.05, -0.30, 0.01))
    # Right hand on the pistol grip: fingers forward-down round the grip, index on top.
    two_bone("R", kit((0.03, -0.112, 0.135), notch), Vector((0, -0.80, -0.60)), Vector((0, -0.60, 0.80)), (70, 80, 50), (10, 25, 20))
    # Left hand under the handguard, palm up, fingers wrapping the right side.
    two_bone("L", kit((-0.008, -0.10, -0.15), notch), Vector((-0.72, -0.68, 0.15)), Vector((0.68, -0.73, 0.05)), (55, 70, 45), (-10, 15, 10))
    act = bpy.data.actions.new(name)
    arm.animation_data.action = act
    for pb in arm.pose.bones:
        for f in (1, 2):
            pb.keyframe_insert("location", frame=f, group=pb.name)
            pb.keyframe_insert("rotation_quaternion", frame=f, group=pb.name)
            pb.keyframe_insert("scale", frame=f, group=pb.name)
    # Offset of the notch from the head bone, in the soldier's glTF frame (faces +Z, Y up).
    d = notch - head
    print("NOTCH_FROM_HEAD", name, [round(v, 4) for v in (d.x, d.z, -d.y)])
    arm.animation_data.action = None
    for pb in arm.pose.bones:
        pb.matrix_basis = Matrix.Identity(4)
    bpy.context.view_layer.update()
    return act

for pb in arm.pose.bones:
    pb.rotation_mode = 'QUATERNION'
aim = build("aim", pick("idle_neutral"), 30)
aim_c = build("aim_crouch", pick("crouch_idle"), 25)
# Keep every action as its own glTF animation.
arm.animation_data.action = None
def clip_name(a):
    # Original clips come back as "<clip>_Bip01"; export them under their original names.
    return a.name[:-len("_Bip01")] if a.name.endswith("_Bip01") else a.name
for a in bpy.data.actions:
    a.use_fake_user = True
    tr = arm.animation_data.nla_tracks.new(); tr.name = clip_name(a)
    tr.strips.new(a.name, int(a.frame_range[0]), a)
bpy.ops.export_scene.gltf(filepath=OUT, export_format='GLB', export_animation_mode='NLA_TRACKS', export_image_format='AUTO')
