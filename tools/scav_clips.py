"""Rifle-carrying versions of Rocketbox's idle, walk and run, and three ways of falling down
dead, for assets/characters/scav_clips.glb.

blender -b -P tools/scav_clips.py -- <soldier.glb> <out.glb> [preview dir [gun.glb]]

The legs and body keep their motion capture; on every frame both arms are solved with two-bone IK
onto a rifle held across the body, which hangs from the chest bone at a fixed offset. `CARRY` in
src/ai.rs has the same offsets and angles, so the gun is where the hands are. The file holds only
the skeleton and the clips (alphabetical: carry_idle, carry_run, carry_walk, die_back, die_front,
die_side); every body shares them.

The falls are keyed by hand: joint angles at a few moments, eased between, with the body moved so
its feet stay put and whatever is lowest rests on the ground.
"""
import bpy, math, sys
from mathutils import Matrix, Vector, Euler

argv = sys.argv[sys.argv.index("--") + 1:]
SRC, OUT = argv[0], argv[1]
SHOW = argv[2] if len(argv) > 2 else None
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=SRC)
arm = [o for o in bpy.data.objects if o.type == 'ARMATURE'][0]
actions = {a.name: a for a in bpy.data.actions}
if arm.animation_data:
    for t in list(arm.animation_data.nla_tracks):
        arm.animation_data.nla_tracks.remove(t)
print("ACTIONS", {k: tuple(a.frame_range) for k, a in actions.items()}, "fps", bpy.context.scene.render.fps)

# Per clip: where the grip is from the chest bone (metres right, up, back), and how the gun is
# turned: yaw to the left, then pitch (up is positive). KEEP IN STEP WITH ai.rs.
CARRY = {
    "carry_idle": ("idle", (0.12, -0.20, -0.24), 0.74, -0.50),
    "carry_walk": ("walk", (0.11, -0.18, -0.24), 0.74, -0.40),
    "carry_run": ("run", (0.13, -0.17, -0.25), 0.95, 0.35),
}
C = Matrix(((-1, 0, 0), (0, 0, 1), (0, 1, 0)))  # x right, y up, z back -> the soldier's space

def pick(name):
    best = [a for k, a in actions.items() if name in k.lower() and "aim" not in k.lower() and "crouch" not in k.lower()]
    print("pick", name, [a.name for a in best])
    return best[0]

def wm(name): return arm.matrix_world @ arm.pose.bones[name].matrix
def set_wm(name, M):
    arm.pose.bones[name].matrix = arm.matrix_world.inverted() @ M
    bpy.context.view_layer.update()
def turn(name, R3):
    M = wm(name); h = M.to_translation()
    set_wm(name, Matrix.Translation(h) @ R3.to_4x4() @ Matrix.Translation(-h) @ M)
def frame(a, b):
    a = a.normalized(); b = (b - a * a.dot(b)).normalized()
    return Matrix((a, b, a.cross(b))).transposed()

