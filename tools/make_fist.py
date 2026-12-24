"""Close the empty hand (arms/aid_thin.glb) into a fist, for the punch bag: arms/fist.glb.

    python3 tools/make_fist.py [IN.glb] [OUT.glb]

The hand was posed round something thin, so its fingers are most of the way there. Each vertex is
turned about the middle and end joints of its finger by how far along the finger it is, and the
thumb comes down across the front of them. In the file x runs from the back of the hand (+) to the
palm (-), y towards the thumb and z back to the elbow.
"""
import json
import struct
import sys

import numpy as np
from scipy.sparse import coo_matrix
from scipy.sparse.csgraph import dijkstra

ARMS = "assets/characters/arms/"
SRC, OUT = (sys.argv[1:] + [ARMS + "aid_thin.glb", ARMS + "fist.glb"][len(sys.argv) - 1:])[:2]

# Where the joints are, seen along y: (x, z), and how much further each one closes.
MIDDLE, MIDDLE_BY = (-0.004, -0.023), np.radians(44)
END, END_BY = (-0.019, -0.004), np.radians(58)
THUMB, THUMB_TIP = np.array((0.022, 0.026, 0.058)), np.array((-0.022, 0.062, 0.012))
THUMB_TO = np.array((-0.022, 0.010, 0.000))


def ramp(v, a, b):
    k = np.clip((v - a) / (b - a), 0, 1)
    return k * k * (3 - 2 * k)


def about(axis, angle):
    """A turn for each vertex: Rodrigues, with an angle each."""
    k = np.array([[0, -axis[2], axis[1]], [axis[2], 0, -axis[0]], [-axis[1], axis[0], 0]])
    s, c = np.sin(angle)[:, None, None], np.cos(angle)[:, None, None]
    return np.eye(3) + s * k + (1 - c) * (k @ k)


raw = open(SRC, "rb").read()
n = struct.unpack("<I", raw[12:16])[0]
gltf, blob = json.loads(raw[20:20 + n]), bytearray(raw[28 + n:])
where = gltf["meshes"][0]["primitives"][0]["attributes"]


def floats(name, width):
    a = gltf["accessors"][where[name]]
    v = gltf["bufferViews"][a["bufferView"]]
    return np.frombuffer(blob, "<f4", a["count"] * width, v.get("byteOffset", 0) + a.get("byteOffset", 0)).reshape(-1, width)


pos, nor, tan = floats("POSITION", 3), floats("NORMAL", 3), floats("TANGENT", 4)
p, q, t = pos.astype(float).copy(), nor.astype(float).copy(), tan[:, :3].astype(float).copy()
x, y, z = pos.T.astype(float)

# The thumb is what you get to first from its tip, going over the skin.
seat = np.unique(np.round(pos, 6), axis=0, return_inverse=True)[1].reshape(-1)
a = gltf["accessors"][gltf["meshes"][0]["primitives"][0]["indices"]]
v = gltf["bufferViews"][a["bufferView"]]
tris = seat[np.frombuffer(blob, "<u2", a["count"], v.get("byteOffset", 0)).reshape(-1, 3)]
spot = np.zeros((seat.max() + 1, 3))
spot[seat] = pos
i, j = np.concatenate((tris[:, :2], tris[:, 1:], tris[:, ::2])).T
skin = coo_matrix((np.linalg.norm(spot[i] - spot[j], axis=1) + 1e-9, (i, j)), shape=(len(spot),) * 2).tocsr()
skin.data = np.minimum(skin.data, 0.05)
tip = seat[y.argmax()]
far = dijkstra(skin, directed=False, indices=tip)[seat]
thumb = far < 0.07
# How far round the finger's curl: 0 at the big knuckles, on past half a turn at the tips.
round_ = np.degrees(np.arctan2(-z, x - 0.002)) % 360
finger = ~thumb & (y < 0.0475) & (z < 0.0235) & ~((x > 0.002) & (z > -0.012))


def turn(rot, at):
    global p, q, t
    p = np.einsum("nij,nj->ni", rot, p - at) + at
    q = np.einsum("nij,nj->ni", rot, q)
    t = np.einsum("nij,nj->ni", rot, t)


for (hx, hz), by, a, b in ((END, END_BY, 150, 190), (MIDDLE, MIDDLE_BY, 82, 122)):
    turn(about((0, 1, 0), np.where(finger, ramp(round_, a, b), 0) * by), np.array((hx, 0, hz)))

have, want = THUMB_TIP - THUMB, THUMB_TO - THUMB
have, want = have / np.linalg.norm(have), want / np.linalg.norm(want)
axis = np.cross(have, want)
angle = np.arcsin(np.linalg.norm(axis))
turn(about(axis / np.linalg.norm(axis), (1 - ramp(far, 0.044, 0.092)) * angle), THUMB)

pos[:], nor[:], tan[:, :3] = p, q / np.linalg.norm(q, axis=1)[:, None], t / np.linalg.norm(t, axis=1)[:, None]
a = gltf["accessors"][where["POSITION"]]
a["min"], a["max"] = pos.min(0).tolist(), pos.max(0).tolist()
head = json.dumps(gltf, separators=(",", ":")).encode()
head += b" " * (-len(head) % 4)
with open(OUT, "wb") as f:
    f.write(struct.pack("<4sIIII", b"glTF", 2, 28 + len(head) + len(blob), len(head), 0x4E4F534A) + head)
    f.write(struct.pack("<II", len(blob), 0x004E4942) + bytes(blob))
print(f"{OUT}: {int(finger.sum())} in the fingers, {int(thumb.sum())} in the thumb, thumb turned {np.degrees(angle):.0f}")
