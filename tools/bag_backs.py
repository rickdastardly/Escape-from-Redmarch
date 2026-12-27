"""Give the packs in gear.glb a back. They're built up from the side that shows when they're worn,
and open where they lie against you, so you could see into one lying on the ground.

    python3 tools/bag_backs.py assets/characters/gear.glb [OUT.glb]

Run it after tools/more_gear.py. A file that's been through it is left alone.
"""
import json
import struct
import sys
from collections import Counter

import numpy as np

PACKS = "drawstring daypack schoolbag tacsling satchel patrolpack medicpack mountainpack scoutraid framepack trapperpack rolltop".split()
KIND = {5123: np.uint16, 5125: np.uint32, 5126: np.float32}
WIDE = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4}

src = sys.argv[1]
out = sys.argv[2] if len(sys.argv) > 2 else src
d = open(src, "rb").read()
size = struct.unpack("<I", d[12:16])[0]
j, data = json.loads(d[20:20 + size]), bytearray(d[28 + size:])
if "backs" in j["asset"].get("extras", {}):
    sys.exit("They have their backs already.")
j["asset"]["extras"] = {"backs": True}


def get(i):
    a = j["accessors"][i]
    v = j["bufferViews"][a["bufferView"]]
    k = np.dtype(KIND[a["componentType"]])
    n = WIDE[a["type"]]
    at = v.get("byteOffset", 0) + a.get("byteOffset", 0)
    return np.ndarray((a["count"], n), k, bytes(data), at, (v.get("byteStride", k.itemsize * n), k.itemsize)).copy()


def put(i, x):
    """The accessor's new contents, at the end of the file."""
    a = dict(j["accessors"][i])
    data.extend(b"\0" * (-len(data) % 4))
    j["bufferViews"].append({"buffer": 0, "byteOffset": len(data), "byteLength": x.nbytes, "target": 34963 if a["type"] == "SCALAR" else 34962})
    data.extend(x.tobytes())
    a.update(bufferView=len(j["bufferViews"]) - 1, count=len(x))
    a.pop("byteOffset", None)
    if "min" in a:
        a["min"], a["max"] = x.min(0).tolist(), x.max(0).tolist()
    j["accessors"].append(a)
    return len(j["accessors"]) - 1


def rim(pos, tri):
    """The biggest flat opening that faces your back: its corners in order, and how deep it is."""
    _, first, same = np.unique((pos * 50).round().astype(int), axis=0, return_index=True, return_inverse=True)
    t = same.reshape(-1)[tri]
    t = t[(t[:, 0] != t[:, 1]) & (t[:, 1] != t[:, 2]) & (t[:, 0] != t[:, 2])]
    edges = Counter(tuple(sorted(e)) for a in t.tolist() for e in ((a[0], a[1]), (a[1], a[2]), (a[2], a[0])))
    near = {}
    for a, b in (e for e, n in edges.items() if n == 1):
        near.setdefault(a, []).append(b)
        near.setdefault(b, []).append(a)
    best, size = None, 0
    seen = set()
    for s in near:
        if s in seen:
            continue
        loop, at = [], s
        while at is not None:
            loop.append(at)
            seen.add(at)
            at = next((n for n in near[at] if n not in seen), None)
        p = pos[first[loop]]
        # (Behind each pocket is the bag itself.)
        if len(loop) < 8 or np.ptp(p[:, 1]) > 0.05 or p[0, 1] < -16:
            continue
        x, z = p[:, 0], p[:, 2]
        area = abs((x * np.roll(z, -1) - z * np.roll(x, -1)).sum()) / 2
        if area > size:
            best, size = first[loop], area
    return best, size


