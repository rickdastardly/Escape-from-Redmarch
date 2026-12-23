"""The clips scavs move from, written out for the tests in src/limbs.rs.

python3 tools/scav_poses.py > tests/scav_poses.txt

A line per frame (24 a second): each of the bones in `limbs::BONES`, turn (x y z w) and place next
to its parent, in the file's own units.
"""
import json, struct, re, os
import numpy as np
HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
KIND = {5126: ('f', 4), 5123: ('H', 2), 5125: ('I', 4), 5121: ('B', 1)}
WIDE = {'SCALAR': 1, 'VEC2': 2, 'VEC3': 3, 'VEC4': 4, 'MAT4': 16}

class Glb:
    def __init__(s, path):
        d = open(path, 'rb').read(); n = struct.unpack('<I', d[12:16])[0]
        s.j, s.b = json.loads(d[20:20 + n]), d[28 + n:]
        s.ix = {x.get('name'): i for i, x in enumerate(s.j['nodes'])}
    def read(s, i):
        a = s.j['accessors'][i]; v = s.j['bufferViews'][a['bufferView']]; f, z = KIND[a['componentType']]; k = WIDE[a['type']]
        o = v.get('byteOffset', 0) + a.get('byteOffset', 0); step = v.get('byteStride', z * k)
        r = np.stack([np.frombuffer(s.b, f, k, o + q * step) for q in range(a['count'])]) if step != z * k else np.frombuffer(s.b, f, a['count'] * k, o).reshape(-1, k)
        return r.astype(float)
    def clip(s, name):
        a = next(a for a in s.j['animations'] if a['name'] == name); out = {}
        for c in a['channels']:
            sm = a['samplers'][c['sampler']]
            out[(c['target']['node'], c['target']['path'])] = (s.read(sm['input'])[:, 0], s.read(sm['output']))
        return out

def at(track, t):
    tt, v = track; i = int(np.clip(np.searchsorted(tt, t) - 1, 0, len(tt) - 1)); j = min(i + 1, len(tt) - 1)
    u = 0 if i == j else np.clip((t - tt[i]) / (tt[j] - tt[i]), 0, 1); a, b = v[i], v[j]
    if len(a) == 4 and a @ b < 0: b = -b
    x = a * (1 - u) + b * u
    return x / np.linalg.norm(x) if len(a) == 4 else x

if __name__ == "__main__":
    bones = re.findall(r'\("(Bip01[^"]*)", (?:NONE|\d+)\)', open(f"{HERE}/src/limbs.rs").read())
    assert len(bones) == 23, bones
    for path, names in (("soldier_01", ["aim"]), ("scav_clips", ["carry_idle", "carry_walk", "carry_run"])):
        g = Glb(f"{HERE}/assets/characters/{path}.glb")
        for name in names:
            c = g.clip(name); end = max(t[0][-1] for t in c.values()); print("#", name)
            for k in range(1 if name == "aim" else min(48, int(end * 24))):
                row = []
                for b in bones:
                    n = g.ix[b]
                    for path, rest in (('rotation', [0, 0, 0, 1]), ('translation', [0, 0, 0])):
                        key = c.get((n, path))
                        row += [*(at(key, k / 24) if key else g.j['nodes'][n].get(path, rest))]
                print(*(f"{v:.5f}" for v in row))
