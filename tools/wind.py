"""Turns over the faces of a .glb that are wound against their own normals, in place.

python3 tools/wind.py assets/vehicles/*.glb

Models made to be drawn from both sides often have whole mirrored parts inside out (the pickup's
right-hand door, a sedan's far wing). Drawn two-sided they show, but lit from the wrong side.
"""
import json, struct, sys
import numpy as np

SIZE = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4}
KIND = {5126: "<f4", 5123: "<u2", 5125: "<u4", 5121: "u1"}

for path in sys.argv[1:]:
    data = bytearray(open(path, "rb").read())
    n = struct.unpack("<I", data[12:16])[0]
    head = json.loads(data[20:20 + n]); start = 28 + n
    def view(i):
        a = head["accessors"][i]; v = head["bufferViews"][a["bufferView"]]
        assert v.get("byteStride") in (None, SIZE[a["type"]] * np.dtype(KIND[a["componentType"]]).itemsize), "interleaved"
        at = start + v.get("byteOffset", 0) + a.get("byteOffset", 0); c = SIZE[a["type"]]
        return np.frombuffer(data, KIND[a["componentType"]], a["count"] * c, at).reshape(-1, c)
    turned = total = 0
    for m in head["meshes"]:
        for p in m["primitives"]:
            v, nrm, tri = view(p["attributes"]["POSITION"]), view(p["attributes"]["NORMAL"]), view(p["indices"]).reshape(-1, 3)
            face = np.cross(v[tri[:, 1]] - v[tri[:, 0]], v[tri[:, 2]] - v[tri[:, 0]])
            wrong = (face * nrm[tri].sum(1)).sum(1) < 0
            tri[wrong] = tri[wrong][:, ::-1]
            turned += wrong.sum(); total += len(tri)
    if turned: open(path, "wb").write(data)
    print(path, turned, "of", total, "turned over")
