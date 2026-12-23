"""Draw what `HOLDOUT_MOVES=<file> cargo test it_writes_the_drill` wrote: scavs as solid stick men,
from the side, the front and above, a sheet of frames at a time.

python3 tools/scav_preview.py <file> <out.jpg> <first> <last> [every]
"""
import sys
import numpy as np
from PIL import Image, ImageDraw

BONES = [-1, 0, 1, 2, 3, 4, 5, 5, 7, 8, 9, 5, 11, 12, 13, 2, 15, 16, 17, 2, 19, 20, 21]
LIMB = {8: 'L', 9: 'L', 10: 'L', 12: 'R', 13: 'R', 14: 'R', 16: 'l', 17: 'l', 18: 'l', 20: 'r', 21: 'r', 22: 'r'}
INK = {'L': (60, 120, 220), 'R': (220, 90, 60), 'l': (40, 90, 170), 'r': (170, 60, 40)}

def rot(q, v):
    x, y, z, w = q; u = np.array([x, y, z]); v = np.array(v, float)
    return v + 2 * np.cross(u, np.cross(u, v) + w * v)

def main(path, out, a, b, every=1):
    rows = [l.split() for l in open(path)][a:b:every]
    W, H, S = 200, 250, 112; cols = 10
    sheet = Image.new('RGB', (cols * W, -(-len(rows) // cols) * H * 2), (236, 236, 232)); d = ImageDraw.Draw(sheet)
    for n, r in enumerate(rows):
        v = np.array(r[1:], float).reshape(-1, 7); q, p = v[:, :4], v[:, 4:]
        root = p[0] * [1, 0, 1]
        fwd = rot(q[0], [0, 0, 1]);
        # The first bone's own axes don't say which way they face: the gun and pelvis do.
        for view in range(2):
            ox, oy = (n % cols) * W, (n // cols) * H * 2 + view * H
            def at(w):
                w = w - root; s = (w[2], w[0])[view]
                return ox + W / 2 + (s if view == 0 else s) * S, oy + H - 22 - w[1] * S
            d.line([(ox, oy + H - 22), (ox + W, oy + H - 22)], fill=(170, 170, 165))
            for g in range(-3, 4):
                # Marks on the ground, a metre apart, to see feet slip against.
                k = g - ((root[2], root[0])[view]) % 1; x = ox + W / 2 + k * S
                if ox <= x < ox + W: d.line([(x, oy + H - 22), (x, oy + H - 16)], fill=(90, 90, 90))
            order = sorted(range(1, 23), key=lambda i: (p[i][0] if view == 0 else -p[i][2]))
            for i in order:
                if BONES[i] < 1: continue
                k = LIMB.get(i); c = INK.get(k, (70, 70, 70)); w = 9 if i in (3, 4, 5) else 6
                d.line([at(p[BONES[i]]), at(p[i])], fill=c, width=w)
            hx, hy = at(p[6] + [0, 0.07, 0]); d.ellipse([hx - 12, hy - 14, hx + 12, hy + 12], fill=(200, 160, 130), outline=(70, 70, 70))
            for i in (10, 14):
                # The fingers, along the hand's X.
                d.line([at(p[i]), at(p[i] + rot(q[i], [0.15, 0, 0]))], fill=INK[LIMB[i]], width=4)
            g, gq = p[23], q[23]
            for m, w, c in (([0, 0.06, -0.62], 4, (20, 20, 20)), ([0, 0.03, 0.24], 6, (90, 60, 30)), ([0, -0.12, -0.02], 4, (20, 20, 20))):
                d.line([at(g + rot(gq, [0, 0.04, 0])), at(g + rot(gq, m))], fill=c, width=w)
            d.line([at(g + rot(gq, [0, 0.02, -0.2])), at(g + rot(gq, [0, -0.13, -0.25]))], fill=(20, 20, 20), width=4)
            if view == 0: d.text((ox + 4, oy + 4), f"{a + n * every} {r[0]}", fill=(0, 0, 0))
    sheet.save(out, quality=88)

if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2], *(int(x) for x in sys.argv[3:]))
