"""Pair of arms for a gun that's held like another one, but with the left hand somewhere else on it.

    python3 tools/move_hand.py FROM.glb TO.glb DX DY DZ     (metres, in the view model's space)

Made with it: assets/characters/arms/mp5.glb, from aks74u.glb by 0 -0.006 0.061 (its hand guard is
shorter, so the hand goes further back).
"""
import json
import struct
import sys

import numpy as np

src, out, by = sys.argv[1], sys.argv[2], np.array([float(v) for v in sys.argv[3:6]], np.float32)
d = open(src, "rb").read()
size = struct.unpack("<I", d[12:16])[0]
j, data = json.loads(d[20:20 + size]), bytearray(d[28 + size:])
p = j["meshes"][0]["primitives"][0]


def look(i, kind, n):
    a = j["accessors"][i]
    v = j["bufferViews"][a["bufferView"]]
    return np.ndarray((a["count"] * {"SCALAR": 1, "VEC3": 3}[a["type"]] // n, n), kind, data, v.get("byteOffset", 0) + a.get("byteOffset", 0))


pos, tri = look(p["attributes"]["POSITION"], np.float32, 3), look(p["indices"], np.uint16, 3)
# Which corners hang together. (Ones in the same place count as joined.)
_, same = np.unique((pos * 1e5).round().astype(np.int64), axis=0, return_inverse=True)
part = np.arange(same.max() + 1)
same = same.reshape(-1)
while True:
    t = part[same[tri]]
    low = t.min(1)
    new = part.copy()
    for k in range(3):
        np.minimum.at(new, same[tri[:, k]], low)
    new = new[new]
    if (new == part).all():
        break
    part = new
ids = part[same]
# The right arm comes first in the file, as src/gun_anim.rs has it.
left = ids != ids[0]
assert len(set(ids[np.unique(tri)])) == 2, "not two arms"
pos[left] += by
a = j["accessors"][p["attributes"]["POSITION"]]
a["min"], a["max"] = [float(v) for v in pos.min(0)], [float(v) for v in pos.max(0)]
text = json.dumps(j, separators=(",", ":")).encode()
text += b" " * (-len(text) % 4)
open(out, "wb").write(b"glTF" + struct.pack("<II", 2, 28 + len(text) + len(data)) + struct.pack("<I", len(text)) + b"JSON" + text + struct.pack("<I", len(data)) + b"BIN\0" + bytes(data))
print("moved", int(left.sum()), "of", len(pos))
