#!/usr/bin/env python3
"""longer_sleeves.py [arms .glb ...]: the scanned sleeves end just above the elbow, and a wide
screen shows the open end in the middle of a swing. This carries each one on up the arm.

Run it on files fresh from pose_hands.py (all of assets/characters/arms by default); one that's been
done is left alone. The cloth past the old edge is the cloth before it, mirrored."""
import glob, json, struct, sys
import numpy as np

LONGER, RINGS = 0.16, 4  # metres past the middle of the old edge, and in how many steps
KIND = {5126: "f4", 5123: "u2", 5125: "u4"}
WIDE = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4}


def read(path):
    raw = open(path, "rb").read()
    n = struct.unpack("<I", raw[12:16])[0]
    return json.loads(raw[20:20 + n]), raw[28 + n:]


def loops(pos, tri):
    """The open edges, as lists of (from, to) corners in the direction their triangles go round."""
    _, weld = np.unique(np.round(pos * 1e5).astype(int), axis=0, return_inverse=True)
    weld = weld.reshape(-1)
    edges = {}
    for t in tri:
        for a, b in ((t[0], t[1]), (t[1], t[2]), (t[2], t[0])):
            edges.setdefault(tuple(sorted((weld[a], weld[b]))), []).append((a, b, t))
    open_ = [e[0] for e in edges.values() if len(e) == 1]
    group = {}
    def root(x):
        while group.setdefault(x, x) != x:
            x = group[x]
        return x
    for a, b, _ in open_:
        group[root(weld[a])] = root(weld[b])
    out = {}
    for e in open_:
        out.setdefault(root(weld[e[0]]), []).append(e)
    return out.values(), weld


def longer(v, tri):
    pos = v["POSITION"]
    found, weld = loops(pos, tri)
    add = {k: [] for k in v}
    faces, count = [], len(pos)
    for loop in found:
        at = np.unique([c for e in loop for c in e[:2]])
        size = np.ptp(pos[at], axis=0)
        if len(at) < 30 or np.linalg.norm(size) < 0.12:
            continue  # the ends of the fingers
        # Up the arm: the elbow's bent, and the cut goes straight across just above it.
        mid = pos[at].mean(0)
        near = pos[np.linalg.norm(pos - mid, axis=1) < 0.24]
        axis = np.linalg.svd(pos[at] - mid)[2][2]
        axis *= np.sign(axis @ (mid - near.mean(0)))
        # How the picture runs along the arm at each corner of the edge, from the triangles there.
        run = {c: [] for c in at}
        for a, b, t in loop:
            e1, e2 = pos[t[1]] - pos[t[0]], pos[t[2]] - pos[t[0]]
            d1, d2 = v["TEXCOORD_0"][t[1]] - v["TEXCOORD_0"][t[0]], v["TEXCOORD_0"][t[2]] - v["TEXCOORD_0"][t[0]]
            k, *_ = np.linalg.lstsq(np.stack([e1, e2], 1), axis, rcond=None)
            for c in (a, b):
                run[c].append(k[0] * d1 + k[1] * d2)
        # (All the way round alike, or neighbours would pull the cloth between them about.)
        whole = np.median([g for gs in run.values() for g in gs], axis=0)
        start = {c: 0 for c in at}
        rings = []
        for r in range(1, RINGS + 1):
            ring = {}
            for c in at:
                far = (LONGER - (pos[c] - mid) @ axis) * r / RINGS
                ring[c] = count
                count += 1
                add["POSITION"].append(pos[c] + axis * far)
                add["NORMAL"].append(v["NORMAL"][c])
                add["TEXCOORD_0"].append(v["TEXCOORD_0"][c] - whole * far)
                if "TANGENT" in v:
                    t = v["TANGENT"][c]
                    add["TANGENT"].append(np.append(t[:3] - 2 * (t[:3] @ axis) * axis, -t[3]))
            rings.append(ring)
        before = {c: c for c in at}
        for ring in rings:
            for a, b, _ in loop:
                faces += [(b, a, ring[a]) if before[a] == a else (before[b], before[a], ring[a]), (before[b], ring[a], ring[b])]
            before = ring
        print(f"  {len(at)} corners, along {axis.round(2)}, uv/m {whole.round(2)}, start {mid.round(3)}")
    return {k: np.array(a, "f4").reshape(-1, v[k].shape[1]) for k, a in add.items()}, faces


def main(paths):
    for path in paths:
        j, blob = read(path)
        if j["asset"].get("extras", {}).get("longer"):
            print(path, "done before")
            continue
        def data(i):
            a = j["accessors"][i]
            view = j["bufferViews"][a["bufferView"]]
            at = view.get("byteOffset", 0) + a.get("byteOffset", 0)
            return np.frombuffer(blob, KIND[a["componentType"]], a["count"] * WIDE[a["type"]], at).reshape(-1, WIDE[a["type"]])
        print(path)
        changed = {}
        for mesh in j["meshes"]:
            for p in mesh["primitives"]:
                v = {k: data(i) for k, i in p["attributes"].items()}
                tri = data(p["indices"]).reshape(-1, 3)
                more, faces = longer(v, tri)
                for k, i in p["attributes"].items():
                    changed[i] = np.concatenate([v[k], more[k]]).astype("f4")
                changed[p["indices"]] = np.concatenate([tri, np.array(faces, int).reshape(-1, 3)]).reshape(-1, 1)
        out = b""
        views = []
        for i, a in enumerate(j["accessors"]):
            d = changed.get(i, data(i))
            if a["type"] == "SCALAR":
                d = d.astype("u4" if d.max() > 65535 else "u2")
                a["componentType"] = 5125 if d.dtype == np.uint32 else 5123
            elif "min" in a:
                a["min"], a["max"] = d.min(0).tolist(), d.max(0).tolist()
            view = {k: x for k, x in j["bufferViews"][a["bufferView"]].items() if k == "target"}
            views.append({"buffer": 0, "byteOffset": len(out), "byteLength": d.nbytes, **view})
            a["bufferView"], a["count"] = i, len(d)
            a.pop("byteOffset", None)
            out += d.tobytes() + bytes(-d.nbytes % 4)
        j["bufferViews"], j["buffers"] = views, [{"byteLength": len(out)}]
        j["asset"]["extras"] = {"longer": LONGER}
        text = json.dumps(j, separators=(",", ":")).encode()
        text += b" " * (-len(text) % 4)
        with open(path, "wb") as f:
            f.write(struct.pack("<III", 0x46546C67, 2, 28 + len(text) + len(out)))
            f.write(struct.pack("<II", len(text), 0x4E4F534A) + text + struct.pack("<II", len(out), 0x004E4942) + out)


if __name__ == "__main__":
    main(sys.argv[1:] or sorted(glob.glob("assets/characters/arms/*.glb")))