rest_fingers = {}
def arm_to(S, palm_pt, fd, across, curl, thumb, first):
    up, fo, ha = f"Bip01 {S} UpperArm", f"Bip01 {S} Forearm", f"Bip01 {S} Hand"
    fd = fd.normalized(); across = (across - fd * fd.dot(across)).normalized()
    palm = across.cross(fd) if S == "R" else fd.cross(across)
    wrist = palm_pt - fd * 0.045
    s, e, w = (wm(n).to_translation() for n in (up, fo, ha))
    a, b = (e - s).length, (w - e).length
    t = wrist - s; d = min(t.length, a + b - 1e-4); n = t.normalized()
    out = Vector((-1 if S == "R" else 1, 0, 0))
    pole = (Vector((0, 0.35, -1)) + out * 0.7).normalized()
    A = math.acos(max(-1, min(1, (a * a + d * d - b * b) / (2 * a * d))))
    pp = (pole - n * n.dot(pole)).normalized()
    e_new = s + n * (a * math.cos(A)) + pp * (a * math.sin(A))
    turn(up, frame(e_new - s, wrist - e_new) @ frame(e - s, w - e).inverted())
    e2, w2 = wm(fo).to_translation(), wm(ha).to_translation()
    turn(fo, frame(wrist - e2, -(e2 - s)) @ frame(w2 - e2, -(e2 - s)).inverted())
    hd = wm(ha).to_translation()
    f_rest = wm(f"Bip01 {S} Finger2").to_translation() - hd
    x_rest = wm(f"Bip01 {S} Finger1").to_translation() - wm(f"Bip01 {S} Finger4").to_translation()
    turn(ha, frame(fd, across) @ frame(f_rest, x_rest).inverted())
    names = [f"Bip01 {S} Finger{f}{'' if k == 0 else k}" for f in range(0, 5) for k in range(3)]
    if first:
        axis = fd.cross(palm).normalized()
        for f in range(1, 5):
            for k, ang in enumerate(curl):
                turn(f"Bip01 {S} Finger{f}{'' if k == 0 else k}", Matrix.Rotation(math.radians(ang), 3, axis))
        for k, ang in enumerate(thumb):
            turn(f"Bip01 {S} Finger0{'' if k == 0 else k}", Matrix.Rotation(math.radians(ang), 3, axis.lerp(fd, 0.5).normalized()))
        rest_fingers[S] = {n: arm.pose.bones[n].matrix_basis.copy() for n in names}
    else:
        for n in names:
            arm.pose.bones[n].matrix_basis = rest_fingers[S][n]
        bpy.context.view_layer.update()
    return (wm(ha).to_translation() - wrist).length

for pb in arm.pose.bones:
    pb.rotation_mode = 'QUATERNION'
guns = []
if SHOW and len(argv) > 3:
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=argv[3])
    guns = [o for o in bpy.data.objects if o not in before and o.parent is None]
    gun_rest = {o.name: o.matrix_world.copy() for o in guns}

