"""Pose the gloved first-person arms on every weapon, without fingers passing through anything.

blender -b -P tools/pose_hands.py -- <arms scene.gltf> <weapons dir> <out.glb> [weapon ...] [--preview dir]

The arms are "Gloves for fps game" by bobeer (CC-BY-4.0). <weapons dir> holds one <weapon>.npz per
weapon (`v` vertices, `f` triangles) in the game's view-model space: metres, +Y up, muzzle -Z.

Each hand starts just off the weapon and slides in until the palm touches it. Then every finger
curls joint by joint until it meets the weapon (or the other hand) and stops there. The forearm
takes up the hand's roll along its length, the way a real one does, so the wrist never pinches.
"""
from mathutils.bvhtree import BVHTree
import bpy, bmesh, math, sys, os
import numpy as np
from mathutils import Matrix, Vector
from scipy import ndimage

argv = sys.argv[sys.argv.index("--") + 1:]
PREVIEW = None
if "--preview" in argv:
    i = argv.index("--preview"); PREVIEW = argv[i + 1]; del argv[i:i + 2]
SRC, WEAPONS, OUT = argv[:3]
SCALE = 0.0089                      # the model is in centimetres, for quite a big hand
TOUCH = 0.0006                      # how far a glove may press into what it holds (metres)

def V(*a): return np.array(a, float)
def unit(v): return v / np.linalg.norm(v)
def rot(axis, ang):
    x, y, z = unit(np.asarray(axis, float)); c, s = math.cos(ang), math.sin(ang); t = 1 - c
    return np.array([[t*x*x+c, t*x*y-s*z, t*x*z+s*y], [t*x*y+s*z, t*y*y+c, t*y*z-s*x], [t*x*z-s*y, t*y*z+s*x, t*z*z+c]])
def between(a, b):
    a, b = unit(a), unit(b); ax = np.cross(a, b); n = np.linalg.norm(ax)
    if n < 1e-7: return np.eye(3)
    return rot(ax, math.atan2(n, float(a @ b)))
def basis(a, b):
    a = unit(a); b = unit(b - a * (a @ b)); return np.stack([a, b, np.cross(a, b)], 1)
def turn(q_x, q_y, q_z):            # the game's Quat::from_euler(XYZ)
    return rot((1, 0, 0), q_x) @ rot((0, 1, 0), q_y) @ rot((0, 0, 1), q_z)

RIFLE_HIP = (V(0.13, -0.11, -0.32), rot((0, 1, 0), 0.04))
PISTOL_HIP = (V(0.10, -0.125, -0.32), np.eye(3))
# For each hand: `at`, a point on the weapon that the middle of the palm faces; `fingers`, the way they
# point before they curl; `palm`, the way the palm faces; `press`, extra slides (direction, distance);
# `trigger`, lay the index finger along the frame. Angles limit each finger's three joints. A hand can instead be
# started from where its `knuckles` go and moved freely, aiming each fingertip (`tips`, `thumb_tip`) at a spot.
def grip(at, trig=True, roll=18, lean=17, far=(V(-0.016, 0, 0), V(-1, 0, 0)), **k):
    """A right hand round an upright grip that leans back by `lean` degrees, turned `roll` round it."""
    up = V(0, math.cos(math.radians(lean)), -math.sin(math.radians(lean)))
    f = rot(up, math.radians(roll)) @ unit(np.cross(up, V(1, 0, 0)) * 1.0)
    if f[2] > 0: f = -f
    return dict(at=V(*at), fingers=f, palm=unit(np.cross(up, f)), axis=up, far=far, trigger=trig, **k)
def under(at, **k):
    """A left hand under a fore-end, fingers wrapping up the far side."""
    return dict(at=V(*at), fingers=unit(V(0.80, 0.04, -0.60)), palm=unit(V(0.30, 0.95, 0.0)), axis=V(0, 0, -1), curl=(40, 45, 30), trigger=False, **k)
def handgun(z):
    """Two hands on a pistol whose backstrap is at `z`. The right hand sits high, three fingers right round the grip
    and the first on the trigger. The left closes over those fingers from the front, first finger tucked under the
    trigger guard, both thumbs forward along the left of the frame."""
    f, up = unit(V(0.40, 0.0, -0.92)), V(0, 1, 0)
    right = dict(knuckles=V(0.033, -0.094, z - 0.026), at=V(0, -0.09, z - 0.03), fingers=f, palm=unit(np.cross(up, f)), axis=up, trigger=True, curl=(22, 80, 35),
                 give=(0.007, 0.0035), tips=[V(0.005, -0.055, z - 0.095), V(-0.021, -0.088, z - 0.056), V(-0.021, -0.107, z - 0.054), V(-0.020, -0.124, z - 0.050)],
                 thumb_tip=V(-0.029, -0.036, z - 0.030))
    f = unit(V(0.42, -0.32, -0.85))
    left = dict(knuckles=V(-0.045, -0.106, z - 0.062), at=V(0, -0.10, z - 0.06), fingers=f, palm=unit(V(0.86, 0.30, 0.40)), axis=up, trigger=False, curl=(25, 60, 35),
                give=(0.005, 0.0006), tips=[V(0.044, y, z - 0.064) for y in (-0.090, -0.107, -0.123, -0.137)], thumb_tip=V(-0.033, -0.048, z - 0.066))
    return dict(hip=PISTOL_HIP, size=0.94, seed=8, R=right, L=left)
# The pickup's steering wheel (drive.rs): its axis, towards the driver, and its middle from their eyes.
WHEEL_UP, WHEEL_HIP = unit(V(0, 0.617, 0.787)), V(-0.004, -0.344, -0.553)
def rim(right, angle=20, r=0.189):
    """A hand on the rim of a steering wheel that lies about its own axis at the origin, `angle` degrees above level."""
    out = 1 if right else -1
    away = unit(np.cross(WHEEL_UP, V(1, 0, 0))); level = np.cross(away, WHEEL_UP)
    c, s = math.cos(math.radians(angle)), math.sin(math.radians(angle))
    spoke = level * c * out + away * s; along = away * c - level * s * out          # out from the middle, and round to the top
    f = unit(-WHEEL_UP * 0.9 + along * 0.42 - spoke * 0.12)
    return dict(at=spoke * r, fingers=f, palm=unit(np.cross(along, f)) * out, axis=along, trigger=False, curl=(40, 70, 45),
                shoulder=V(0.21 * out, -0.27, 0.06), tries=200)
