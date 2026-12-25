"""second_hand.py <pickaxe.glb as posed by pose_hands.py> <out.glb>: a pickaxe takes two hands. The left
is the right one mirrored, further up the handle and turned so that its arm comes from the left shoulder."""
import json
import struct
import sys

import numpy as np

UP = 0.215                                   # metres up the handle from the right hand
HIP = (-0.45, 0.30, 0.22)                    # weapons.rs, hip_pose
SHOULDER = np.array([-0.52, -0.16, 0.42])    # from the left hand, as you see it

raw = open(sys.argv[1], "rb").read()
n = struct.unpack("<I", raw[12:16])[0]
doc, blob = json.loads(raw[20:20 + n]), raw[28 + n:]
prim = doc["meshes"][0]["primitives"][0]


def read(i):
    a = doc["accessors"][i]
    v = doc["bufferViews"][a["bufferView"]]
    kind = {5126: "<f4", 5125: "<u4", 5123: "<u2"}[a["componentType"]]
    c = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4}[a["type"]]
    return np.frombuffer(blob, kind, a["count"] * c, v.get("byteOffset", 0) + a.get("byteOffset", 0)).reshape(-1, c).copy()


def rot(axis, a):
    c, s = np.cos(a), np.sin(a)
    return np.array({"x": [[1, 0, 0], [0, c, -s], [0, s, c]], "y": [[c, 0, s], [0, 1, 0], [-s, 0, c]], "z": [[c, -s, 0], [s, c, 0], [0, 0, 1]]}[axis])


att = {k: read(i) for k, i in prim["attributes"].items()}
tri = read(prim["indices"]).reshape(-1, 3).astype(np.uint32)
flip = np.array([-1.0, 1.0, 1.0])
p = att["POSITION"] * flip
# Where the arm goes, round the handle, and where it should.
end = p[np.argsort(p[:, 1])[: len(p) // 20]].mean(0)
want = (rot("x", HIP[0]) @ rot("y", HIP[1]) @ rot("z", HIP[2])).T @ SHOULDER
turn = rot("y", np.arctan2(want[0], want[2]) - np.arctan2(end[0], end[2]))
print("arm", end.round(3), "wants", want.round(3), "turned", np.degrees(np.arctan2(want[0], want[2]) - np.arctan2(end[0], end[2])).round(1))
left = {
    "POSITION": p @ turn.T + [0, UP, 0],
    "NORMAL": (att["NORMAL"] * flip) @ turn.T,
    "TEXCOORD_0": att["TEXCOORD_0"],
    "TANGENT": np.concatenate([(att["TANGENT"][:, :3] * flip) @ turn.T, -att["TANGENT"][:, 3:]], 1),
}
out, views, accs = bytearray(), [], []
for k, i in prim["attributes"].items():
    d = np.concatenate([att[k], left[k]]).astype("<f4")
    views.append({"buffer": 0, "byteOffset": len(out), "byteLength": d.nbytes, "target": 34962})
    accs.append({"bufferView": len(views) - 1, "componentType": 5126, "count": len(d), "type": doc["accessors"][i]["type"], **({"min": d.min(0).tolist(), "max": d.max(0).tolist()} if k == "POSITION" else {})})
    prim["attributes"][k] = len(accs) - 1
    out += d.tobytes()
idx = np.concatenate([tri, tri[:, ::-1] + len(p)]).astype("<u4")
views.append({"buffer": 0, "byteOffset": len(out), "byteLength": idx.nbytes, "target": 34963})
accs.append({"bufferView": len(views) - 1, "componentType": 5125, "count": idx.size, "type": "SCALAR"})
prim["indices"] = len(accs) - 1
out += idx.tobytes()
doc.update(bufferViews=views, accessors=accs, buffers=[{"byteLength": len(out)}])
text = json.dumps(doc, separators=(",", ":")).encode()
text += b" " * (-len(text) % 4)
open(sys.argv[2], "wb").write(struct.pack("<4sII", b"glTF", 2, 28 + len(text) + len(out)) + struct.pack("<I4s", len(text), b"JSON") + text + struct.pack("<I4s", len(out), b"BIN\0") + bytes(out))
