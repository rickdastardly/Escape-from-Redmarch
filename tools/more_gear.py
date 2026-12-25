#!/usr/bin/env python3
"""The raid pack, field rucksack and duffel bag as they're worn, and a chest rig.

    python3 tools/more_gear.py            adds them to assets/characters/worn.glb, in place
    python3 tools/more_gear.py --look x.png   and draws them on somebody

The three bags are the ones that lie on the ground (assets/items/ground.glb), stood against your
back in the space of the bone they ride on, with shoulder straps that go round you. Their pictures
stay in ground.glb: src/ai.rs knows which of its materials each part has. The chest rig is the
pouches and the lower half of the tactical vest, on a pair of straps, and shares its picture.
Run it after fit_packs.py. A second run makes them afresh.
"""
import json, struct, sys
import numpy as np
from fit_packs import BODIES, HERE, WORN, body, load, look, read, tight

GROUND = HERE + "/assets/items/ground.glb"
BACK = -33.0
NEW = ["raidpack", "fieldrucksack", "duffelbag", "chestrig"]


class Part:
    """Corners as (place, normal, tangent with its hand, uv), and the triangles between them."""

    def __init__(self, v, tri, mat):
        self.v, self.tri, self.mat = v, tri, mat

    @staticmethod
    def of(j, b, pr):
        at = pr["attributes"]
        p = read(j, b, at["POSITION"])[0].astype("f8")
        n = read(j, b, at["NORMAL"])[0].astype("f8")
        t = read(j, b, at["TANGENT"])[0].astype("f8") if "TANGENT" in at else np.tile([1.0, 0, 0, 1], (len(p), 1))
        uv = read(j, b, at["TEXCOORD_0"])[0].astype("f8")
        return Part(np.c_[p, n, t, uv], read(j, b, pr["indices"])[0].reshape(-1, 3).astype(int), pr["material"])

    def keep(self, tris):
        """Only those triangles, and the corners they need."""
        used, tri = np.unique(self.tri[tris], return_inverse=True)
        return Part(self.v[used], tri.reshape(-1, 3), self.mat)

    def cut(self, axis, at, below=True):
        """What's on one side of a plane, with a clean edge."""
        d = (self.v[:, axis] - at) * (-1 if below else 1)
        v, out, made = list(self.v), [], {}

        def between(a, b):
            key = (min(a, b), max(a, b))
            if key not in made:
                k = d[a] / (d[a] - d[b])
                made[key] = len(v)
                v.append(self.v[a] + (self.v[b] - self.v[a]) * k)
            return made[key]

        for t in self.tri:
            ring = []
            for a, b in zip(t, np.roll(t, -1)):
                if d[a] >= 0:
                    ring.append(a)
                if (d[a] >= 0) != (d[b] >= 0):
                    ring.append(between(a, b))
            out += [(ring[0], ring[k], ring[k + 1]) for k in range(1, len(ring) - 1)]
        return Part(np.array(v), np.array(out, int).reshape(-1, 3), self.mat).keep(slice(None))


def stand(q, panel, top, scale=1.0):
    """From lying about, in metres with y up and z the way the pouches face, to a back: up is x,
    forward is y. The side that goes against you comes to rest at BACK."""
    to = np.array([[0, 1, 0], [0, 0, -1], [-1, 0, 0]], float)
    q.v[:, :3] = q.v[:, :3] @ to.T * 100 * scale
    q.v[:, 3:6], q.v[:, 6:9] = q.v[:, 3:6] @ to.T, q.v[:, 6:9] @ to.T
    q.v[:, :3] += [top, BACK - panel * 100 * scale, 0]


def rest_at(pts):
    """How far back the bag comes: against the back."""
    near = pts[(np.abs(pts[:, 2]) < 7) & (pts[:, 0] > -25) & (pts[:, 0] < 5)]
    return np.percentile([near[np.floor(near[:, 0]) == x, 1].min() for x in range(-25, 5)], 10) - 0.6


