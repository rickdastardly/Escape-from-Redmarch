#!/usr/bin/env python3
"""Fit the packs scavs wear to their backs.

    python3 tools/fit_packs.py            changes assets/characters/worn.glb in place
    python3 tools/fit_packs.py --look x.png   and draws what it did, from the side and the front

tools/render_loadout.py (WORN=...) writes each piece in the space of the bone it rides on, but it
stands the packs a hand's breadth off the back, straps and all. This brings the bag up against the
back and carries the shoulder straps over the shoulders and down the chest, just clear of the
thickest of the bodies without a vest. Run it after that; a second run finds nothing to do.
"""
import json, struct, sys
import numpy as np

HERE = __file__.rsplit("/tools/", 1)[0] if "/tools/" in __file__ else ".."
CHARS = HERE + "/assets/characters/"
WORN = CHARS + "worn.glb"
# (Everyone a pack is ever put on: the first two soldiers have vests built in.)
BODIES = ["soldier_05", "scav_tracksuit", "scav_hoodie", "scav_worker", "scav_flannel", "scav_woodsman"]
# Bone space, centimetres: x up the spine, y forward, z to the side. Where the side of the bag that
# goes against you is in the file, and the middle of the bag.
PACKS = {"hikingpack": (-33.0, 1.5), "assaultpack": (-36.0, 1.0)}
# Whose straps are only a few corners round.
LOOPS = {"hikingpack": True, "assaultpack": False}
KIND = {5121: "u1", 5123: "<u2", 5125: "<u4", 5126: "<f4", 5120: "i1", 5122: "<i2"}
WIDE = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4, "MAT4": 16}


def load(path):
    d = open(path, "rb").read()
    n = struct.unpack("<I", d[12:16])[0]
    return json.loads(d[20:20 + n]), bytearray(d[28 + n:]), 28 + n, d


def read(j, b, i):
    a = j["accessors"][i]
    v = j["bufferViews"][a["bufferView"]]
    t, n = np.dtype(KIND[a["componentType"]]), WIDE[a["type"]]
    at, step = v.get("byteOffset", 0) + a.get("byteOffset", 0), v.get("byteStride", t.itemsize * n)
    where = at + np.arange(a["count"])[:, None] * step + np.arange(t.itemsize * n)
    return np.frombuffer(b, "u1")[where].copy().view(t).reshape(-1, n), where


def surface(p, tri, gap=1.0):
    """Points all over a mesh, about `gap` apart."""
    a, b, c = p[tri[:, 0]], p[tri[:, 1]], p[tri[:, 2]]
    long = np.maximum.reduce([np.linalg.norm(a - b, axis=1), np.linalg.norm(b - c, axis=1), np.linalg.norm(c - a, axis=1)])
    out = [p]
    for k in range(1, int(np.ceil(long.max() / gap)) + 1):
        pick = np.ceil(long / gap) == k
        for u in range(k + 1):
            for v in range(k + 1 - u):
                out.append(a[pick] + (b[pick] - a[pick]) * u / k + (c[pick] - a[pick]) * v / k)
    return np.concatenate(out)


def body(name):
    j, b, _, _ = load(CHARS + name + ".glb")
    skin = j["skins"][0]
    bone = [j["nodes"][i].get("name") for i in skin["joints"]].index("Bip01 Spine2")
    to = read(j, b, skin["inverseBindMatrices"])[0][bone].reshape(4, 4).T
    pts = []
    for m in j["meshes"]:
        for p in m["primitives"]:
            if "JOINTS_0" in p["attributes"]:
                v = read(j, b, p["attributes"]["POSITION"])[0].astype("f4")
                v = (np.c_[v, np.ones(len(v))] @ to.T)[:, :3]
                pts.append(surface(v, read(j, b, p["indices"])[0].reshape(-1, 3).astype(int)))
    pts = np.concatenate(pts)
    return pts[(np.abs(pts[:, 2]) < 19) & (pts[:, 0] > -45) & (pts[:, 0] < 25)]


