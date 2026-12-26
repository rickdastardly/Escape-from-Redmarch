"""How make_gear.py sews: a body to fit to, and sheets, pouches, straps, buckles and tubes that lie
on it. Everything's in the space of the bone it rides on, in centimetres: x up the spine, y forward,
z to the side. (numpy only; Blender's own Python runs it too.)"""
import os, sys
import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from gear_cloth import BANDS, CM, GREY, N
from fit_packs import BODIES, CHARS, load, read, surface


def dye(hexed):
    """What to multiply the plain cloth by to get a colour."""
    c = np.array([int(hexed[i:i + 2], 16) / 255 for i in (0, 2, 4)])
    return np.where(c <= 0.04045, c / 12.92, ((c + 0.055) / 1.055) ** 2.4) / GREY


PLAIN = np.ones(3)


def points(name, bone, parts):
    """The surface of one of the bodies in a bone's own space, leaving out what `parts` moves."""
    j, b, _, _ = load(CHARS + name + ".glb")
    skin = j["skins"][0]
    names = [j["nodes"][i].get("name", "") for i in skin["joints"]]
    to = read(j, b, skin["inverseBindMatrices"])[0][names.index(bone)].reshape(4, 4).T
    skip = np.array([any(p in n for p in parts) for n in names])
    out = []
    for m in j["meshes"]:
        for p in m["primitives"]:
            at = p["attributes"]
            if "JOINTS_0" not in at:
                continue
            v = (np.c_[read(j, b, at["POSITION"])[0].astype("f4"), np.ones(j["accessors"][at["POSITION"]]["count"])] @ to.T)[:, :3]
            w, k = read(j, b, at["WEIGHTS_0"])[0].astype(float), read(j, b, at["JOINTS_0"])[0].astype(int)
            w /= w.sum(1, keepdims=True)
            off = (w * skip[k]).sum(1) > 0.35
            t = read(j, b, p["indices"])[0].reshape(-1, 3).astype(int)
            t = t[~off[t].any(1)]
            if len(t):
                used, t = np.unique(t, return_inverse=True)
                out.append(surface(v[used], t.reshape(-1, 3)))
    return np.concatenate(out)


def apart(c):
    """In order, with nothing closer than a few millimetres to the last."""
    c = np.sort(c)
    keep = [c[0]]
    for a in c[1:-1]:
        if a - keep[-1] > 0.35 and c[-1] - a > 0.35:
            keep.append(a)
    return np.array(keep + [c[-1]])


def hull(p):
    """Round the outside of some points on a plane, anticlockwise."""
    p = np.unique(p, axis=0)
    def half(q):
        h = []
        for a in q:
            while len(h) > 1 and np.cross(h[-1] - h[-2], a - h[-2]) <= 0:
                h.pop()
            h.append(a)
        return h[:-1]
    return np.array(half(p) + half(p[::-1]))