POSES = {
    "pistol": handgun(-0.108), "makarov": handgun(-0.098),
    "rifle": dict(hip=RIFLE_HIP, R=grip((0, -0.108, 0.196)), L=under((0, -0.03, -0.125))),
    "rifle_rail": dict(hip=RIFLE_HIP, R=grip((0, -0.108, 0.196)), L=under((0.012, -0.035, -0.150), tries=260)),
    "rifle_foregrip": dict(hip=RIFLE_HIP, R=grip((0, -0.108, 0.196)), L=under((0, -0.05, -0.160))),
    "ak74m": dict(hip=RIFLE_HIP, R=grip((0, -0.108, 0.196)), L=under((0, -0.03, -0.125))),
    "aks74u": dict(hip=RIFLE_HIP, R=grip((0, -0.108, 0.202)), L=under((0, -0.03, -0.115))),
    "vss": dict(hip=RIFLE_HIP, R=grip((0, -0.106, 0.178), lean=8, far=None), L=under((0, -0.03, -0.150))),
    "slr": dict(hip=RIFLE_HIP, R=grip((0, -0.092, 0.190), lean=22, roll=10), L=under((0, -0.03, -0.160))),
    "mr133": dict(hip=RIFLE_HIP, R=grip((0, -0.080, 0.190), lean=40), L=under((0, -0.058, -0.275))),
    "hatchet": dict(hip=(V(0.22, -0.27, -0.42), turn(0.25, 0.25, -0.35)), R=grip((0, 0.0, 0.0), trig=False, lean=0, roll=10), L=None),
    # Holding something small, and the arm you work on: a loose fist, thumb up.
    **{f"aid_{k}": dict(hip=(V(0.10, -0.16, -0.36), np.eye(3)), R=grip((0, 0, 0), trig=False, lean=0, roll=12), L=None) for k in ("thin", "mid", "wide")},
    "aid_arm": dict(hip=(V(-0.10, -0.16, -0.36), np.eye(3)), R=None, L=dict(grip((0, 0, 0), trig=False, lean=0, roll=-12), palm=V(1, 0, 0), far=(V(0.016, 0, 0), V(1, 0, 0)))),
    "wheel": dict(hip=(WHEEL_HIP, np.eye(3)), R=rim(True), L=rim(False)),
    "pickaxe": dict(hip=(V(0.22, -0.28, -0.40), turn(-0.45, 0.3, 0.22)), R=grip((0, 0.0, 0.0), trig=False, lean=0, roll=10), L=None),
}

# --- the arms, at rest, in game space (standing, facing -Z, arms hanging down) ---
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=SRC)
bpy.context.view_layer.update()
rig = [o for o in bpy.data.objects if o.type == "ARMATURE"][0]
parts = [o for o in bpy.data.objects if o.type == "MESH" and o.vertex_groups]
print("PARTS", [(o.name, len(o.data.vertices), [m.name for m in o.data.materials]) for o in parts])
body = parts[0]
bpy.ops.object.select_all(action="DESELECT")
for o in parts: o.select_set(True)
bpy.context.view_layer.objects.active = body
if len(parts) > 1: bpy.ops.object.join()
for m in list(body.modifiers): body.modifiers.remove(m)
B2G = np.array([[-1, 0, 0], [0, 0, 1], [0, 1, 0]], float) * SCALE
heads = {b.name: B2G @ np.array(rig.matrix_world @ b.head_local) for b in rig.data.bones}
W2 = np.array(body.matrix_world)
# Round off the low-poly knuckles and cuffs (the weights are interpolated too).
sub = body.modifiers.new("sub", "SUBSURF"); sub.levels = 1; sub.render_levels = 1
bpy.context.view_layer.objects.active = body
bpy.ops.object.modifier_apply(modifier="sub")
me = body.data
co = np.empty(len(me.vertices) * 3); me.vertices.foreach_get("co", co); co = co.reshape(-1, 3)
rest = (co @ W2[:3, :3].T + W2[:3, 3]) @ B2G.T
rest_n = np.empty(len(me.vertices) * 3); me.vertices.foreach_get("normal", rest_n)
rest_n = rest_n.reshape(-1, 3) @ np.linalg.inv(W2[:3, :3]) @ B2G.T; rest_n /= np.linalg.norm(rest_n, axis=1, keepdims=True)
names = [g.name for g in body.vertex_groups]
weights = np.zeros((len(rest), len(names)))
for i, v in enumerate(me.vertices):
    for g in v.groups: weights[i, g.group] = g.weight
weights /= weights.sum(1, keepdims=True).clip(1e-9)
me.calc_loop_triangles()
tris = np.empty(len(me.loop_triangles) * 3, int); me.loop_triangles.foreach_get("vertices", tris); tris = tris.reshape(-1, 3)
print("ARMS", len(rest), "verts", rest.min(0).round(3), rest.max(0).round(3), "det", np.linalg.det(B2G) > 0)

def n(prefix):                       # "joint5" -> "joint5_05"
    return next(b for b in heads if b.split("_")[0] == prefix)
def hand_joints(o):
    j = lambda k: n(f"joint{k}" if k else "joint")
    if o == 0:  # the arm on +X in the file: the character's left
        return dict(shoulder=j(0), elbow=j(2), wrist=j(3), palm=j(4), fingers=[[j(5), j(18), j(19), j(20)], [j(6), j(7), j(8), j(9)], [j(10), j(11), j(12), j(13)], [j(14), j(15), j(16), j(17)]], thumb=[j(21), j(22), j(23)])
    return dict(shoulder=j(24), elbow=j(25), wrist=j(26), palm=j(27), fingers=[[j(28), j(29), j(30), j(31)], [j(32), j(33), j(34), j(35)], [j(36), j(37), j(38), j(39)], [j(40), j(41), j(42), j(43)]], thumb=[j(44), j(45), j(46)])
