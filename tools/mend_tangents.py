"""Give every corner of a model a whole tangent.

    python3 tools/mend_tangents.py assets/vehicles/*.glb

Where a triangle's picture coordinates are all in one place there's no telling which way its tangent
goes, and some makers write (0, 0, 0). A graphics card turns that into "not a number", and one such
pixel can spread until the whole screen is black. Any direction square to the normal will do.
`cargo test` looks for any that are left (models.rs).
"""
import json
import struct
import sys

import numpy as np

KIND = {5126: "f4", 5123: "u2", 5125: "u4", 5121: "u1"}
WIDE = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4}


def mended(t, n):
    """Tangents (x, y, z, hand) with the broken ones put right, and how many there were."""
    t = np.array(t, float)
    size = np.linalg.norm(t[:, :3], axis=1)
    bad = ~np.isfinite(t).all(1) | ~np.isfinite(size) | (np.abs(size - 1) > 0.1)
    bad |= np.abs((np.nan_to_num(t[:, :3]) * n).sum(1)) > 0.99
    if bad.any():
        m = n[bad]
        across = np.where(np.abs(m[:, :1]) < 0.7, [[1.0, 0, 0]], [[0, 1.0, 0]])
        s = np.cross(across, m)
        s /= np.maximum(np.linalg.norm(s, axis=1, keepdims=True), 1e-9)
        t[bad] = np.c_[s, np.where(t[bad][:, 3] < 0, -1.0, 1.0)]
    return t, int(bad.sum())


def mend(path):
    d = bytearray(open(path, "rb").read())
    n = struct.unpack("<I", d[12:16])[0]
    j = json.loads(d[20:20 + n])
    start, total = 28 + n, 0

    def there(i):
        a = j["accessors"][i]
        v = j["bufferViews"][a["bufferView"]]
        k = WIDE[a["type"]]
        assert a["componentType"] == 5126 and v.get("byteStride", k * 4) == k * 4, "not packed floats"
        return np.frombuffer(d, KIND[5126], a["count"] * k, start + v.get("byteOffset", 0) + a.get("byteOffset", 0)).reshape(-1, k)

    for m in j.get("meshes", []):
        for p in m["primitives"]:
            a = p["attributes"]
            if "TANGENT" in a and "NORMAL" in a:
                t = there(a["TANGENT"])
                new, bad = mended(t, there(a["NORMAL"]))
                if bad:
                    t[:] = new
                    total += bad
    if total:
        open(path, "wb").write(d)
        print(path, total)


if __name__ == "__main__":
    for path in sys.argv[1:]:
        mend(path)