class Torso:
    """A shirt pulled tight round the thickest of everybody. `at(s, x, off)` is a place `s` cm round
    from the breastbone, at height `x`, standing `off` cm out from it."""

    LOW, HIGH = -46, 22
    # Heights are given from the armpits.
    RAISE = 7.0

    def __init__(self):
        pts = np.concatenate([points(n, "Bip01 Spine2", ("Arm", "Hand", "Finger", "Forearm", "Head", "Neck", "Thigh", "Calf", "Foot")) for n in BODIES])
        self.pts = pts
        xs = np.arange(self.LOW, self.HIGH + 1)
        self.mid = 1.5
        ang = np.linspace(-np.pi, np.pi, 181)
        R = np.zeros((len(xs), len(ang)))
        for i, x in enumerate(xs):
            q = pts[np.abs(pts[:, 0] - x) < 1.0][:, [2, 1]] - [0, self.mid]
            h = hull(q)
            h = np.concatenate([h, h[:1]])
            for k in range(len(ang)):
                d = np.array([np.sin(ang[k]), np.cos(ang[k])])
                a, e = h[:-1], h[1:] - h[:-1]
                den = d[0] * e[:, 1] - d[1] * e[:, 0]
                with np.errstate(all="ignore"):
                    t, u = (a[:, 0] * e[:, 1] - a[:, 1] * e[:, 0]) / den, (a[:, 0] * d[1] - a[:, 1] * d[0]) / den
                ok = (t > 0) & (u >= -1e-6) & (u <= 1 + 1e-6)
                R[i, k] = t[ok].max() if ok.any() else np.nan
        for r in R:
            bad = np.isnan(r)
            r[bad] = np.interp(ang[bad], ang[~bad], r[~bad])
        R = (R + R[:, ::-1]) / 2
        # Never tighter than a little higher up or down.
        for _ in range(2):
            R = np.maximum(R, 0.5 * (np.roll(R, 2, 0) + np.roll(R, -2, 0)))
            R[:2], R[-2:] = R[2], R[-3]
        g = np.exp(-0.5 * (np.arange(-5, 6) / 2.2) ** 2)
        g /= g.sum()
        pad = np.pad(R, ((5, 5), (0, 0)), "edge")
        R = np.stack([np.convolve(pad[:, k], g, "valid") for k in range(R.shape[1])], 1)
        self.xs, self.ang, self.R = xs.astype(float), ang, R
        y, z = R * np.cos(ang), R * np.sin(ang)
        step = np.hypot(np.diff(y, axis=1), np.diff(z, axis=1))
        self.S = np.concatenate([np.zeros((len(xs), 1)), np.cumsum(step, 1)], 1)
        self.S -= self.S[:, 90:91]
        # Half way round, at the height of the ribs.
        self.half = float(self.S[int(-20 - self.LOW), -1])

    def base(self, s, x):
        s, x = np.broadcast_arrays(np.asarray(s, float), np.asarray(x, float))
        s, x = (s + self.half) % (2 * self.half) - self.half, x + self.RAISE
        f = np.clip(x - self.LOW, 0, len(self.xs) - 1.001)
        i, t = f.astype(int), f - f.astype(int)
        out = np.zeros(s.shape + (3,))
        # Round the back is measured from the breastbone too, so scale each row to the ribs' own size.
        for row, w in ((i, 1 - t), (i + 1, t)):
            flat, sf = row.ravel(), s.ravel()
            a = np.empty(len(sf))
            for r in np.unique(flat):
                m = flat == r
                k = self.S[r, -1] / self.half
                u = np.where(np.abs(sf[m]) < 14, sf[m], np.sign(sf[m]) * (14 + (np.abs(sf[m]) - 14) * (self.S[r, -1] - 14) / (self.half - 14)))
                a[m] = np.interp(u, self.S[r], self.ang)
            rad = np.array([np.interp(q, self.ang, self.R[r]) for q, r in zip(a, flat)])
            p = np.stack([np.zeros_like(a), self.mid + rad * np.cos(a), rad * np.sin(a)], -1).reshape(s.shape + (3,))
            out += p * w[..., None]
        out[..., 0] = x
        return out

    def at(self, s, x, off=0.0):
        e = 0.8
        du = self.base(np.asarray(s) + e, x) - self.base(np.asarray(s) - e, x)
        dv = self.base(s, np.asarray(x) + e) - self.base(s, np.asarray(x) - e)
        n = np.cross(dv, du)
        n /= np.linalg.norm(n, axis=-1, keepdims=True) + 1e-9
        p = self.base(s, x)
        out = p - np.array([0, self.mid, 0])
        out[..., 0] = 0
        n *= np.sign((n * out).sum(-1, keepdims=True) + 1e-9)
        return p + n * np.broadcast_to(np.asarray(off, float), n.shape[:-1])[..., None]


class Skull:
    """A stocking pulled over everybody's head at once. `s` is cm round from the nose and `x` cm up from
    the level of the ears, on a ball 10 cm across the middle."""

    MID = np.array([11.5, -0.6, 0.0])

    def __init__(self):
        self.lon, self.lat = np.linspace(-np.pi, np.pi, 73), np.linspace(-np.pi / 2, np.pi / 2, 37)
        all_ = np.array([self.round(n) for n in BODIES])
        # Close over the face, which is much the same on everybody; over nearly all the hair behind.
        face = np.clip((np.cos(self.lon) - 0.05) / 0.45, 0, 1)[None] * np.clip((0.42 - self.lat) / 0.25, 0, 1)[:, None]
        R = np.percentile(all_, 55, axis=0) * face + np.percentile(all_, 82, axis=0) * (1 - face)
        R = (R + R[:, ::-1]) / 2
        for _ in range(3):
            q = np.pad(R, 1, "wrap")
            q[0], q[-1] = q[1], q[-2]
            R = np.maximum(R * 0.99, (q[:-2, 1:-1] + q[2:, 1:-1] + q[1:-1, :-2] + q[1:-1, 2:] + 2 * q[1:-1, 1:-1]) / 6)
        self.R = R

    def round(self, name):
        """How far out one head goes, every way there is."""
        d = points(name, "Bip01 Head", ("Spine", "Clavicle", "Arm", "Hand", "Finger", "Thigh", "Calf", "Foot", "Pelvis", "Toe", "Neck"))
        d = d[d[:, 0] > -2] - self.MID
        size = np.linalg.norm(d, axis=1)
        d /= size[:, None]
        R = np.full((37, 73), np.nan)
        for i, a in enumerate(self.lat):
            for k, o in enumerate(self.lon):
                near = d @ np.array([np.sin(a), np.cos(a) * np.cos(o), np.cos(a) * np.sin(o)]) > 0.9945
                if near.sum() > 2:
                    R[i, k] = np.percentile(size[near], 92)
        for r in R.T:
            bad = np.isnan(r)
            r[bad] = np.interp(self.lat[bad], self.lat[~bad], r[~bad]) if (~bad).any() else 9.5
        return R

    def at(self, s, x, off=0.0):
        s, x, off = np.broadcast_arrays(*(np.asarray(v, float) for v in (s, x, off)))
        o, a = (s / 10 + np.pi) % (2 * np.pi) - np.pi, np.clip(x / 10, -np.pi / 2, np.pi / 2)
        i, k = (a + np.pi / 2) / np.pi * 36, (o + np.pi) / (2 * np.pi) * 72
        i0, k0 = np.clip(i.astype(int), 0, 35), np.clip(k.astype(int), 0, 71)
        t, u = i - i0, k - k0
        R = self.R
        r = (R[i0, k0] * (1 - t) + R[i0 + 1, k0] * t) * (1 - u) + (R[i0, k0 + 1] * (1 - t) + R[i0 + 1, k0 + 1] * t) * u
        return self.MID + np.stack([np.sin(a), np.cos(a) * np.cos(o), np.cos(a) * np.sin(o)], -1) * (r + off)[..., None]