def smooth(line, step=1.0):
    """Evenly spaced, with the corners rounded off."""
    for _ in range(3):
        run = np.r_[0, np.cumsum(np.linalg.norm(np.diff(line, axis=0), axis=1))]
        t = np.linspace(0, run[-1], max(int(run[-1] / step), 4))
        line = np.stack([np.interp(t, run, line[:, k]) for k in range(3)], 1)
        line[1:-1] = (line[:-2] + line[1:-1] * 2 + line[2:]) / 4
    return line


def ribbon(line, out, wide, uv, mat, width=4.4, thick=0.5):
    """A strap along a line. `out` is the way its outer face looks at each point of it, `uv` a patch
    of webbing: (corner, across, along)."""
    v, tri = [], []
    along = np.gradient(line, axis=0)
    along /= np.linalg.norm(along, axis=1)[:, None]
    side = np.cross(along, out)
    side /= np.linalg.norm(side, axis=1)[:, None]
    side *= np.sign((side * wide).sum(1))[:, None]
    face = out - along * (out * along).sum(1)[:, None]
    face /= np.linalg.norm(face, axis=1)[:, None]
    # Round it: outer face, edge, inner face, edge.
    w, h = width / 2, thick / 2
    rim = [(-w, h, 0, 1), (w, h, 0, 1), (w, h, 1, 0), (w, -h, 1, 0), (w, -h, 0, -1), (-w, -h, 0, -1), (-w, -h, -1, 0), (-w, h, -1, 0)]
    flip = np.linalg.det(np.stack([side[0], face[0], along[0]])) < 0
    run = np.r_[0, np.cumsum(np.linalg.norm(np.diff(line, axis=0), axis=1))]
    for n in range(len(line)):
        # (There and back over the patch, so it never runs off it.)
        k = 1 - abs((run[n] / 9.0) % 2 - 1)
        for x, y, nx, ny in rim:
            across = uv[1] * (x / width + 0.5) if ny else uv[1] * 0.04
            v.append(np.r_[line[n] + side[n] * x + face[n] * y, side[n] * nx + face[n] * ny, along[n], 1, uv[0] + across + uv[2] * k])
        if n:
            for e in (0, 2, 4, 6):
                a, b = (n - 1) * 8 + e, n * 8 + e
                quad = [(a, a + 1, b), (a + 1, b + 1, b)]
                tri += [t[::-1] if flip else t for t in quad]
    return Part(np.array(v, float), np.array(tri), mat)


def straps(pts, top, low, rest, uv, mat, lane=9.5):
    """Up from the top of a bag, over the shoulders, down the chest and back under the arms to its foot."""
    out = []
    slab = pts[(np.abs(pts[:, 2]) > 7) & (np.abs(pts[:, 2]) < 12)][:, :2]
    for sign in (-1.0, 1.0):
        end = np.array([-17.0, slab[np.abs(slab[:, 0] + 17) < 2, 1].max()])
        ring = tight(np.array([top, rest]), end, slab)
        ribs = np.abs(pts[(pts[:, 0] < -18) & (pts[:, 0] > -30) & (pts[:, 2] * sign > 0) & (np.abs(pts[:, 1]) < 5), 2]).max()
        a, c = np.append(end, lane), np.array([low, rest, lane + 3])
        b = np.array([(end[0] + low) / 2, 0.0, 2 * (ribs + 2.6) - lane])
        k = np.linspace(0, 1, 24)[1:, None]
        line = smooth(np.r_[np.c_[ring, np.full(len(ring), lane)], a * (1 - k) ** 2 + b * 2 * k * (1 - k) + c * k * k])
        # Out from the body: from its middle over the shoulder, from the ribs at the side.
        hub = np.array([-12.0, 0, 0])
        face = (line - hub) * [1, 1, 0]
        face /= np.linalg.norm(face, axis=1)[:, None]
        past = np.clip((np.cumsum(np.r_[0, np.linalg.norm(np.diff(line, axis=0), axis=1)]) - 48) / 8, 0, 1)[:, None]
        round_you = line * [0, 1, 1]
        round_you /= np.linalg.norm(round_you, axis=1)[:, None]
        face = face * (1 - past) + round_you * past
        wide = np.array([0, 0, 1.0]) * (1 - past) + np.array([1.0, 0, 0]) * past
        line = (line + face / np.linalg.norm(face, axis=1)[:, None] * 0.9)
        out.append(ribbon(line * [1, 1, sign], face * [1, 1, sign], wide, uv, mat))
    return out


