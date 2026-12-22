"""The L1A1 self-loading rifle, out of a file with two of them in it.

    DISPLAY=:99 blender -b --python tools/build_slr.py -- <g11_l1a1/model.glb> <out.glb>

The source is "[FREE - Modular] L1A1 SLR" by Aperture Aerospace (CC-BY-4.0): one rifle in wood with
a 30-round magazine and one in black with a 20-round one. Both receivers are the same mesh, so the
black one's furniture and magazine are moved onto the wooden one, and the game shows whichever is
fitted. Written in grip space (metres, +Y up, muzzle -Z, origin at the top of the pistol grip).
Afterwards run tools/slr_furniture.py on the result, or its wood shines like metal.
"""
import bpy, bmesh, sys
import numpy as np
from mathutils import Matrix

argv = sys.argv[sys.argv.index("--") + 1:]
SRC, OUT = argv[:2]
LENGTH = 1.143
# The top of the pistol grip, along the barrel from the butt and up from the bore (metres).
GRIP = (0.314, -0.030)

bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=SRC)
bpy.context.view_layer.update()
def world(o):
    v = np.empty(len(o.data.vertices) * 3); o.data.vertices.foreach_get("co", v)
    W = np.array(o.matrix_world)
    return v.reshape(-1, 3) @ W[:3, :3].T + W[:3, 3]
ob = {n: bpy.data.objects[f"Object_{n}"] for n in (20, 22, 24, 29, 31, 33)}
co = {n: world(o) for n, o in ob.items()}
flip = {n: np.linalg.det(np.array(o.matrix_world)[:3, :3]) < 0 for n, o in ob.items()}
# The black rifle onto the wooden one.
A, B = co[22], co[31]
ca, cb = A.mean(0), B.mean(0)
U, _, Vt = np.linalg.svd((B - cb).T @ (A - ca))
R = Vt.T @ np.diag([1, 1, np.sign(np.linalg.det(Vt.T @ U.T))]) @ U.T
for n in (29, 33): co[n] = (co[n] - cb) @ R.T + ca

def islands(o, p):
    up = list(range(len(p)))
    def root(i):
        while up[i] != i: up[i] = up[up[i]]; i = up[i]
        return i
    seen = {}
    for i, q in enumerate(np.round(p * 1e5).astype(int)):
        k = tuple(q)
        if k in seen: up[root(i)] = root(seen[k])
        else: seen[k] = i
    for e in o.data.edges: up[root(e.vertices[0])] = root(e.vertices[1])
    return np.array([root(i) for i in range(len(p))])

# The barrel is the long thin piece out at the muzzle: its axis is the bore.
isl = islands(ob[22], A)
def fit(i):
    q = A[isl == i]; c = q.mean(0); _, _, vt = np.linalg.svd(q - c, full_matrices=False)
    return c, vt[0], np.ptp((q - c) @ vt.T, axis=0)
long_thin = [(i, *fit(i)) for i in np.unique(isl)]
long_thin = [q for q in long_thin if q[3][0] > 0.18 and q[3][1] < 0.03 and q[3][2] < 0.03]
i, bore, fwd, _ = max(long_thin, key=lambda q: q[1][2])
if (bore - ca) @ fwd < 0: fwd = -fwd
side = np.array([1.0, 0, 0]); up = np.cross(side, fwd); up /= np.linalg.norm(up)
if up[1] < 0: up = -up
right = np.cross(fwd, up)
print("BORE", bore.round(4), "fwd", fwd.round(4), "up", up.round(4), "right", right.round(3))
G = np.stack([right, up, -fwd])                      # rows: game X, Y, Z
for n in co: co[n] = (co[n] - bore) @ G.T
allv = np.concatenate([co[n] for n in (20, 22, 24)])
k = LENGTH / np.ptp(allv[:, 2])
butt = allv[:, 2].max() * k
for n in co: co[n] = co[n] * k + np.array([0, -GRIP[1], GRIP[0] - butt])
print("SCALE", k, "muzzle z", (allv[:, 2].min() * k + GRIP[0] - butt).round(4), "butt z", round(GRIP[0], 4), "bore y", -GRIP[1])