class Flat:
    """A flat face to sew on: `at(s, x, off)` with s to the side, x up and off out of it."""

    def __init__(self, origin, side, up=(1, 0, 0), bend=0.0):
        self.o, self.a, self.u = (np.array(v, float) for v in (origin, side, up))
        self.n, self.bend = np.cross(self.u, self.a), bend

    def facing(self, way):
        if self.n @ np.array(way, float) < 0:
            self.n = -self.n
        return self

    def at(self, s, x, off=0.0):
        s, x, off = np.broadcast_arrays(*(np.asarray(v, float) for v in (s, x, off)))
        return self.o + s[..., None] * self.a + x[..., None] * self.u + (off - self.bend * s * s)[..., None] * self.n


class Sewing:
    """What's been made so far."""

    def __init__(self, seed=1):
        self.v, self.n, self.uv, self.c, self.t, self.count = [], [], [], [], [], 0
        self.rng = np.random.default_rng(seed)

    def patch(self, p, uv, colour, out=None, away=None, wrap=False):
        """A grid of points as cloth, smooth all over, facing `out` (a grid) or away from a point."""
        h, w = p.shape[:2]
        i = np.arange(h * w).reshape(h, w)
        q = np.stack([i[:-1, :-1], i[:-1, 1:], i[1:, 1:], i[1:, :-1]], -1).reshape(-1, 4)
        t = np.concatenate([q[:, [0, 1, 2]], q[:, [0, 2, 3]]])
        f = p.reshape(-1, 3)
        fn = np.cross(f[t[:, 1]] - f[t[:, 0]], f[t[:, 2]] - f[t[:, 0]])
        size = np.linalg.norm(fn, axis=1)
        t, fn = t[size > 1e-5], fn[size > 1e-5]
        want = out.reshape(-1, 3)[t].mean(1) if out is not None else f[t].mean(1) - (away if away is not None else f.mean(0))
        if (fn * want).sum() < 0:
            t, fn = t[:, ::-1], -fn
        # Corners in the same place share a normal, so that nothing shows a seam.
        key = np.unique(np.round(f, 3), axis=0, return_inverse=True)[1].ravel()
        n = np.zeros((key.max() + 1, 3))
        for k in range(3):
            np.add.at(n, key[t[:, k]], fn)
        n = n[key]
        n /= np.linalg.norm(n, axis=1, keepdims=True) + 1e-9
        self.v.append(f), self.n.append(n), self.uv.append(uv.reshape(-1, 2))
        self.c.append(np.broadcast_to(np.asarray(colour, float), (h, w, 3)).reshape(-1, 3) if np.ndim(colour) != 3 else colour.reshape(-1, 3))
        self.t.append(t + self.count)
        self.count += h * w

    def stuff(self, a, b, band):
        """Where in the sheet cloth `a` cm along and `b` cm across is cut from. For anything but cloth,
        `b` runs 0 to 1 across the band."""
        top, low = BANDS[band]
        if band == "cloth":
            high = (low - top) / CM
            b = b - b.min()
            room = high - b.max()
            b = b + self.rng.uniform(0.2, room - 0.2) if room > 0.5 else 0.2 + b * (high - 0.4) / b.max()
            v = (top + b * CM) / N
        else:
            v = (top + 1.5 + b * (low - top - 3)) / N
        return np.stack([a * CM / N + self.rng.uniform(0, 1), v], -1)

    def sheet(self, m, rows, colour, thick=0.7, off=0.35, band="cloth", nu=13, lump=0.0, edge=None):
        """Cloth lying on `m`: `rows` is [(x, left, right)], low to high. Rounded off at its edge, and
        bound with tape there if `edge` is a colour."""
        r = np.array(rows, float)
        xs = np.unique(np.concatenate([r[:, 0], np.arange(r[0, 0], r[-1, 0], 1.7)]))
        l, k = np.interp(xs, r[:, 0], r[:, 1]), np.interp(xs, r[:, 0], r[:, 2])
        u = np.linspace(0, 1, nu)
        # The rim: in to the body all round.
        S, X = l[:, None] + (k - l)[:, None] * u, np.repeat(xs[:, None], nu, 1)
        off_ = np.full(S.shape, off + thick)
        if lump:
            off_ += lump * np.sin(np.pi * u)[None] * np.sin(np.pi * (xs - xs[0]) / (xs[-1] - xs[0]))[:, None]
        S, X, off_ = (np.pad(a, 1, "edge") for a in (S, X, off_))
        off_[0], off_[-1], off_[:, 0], off_[:, -1] = 0, 0, 0, 0
        p = m.at(S, X, off_)
        up = m.at(S, X, off_ + 1) - p
        self.patch(p, self.stuff(S, X, band) if band == "cloth" else self.stuff(S, (X - xs[0]) / np.ptp(xs), band), colour, out=up)
        if edge is not None:
            ring = [(a, x) for a, x in zip(l, xs)] + [(a, xs[-1]) for a in np.linspace(l[-1], k[-1], 7)[1:-1]] + [(a, x) for a, x in zip(k[::-1], xs[::-1])] + [(a, xs[0]) for a in np.linspace(k[0], l[0], 7)[1:]]
            self.belt(m, ring, 1.5, edge, off=off + thick, thick=0.18, band="tape")

    def belt(self, m, path, wide, colour, off=0.0, thick=0.22, band="web"):
        """Webbing along a line drawn on `m`, as (s, x)."""
        q = np.array(path, float)
        d = np.r_[0, np.cumsum(np.hypot(*np.diff(q, axis=0).T))]
        n = max(3, int(d[-1] / 2.2) + 1)
        g = np.linspace(0, d[-1], n)
        c = apart(np.concatenate([g, d])) if len(q) < 40 else g
        s, x = np.interp(c, d, q[:, 0]), np.interp(c, d, q[:, 1])
        ds, dx = np.gradient(s, c), np.gradient(x, c)
        k = np.hypot(ds, dx) + 1e-9
        a = np.array([-0.5, -0.5, 0.5, 0.5]) * wide
        h = np.array([0.0, 1.0, 1.0, 0.0]) * thick
        o = np.interp(c, np.linspace(0, d[-1], np.size(off)), np.atleast_1d(off)) if np.size(off) > 1 else np.full(len(c), float(off))
        S, X = s[:, None] - (dx / k)[:, None] * a, x[:, None] + (ds / k)[:, None] * a
        O = o[:, None] + h
        p = m.at(S, X, O)
        self.patch(p, self.stuff(np.repeat(c[:, None], 4, 1), np.repeat(np.array([[0.02, 0.0, 1.0, 0.98]]), len(c), 0), band), colour, out=m.at(S, X, O + 1) - p)

    def ribbon(self, p, wide, face, colour, thick=0.35, band="web"):
        """A strap through the air: along `p`, `wide` across the way each `face` isn't looking."""
        p, face = np.asarray(p, float), np.asarray(face, float)
        along = np.gradient(p, axis=0)
        along /= np.linalg.norm(along, axis=1, keepdims=True) + 1e-9
        face = face - along * (face * along).sum(1, keepdims=True)
        face /= np.linalg.norm(face, axis=1, keepdims=True) + 1e-9
        side = np.cross(along, face)
        d = np.r_[0, np.cumsum(np.linalg.norm(np.diff(p, axis=0), axis=1))]
        w = np.broadcast_to(np.asarray(wide, float), (len(p),))
        ring = [(-0.5, 0), (-0.5, 0.75), (-0.42, 1), (0.42, 1), (0.5, 0.75), (0.5, 0), (-0.5, 0)]
        g = np.stack([p + side * (a * w)[:, None] + face * (b * thick) for a, b in ring], 1)
        out = np.stack([side * a * 2 + face * (b * 2 - 0.7) for a, b in ring], 1)
        across = np.array([0.06, 0.02, 0.0, 1.0, 0.98, 0.94, 0.06])
        A, B = np.repeat(d[:, None], 7, 1), np.repeat(across[None], len(p), 0)
        self.patch(g, self.stuff(A, B * (w.max() if band == "cloth" else 1), band), colour, out=out)

    def pouch(self, m, s, x, w, h, d, colour, off=0.0, r=0.8, puff=0.6, sag=0.25, band="cloth", taper=0.0, tilt=0.0, soft=1.0, open_top=False):
        """A stuffed bag sewn on at its middle (s, x): w by h, standing d out."""
        def side(size, n):
            q = min(r, size * 0.45, d * 0.6)
            c = np.array([0, 0.293, 1.0]) * q
            a = np.r_[0, 0, c, np.linspace(q, size - q, n)[1:-1], size - c[::-1], size, size]
            z = np.r_[0, d - q, d - q + np.array([0, 0.707, 1.0]) * q * [0, 1, 1], np.full(n - 2, d), (d - q + np.array([0, 0.707, 1.0]) * q * [0, 1, 1])[::-1], d - q, 0]
            keep = np.r_[True, (np.diff(a) != 0) | (np.diff(z) != 0)]
            a, z = a[keep], z[keep]
            return a - size / 2, z, np.r_[0, np.cumsum(np.hypot(np.diff(a), np.diff(z)))]
        n = lambda size: int(np.clip(size / 2.0, 4, 9)) + 1
        px, zx, lx = side(w, n(w))
        py, zy, ly = side(h, n(h))
        A, B = np.meshgrid(px, py)
        Z = np.minimum(zx[None], zy[:, None])
        # Round the corners off.
        rc = min(r * 1.2, w * 0.4, h * 0.4)
        cx, cy = w / 2 - rc, h / 2 - rc
        ox, oy = np.clip(np.abs(A) - cx, 0, None), np.clip(np.abs(B) - cy, 0, None)
        big, both = np.maximum(ox, oy), (ox > 0) & (oy > 0)
        k = np.where(both, big / (np.hypot(ox, oy) + 1e-9), 1)
        A, B = np.where(both, np.sign(A) * (cx + ox * k), A), np.where(both, np.sign(B) * (cy + oy * k), B)
        u, v = A / (w / 2), B / (h / 2)
        top = Z / d
        bulge = (1 - np.clip(np.abs(u), 0, 1) ** 2.4) * (1 - np.clip(np.abs(v + 0.18), 0, 1) ** 2.4)
        wob = self.rng.uniform(0, 6.3, 4)
        crumple = np.sin(A * 0.9 + B * 0.5 + wob[0]) * 0.35 + np.sin(B * 1.5 - A * 0.3 + wob[1]) * 0.4 + np.sin(A * 1.7 + wob[2]) * np.sin(B * 0.8 + wob[3]) * 0.4
        Z = Z + top * (puff * np.clip(bulge, 0, 1) + sag * -v * (1 - np.abs(u) ** 2) + 0.13 * soft * crumple * np.clip(1.15 - np.maximum(np.abs(u), np.abs(v)), 0, 1))
        A = A * (1 - taper * v * 0.5) + 0.10 * soft * top * np.sin(B * 1.3 + wob[1])
        ca, sa = np.cos(tilt), np.sin(tilt)
        S, X = s + A * ca - B * sa, x + A * sa + B * ca
        p = m.at(S, X, off + Z)
        middle = m.at(np.array(s), np.array(x), off + d * 0.3)
        U, V = np.meshgrid(lx, ly)
        self.patch(p, self.stuff(U, V if band == "cloth" else V / ly[-1], band), colour, away=middle)
        return off + d + puff * 0.8

    def buckle(self, m, s, x, colour, off, w=2.6, h=3.4, tilt=0.0):
        """A side-release buckle."""
        self.pouch(m, s, x, w, h, 0.55, colour, off, r=0.25, puff=0.08, sag=0, band="hard", soft=0, tilt=tilt)
        self.pouch(m, s, x, w * 1.18, h * 0.34, 0.4, colour, off, r=0.2, puff=0, sag=0, band="hard", soft=0, tilt=tilt)

    def tube(self, p, r, colour, band="hard", sides=8, close=True):
        """Round and long: a cable, a cartridge, a handle."""
        p = np.asarray(p, float)
        r = np.broadcast_to(np.asarray(r, float), (len(p),)).copy()
        along = np.gradient(p, axis=0)
        along /= np.linalg.norm(along, axis=1, keepdims=True) + 1e-9
        ref = np.array([0.31, 0.21, 0.93]) if abs(along[0] @ [0.31, 0.21, 0.93]) < 0.8 else np.array([0.9, 0.1, 0.0])
        a = np.cross(along, ref)
        a /= np.linalg.norm(a, axis=1, keepdims=True)
        b = np.cross(along, a)
        t = np.linspace(0, 2 * np.pi, sides + 1)
        d = np.r_[0, np.cumsum(np.linalg.norm(np.diff(p, axis=0), axis=1))]
        if close:
            p, r, a, b, d = np.r_[p[:1], p, p[-1:]], np.r_[0, r, 0], np.r_[a[:1], a, a[-1:]], np.r_[b[:1], b, b[-1:]], np.r_[d[:1], d, d[-1:]]
        out = a[:, None] * np.cos(t)[None, :, None] + b[:, None] * np.sin(t)[None, :, None]
        g = p[:, None] + out * r[:, None, None]
        A, B = np.repeat(d[:, None], sides + 1, 1), np.repeat((t / (2 * np.pi))[None], len(p), 0)
        self.patch(g, self.stuff(A, B * r.max() * 6.28 if band == "cloth" else B, band), colour, out=out)

    def dome(self, m, rim, colour, off=0.5, thick=0.5, band="cloth", top=15.7, nu=40, nv=9, shape=None, inside=True):
        """A cap over the top of a `Skull`: down to `rim(s)` all the way round."""
        s = np.linspace(-31.416, 31.416, nu + 1)
        low = np.array([rim(a) for a in s])
        t = np.linspace(0, 1, nv)[:, None] ** 0.8
        X, S = top * (1 - t) + low[None] * t, np.repeat(s[None], nv, 0)
        O = np.full(S.shape, off + thick)
        if shape is not None:
            O = O + shape(S, X)
        p, up = m.at(S, X, O), m.at(S, X, O + 1)
        flat = lambda S, X: self.stuff(S * np.cos(np.clip(X / 10, 0, 1.2)), X, "cloth") if band == "cloth" else self.stuff(S, np.clip((X - X.min()) / np.ptp(X), 0, 1), band)
        self.patch(p, flat(S, X), colour, out=up - p)
        if inside:
            e, f = m.at(s, low, O[-1] - thick), m.at(s, low + 3.5, O[-1] - thick)
            q = np.array([p[-1], e, f])
            down = np.array([p[-1] - p[-2], p[-1] - p[-2], m.MID - f])
            self.patch(q, self.stuff(np.repeat(s[None], 3, 0), np.repeat([[0.0], [0.5], [1.0]], nu + 1, 1), "tape"), np.asarray(colour) * 0.55, out=down)
        return O[-1]

    # What's sewn onto things ---------------------------------------------------------------------

    def molle(self, m, s0, s1, x0, x1, colour, off, every=3.8, thick=0.16):
        """Rows of webbing to hang pouches from."""
        for x in np.arange(x0, x1 + 0.01, every):
            self.belt(m, [(s, x) for s in np.linspace(s0, s1, max(2, int(abs(s1 - s0) / 2.5)))], 2.5, colour, off, thick, "molle")

    def tabbed(self, m, s, x, w, h, d, cloth, trim, off=0.0, flap=0.42, clip=None, tab=2.0, **k):
        """A pouch with a flap held down by a tab, or by a buckle if there's a `clip` colour."""
        self.pouch(m, s, x, w, h, d, cloth, off, **k)
        fh = h * flap
        self.pouch(m, s, x + h / 2 - fh / 2 + 0.3, w + 0.35, fh, d + 0.42, cloth, off, r=0.7, puff=0.45, sag=0.1, soft=0.6)
        o = off + d + 0.42 + 0.45
        self.belt(m, [(s, x + h / 2 - 0.4), (s, x + h / 2 - fh * 0.5), (s, x + h / 2 - fh - 1.6)], tab, trim, [o - 0.3, o, o - 0.35])
        if clip is not None:
            self.buckle(m, s, x + h / 2 - fh - 0.6, clip, o - 0.35, tab + 0.6, 2.8)
        else:
            self.belt(m, [(s, x + h / 2 - fh - 1.0), (s, x + h / 2 - fh - 2.4)], tab * 1.05, trim, o - 0.32, 0.3, "tape")

    def zipped(self, m, s, x, w, h, d, cloth, trim, off=0.0, **k):
        """A pouch that zips round the top, with a pull."""
        o = self.pouch(m, s, x, w, h, d, cloth, off, **k)
        e = off + d * 0.60
        z = [(s - w / 2 - 0.05, x - h * 0.18), (s - w / 2 - 0.05, x + h / 2 - 0.9), (s - w / 2 + 0.7, x + h / 2 - 0.05), (s + w / 2 - 0.7, x + h / 2 - 0.05), (s + w / 2 + 0.05, x + h / 2 - 0.9), (s + w / 2 + 0.05, x - h * 0.18)]
        self.lip(m, z, e, 1.0, trim)
        q = m.at(np.array([s + w / 2 + 0.25] * 3), x - h * 0.18 - np.array([0.0, 1.2, 2.6]), np.array([e, e + 0.35, e + 0.2]))
        self.tube(q, 0.17, trim, "rubber", 5)
        return o

    def lip(self, m, path, off, wide, colour, band="zip"):
        """A zip along the edge of something, standing on it rather than lying on `m`."""
        q = np.array(path, float)
        d = np.r_[0, np.cumsum(np.hypot(*np.diff(q, axis=0).T))]
        c = apart(np.r_[np.linspace(0, d[-1], int(d[-1] / 1.5) + 2), d])
        s, x = np.interp(c, d, q[:, 0]), np.interp(c, d, q[:, 1])
        mid = q.mean(0)
        out2 = np.stack([s - mid[0], x - mid[1]], 1)
        t = np.stack([np.gradient(s, c), np.gradient(x, c)], 1)
        n2 = np.stack([-t[:, 1], t[:, 0]], 1)
        n2 *= np.sign((n2 * out2).sum(1, keepdims=True) + 1e-9) / (np.linalg.norm(n2, axis=1, keepdims=True) + 1e-9)
        ring = np.array([(0.0, -0.5), (0.13, -0.5), (0.13, 0.5), (0.0, 0.5)])
        S, X = s[:, None] + n2[:, :1] * ring[:, 0], x[:, None] + n2[:, 1:] * ring[:, 0]
        O = off + ring[None, :, 1] * wide + 0 * S
        p = m.at(S, X, O)
        o = m.at(S + n2[:, :1], X + n2[:, 1:], O) - p
        self.patch(p, self.stuff(np.repeat(c[:, None], 4, 1), np.repeat([[0.0, 0.02, 0.98, 1.0]], len(c), 0), band), colour, out=o)

    def magazine(self, m, s, x, w, h, d, colour, off, lean=0.0):
        """The top of a magazine sticking out of a pouch: ribbed, with its feed lips."""
        self.pouch(m, s, x, w, h, d, colour, off, r=0.35, puff=0.0, sag=0, band="hard", soft=0, tilt=lean)
        for k in (-0.22, 0.22):
            self.pouch(m, s + k * w, x - 0.3, 0.5, h * 0.8, d + 0.18, colour * 0.8, off, r=0.15, puff=0, sag=0, band="hard", soft=0, tilt=lean)

    def mags(self, m, s, x, n, w, h, d, cloth, trim, off=0.0, mag=None, cord=True, tall=3.4):
        """A row of open pouches with magazines in, and shock cord over the top of each."""
        for i in range(n):
            c = s + (i - (n - 1) / 2) * (w + 0.35)
            if mag is not None:
                self.magazine(m, c, x + h / 2 + tall / 2 - 0.8, w * 0.74, tall + 1.6, d * 0.72, mag, off + 0.25)
            self.pouch(m, c, x, w, h, d, cloth, off, puff=0.30, sag=0.12, r=0.6)
            self.belt(m, [(c - w / 2 + 0.2, x + h / 2 - 0.9), (c, x + h / 2 - 0.9), (c + w / 2 - 0.2, x + h / 2 - 0.9)], 1.4, trim, off + d + 0.12, 0.16, "tape")
            self.belt(m, [(c, x - h / 2 + 0.6), (c, x + h * 0.18)], 2.0, trim, [off + d + 0.15, off + d + 0.30], 0.18, "web")
            if cord and mag is not None:
                e = off + d * 0.5
                q = m.at(c + np.array([0, 0, 0, 0, 0.0]), x + h / 2 + np.array([-2.4, 0.2, tall * 0.8, tall + 0.5, tall * 0.2]), np.array([off + d + 0.45, off + d + 0.5, off + d * 0.85, e, off + 0.15]))
                self.tube(q, 0.16, trim * 0.6, "rubber", 5)

    def shells(self, m, s, x, n, colour, trim, off, gap=2.35):
        """Shotgun cartridges in elastic loops."""
        for i in range(n):
            c = s + (i - (n - 1) / 2) * gap
            q = m.at(np.full(4, c), x + np.array([-2.9, -1.9, -1.85, 3.1]), np.full(4, off + 1.05))
            self.tube(q[:2], 1.02, PLAIN * np.array([1.15, 0.86, 0.42]), "brass", 9)
            self.tube(q[2:], 0.97, colour, "rubber", 9)
        w = (n - 1) * gap / 2 + 1.2
        z = np.linspace(-w, w, n * 4 + 1)
        ring = off + 0.25 + 1.95 * np.abs(np.cos(np.pi * (z / gap + (0.5 if n % 2 == 0 else 0))))
        p = m.at(s + z, np.full(len(z), x - 0.2), ring)
        f = m.at(s + z, np.full(len(z), x - 0.2), ring + 1) - p
        self.ribbon(p, 2.4, f, trim, 0.12)

    def radio(self, m, s, x, off, cloth, trim, black):
        """A handset in its pouch, aerial and all."""
        self.pouch(m, s, x + 5.2, 5.2, 5.0, 2.7, black, off + 0.3, r=0.5, puff=0, sag=0, band="hard", soft=0)
        self.tube(m.at(np.array([s - 1.5] * 2), x + np.array([7.5, 9.0]), np.full(2, off + 1.7)), 0.7, black, "rubber")
        self.tube(m.at(np.array([s + 1.4] * 4), x + np.array([7.4, 9.0, 17.0, 21.5]), np.full(4, off + 1.7)), np.array([0.62, 0.55, 0.42, 0.34]), black, "rubber")
        self.pouch(m, s, x, 6.2, 9.5, 3.3, cloth, off, puff=0.25)
        self.belt(m, [(s, x - 4), (s, x + 3.6)], 2.0, trim, off + 3.6)
        self.buckle(m, s, x + 1.4, black, off + 3.75, 2.4, 3.0)

    def patch_of(self, m, s, x, w, h, colour, off):
        """Somewhere to stick a badge."""
        self.pouch(m, s, x, w, h, 0.22, colour, off, r=0.1, puff=0, sag=0, band="velcro", soft=0)

    def done(self):
        return tuple(np.concatenate(a) for a in (self.v, self.n, self.uv, self.c, self.t))


