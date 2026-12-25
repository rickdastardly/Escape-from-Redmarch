"""Three of the scanned cars sat askew in their files, so their solid boxes didn't match what you
saw. This turns each square to its own axes, puts its body in the middle, and cuts one car's wheels
out as a part of their own for the car that came without any.

    python3 tools/straighten_cars.py assets/vehicles

Run once, on the files as they came from tools/build_vehicles.py.
"""
import json
import os
import struct
import sys

import numpy as np

# Degrees to turn, then metres to move across and along (None: work it out).
CARS = {"sedan_a": (0.0, -0.30, 0.0), "sedan_b": (-29.25, None, None), "crashed": (-15.0, None, None)}


def load(path):
    raw = open(path, "rb").read()
    n = struct.unpack("<I", raw[12:16])[0]
    return json.loads(raw[20:20 + n]), bytearray(raw[28 + n:])


def save(path, doc, blob):
    text = json.dumps(doc, separators=(",", ":")).encode()
    text += b" " * (-len(text) % 4)
    blob = bytes(blob) + b"\0" * (-len(blob) % 4)
    out = struct.pack("<4sII", b"glTF", 2, 28 + len(text) + len(blob))
    out += struct.pack("<I4s", len(text), b"JSON") + text + struct.pack("<I4s", len(blob), b"BIN\0") + blob
    # (A new file, not the old one written over: copies elsewhere may be links to it.)
    open(path + ".new", "wb").write(out)
    os.replace(path + ".new", path)


def view(doc, blob, i):
    a = doc["accessors"][i]
    v = doc["bufferViews"][a["bufferView"]]
    kind = {5126: "<f4", 5125: "<u4", 5123: "<u2"}[a["componentType"]]
    c = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4}[a["type"]]
    size = np.dtype(kind).itemsize
    at = v.get("byteOffset", 0) + a.get("byteOffset", 0)
    return np.ndarray((a["count"], c), kind, blob, at, (v.get("byteStride", 0) or c * size, size))


def islands(p, tri):
    _, same = np.unique(np.round(p * 2000).astype(int), axis=0, return_inverse=True)
    t = same.ravel()[tri]
    lab = np.arange(same.max() + 1)
    while True:
        low, new = lab[t].min(1), lab.copy()
        for c in range(3):
            np.minimum.at(new, t[:, c], low)
        new = new[new]
        if (new == lab).all():
            return lab[same.ravel()]
        lab = new


def main(folder):
    for name, (deg, dx, dz) in CARS.items():
        path = f"{folder}/{name}.glb"
        doc, blob = load(path)
        att = doc["meshes"][0]["primitives"][0]["attributes"]
        p = view(doc, blob, att["POSITION"])
        r = np.radians(deg)
        for key in ("POSITION", "NORMAL", "TANGENT"):
            v = view(doc, blob, att[key])
            x, z = v[:, 0].copy(), v[:, 2].copy()
            v[:, 0], v[:, 2] = x * np.cos(r) + z * np.sin(r), z * np.cos(r) - x * np.sin(r)
        if dx is None:
            # The bodywork below the windows, without doors that hang open.
            body = np.array(p[(p[:, 1] > 0.45) & (p[:, 1] < 0.75) & (abs(p[:, 2]) > 1.3)])
            lo, hi = np.percentile(body[:, [0, 2]], [0.5, 99.5], axis=0)
            dx, dz = -(lo + hi) / 2
        if name == "sedan_b":
            # Its bonnet comes to a point, and it needs lifting to stand on wheels.
            dx, dz = dx - 0.03, dz - 0.114
            p[:, 1] += 0.16
        p[:, 0] += dx
        p[:, 2] += dz
        a = doc["accessors"][att["POSITION"]]
        a["min"], a["max"] = p.min(0).tolist(), p.max(0).tolist()
        print(name, "moved", round(float(dx), 3), round(float(dz), 3))
        save(path, doc, blob)
        if name == "sedan_a":
            wheels(doc, blob, att, f"{folder}/sedan_wheel.glb")


def wheels(doc, blob, att, path):
    """The front left wheel, with its middle at the origin and its face towards -X."""
    p = np.array(view(doc, blob, att["POSITION"]))
    tri = np.array(view(doc, blob, doc["meshes"][0]["primitives"][0]["indices"])).reshape(-1, 3).astype(int)
    lab = islands(p, tri)
    for c in np.unique(lab):
        q = p[lab == c]
        # (The one that stands straight.)
        if len(q) == 220 and np.ptp(q[:, 0]) < 0.26 and q[:, 0].mean() < 0:
            use = np.flatnonzero(lab == c)
            q = (q.min(0) + q.max(0)) / 2
            break
    else:
        raise SystemExit("no wheel")
    new = {int(k): i for i, k in enumerate(use)}
    idx = np.array([[new[int(k)] for k in t] for t in tri if int(t[0]) in new], "<u4")
    out, views, accs, names = bytearray(), [], [], {}
    for key, kind in (("POSITION", "VEC3"), ("NORMAL", "VEC3"), ("TEXCOORD_0", "VEC2"), ("TANGENT", "VEC4")):
        d = np.array(view(doc, blob, att[key]))[use].astype("<f4")
        if key == "POSITION":
            d -= q.astype("<f4")
            print("wheel", np.ptp(d, axis=0))
        views.append({"buffer": 0, "byteOffset": len(out), "byteLength": d.nbytes, "target": 34962})
        accs.append({"bufferView": len(views) - 1, "componentType": 5126, "count": len(d), "type": kind, **({"min": d.min(0).tolist(), "max": d.max(0).tolist()} if key == "POSITION" else {})})
        names[key] = len(accs) - 1
        out += d.tobytes()
    views.append({"buffer": 0, "byteOffset": len(out), "byteLength": idx.nbytes, "target": 34963})
    accs.append({"bufferView": len(views) - 1, "componentType": 5125, "count": idx.size, "type": "SCALAR"})
    out += idx.tobytes()
    save(path, {
        "asset": {"version": "2.0"}, "scene": 0, "scenes": [{"nodes": [0]}], "nodes": [{"mesh": 0, "name": "sedan_wheel"}],
        "meshes": [{"primitives": [{"attributes": names, "indices": len(accs) - 1}]}],
        "accessors": accs, "bufferViews": views, "buffers": [{"byteLength": len(out)}],
    }, out)


if __name__ == "__main__":
    main(sys.argv[1])