HAND = {"L": hand_joints(0), "R": hand_joints(1)}
assert heads[HAND["L"]["shoulder"]][0] < 0 < heads[HAND["R"]["shoulder"]][0]
print("HAND length", round(float(np.linalg.norm(heads[HAND["R"]["wrist"]] - rest[np.argmin(rest[:, 1])])), 3), "m, wrist to fingertip")
gi = {name: i for i, name in enumerate(names)}

class Hand:
    def __init__(self, side):
        J = self.J = HAND[side]; self.side = side
        chain = [J["shoulder"], J["elbow"], J["wrist"], J["palm"]] + sum(J["fingers"], []) + J["thumb"]
        idx = [gi[c] for c in chain if c in gi]
        self.verts = np.where(weights[:, idx].sum(1) > 0.5)[0]
        self.v = rest[self.verts]; self.w = weights[self.verts]
        self.top = np.array(names)[self.w.argmax(1)]
        h = heads
        self.f0 = unit(np.mean([h[f[0]] for f in J["fingers"]], 0) - h[J["wrist"]])       # fingers at rest
        self.x0 = unit(h[J["fingers"][0][0]] - h[J["fingers"][3][0]])                     # little -> index
        c = np.cross(self.f0, self.x0)
        # The palms face the thighs at rest.
        self.p0 = unit(c if c[0] * (1 if side == "R" else -1) < 0 else -c)
        self.sign = 1.0 if np.cross(self.f0, self.p0) @ self.x0 > 0 else -1.0
        knuckles = np.mean([h[f[0]] for f in J["fingers"]], 0)
        self.palm_mid = h[J["wrist"]] * 0.35 + knuckles * 0.65
        self.curl = [[0.0, 0.0, 0.0] for _ in range(4)]; self.thumb = [0.0] * 4; self.swing = [0.0] * 4
        self.cache = {}; self.t_curl = np.cross(self.f0, self.p0)
        t = unit(h[J["thumb"][2]] - h[J["thumb"][0]])
        self.t_open = unit(np.cross(t, self.p0))                        # lifts it off the palm
        self.t_fold = unit(np.cross(t, self.p0 * 0.6 - self.x0 * 0.8))  # folds it across
        self.hand_verts = np.isin(self.top, [J["wrist"], J["palm"]] + sum(J["fingers"], []) + J["thumb"])
        # The gauntlet end of the glove belongs to the wrist, and doesn't touch the weapon.
        beyond = (self.v - h[J["wrist"]]) @ self.f0
        self.palm_verts = np.isin(self.top, [J["wrist"], J["palm"]]) & (beyond > 0.035)
        facing = self.facing = (rest_n[self.verts] @ self.p0) > 0.35
        thumb = np.isin(self.top, J["thumb"][1:])
        self.seg = [[np.isin(self.top, f[k:k + 1] + (f[3:] if k == 2 else [])) for k in range(3)] for f in J["fingers"]]
        self.finger = [s[0] | s[1] | s[2] for s in self.seg]
        self.thumb_seg = np.isin(self.top, J["thumb"])
        self.pads = facing & (self.palm_verts | self.finger[1] | self.finger[2] | self.finger[3])
        self.thumb_pads = thumb

    # Where the shoulder is, from the eyes, for an arm that shows all the way up (else it comes in from the corner).
    shoulder = None
    def place(self, R, wrist, R_hip):
        """Hand rotation and wrist position in the weapon's space; lay the arm out behind it."""
        self.R, self.wrist = R, wrist
        h, J = heads, self.J; out = 1 if self.side == "R" else -1
        b = np.linalg.norm(h[J["wrist"]] - h[J["elbow"]])
        # The forearm comes in from the bottom corner of the view, but a wrist only bends so far.
        f = R @ self.f0; want = R_hip.T @ unit(V(-0.30 * out, 0.42, -0.86))
        self.bend = math.degrees(math.acos(np.clip(want @ f, -1, 1)))
        if self.bend > 24: want = rot(np.cross(f, want), math.radians(24)) @ f
        fore = want; e = wrist - fore * b
        up = R_hip.T @ unit(V(-0.10 * out, 0.55, -0.65))      # upper arm: straight down out of view
        a = np.linalg.norm(h[J["elbow"]] - h[J["shoulder"]])
        if self.shoulder is not None:
            # Both bones their own length, elbow hanging down and a little out.
            to = self.shoulder - wrist; d = min(np.linalg.norm(to), (a + b) * 0.995); to = unit(to)
            k = (d * d + b * b - a * a) / (2 * d); drop = V(0.35 * out, -1, 0); drop = unit(drop - to * (drop @ to))
            e = wrist + to * k + drop * math.sqrt(max(b * b - k * k, 0))
            fore, up = unit(wrist - e), unit(e - (wrist + to * d))
            self.bend = math.degrees(math.acos(np.clip(fore @ f, -1, 1)))
        self.elbow, self.shoulder_at = e, e - up * a
        self.R_up = between(h[J["elbow"]] - h[J["shoulder"]], up)
        fore0 = unit(h[J["wrist"]] - h[J["elbow"]])
        self.R_fore = between(self.R_up @ fore0, fore) @ self.R_up
        # What's left over from forearm to hand: a swing at the wrist, and a roll along the forearm.
        rel = R @ self.R_fore.T
        tw = between(fore, rel @ fore).T @ rel
        p = unit(np.cross(fore, V(0.1, 1, 0.2))); q = tw @ p
        self.fore, self.roll_a = fore, math.atan2(fore @ np.cross(p, q), p @ q)

    def chain(self, joints, turns, only):
        """Skin the vertices `only` of one finger or thumb: the quick path for trying poses."""
        h = heads; key = (joints[0], id(only))
        if key not in self.cache:
            w = np.stack([self.w[only, gi[j]] if j in gi else np.zeros(len(only)) for j in joints], 1)
            if len(joints) == 4: w[:, 2] += w[:, 3]; w = w[:, :3]
            self.cache[key] = (only, w, 1 - w.sum(1), [self.v[only] - h[j] for j in joints[:3]], self.v[only] - h[self.J["wrist"]])
        _, w, rest_w, local, hand = self.cache[key]
        out = (hand @ self.R.T + self.wrist) * rest_w[:, None]
        R, o = self.R, self.R @ (h[joints[0]] - h[self.J["wrist"]]) + self.wrist
        for k in range(3):
            R = R @ turns[k]; out += (local[k] @ R.T + o) * w[:, k:k + 1]
            if k < 2: o = o + R @ (h[joints[k + 1]] - h[joints[k]])
        return out
    def thumb_turns(self): return [rot(self.t_open, self.thumb[1]) @ rot(self.t_fold, self.thumb[0]), rot(self.t_fold, self.thumb[2]), rot(self.t_fold, self.thumb[3])]

    def skin(self, only=None):
        """Linear blend skinning, with the forearm's roll spread along it."""
        h, J = heads, self.J
        v, w = (self.v, self.w) if only is None else (self.v[only], self.w[only])
        out = np.zeros_like(v)
        def add(name, X):
            if name in gi:
                k = w[:, gi[name]]
                if k.any(): out[:] += X * k[:, None]
        add(J["shoulder"], (v - h[J["shoulder"]]) @ self.R_up.T + self.shoulder_at)
        # Forearm: roll 0 at the elbow, all of it by the wrist.
        L = np.linalg.norm(h[J["wrist"]] - h[J["elbow"]]); ax0 = (h[J["wrist"]] - h[J["elbow"]]) / L
        t = np.clip(((v - h[J["elbow"]]) @ ax0) / L, 0, 1); t = t * t * (3 - 2 * t)
        X = (v - h[J["elbow"]]) @ self.R_fore.T
        c, s_ = np.cos(self.roll_a * t)[:, None], np.sin(self.roll_a * t)[:, None]
        k = self.fore
        X = X * c + np.cross(k, X) * s_ + k * (X @ k)[:, None] * (1 - c) + self.elbow
        add(J["elbow"], X)
        R0 = self.R; at = lambda p: R0 @ (p - h[J["wrist"]]) + self.wrist
        X = (v - h[J["wrist"]]) @ R0.T + self.wrist
        add(J["wrist"], X); add(J["palm"], X)
        axis0 = np.cross(self.f0, self.p0)            # curling axis at rest, in the hand's frame
        for fi, joints in enumerate(J["fingers"]):
            R, o = R0, at(h[joints[0]])
            R = R @ rot(self.p0, self.swing[fi])
            for ji in range(3):
                R = R @ rot(axis0, self.curl[fi][ji])
                add(joints[ji], (v - h[joints[ji]]) @ R.T + o)
                nxt = o + R @ (h[joints[ji + 1]] - h[joints[ji]])
                if ji == 2: add(joints[3], (v - h[joints[3]]) @ R.T + nxt)
                o = nxt
        # Thumb: the base swings two ways, the two end joints only fold.
        R, o = R0, at(h[J["thumb"][0]])
        turns = self.thumb_turns()
        for ji in range(3):
            R = R @ turns[ji]
            add(J["thumb"][ji], (v - h[J["thumb"][ji]]) @ R.T + o)
            if ji < 2: o = o + R @ (h[J["thumb"][ji + 1]] - h[J["thumb"][ji]])
        return out

