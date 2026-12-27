"""Finds normals that point into a model instead of out of it, and turns them round.

    python3 tools/right_way_out.py FILE.glb [OUT.glb]

A surface like that is lit from behind: black on the sunny side. Exporters leave them on pieces
that were mirrored. With no OUT it only counts them.
"""
import json
import struct
import sys

import numpy as np

KINDS = {5121: np.uint8, 5123: np.uint16, 5125: np.uint32, 5126: np.float32}
WIDE = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4}


def look(j, data, i):
    """A view into the file of what accessor `i` holds."""
    a = j["accessors"][i]
    v = j["bufferViews"][a["bufferView"]]
    kind, n = np.dtype(KINDS[a["componentType"]]), WIDE[a["type"]]
    step = v.get("byteStride", kind.itemsize * n)
    return np.ndarray((a["count"], n), kind, data, v.get("byteOffset", 0) + a.get("byteOffset", 0), (step, kind.itemsize))


d = open(sys.argv[1], "rb").read()
size = struct.unpack("<I", d[12:16])[0]
j, data = json.loads(d[20:20 + size]), bytearray(d[28 + size:])
done = set()
for m in j["meshes"]:
    turned = total = 0
    for p in m["primitives"]:
        at = p["attributes"]
        if at["NORMAL"] in done or "indices" not in p:
            continue
        done.add(at["NORMAL"])
        where, normal, tri = look(j, data, at["POSITION"]), look(j, data, at["NORMAL"]), look(j, data, p["indices"]).reshape(-1, 3)
        a, b, c = (where[tri[:, k]].astype(np.float64) for k in range(3))
        face = np.cross(b - a, c - a)
        out = np.zeros((len(where), 3))
        for k in range(3):
            np.add.at(out, tri[:, k], face)
        # (Clearly the other way: a sharp corner that's shared can lean a little past square.)
        long = np.linalg.norm(out, axis=1)
        wrong = (out * normal).sum(1) < -0.5 * long
        normal[wrong] *= -1
        turned, total = turned + int(wrong.sum()), total + len(wrong)
    if turned:
        print(f"{sys.argv[1].split('/')[-1]}: {m['name']}: {turned} of {total} were inside out")
if len(sys.argv) > 2:
    open(sys.argv[2], "wb").write(d[:28 + size] + bytes(data))