for node in j["nodes"]:
    if node.get("name", "").lower() not in PACKS:
        continue
    p = j["meshes"][node["mesh"]]["primitives"][0]
    at = {k: get(i) for k, i in p["attributes"].items()}
    tri = get(p["indices"]).reshape(-1, 3)
    pos, uv = at["POSITION"], at["TEXCOORD_0"]
    loop, area = rim(pos, tri)
    if loop is None or area < 300:
        sys.exit(f"{node['name']} has no opening to close")
    # The cloth of the bag's own side, at the size it is there. It runs there and back over the
    # patch of the picture that the bag uses, so it never runs off it.
    group = {int(v) for v in loop}
    for _ in range(3):
        hit = np.isin(tri, list(group)).any(1)
        group |= {int(v) for v in tri[hit].reshape(-1)}
    patch = uv[sorted(group)]
    lo, wide = patch.min(0), np.maximum(np.ptp(patch, axis=0), 1e-4)
    side = tri[np.isin(tri, sorted(group)).all(1)]
    e, u = pos[side[:, 1]] - pos[side[:, 0]], uv[side[:, 1]] - uv[side[:, 0]]
    long = np.linalg.norm(e, axis=1) > 0.2
    per = float(np.median(np.linalg.norm(u[long], axis=1) / np.linalg.norm(e[long], axis=1)))
    rim_at = pos[loop]
    ring = np.vstack([rim_at, rim_at.mean(0)])
    flat = (ring[:, [2, 0]] - ring[:, [2, 0]].min(0)) * per / wide
    back = lo + wide * (1 - abs(1 - flat % 2))
    new = {"POSITION": ring, "TEXCOORD_0": back, "NORMAL": np.tile([0, 1, 0], (len(ring), 1)), "TANGENT": np.tile([0, 0, 1, 1], (len(ring), 1))}
    n = len(loop)
    a, b = np.arange(n), (np.arange(n) + 1) % n
    fan = np.stack([a, b, np.full(n, n)], 1)
    q = ring[fan]
    if np.cross(q[:, 1] - q[:, 0], q[:, 2] - q[:, 0])[:, 1].sum() < 0:
        fan = fan[:, ::-1]
    for k in p["attributes"]:
        more = new.get(k)
        if more is None:
            more = np.repeat(at[k][loop[:1]], n + 1, 0)
        p["attributes"][k] = put(p["attributes"][k], np.vstack([at[k], more.astype(at[k].dtype)]))
    p["indices"] = put(p["indices"], np.vstack([tri, (fan + len(pos)).astype(tri.dtype)]).reshape(-1, 1))
    print(node["name"], "closed:", n, "corners,", round(area), "square cm, patch", wide.round(3), "per cm", round(per, 4))

# What's been replaced goes.
assert not j.get("skins") and not j.get("animations")
prims = [p for m in j["meshes"] for p in m["primitives"]]
used = sorted({i for p in prims for i in [p["indices"], *p["attributes"].values()]})
place = {old: new for new, old in enumerate(used)}
for p in prims:
    p["indices"], p["attributes"] = place[p["indices"]], {k: place[i] for k, i in p["attributes"].items()}
j["accessors"] = [j["accessors"][i] for i in used]
views = [*j["accessors"], *(i for i in j.get("images", []) if "bufferView" in i)]
kept, whole = {}, bytearray()
for v in views:
    old = v["bufferView"]
    if old not in kept:
        b = j["bufferViews"][old]
        whole.extend(b"\0" * (-len(whole) % 4))
        start = b.get("byteOffset", 0)
        kept[old] = (len(kept), {**b, "byteOffset": len(whole)})
        whole.extend(data[start:start + b["byteLength"]])
    v["bufferView"] = kept[old][0]
j["bufferViews"], data = [b for _, b in kept.values()], whole
j["buffers"][0]["byteLength"] = len(data)
data.extend(b"\0" * (-len(data) % 4))
text = json.dumps(j, separators=(",", ":")).encode()
text += b" " * (-len(text) % 4)
with open(out, "wb") as f:
    f.write(b"glTF" + struct.pack("<II", 2, 28 + len(text) + len(data)) + struct.pack("<I", len(text)) + b"JSON" + text)
    f.write(struct.pack("<I", len(data)) + b"BIN\0" + data)