LO, N = np.array([-46.0, -30.0, -22.0]), np.array([80, 60, 44])


def furthest(pts, axis, sign):
    """A map of how far the body goes along an axis, by where you are on the other two."""
    u, v = [k for k in range(3) if k != axis]
    m = np.full((N[u], N[v]), -np.inf)
    cell = np.floor(pts - LO).astype(int)
    # (And one cell round it, so nothing slips between.)
    for du in (-1, 0, 1):
        for dv in (-1, 0, 1):
            np.maximum.at(m, (np.clip(cell[:, u] + du, 0, N[u] - 1), np.clip(cell[:, v] + dv, 0, N[v] - 1)), pts[:, axis] * sign)
    return lambda p: m[tuple(np.clip(np.floor(p[:, k] - LO[k]).astype(int), 0, N[k] - 1) for k in (u, v))]


def tight(start, end, slab):
    """A strap pulled tight from one place to another, over a slice through the shoulder."""
    around = np.concatenate([np.unique((slab[slab[:, 0] > end[0]] * 2).round() / 2, axis=0), [end]])
    ring, way = [start], np.array([0.3, -1.0])
    while np.linalg.norm(ring[-1] - end) > 1e-6 and len(ring) < 60:
        to = around - ring[-1]
        turn_in = (np.arctan2(way[0] * to[:, 1] - way[1] * to[:, 0], to @ way) + 0.05) % (2 * np.pi)
        turn_in[np.linalg.norm(to, axis=1) < 0.4] = 9
        way = to[turn_in.argmin()]
        ring.append(around[turn_in.argmin()])
    return np.array(ring)


def thread(q, panel, rest, pts):
    """Plain straps, too few corners to push about one by one: lay each along the line a strap would
    take pulled tight, up the back, over the shoulder, down the chest and back under the arm."""
    out = np.empty_like(q)
    slab = pts[(np.abs(pts[:, 2]) > 7) & (np.abs(pts[:, 2]) < 12)][:, :2]
    for sign in (-1.0, 1.0):
        mine = np.where(q[:, 2] * sign > 0)[0]
        v = q[mine]
        lane = np.abs(v[:, 2]).mean()
        # How far round the loop each corner is in the file, and which face of the strap it's on.
        hub = np.array([(v[:, 0].max() + v[:, 0].min()) / 2, panel])
        d = v[:, :2] - hub
        turn, far = np.arctan2(d[:, 1], d[:, 0]), np.linalg.norm(d, axis=1)
        at = np.linspace(0, np.pi, 40)
        mid = np.interp(at, *zip(*[(turn[k].mean(), far[k].mean()) for a in at if (k := np.abs(turn - a) < 0.09).any()]))
        line = hub + np.c_[np.cos(at), np.sin(at)] * mid[:, None]
        run = np.r_[0, np.cumsum(np.linalg.norm(np.diff(line, axis=0), axis=1))]
        t, thick = np.interp(turn, at, run), far - np.interp(turn, at, mid)
        turned = run[np.argmin(np.abs(line[:, 0] + 19) + 99 * (at < 1.2))]
        # The tight line: the hull of a slice through the shoulder, from the bag to the ribs.
        start, end, low = np.array([line[0, 0], rest]), np.array([-17.0, 0.0]), np.array([line[-1, 0], rest])
        end[1] = slab[np.abs(slab[:, 0] - end[0]) < 2, 1].max()
        # (Wrapping: the next corner is always the one that turns least towards the body.)
        ring = tight(start, end, slab)
        ring_run = np.r_[0, np.cumsum(np.linalg.norm(np.diff(ring, axis=0), axis=1))]
        ribs = np.abs(pts[(pts[:, 0] < -18) & (pts[:, 0] > -30) & (pts[:, 2] * sign > 0) & (np.abs(pts[:, 1]) < 5), 2]).max()
        a, c = np.append(end, lane), np.append(low, lane)
        b = np.array([(end[0] + low[0]) / 2, 0.0, 2 * (ribs + 2.6) - lane])

        def spot(u):
            if u <= turned:
                k = u / turned * ring_run[-1]
                return np.array([np.interp(k, ring_run, ring[:, 0]), np.interp(k, ring_run, ring[:, 1]), lane])
            k = (u - turned) / (run[-1] - turned)
            return a * (1 - k) ** 2 + b * 2 * k * (1 - k) + c * k * k

        for n, k in enumerate(mine):
            e = 0.8
            on, along = spot(t[n]), spot(min(t[n] + e, run[-1])) - spot(max(t[n] - e, 0))
            along /= np.linalg.norm(along)
            # Out from the body: away from the shoulder in front, away from the ribs at the side.
            side = np.clip((t[n] - turned) / (run[-1] - turned) * 2.5, 0, 1)
            wide = np.array([0, 0, 1.0]) * (1 - side) + np.array([0.8, 0.6, 0]) * side
            face = np.cross(wide, along)
            face /= np.linalg.norm(face)
            if face @ (on - np.array([0, 0, 0])) < 0:
                face = -face
            wide = np.cross(along, face)
            wide *= np.sign(wide[2] + 1e-9) if side < 0.5 else np.sign(wide[0] + 1e-9)
            # (Standing off a little where it turns under the arm, or the corner sinks in.)
            slack = 1.3 * np.exp(-((t[n] - turned) / 5.0) ** 2)
            new = on + face * (np.clip(thick[n], -0.5, 0.8) + 1.1 + slack) + wide * (np.abs(v[n, 2]) - lane)
            out[k] = new * [1, 1, sign]
    return out