def build(name):
    base_name, off, yaw, pitch = CARRY[name]
    base = pick(base_name)
    arm.animation_data_create()
    R = Matrix.Rotation(yaw, 3, 'Y') @ Matrix.Rotation(pitch, 3, 'X')
    turn_c = C @ R @ C.inverted()
    f0, f1 = int(base.frame_range[0]), int(round(base.frame_range[1]))
    act = bpy.data.actions.new(name)
    worst = 0
    for i, f in enumerate(range(f0, f1 + 1)):
        arm.animation_data.action = base
        bpy.context.scene.frame_set(f)
        bpy.context.view_layer.update()
        basis = {pb.name: pb.matrix_basis.copy() for pb in arm.pose.bones}
        arm.animation_data.action = None
        for pb in arm.pose.bones:
            pb.matrix_basis = basis[pb.name]
        bpy.context.view_layer.update()
        chest = wm("Bip01 Spine2").to_translation()
        grip = chest + C @ Vector(off)
        at = lambda p: grip + C @ (R @ Vector(p))
        d = lambda v: turn_c @ Vector(v)
        rest_fingers_first = i == 0
        # Right hand on the pistol grip, left hand palm up under the handguard.
        worst = max(worst, arm_to("R", at((0.03, 0.005, 0.007)), d((0, -0.80, -0.60)), d((0, -0.60, 0.80)), (70, 80, 50), (10, 25, 20), rest_fingers_first))
        worst = max(worst, arm_to("L", at((-0.008, 0.017, -0.25)), d((-0.72, -0.68, 0.15)), d((0.68, -0.73, 0.05)), (55, 70, 45), (-10, 15, 10), rest_fingers_first))
        if SHOW and i in (0, (f1 - f0) // 2):
            show(f"{name}_{i}", grip, C @ R)
        arm.animation_data.action = act
        for pb in arm.pose.bones:
            pb.keyframe_insert("location", frame=i + 1, group=pb.name)
            pb.keyframe_insert("rotation_quaternion", frame=i + 1, group=pb.name)
            pb.keyframe_insert("scale", frame=i + 1, group=pb.name)
        arm.animation_data.action = None
    print("BUILT", name, "from", base.name, f1 - f0 + 1, "frames, hands off by at most", round(worst, 3))

def show(tag, grip, M):
    sc = bpy.context.scene
    b_inv = Matrix(((1, 0, 0), (0, 0, 1), (0, -1, 0)))  # Blender's import axes back to gun space
    for o in guns:
        o.matrix_world = Matrix.Translation(grip) @ (M @ b_inv).to_4x4() @ gun_rest[o.name]
    if not sc.camera:
        cam = bpy.data.objects.new("cam", bpy.data.cameras.new("cam")); sc.collection.objects.link(cam); sc.camera = cam
        cam.data.lens = 48 if tag[0] == "c" else 26
        sc.render.engine = 'BLENDER_WORKBENCH'; sc.display.shading.light = 'STUDIO'; sc.display.shading.color_type = 'TEXTURE'
        sc.render.resolution_x, sc.render.resolution_y = 480, 640
    for k, p in enumerate([(-0.4, -3.4, 1.35), (-3.6, -1.6, 1.5), (2.4, -2.4, 1.5)]):
        sc.camera.location = p
        sc.camera.rotation_euler = (Vector((0, 0, 0.95 if tag[0] == "c" else 0.6)) - Vector(p)).to_track_quat('-Z', 'Y').to_euler()
        sc.render.filepath = f"{SHOW}/{tag}_{k}.png"
        bpy.ops.render.render(write_still=True)

def turn_body(name, axis, deg):
    """Turn a bone about one of the body's own axes: r (its right), f (forward), u (up)."""
    P = wm("Bip01 Pelvis").to_3x3() @ pelvis0.inverted()
    ax = P @ {"r": Vector((-1, 0, 0)), "f": Vector((0, -1, 0)), "u": Vector((0, 0, 1))}[axis]
    turn(name, Matrix.Rotation(math.radians(deg), 3, ax.normalized()))

# time: tilt back / to its right / twist of the whole body, then joints. Limbs: + swings forward,
# knees bend with -, torso leans back with +.
def pose(tilt=0, side=0, twist=0, spine=0, head=0, look=0, thigh=(0, 0), knee=(0, 0), splay=(0, 0), out=(0, 0), swing=(0, 0), elbow=(0, 0)):
    return dict(tilt=tilt, side=side, twist=twist, spine=spine, head=head, look=look, thigh=thigh, knee=knee, splay=splay, out=out, swing=swing, elbow=elbow)
STAND = pose()
FALLS = {
    "die_back": [
        (0.0, STAND),
        (0.22, pose(tilt=8, twist=12, spine=10, head=-22, thigh=(24, 10), knee=(-34, -22), out=(26, 34), swing=(18, 8), elbow=(38, 26))),
        (0.55, pose(tilt=46, twist=18, spine=-14, head=-26, thigh=(62, 44), knee=(-88, -62), out=(48, 58), swing=(26, 12), elbow=(44, 30))),
        (0.86, pose(tilt=88, side=4, twist=20, spine=-4, head=14, look=10, thigh=(46, 18), knee=(-78, -30), splay=(8, 8), out=(62, 72), swing=(4, -4), elbow=(26, 18))),
        (1.10, pose(tilt=89, side=6, twist=20, spine=0, head=8, look=34, thigh=(34, 6), knee=(-66, -10), splay=(26, 12), out=(58, 66), swing=(-2, -6), elbow=(34, 14))),
    ],
    "die_front": [
        (0.0, STAND),
        (0.28, pose(tilt=-4, spine=-26, head=-26, thigh=(38, 30), knee=(-80, -66), out=(8, 14), swing=(16, 10), elbow=(20, 26))),
        (0.55, pose(tilt=-8, side=4, spine=-34, head=-30, thigh=(6, 14), knee=(-100, -104), out=(12, 18), swing=(24, 18), elbow=(30, 38))),
        (0.90, pose(tilt=-82, side=6, twist=10, spine=-4, head=10, look=26, thigh=(4, 10), knee=(-34, -48), splay=(6, 10), out=(34, 60), swing=(34, 26), elbow=(66, 54))),
        (1.10, pose(tilt=-88, side=4, twist=12, spine=2, head=6, look=52, thigh=(2, 14), knee=(-12, -30), splay=(8, 20), out=(38, 70), swing=(14, 10), elbow=(74, 62))),
    ],
    "die_side": [
        (0.0, STAND),
        (0.26, pose(side=8, twist=-20, spine=-18, head=-16, thigh=(30, 42), knee=(-58, -84), out=(18, 10), swing=(14, 22), elbow=(34, 40))),
        (0.55, pose(tilt=6, side=34, twist=-34, spine=-22, head=-20, thigh=(40, 62), knee=(-82, -112), out=(34, 10), swing=(30, 34), elbow=(40, 58))),
        (0.88, pose(tilt=8, side=84, twist=-40, spine=-18, head=-10, thigh=(38, 58), knee=(-60, -88), splay=(-4, 4), out=(12, 6), swing=(52, 66), elbow=(46, 40))),
        (1.10, pose(tilt=16, side=86, twist=-42, spine=-12, head=-6, look=8, thigh=(28, 52), knee=(-44, -82), splay=(-8, 2), out=(4, 4), swing=(46, 74), elbow=(56, 30))),
    ],
}
SOLID = [("Foot", 0.085), ("Toe0", 0.03), ("Calf", 0.065), ("UpperArm", 0.075)]
BODY = [("Pelvis", 0.125), ("Spine1", 0.13), ("Spine2", 0.135), ("Head", 0.06)]

def mix(a, b, u):
    if isinstance(a, tuple): return tuple(mix(x, y, u) for x, y in zip(a, b))
    return a + (b - a) * u

def lowest():
    z = [wm(f"Bip01 {s} {n}").to_translation().z - r for n, r in SOLID for s in "LR"]
    z += [wm(f"Bip01 {n}").to_translation().z - r for n, r in BODY]
    # The head bone is at the neck; the skull's middle is about 11 cm up from it.
    h = wm("Bip01 Head"); up = (h.to_translation() - wm("Bip01 Neck").to_translation()).normalized()
    z.append((h.to_translation() + up * 0.11).z - 0.105)
    return min(z)

def lay(joint, end, clear):
    """Lift a limb that would go through the ground until its far end rests on it."""
    a, b = wm(joint).to_translation(), wm(end).to_translation()
    v = b - a
    dz = clear - a.z
    if b.z >= clear or abs(dz) >= v.length: return
    flat = Vector((v.x, v.y, 0))
    flat = flat.normalized() if flat.length > 1e-4 else Vector((1, 0, 0))
    turn(joint, v.rotation_difference(flat * math.sqrt(v.length_squared - dz * dz) + Vector((0, 0, dz))).to_matrix())

def fall(name):
    global pelvis0
    keys = FALLS[name]
    base = pick("idle")
    arm.animation_data_create(); arm.animation_data.action = base
    bpy.context.scene.frame_set(0); bpy.context.view_layer.update()
    basis = {pb.name: pb.matrix_basis.copy() for pb in arm.pose.bones}
    arm.animation_data.action = None
    act = bpy.data.actions.new(name)
    frames = int(keys[-1][0] * 30) + 1
    feet0 = None
    for i in range(frames):
        t = i / 30
        k = max(j for j in range(len(keys)) if keys[j][0] <= t + 1e-6)
        if k + 1 < len(keys):
            u = (t - keys[k][0]) / (keys[k + 1][0] - keys[k][0])
            # Falling speeds up until it lands, then settles gently.
            u = u * u * (3 - 2 * u) if k in (0,) else (1 - (1 - u) ** 2 if k == len(keys) - 2 else u ** 1.25)
            p = {n: mix(keys[k][1][n], keys[k + 1][1][n], u) for n in STAND}
        else:
            p = keys[k][1]
        for pb in arm.pose.bones:
            pb.matrix_basis = basis[pb.name]
        bpy.context.view_layer.update()
        pelvis0 = wm("Bip01 Pelvis").to_3x3()
        if feet0 is None:
            feet0 = (wm("Bip01 L Foot").to_translation() + wm("Bip01 R Foot").to_translation()) / 2
            low0 = lowest()
        turn("Bip01 Pelvis", Matrix.Rotation(math.radians(p["twist"]), 3, 'Z') @ Matrix.Rotation(math.radians(p["side"]), 3, Vector((0, -1, 0))) @ Matrix.Rotation(math.radians(p["tilt"]), 3, Vector((-1, 0, 0))))
        for n in ("Bip01 Spine", "Bip01 Spine1", "Bip01 Spine2"):
            turn_body(n, "r", p["spine"] / 3)
        turn_body("Bip01 Neck", "r", p["head"] * 0.5); turn_body("Bip01 Head", "r", p["head"] * 0.5)
        turn_body("Bip01 Neck", "u", p["look"] * 0.4); turn_body("Bip01 Head", "u", p["look"] * 0.6)
        for j, S in enumerate("LR"):
            sgn = -1 if S == "L" else 1
            turn_body(f"Bip01 {S} Thigh", "f", -sgn * p["splay"][j])
            turn_body(f"Bip01 {S} Thigh", "r", p["thigh"][j])
            turn_body(f"Bip01 {S} Calf", "r", p["knee"][j])
            turn_body(f"Bip01 {S} Foot", "r", max(-35, min(0, p["knee"][j] * 0.25)))
            turn_body(f"Bip01 {S} UpperArm", "f", -sgn * p["out"][j])
            turn_body(f"Bip01 {S} UpperArm", "r", p["swing"][j])
            turn_body(f"Bip01 {S} Forearm", "r", p["elbow"][j])
        feet = (wm("Bip01 L Foot").to_translation() + wm("Bip01 R Foot").to_translation()) / 2
        shift = feet0 - feet; shift.z = low0 * max(0, 1 - t * 4) - lowest()
        set_wm("Bip01 Pelvis", Matrix.Translation(shift) @ wm("Bip01 Pelvis"))
        for S in "LR":
            lay(f"Bip01 {S} UpperArm", f"Bip01 {S} Forearm", 0.055)
            lay(f"Bip01 {S} Forearm", f"Bip01 {S} Hand", 0.045)
            lay(f"Bip01 {S} Hand", f"Bip01 {S} Finger21", 0.03)
        if SHOW and i in (0, 7, 14, 20, frames - 1):
            show(f"{name}_{i:02d}", Vector((9, 9, 9)), C)
        arm.animation_data.action = act
        for pb in arm.pose.bones:
            pb.keyframe_insert("location", frame=1 + i * 24 / 30, group=pb.name)
            pb.keyframe_insert("rotation_quaternion", frame=1 + i * 24 / 30, group=pb.name)
            pb.keyframe_insert("scale", frame=1 + i * 24 / 30, group=pb.name)
        arm.animation_data.action = None
    print("BUILT", name, frames, "frames")

ONLY = sys.argv[-1].split("=")[1].split(",") if sys.argv[-1].startswith("only=") else None
for n in CARRY:
    rest_fingers.clear()
    if not ONLY or n in ONLY: build(n)
for n in FALLS:
    if not ONLY or n in ONLY: fall(n)
if ONLY: raise SystemExit
CLIPS = [*CARRY, *FALLS]
# Only the skeleton and the new clips.
for o in list(bpy.data.objects):
    if o != arm and o.type in ('MESH', 'CAMERA'):
        bpy.data.objects.remove(o)
for o in guns:
    try: bpy.data.objects.remove(o)
    except ReferenceError: pass
for a in list(bpy.data.actions):
    if a.name not in CLIPS:
        bpy.data.actions.remove(a)
arm.animation_data.action = None
for pb in arm.pose.bones:
    pb.matrix_basis = Matrix.Identity(4)
for n in sorted(CLIPS):
    a = bpy.data.actions[n]
    tr = arm.animation_data.nla_tracks.new(); tr.name = n
    tr.strips.new(n, 1, a)
bpy.ops.export_scene.gltf(filepath=OUT, export_format='GLB', export_animation_mode='NLA_TRACKS')