B2 = np.array([[1, 0, 0], [0, 0, -1], [0, 1, 0]], float)   # game -> Blender
def piece(n, name, keep=None):
    o = ob[n]; me = o.data.copy(); me.name = name
    me.vertices.foreach_set("co", (co[n] @ B2.T).ravel())
    if flip[n]: me.flip_normals()
    q = bpy.data.objects.new(name, me); bpy.context.scene.collection.objects.link(q)
    if keep is not None:
        bm = bmesh.new(); bm.from_mesh(me); bm.verts.ensure_lookup_table()
        bmesh.ops.delete(bm, geom=[bm.verts[i] for i in np.where(~keep)[0]], context="VERTS"); bm.to_mesh(me); bm.free()
    v = co[n] if keep is None else co[n][keep]
    print("PART", name, len(v), v.min(0).round(4).tolist(), v.max(0).round(4).tolist())
    return q
# What moves, and what's replaced, by where it is on the receiver: low and high corners (metres).
def at(lo, hi):
    got = [i for i in np.unique(isl) if np.abs(co[22][isl == i].min(0) - lo).max() < 0.002 and np.abs(co[22][isl == i].max(0) - hi).max() < 0.002]
    assert len(got) == 1, (lo, hi, len(got))
    return isl == got[0]

def ghost_ring(y, z):
    """A rear sight you can see through at arm's length: the real one's hole is 3 mm across."""
    bm = bmesh.new(); n = 48; rings = []
    for r, d in ((0.0056, -0.0009), (0.0070, -0.0009), (0.0070, 0.0009), (0.0056, 0.0009)):
        rings.append([bm.verts.new((r * np.sin(a), -(z + d), y + r * np.cos(a))) for a in np.linspace(0, 2 * np.pi, n, endpoint=False)])
    for k in range(4):
        for i in range(n):
            bm.faces.new((rings[k][i], rings[k][(i + 1) % n], rings[(k + 1) % 4][(i + 1) % n], rings[(k + 1) % 4][i]))
    bmesh.ops.create_cube(bm, size=1, matrix=Matrix.Translation((0, -z, y - 0.0100)) @ Matrix.Diagonal((0.0062, 0.0018, 0.0068, 1)))
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    me = bpy.data.meshes.new("sight/ring"); bm.to_mesh(me); bm.free()
    for p in me.polygons: p.use_smooth = p.index < n * 4 and (p.index // n) % 2 == 1
    m = bpy.data.materials.new("sight_steel"); m.use_nodes = True; b = m.node_tree.nodes["Principled BSDF"]
    b.inputs["Base Color"].default_value = (0.022, 0.022, 0.024, 1); b.inputs["Metallic"].default_value = 0.4; b.inputs["Roughness"].default_value = 0.6
    me.materials.append(m); o = bpy.data.objects.new("sight/ring", me); bpy.context.scene.collection.objects.link(o)
    return o

SIGHT = 0.0815                                       # the tip of the front post
if __name__ == "__main__":
    bolt = at((-0.0082, 0.0241, -0.1993), (0.0091, 0.0430, -0.1157)) | at((-0.0139, 0.0304, -0.1993), (0.0147, 0.0609, -0.1151))
    handle = at((-0.0299, 0.0236, -0.2343), (-0.0152, 0.0348, -0.1953)) | at((-0.0279, 0.0251, -0.2079), (-0.0152, 0.0333, -0.0771))
    leaf = at((-0.0031, 0.0666, 0.0486), (0.0039, 0.0854, 0.0541))
    made = [piece(22, "receiver", ~(bolt | handle | leaf)), piece(22, "bolt/carrier", bolt), piece(22, "handle/cocking", handle), ghost_ring(SIGHT, 0.0530),
            piece(24, "furniture/wood"), piece(33, "furniture/black"), piece(29, "Magazine_20"), piece(20, "Magazine_30")]
    for o in list(bpy.data.objects):
        if o not in made: bpy.data.objects.remove(o)
    bpy.ops.object.select_all(action="SELECT")
    bpy.ops.export_scene.gltf(filepath=OUT, export_format="GLB", export_yup=True, export_image_format="AUTO", use_selection=True)