def fit(bag_name, p, nrm, panel, middle, pts):
    front, back, over = furthest(pts, 1, 1), furthest(pts, 1, -1), furthest(pts[pts[:, 0] < 22], 0, 1)
    # (The shoulder's height beside the neck, not the neck's own.)
    top = lambda q: over(np.c_[q[:, :2], np.where(q[:, 2] > 0, 1, -1) * np.maximum(np.abs(q[:, 2]), 9.0)])
    right, left = furthest(pts, 2, 1), furthest(pts, 2, -1)
    bag = p[:, 1] <= panel + 1.5
    spine = -np.array([back(np.array([[x, 0.0, z]]))[0] for x in range(-25, 5) for z in (-6, 0, 6)])
    rest = np.percentile(spine[np.isfinite(spine)], 10) - 0.6
    new = p.copy()
    new[:, 1] += rest - panel
    new[:, 2] -= middle
    s = np.where(~bag)[0]
    if LOOPS[bag_name]:
        new[s] = thread(p[s] - [0, 0, middle], panel, rest, pts)
        return new, bag
    # The straps, let out until they reach round you.
    deep = p[s, 1].max() - panel
    chest = front(np.c_[np.full(2, -8.0), np.zeros(2), [-9.0, 9.0]]).max()
    new[s, 1] = rest + (p[s, 1] - panel) * (chest + 1.5 - rest) / deep
    sign_of = lambda q: np.where(q[:, 2] > 0, 1.0, -1.0)

    def ways_out(q):
        """How deep in the body each point is, up, forward and sideways; and whether it's in at all."""
        up, out = top(q) - q[:, 0], front(q) - q[:, 1]
        side = np.where(q[:, 2] > 0, right(q), left(q)) - np.abs(q[:, 2])
        inside = (up > 0) & (out > 0) & (back(q) + q[:, 1] > 0) & (side > 0)
        side[q[:, 0] > -9] = np.inf
        return np.stack([up, out, side], 1), inside

    for _ in range(3):
        q, m = new[s], nrm[s]
        ways, inside = ways_out(q)
        way, sign = ways.argmin(1), sign_of(q)
        # The face away from you lies a strap's thickness further out than the one against you.
        facing = np.choose(way, [m[:, 0], m[:, 1], m[:, 2] * sign])
        push = ways.min(1) + np.where(facing > 0, 1.3, 0.4)
        for k, (axis, d) in enumerate([(0, 1.0), (1, 1.0), (2, sign)]):
            hit = inside & (way == k)
            new[s[hit], axis] += (push * d)[hit]
    return new, bag