def patch(part, want):
    """A small square of the picture out of the middle of the biggest triangle that `want` likes."""
    t = part.v[part.tri]
    area = np.linalg.norm(np.cross(t[:, 1, :3] - t[:, 0, :3], t[:, 2, :3] - t[:, 0, :3]), axis=1) * want(t[:, :, :6].mean(1))
    uv = t[area.argmax()][:, 10:12]
    mid = uv.mean(0)
    r = min(np.linalg.norm(np.cross(np.r_[uv[(k + 1) % 3] - uv[k], 0], np.r_[mid - uv[k], 0])) / np.linalg.norm(uv[(k + 1) % 3] - uv[k]) for k in range(3)) * 0.6
    return mid - r, np.array([2 * r, 0]), np.array([0, 2 * r])


def make():
    pts = np.concatenate([body(n) for n in BODIES])
    rest = rest_at(pts)
    g, gb, _, _ = load(GROUND)
    w, wb, _, _ = load(WORN)
    of = {m["name"]: [Part.of(g, gb, p) for p in m["primitives"]] for m in g["meshes"]}
    gear = {}
    for name, new, panel, top, scale in (("RaidPack", "raidpack", 0.125, -46.0, 1.0), ("FieldRucksack", "fieldrucksack", 0.172, -50.0, 0.92)):
        parts = of[name]
        for q in parts:
            stand(q, panel, top, scale)
        # Its own straps hang flat behind it: off with them, and on with ones that go round you.
        parts = [q.keep((q.v[q.tri][:, :, 1] < BACK + 1.2).all(1)) for q in parts]
        cloth = parts[-1]
        for q in parts:
            q.v[:, 1] += rest - BACK
        gear[new] = parts + straps(pts, 2.0, -40.0, rest, patch(cloth, lambda c: c[:, 4] < -0.5), cloth.mat)
    # The duffel bag, on end with its flat foot against you.
    (q,) = of["Duffel"]
    to = np.array([[0, 0, 1], [0, -1, 0], [1, 0, 0]], float)
    q.v[:, :3] = q.v[:, :3] @ to.T * 92 + [-15.0, rest, 0]
    q.v[:, 3:6], q.v[:, 6:9] = q.v[:, 3:6] @ to.T, q.v[:, 6:9] @ to.T
    gear["duffelbag"] = [q] + straps(pts, 4.0, -38.0, rest, patch(q, lambda c: c[:, 4] < -0.5), q.mat)
    # The chest rig.
    vest = Part.of(w, wb, next(m for m in w["meshes"] if m["name"] == "tacticalvest")["primitives"][0])
    mid = vest.v[vest.tri][:, :, :3].mean(1)
    pouch = (mid[:, 1] > 19.0) & (mid[:, 0] < -4) & (np.abs(mid[:, 2]) < 17)
    can = (mid[:, 1] < -19.0) & (np.abs(mid[:, 2]) < 12)
    uv = patch(vest, lambda c: (c[:, 4] < -0.5) & (c[:, 0] < -8) & (c[:, 1] > -20))
    rig = [vest.keep(pouch).cut(0, -31.0, below=False), vest.keep(~pouch & ~can).cut(0, -10.0).cut(0, -32.0, below=False)]
    for q in rig:
        q.v[:, 0] += 4.0
    slab = pts[(np.abs(pts[:, 2]) > 7) & (np.abs(pts[:, 2]) < 12)][:, :2]
    band = rig[1].v
    edge = [band[(band[:, 0] > -7.5) & (np.abs(np.abs(band[:, 2]) - 9.5) < 3) & (band[:, 1] * s > 0), 1].mean() for s in (-1, 1)]
    for sign in (-1.0, 1.0):
        ring = tight(np.array([-8.0, edge[0]]), np.array([-8.0, edge[1]]), slab)
        line = smooth(np.c_[ring, np.full(len(ring), 9.5)])
        face = (line - [-12.0, 0, 0]) * [1, 1, 0]
        face /= np.linalg.norm(face, axis=1)[:, None]
        rig.append(ribbon((line + face * 0.7) * [1, 1, sign], face, np.array([0, 0, 1.0]), uv, vest.mat, width=4.0))
    gear["chestrig"] = rig
    return gear