CELL = 0.0012
class Solid:
    """Signed distance to a set of meshes on a grid round one hand: positive inside, negative outside.

    Weapons are loose shells with holes and inner faces, so "inside" is whatever a flood from the
    outside can't reach. Some receivers are open underneath: `fill` also counts anything with metal
    on its left and right and either above and below or in front and behind (which leaves the
    trigger guard open)."""
    def __init__(self, meshes, centre, half=0.15, fill=True):
        self.lo = centre - half; self.n = int(2 * half / CELL)
        shell = np.zeros((self.n,) * 3, bool)
        for v, f in meshes:
            t = v[f]; keep = ((t.max(1) > self.lo) & (t.min(1) < centre + half)).all(1); t = t[keep]
            edge = np.max([np.linalg.norm(t[:, i] - t[:, (i + 1) % 3], axis=1) for i in range(3)], 0)
            for k in range(1, 10):                # triangles by size, each covered in dots under a cell apart
                n = 2 ** k; pick = (edge <= n * CELL * 0.7) & (edge > (n / 2 * CELL * 0.7 if k > 1 else -1))
                if k == 9: pick = edge > 256 * CELL * 0.7
                if not pick.any(): continue
                i, j = np.meshgrid(np.arange(n + 1), np.arange(n + 1)); m = i + j <= n; u, w = i[m] / n, j[m] / n
                q = t[pick]
                for part in np.array_split(q, max(1, len(q) * len(u) // 2_000_000)):
                    P = part[:, None, 0] * (1 - u - w)[None, :, None] + part[:, None, 1] * u[None, :, None] + part[:, None, 2] * w[None, :, None]
                    c = ((P.reshape(-1, 3) - self.lo) / CELL).astype(int); c = c[((c >= 0) & (c < self.n)).all(1)]
                    shell[c[:, 0], c[:, 1], c[:, 2]] = True
        lab, _ = ndimage.label(~shell)
        edge = np.zeros_like(shell); edge[[0, -1]] = edge[:, [0, -1]] = edge[:, :, [0, -1]] = True
        free = np.isin(lab, np.unique(lab[edge & ~shell]))
        if fill:
            both = [np.logical_or.accumulate(shell, a) & np.flip(np.logical_or.accumulate(np.flip(shell, a), a), a) for a in range(3)]
            free &= ~(both[0] & (both[1] | both[2]))
        self.d = ((ndimage.distance_transform_edt(~free) - ndimage.distance_transform_edt(free)) * CELL).astype(np.float32)
    def at(self, pts):
        c = (pts - self.lo) / CELL - 0.5; c = np.clip(c, 0, self.n - 1.001); i = c.astype(int); f = c - i
        out = 0
        for x in (0, 1):
            for y in (0, 1):
                for z in (0, 1):
                    w = (f[:, 0] if x else 1 - f[:, 0]) * (f[:, 1] if y else 1 - f[:, 1]) * (f[:, 2] if z else 1 - f[:, 2])
                    out = out + w * self.d[i[:, 0] + x, i[:, 1] + y, i[:, 2] + z]
        return out

def inside(solids, pts):
    """How deep each point is inside the solids (0 outside)."""
    return np.maximum(np.max([s.at(pts) for s in solids], 0), 0)
def gap(solids, pts, reach=0.03):
    """Distance from each point to the nearest surface, capped."""
    return np.clip(-np.max([s.at(pts) for s in solids], 0), 0, reach)

rng = None                          # reseeded for each weapon, so a pose comes out the same every time
def bend(H, fi, solids, idx, seg, pad, c1, c2, c3, splay, tip=None, give=TOUCH):
    """Try every combination of joint angles for one finger at once. Returns angles and their cost."""
    h, joints = heads, H.J["fingers"][fi]
    A = np.stack(np.meshgrid(c1, c2, c3, splay, indexing="ij"), -1).reshape(-1, 4)
    if fi == 0:
        ok = np.ones(len(A), bool)
    else:                                          # the end joint can't fold without the middle one
        ok = (A[:, 2] <= A[:, 1] * 0.9 + 0.15) & (A[:, 2] >= A[:, 1] * 0.2 - 0.05)
    A = A[ok]; ax = H.t_curl; cum = np.cumsum(A[:, :3], 1)
    def spin(L, ang):                              # rows of L turned by each angle -> (angles, rows, 3)
        along = (L @ ax)[:, None] * ax; per = L - along; q = np.cross(ax, per)
        return along + np.cos(ang)[:, None, None] * per + np.sin(ang)[:, None, None] * q
    w = np.stack([H.w[idx, gi[j]] if j in gi else np.zeros(len(idx)) for j in joints], 1); w[:, 2] += w[:, 3]
    root = h[joints[0]]
    o1 = spin((h[joints[1]] - root)[None], cum[:, 0]); o2 = o1 + spin((h[joints[2]] - h[joints[1]])[None], cum[:, 1])
    out = spin(H.v[idx] - root, cum[:, 0]) * w[:, 0:1] + (spin(H.v[idx] - h[joints[1]], cum[:, 1]) + o1) * w[:, 1:2] + (spin(H.v[idx] - h[joints[2]], cum[:, 2]) + o2) * w[:, 2:3]
    # Sideways swing at the knuckle, about the palm's normal.
    p0 = H.p0; c, s_ = np.cos(A[:, 3])[:, None, None], np.sin(A[:, 3])[:, None, None]
    out = out * c + np.cross(p0, out) * s_ + (out @ p0)[..., None] * p0 * (1 - c)
    still = 1 - w[:, :3].sum(1)
    out = out + (H.v[idx] - root) * still[:, None]
    X = (out + root - h[H.J["wrist"]]) @ H.R.T + H.wrist
    d = np.max([q.at(X.reshape(-1, 3)) for q in solids], 0).reshape(len(A), -1)
    deep = d.max(1); near = np.clip(-d[:, pad], 0, 0.03)
    cost = near.mean(1) + 40 * np.clip(deep - give, 0, None)
    if tip is not None:
        end = (H.v[idx] @ H.f0).argsort()[-6:]
        cost = cost + 0.5 * np.linalg.norm(X[:, end].mean(1) - tip, axis=1)
    return A, cost, near

RAD = math.radians
def close(H, P, solids, pick, fine=False):
    """Close every finger round what's there: as much of its pad touching as will fit, nothing inside."""
    total = 0; last = None
    for fi in range(4):
        key = ("finger", fi, fine)
        if key not in H.cache:
            idx = np.where(H.finger[fi] & pick)[0]
            H.cache[key] = (idx, np.select([m[idx] for m in H.seg[fi]], [0, 1, 2]), H.facing[idx])
        idx, seg, pad = H.cache[key]
        tip = P["tips"][fi] if "tips" in P else None
        point = fi == 0 and P["trigger"] and tip is None
        give = P["give"][1] if fi == 0 and "give" in P else TOUCH
        prior = np.radians((12, 22, 14) if point else P.get("curl", (45, 65, 40)))
        if last is not None: prior = prior * 0.4 + last * 0.6    # neighbouring fingers move together
        swing = np.radians((-10, -5, 0, 5, 10) if point or (fi == 0 and tip is not None) else (0,))
        def score(A, cost):
            return cost + (0.004 if point else 0.0022) * (((A[:, :3] - prior) / 0.6) ** 2).sum(1) + 0.004 * (A[:, 3] / 0.2) ** 2
        if point: grid = [np.radians(np.arange(-12, 50, 8)), np.radians(np.arange(0, 60, 12)), np.radians(np.arange(0, 45, 12))]
        else: grid = [np.radians(np.arange(-10, 91, 10)), np.radians(np.arange(0, 106, 12)), np.radians(np.arange(0, 80, 14))]
        A, cost, _ = bend(H, fi, solids, idx, seg, pad, *grid, swing, tip, give); k = score(A, cost); best = A[k.argmin()]
        for r in ((5, 2.5) if fine else ()):
            g = [best[i] + np.radians((-r, -r / 2, 0, r / 2, r)) for i in range(3)]
            A, cost, _ = bend(H, fi, solids, idx, seg, pad, *g, best[3] + (np.radians((-r / 2, 0, r / 2)) if point else np.zeros(1)), tip, give)
            k = score(A, cost); best = A[k.argmin()]
        H.curl[fi] = list(best[:3]); last = None if point or (fi == 0 and P["trigger"]) else best[:3]; H.swing[fi] = best[3]; total += cost[k.argmin()] * (0.5 if point else 1)
    return total / 4

def fold_thumb(H, trees, pick, tries, start=None, far=None, to=None):
    """Find where the thumb rests best: touching, nothing passing through, joints comfortable."""
    if ("thumb", id(pick)) not in H.cache: H.cache["thumb", id(pick)] = np.where(H.thumb_seg & pick)[0]
    seg = H.cache["thumb", id(pick)]; pad = H.thumb_pads[seg]
    lo, hi = np.radians([-40, -30, -15, -20]), np.radians([45, 80, 55, 65]); ease = np.radians([0, 20, 15, 15])
    tip = int(((H.v[seg] - heads[H.J["wrist"]]) @ unit(heads[H.J["thumb"][2]] - heads[H.J["thumb"][0]])).argmax())
    def cost(t):
        H.thumb = list(t)
        X = H.chain(H.J["thumb"], H.thumb_turns(), seg)
        d = np.max([q.at(X) for q in trees], 0)
        # A right thumb wraps over to the far side of the grip.
        side = 0.0 if far is None else 0.5 * max((far[0] - X[tip]) @ far[1], 0)
        if to is not None: side += 0.5 * float(np.linalg.norm(X[tip] - to))
        return side + 60 * max(d.max(), 0) + np.clip(-d[pad], 0, 0.03).mean() + 0.0025 * float((((t - ease) / 0.7) ** 2).sum())
    best = start if start is not None else ease.copy(); c = cost(best)
    for i in range(tries):
        wide = i < tries * 0.4 and start is None
        t = lo + (hi - lo) * rng.random(4) if wide else np.clip(best + rng.normal(0, 0.22 * (1 - i / tries) + 0.02, 4), lo, hi)
        k = cost(t)
        if k < c: best, c = t, k
    H.thumb = list(best)
    return c

def solve(side, P, hip, trees):
    H = Hand(side); J = H.J; R_hip = hip[1]
    if "shoulder" in P: H.shoulder = R_hip.T @ (P["shoulder"] - hip[0])
    f, p = unit(P["fingers"]), P["palm"]; p = unit(p - f * (p @ f)); axis = unit(P["axis"])
    base = basis(f, p) @ basis(H.f0, H.p0).T
    coarse = np.zeros(len(H.v), bool); coarse[rng.permutation(len(H.v))[: len(H.v) // 5]] = True
    fine = np.ones(len(H.v), bool)
    def attempt(q, pick, tries=50, thumb=None):
        """q = forward, along the grip, turn round it (deg), tilt (deg)."""
        R = rot(axis, math.radians(q[2])) @ base; R = rot(R @ H.p0, math.radians(q[3])) @ R
        ff, pp = R @ H.f0, R @ H.p0
        at = P["at"] + ff * q[0] + axis * q[1]; mid = R @ (H.palm_mid - heads[J["wrist"]])
        pv = np.where(H.palm_verts & pick)[0]
        rigid = (H.v[pv] - H.palm_mid) @ R.T + at
        s = np.arange(-0.08, 0.03, 0.001)
        deep = inside(trees, (rigid[None] + pp * s[:, None, None]).reshape(-1, 3)).reshape(len(s), -1).max(1) > TOUCH
        s = s[max(int(np.argmax(deep)) - 1, 0)] if deep.any() else s[-1]
        H.place(R, at + pp * s - mid, R_hip)
        grip = close(H, P, trees, pick, pick is fine)
        palm = gap(trees, (rigid + pp * s)[H.facing[pv]]).mean()
        th = trees
        if pick is fine: th = trees + [Solid([(H.skin(), H.finger_tris)], P["at"], 0.12, False)]
        c = grip + 0.6 * palm + 0.4 * fold_thumb(H, th, pick, tries, thumb, P.get("far"), P.get("thumb_tip")) + 0.0009 * max(H.bend - 26, 0)
        return c + 0.000004 * q[2] ** 2 + 0.00001 * q[3] ** 2
    knuckles = np.mean([heads[q[0]] for q in J["fingers"]], 0) - heads[J["wrist"]]
    def settle(q, pick, tries=50, thumb=None):
        """q = the knuckles' offset (metres), then turns round the grip, sideways and nose-down (deg)."""
        R = rot(axis, math.radians(q[3])) @ base; R = rot(R @ H.p0, math.radians(q[4])) @ R
        R = rot(np.cross(R @ H.f0, R @ H.p0), math.radians(q[5])) @ R
        H.place(R, P["knuckles"] + q[:3] - R @ knuckles, R_hip)
        pv = np.where(H.palm_verts & pick)[0]
        palm = (H.v[pv] - heads[J["wrist"]]) @ R.T + H.wrist
        # A palm gives against a hard grip, far more than a finger's edge does.
        deep = max(inside(trees, palm).max() - P["give"][0], 0)
        grip = close(H, P, trees, pick, pick is fine)
        th = trees
        if pick is fine: th = trees + [Solid([(H.skin(), H.finger_tris)], P["at"], 0.12, False)]
        c = grip + 25 * deep + 0.4 * gap(trees, palm[H.facing[pv]]).mean() + 0.4 * fold_thumb(H, th, pick, tries, thumb, None, P["thumb_tip"])
        return c + 0.0006 * max(H.bend - 30, 0) + 0.05 * np.abs(q[:3]).sum() + 0.000006 * (q[3:] ** 2).sum()
    free = "knuckles" in P
    if free: attempt = settle
    own = np.zeros(len(rest), bool); own[H.verts[H.finger[0] | H.finger[1] | H.finger[2] | H.finger[3]]] = True
    back = np.zeros(len(rest), int); back[H.verts] = np.arange(len(H.verts))
    H.finger_tris = back[tris[own[tris].all(1)]]
    span = ((-0.014, 0.014), (-0.014, 0.014), (-0.016, 0.016), (-22, 22), (-16, 16), (-18, 18)) if free else ((-0.05, 0.03), (-0.022, 0.02), (-20, 60), (-15, 15))
    lo, hi = np.array(span, float).T
    best, c = None, 1e9
    n_tries = P.get("tries", 160)
    for i in range(n_tries):
        q = lo + (hi - lo) * rng.random(len(lo)) if i < n_tries * 0.55 else np.clip(best + rng.normal(0, 0.16 * (1 - i / n_tries) + 0.03, len(lo)) * (hi - lo), lo, hi)
        k = attempt(q, coarse)
        if k < c: best, c = q, k
    final = attempt(best, fine, 260)
    X = H.skin(); d = inside(trees, X[H.hand_verts])
    print(f"  {side}: moved {[round(float(x), 3) for x in best]} | wrist {H.bend:.0f} roll {math.degrees(H.roll_a):.0f} | worst overlap {d.max()*1000:.1f} mm, {int((d > 0.0015).sum())} of {len(d)} verts over 1.5 mm | gap {final*1000:.1f} | curls {[[int(math.degrees(c)) for c in q] for q in H.curl]} thumb {[int(math.degrees(c)) for c in H.thumb]}")
    print(f"  {side}: wrist at {H.wrist.round(4).tolist()} elbow at {H.elbow.round(4).tolist()}")
    return H, X

def longer_sleeve(bm, elbow, shoulder, past=0.05, steps=9, dome=5, fold=0.13):
    """Carry a sleeve on past where the scan was cut off, for an arm you can see all the way up: from the
    slanting cut to a rounded shoulder. The cloth is the last stretch again, mirrored to and fro across the
    cut, so that its pattern runs on without a seam."""
    up = (shoulder - elbow).normalized(); side = up.orthogonal().normalized(); over = up.cross(side)
    at = lambda p: (p - elbow).dot(up)
    out = lambda p: (p - elbow) - up * at(p)
    bm.normal_update(); bm.edges.ensure_lookup_table(); bm.faces.ensure_lookup_table(); bm.faces.index_update()
    tree = BVHTree.FromBMesh(bm); uv = bm.loops.layers.uv.active; faces = list(bm.faces)
    # The cut: the longest loop of open edges that lies round this arm, above the elbow.
    open_ = [e for e in bm.edges if e.is_boundary and all(at(v.co) > 0.02 and out(v.co).length < 0.16 for v in e.verts)]
    links = {}
    for e in open_:
        for v in e.verts: links.setdefault(v, []).append(e)
    loops, seen = [], set()
    for v in links:
        if v in seen: continue
        ring, e = [v], links[v][0]; seen.add(v)
        while (n := e.other_vert(ring[-1])) not in seen:
            ring.append(n); seen.add(n); e = next((x for x in links[n] if x is not e), e)
        loops.append(ring)
    ring = max(loops, key=len); n = len(ring)
    level = [at(v.co) for v in ring]; end = max(level) + past
    middle = sum((out(v.co) for v in ring), Vector()) / n
    width = sum((out(v.co) - middle).length for v in ring) / n
    print(f"  sleeve: {len(loops)} openings, {n} round the cut, from {min(level):.3f} to {max(level):.3f}, {width*2000:.0f} mm across, now to {end:.3f}")
    material = links[ring[0]][0].link_faces[0].material_index
    def cloth(p, i):
        """The place on the scanned cloth for a point past the cut at rim vertex i."""
        past_cut = at(p) - level[i % n]; m = abs((past_cut + fold) % (2 * fold) - fold)
        c = elbow + up * (level[i % n] - 0.004 - m) + middle; ray = (out(p) - middle)
        ray = ray.normalized() if ray.length > 1e-4 else side
        hit, _, f, _ = tree.ray_cast(c + ray * 0.2, -ray, 0.35)
        return (hit, f) if hit else None
    def reads(f, p):
        t = faces[f]; a, b, c = (l.vert.co for l in t.loops[:3]); u = [l[uv].uv for l in t.loops[:3]]
        x, y, w = b - a, c - a, p - a; d = x.dot(x) * y.dot(y) - x.dot(y) ** 2
        if abs(d) < 1e-16: return u[0].copy()
        r = (y.dot(y) * w.dot(x) - x.dot(y) * w.dot(y)) / d; q = (x.dot(x) * w.dot(y) - x.dot(y) * w.dot(x)) / d
        return u[0] + (u[1] - u[0]) * r + (u[2] - u[0]) * q
    rows = [ring]
    for k in range(1, steps + dome):
        row = []
        for i, v in enumerate(ring):
            o = out(v.co) - middle; o = o.lerp(o.normalized() * width, min(k / 3, 1.0))
            if k <= steps: h, r = level[i] + (end - level[i]) * k / steps, 1.0
            else: t = (k - steps) / dome * math.pi / 2; h, r = end + math.sin(t) * width, math.cos(t)
            row.append(bm.verts.new(elbow + up * h + middle + o * r))
        rows.append(row)
    tip = bm.verts.new(elbow + up * (end + width) + middle)
    first = links[ring[0]]; e = next(x for x in first if ring[1] in x.verts); l = e.link_loops[0]
    flip = l.vert is ring[0]    # the scan's own face runs this edge the same way, so ours runs it back
    def skin(vs, rim):
        vs = list(reversed(vs)) if flip else vs
        f = bm.faces.new(vs); f.material_index = material; f.smooth = True
        mid = cloth(sum((v.co for v in vs), Vector()) / len(vs), rim)
        for l in f.loops:
            here = cloth(l.vert.co, rim)
            if mid is None or here is None: continue
            own = reads(*reversed(here)); l[uv].uv = own if (own - reads(*reversed(mid))).length < 0.06 else reads(mid[1], here[0])
        return f
    for a, b in zip(rows, rows[1:]):
        for i in range(n): skin([a[i], a[(i + 1) % n], b[(i + 1) % n], b[i]], i)
    for i in range(n): skin([rows[-1][i], rows[-1][(i + 1) % n], tip], i)

chosen = argv[3:] or list(POSES)
made = []
full_rest, full_heads = rest, heads
G2B = Matrix(((1, 0, 0, 0), (0, 0, -1, 0), (0, 1, 0, 0), (0, 0, 0, 1)))
for name in chosen:
    P = POSES[name]; z = np.load(f"{WEAPONS}/{name}.npz")
    print("POSE", name)
    rng = np.random.default_rng(P.get("seed", 7))
    size = P.get("size", 1.0); rest = full_rest * size; heads = {k: v * size for k, v in full_heads.items()}
    held = [(z["v"], z["f"])]
    pos = rest.copy(); used = np.zeros(len(rest), bool); arms = []
    for side in ("R", "L"):
        if not P[side]: continue
        H, X = solve(side, P[side], P["hip"], [Solid(held, P[side]["at"])])
        pos[H.verts] = X; used[H.verts] = True
        if H.shoulder is not None: arms.append((H.elbow, H.shoulder_at))
        full = used[tris].all(1)
        remap = np.where(np.isin(np.arange(len(rest)), H.verts))[0]
        own = np.isin(tris, H.verts).all(1)
        held.append((pos.copy(), tris[own]))
    m = me.copy(); m.name = f"arms_{name}"
    blend = pos @ np.array([[1, 0, 0], [0, 0, 1], [0, -1, 0]], float)   # game -> Blender
    m.vertices.foreach_set("co", blend.ravel()); m.update()
    o = bpy.data.objects.new(f"arms_{name}", m); bpy.context.scene.collection.objects.link(o)
    bm = bmesh.new(); bm.from_mesh(m); bm.verts.ensure_lookup_table()
    # Drop the arm that isn't used, and the top of each sleeve (behind the camera).
    t_hip, R_hip = P["hip"]; eye = -(R_hip.T @ t_hip); ahead = R_hip.T @ V(0, 0, -1)
    bmesh.ops.delete(bm, geom=[bm.verts[i] for i in np.where(~used)[0]], context="VERTS")
    # The scan's vertices are doubled along the seams of its cloth: whole first, or the cut isn't one loop.
    if arms: bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=0.00002)
    for elbow, shoulder in arms: longer_sleeve(bm, *((G2B @ Vector(p).to_4d()).to_3d() for p in (elbow, shoulder)))
    bm.normal_update()
    bm.to_mesh(m); bm.free()
    for q in m.polygons: q.use_smooth = True
    made.append((name, o))

keep = {o for _, o in made}
for o in list(bpy.data.objects):
    if o not in keep: bpy.data.objects.remove(o)
bpy.ops.object.select_all(action="SELECT")
bpy.ops.export_scene.gltf(filepath=OUT, export_format="GLB", export_image_format="NONE", export_animations=False, export_tangents=True)

if PREVIEW:
    sc = bpy.context.scene
    grey = bpy.data.materials.new("gun"); grey.use_nodes = True
    grey.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (0.12, 0.12, 0.13, 1)
    grey.node_tree.nodes["Principled BSDF"].inputs["Roughness"].default_value = 0.5
    cam = bpy.data.objects.new("cam", bpy.data.cameras.new("cam")); sc.collection.objects.link(cam); sc.camera = cam
    cam.data.sensor_fit = "VERTICAL"; cam.data.clip_start = 0.02
    for e, r in ((3.0, (0.6, 0.3, 0.5)), (1.2, (-0.5, -0.9, 0))):
        s = bpy.data.objects.new("sun", bpy.data.lights.new("sun", "SUN")); s.data.energy = e; s.rotation_euler = r; sc.collection.objects.link(s)
    w = bpy.data.worlds.new("w"); w.use_nodes = True; w.node_tree.nodes["Background"].inputs[0].default_value = (0.5, 0.53, 0.56, 1); sc.world = w
    sc.render.engine = "BLENDER_EEVEE"; sc.eevee.taa_render_samples = 8; sc.view_settings.view_transform = "Standard"
    sc.render.resolution_x, sc.render.resolution_y = 560, 420
    for name, o in made:
        z = np.load(f"{WEAPONS}/{name}.npz")
        gm = bpy.data.meshes.new("g"); gm.from_pydata((z["v"] @ np.array([[1, 0, 0], [0, 0, 1], [0, -1, 0]], float)).tolist(), [], z["f"].tolist())
        gm.materials.append(grey); go = bpy.data.objects.new("g", gm); sc.collection.objects.link(go)
        for _, q in made: q.hide_render = q is not o
        t_hip, R_hip = POSES[name]["hip"]
        eye = -(R_hip.T @ t_hip); fwd = R_hip.T @ V(0, 0, -1); up = R_hip.T @ V(0, 1, 0)
        A = (POSES[name]["R"] or POSES[name]["L"])["at"]; L = POSES[name]["L"]["at"] if POSES[name]["L"] else A
        views = {"eye": (eye, fwd, up, 72)}
        for side, w in (("r", A), ("l", L)):
            for vn, off in (("out", V(0.3, 0.06, 0.0)), ("in", V(-0.3, 0.0, -0.08)), ("front", V(-0.08, -0.05, -0.3)), ("low", V(-0.02, -0.3, -0.05))):
                if side == "l": off = off * V(-1, 1, 1)
                views[side + vn] = (w + off, -off, V(0, 1, 0) if vn != "low" else V(0, 0, -1), 42)
        for vn, (c, d, u, fov) in views.items():
            c, d, u = (G2B @ Vector(c).to_4d()).to_3d(), (G2B.to_3x3() @ Vector(d)).normalized(), G2B.to_3x3() @ Vector(u)
            x = d.cross(u).normalized(); y = x.cross(d)
            cam.matrix_world = Matrix.Translation(c) @ Matrix((x, y, -d)).transposed().to_4x4()
            cam.data.angle = math.radians(fov)
            sc.render.filepath = f"{PREVIEW}/{name}_{vn}.png"; bpy.ops.render.render(write_still=True)
        bpy.data.objects.remove(go)