def main():
    j, b, start, whole = load(WORN)
    pts = None
    shown, changed = {}, False
    for m in j["meshes"]:
        if m["name"] not in PACKS:
            continue
        panel, middle = PACKS[m["name"]]
        parts = [(read(j, b, p["attributes"]["POSITION"]), read(j, b, p["attributes"]["NORMAL"])[0], p) for p in m["primitives"]]
        p = np.concatenate([v for (v, _), _, _ in parts])
        tris, base = [], 0
        for (v, _), _, pr in parts:
            tris.append(read(j, b, pr["indices"])[0].reshape(-1, 3).astype(int) + base)
            base += len(v)
        if p[:, 1].max() > -5:
            print(m["name"], "already fitted")
        else:
            pts = np.concatenate([body(n) for n in BODIES]) if pts is None else pts
            p, bag = fit(m["name"], p, np.concatenate([n for _, n, _ in parts]), panel, middle, pts)
            changed, base = True, 0
            raw = np.frombuffer(b, "u1").copy()
            for (v, where), _, pr in parts:
                now = p[base:base + len(v)].astype("<f4")
                raw[where] = now.view("u1").reshape(where.shape)
                a = j["accessors"][pr["attributes"]["POSITION"]]
                a["min"], a["max"] = [float(x) for x in now.min(0)], [float(x) for x in now.max(0)]
                base += len(v)
            b = bytearray(raw.tobytes())
            print(m["name"], "fitted: bag against y", round(float(p[bag, 1].max()), 1), "straps out to", round(float(p[:, 1].max()), 1))
        shown[m["name"]] = (p, np.concatenate(tris))
    if changed:
        text = json.dumps(j, separators=(",", ":")).encode()
        text += b" " * (-len(text) % 4)
        with open(WORN, "wb") as f:
            f.write(struct.pack("<4sII", b"glTF", 2, 28 + len(text) + len(b)) + struct.pack("<I4s", len(text), b"JSON") + text + struct.pack("<I4s", len(b), b"BIN\0") + b)
    if "--look" in sys.argv:
        look(shown, sys.argv[sys.argv.index("--look") + 1])


def look(shown, path):
    """Side, front and back, flat shaded, nearest on top."""
    from PIL import Image
    S, tiles = 7, []
    bodies = {n: body(n) for n in ("scav_worker",)}
    for name, (p, tri) in shown.items():
        for who, bp in bodies.items():
            pack = surface(p, tri, 0.5)
            for axis, sign, u, us in ((2, 1, 1, 1), (1, 1, 2, -1), (1, -1, 2, 1)):
                img, depth = np.full((78 * S, 70 * S, 3), 255, "u1"), np.full((78 * S, 70 * S), -np.inf)
                for q, col, r in ((bp, (150, 160, 170), 4), (pack, (190, 90, 50), 2)):
                    x = ((q[:, u] * us + 35) * S).astype(int)
                    y = ((32 - q[:, 0]) * S).astype(int)
                    d = q[:, axis] * sign
                    order = np.argsort(d)
                    shade = np.clip(0.55 + 0.45 * (d - d.min()) / np.ptp(d), 0, 1)
                    for dx in range(-r, r + 1):
                        for dy in range(-r, r + 1):
                            X, Y = x[order] + dx, y[order] + dy
                            ok = (X >= 0) & (X < 70 * S) & (Y >= 0) & (Y < 78 * S)
                            X, Y, D, O = X[ok], Y[ok], d[order][ok], order[ok]
                            near = D > depth[Y, X]
                            # (Sorted, so the last write to a pixel is the nearest.)
                            depth[Y[near], X[near]] = D[near]
                            img[Y[near], X[near]] = (np.array(col) * shade[O[near]][:, None]).astype("u1")
                tiles.append(img)
    rows = [np.concatenate(tiles[i:i + 3], 1) for i in range(0, len(tiles), 3)]
    Image.fromarray(np.concatenate(rows, 0)).resize((1260, 936)).save(path)


if __name__ == "__main__":
    main()