def over_shoulder(torso, lane, front_x, back_x, off=0.9, slack=0.0, n=30, tuck=True):
    """The line a strap takes from the chest at height `front_x`, over the shoulder `lane` cm out, to the
    back at `back_x`, and which way is out all along it."""
    pts = torso.pts
    low = min(front_x, back_x) + torso.RAISE - 3
    slab = pts[(np.abs(np.abs(pts[:, 2]) - lane) < 2.5) & (pts[:, 0] > low) & (pts[:, 0] < 20.5)][:, :2]
    a = torso.at(lane, front_x, 0.0)
    s_back = torso.half - lane
    b = torso.at(s_back, back_x, 0.0)
    h = hull(np.r_[slab, a[None, :2], b[None, :2], [[low, 1.5]]])
    # From front to back over the top.
    h = np.concatenate([np.linspace(a_, b_, max(2, int(np.linalg.norm(b_ - a_)) + 1))[:-1] for a_, b_ in zip(h, np.roll(h, -1, 0))])
    ia, ib = (np.linalg.norm(h - q[:2], axis=1).argmin() for q in (a, b))
    way = [h[(ia + k) % len(h)] for k in range((ib - ia) % len(h) + 1)]
    other = [h[(ia - k) % len(h)] for k in range((ia - ib) % len(h) + 1)]
    line = np.array(max((way, other), key=lambda w: max(p[0] for p in w)))
    d = np.r_[0, np.cumsum(np.linalg.norm(np.diff(line, axis=0), axis=1))]
    c = np.linspace(0, d[-1], n)
    q = np.stack([np.interp(c, d, line[:, 0]), np.interp(c, d, line[:, 1])], 1)
    for _ in range(3):
        q[1:-1] = (q[:-2] + 2 * q[1:-1] + q[2:]) / 4
    t = np.gradient(q, axis=0)
    out = np.stack([-t[:, 1], t[:, 0]], 1)
    out /= np.linalg.norm(out, axis=1, keepdims=True) + 1e-9
    out *= np.sign((out * (q - q.mean(0))).sum(1).sum())
    o = off + slack * np.sin(np.pi * c / d[-1])
    # Tucked under at both ends.
    o = (o - 0.55) * np.clip(np.minimum(c, d[-1] - c) / 2.5, 0, 1) + 0.55 if tuck else o + 0 * c
    q = q + out * o[:, None]
    z = np.interp(c, [0, d[-1]], [a[2], b[2]])
    return np.c_[q, z], np.c_[out, np.zeros(n)]


def mirror(line):
    return line * [1, 1, -1]