def together(parts):
    """Parts with the same picture as one."""
    out = {}
    for q in parts:
        if q.mat in out:
            o = out[q.mat]
            out[q.mat] = Part(np.r_[o.v, q.v], np.r_[o.tri, q.tri + len(o.v)], q.mat)
        else:
            out[q.mat] = q
    return list(out.values())


def main():
    gear = {k: together(v) for k, v in make().items()}
    j, b, _, _ = load(WORN)
    old = [m for m in j["meshes"] if m["name"] in NEW]
    if old:
        # (Made afresh: they're the last things in the file.)
        first = min(p["attributes"]["POSITION"] for m in old for p in m["primitives"])
        b = b[: j["bufferViews"][j["accessors"][first]["bufferView"]]["byteOffset"]]
        j["bufferViews"], j["accessors"] = j["bufferViews"][: j["accessors"][first]["bufferView"]], j["accessors"][:first]
        gone = len(j["meshes"]) - len(old)
        j["meshes"], j["nodes"] = j["meshes"][:gone], [n for n in j["nodes"] if n.get("mesh", 0) < gone]
        j["scenes"][0]["nodes"] = list(range(len(j["nodes"])))
        j["materials"] = [m for m in j["materials"] if m["name"] != "in ground.glb"]
    vest = next(m for m in j["meshes"] if m["name"] == "tacticalvest")["primitives"][0]["material"]
    j["materials"].append({"name": "in ground.glb"})

    def add(a, kind, comp, target):
        b.extend(b"\0" * (-len(b) % 4))
        j["bufferViews"].append({"buffer": 0, "byteOffset": len(b), "byteLength": a.nbytes, "target": target})
        b.extend(a.tobytes())
        j["accessors"].append({"bufferView": len(j["bufferViews"]) - 1, "componentType": comp, "count": len(a), "type": kind} | ({"min": a.min(0).tolist(), "max": a.max(0).tolist()} if kind == "VEC3" else {}))
        return len(j["accessors"]) - 1

    for name, parts in gear.items():
        prims = []
        for q in parts:
            f = lambda a, z: q.v[:, a:z].astype("<f4")
            n = f(3, 6) / np.linalg.norm(f(3, 6), axis=1)[:, None]
            t = f(6, 10)
            t[:, :3] /= np.maximum(np.linalg.norm(t[:, :3], axis=1), 1e-6)[:, None]
            at = {"POSITION": add(f(0, 3), "VEC3", 5126, 34962), "NORMAL": add(n, "VEC3", 5126, 34962), "TEXCOORD_0": add(f(10, 12), "VEC2", 5126, 34962), "TANGENT": add(t, "VEC4", 5126, 34962)}
            prims.append({"attributes": at, "indices": add(q.tri.reshape(-1).astype("<u2"), "SCALAR", 5123, 34963), "material": vest if name == "chestrig" else len(j["materials"]) - 1})
        j["meshes"].append({"name": name, "primitives": prims})
        j["nodes"].append({"mesh": len(j["meshes"]) - 1, "name": name})
        j["scenes"][0]["nodes"].append(len(j["nodes"]) - 1)
        print(name, [(q.mat, len(q.v), len(q.tri)) for q in parts])
    b.extend(b"\0" * (-len(b) % 4))
    j["buffers"][0]["byteLength"] = len(b)
    text = json.dumps(j, separators=(",", ":")).encode()
    text += b" " * (-len(text) % 4)
    with open(WORN, "wb") as f:
        f.write(struct.pack("<4sII", b"glTF", 2, 28 + len(text) + len(b)) + struct.pack("<I4s", len(text), b"JSON") + text + struct.pack("<I4s", len(b), b"BIN\0") + b)
    if "--look" in sys.argv:
        shown = {}
        for name, parts in gear.items():
            base = np.cumsum([0] + [len(q.v) for q in parts])
            shown[name] = (np.concatenate([q.v[:, :3] for q in parts]).astype("f4"), np.concatenate([q.tri + n for q, n in zip(parts, base)]))
        look(shown, sys.argv[sys.argv.index("--look") + 1])


if __name__ == "__main__":
    main()
