"""Where a gun's maker would have stamped it: the biggest flat spot on the left of each receiver.

    blender -b --python tools/gun_marks.py -- GUNS_DIR [names...]

Prints src/marking.rs's table: the middle of the spot, which way it faces, and how wide and high it is.
Rays go in from the left over a grid; a spot will do if everything in it lies within a third of a
millimetre of a plane, on metal that doesn't move.
"""
import os
import re
import sys

import bpy
import numpy as np
from mathutils import Vector
from mathutils.bvhtree import BVHTree

SRC = sys.argv[sys.argv.index("--") + 1]
ONLY = set(sys.argv[sys.argv.index("--") + 2:])
MOVES = re.compile(r"magazine|shutter|slider|trigger|hammer|handle|bolt|stock|grip/|break|lever|furniture|glass|reticle|guard/|mag/|foregrip|mount|muzzle|handguard|wood|saddle|bipod|mag1|hummer|_3$", re.I)

here = os.path.dirname(os.path.abspath(__file__))
# About where to look: near where it is already.
hints = {f: (float(y), float(z)) for f, y, z in re.findall(r'file: "(\w+)", at: v\([-\d.]+, ([-\d.]+), ([-\d.]+)\)', open(os.path.join(here, "../src/marking.rs")).read())}

STEP = 0.0015
SIZES = [(w, h) for h in (0.0135, 0.0105, 0.0085, 0.0065, 0.005) for w in (0.062, 0.05, 0.04, 0.032, 0.025)]
SIZES.sort(key=lambda s: -(s[0] * s[1] ** 1.3))

for name, (hy, hz) in sorted(hints.items()):
    if ONLY and name not in ONLY:
        continue
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=os.path.join(SRC, name + ".glb"))
    bpy.context.view_layer.update()
    verts, tris, moves = [], [], []
    for o in bpy.data.objects:
        if o.type != "MESH":
            continue
        up, off = o, False
        while up:
            up, off = up.parent, off or bool(MOVES.search(up.name))
        o.data.calc_loop_triangles()
        at = len(verts)
        verts += [o.matrix_world @ v.co for v in o.data.vertices]
        tris += [tuple(at + i for i in t.vertices) for t in o.data.loop_triangles]
        moves += [off] * len(o.data.loop_triangles)
    tree = BVHTree.FromPolygons(verts, tris)
    ny, nz = 41, 101
    x = np.full((ny, nz), np.nan)
    for i in range(ny):
        for j in range(nz):
            y, z = hy + (i - ny // 2) * STEP, hz + (j - nz // 2) * STEP
            # (glTF's x, y, z are Blender's x, z, -y.)
            hit = tree.ray_cast(Vector((-0.3, -z, y)), Vector((1, 0, 0)), 0.33)
            if hit[0] is not None and not moves[hit[2]]:
                x[i, j] = hit[0].x
    best = None
    for w, h in SIZES:
        a, b = max(2, round(h / STEP)), round(w / STEP)
        gy, gz = np.meshgrid(np.arange(a + 1) * STEP, np.arange(b + 1) * STEP, indexing="ij")
        m = np.stack([gy.ravel(), gz.ravel(), np.ones(gy.size)], 1)
        inv = np.linalg.pinv(m)
        for i in range(ny - a):
            for j in range(nz - b):
                p = x[i:i + a + 1, j:j + b + 1].ravel()
                if np.isnan(p).any():
                    continue
                c = inv @ p
                off = np.abs(m @ c - p).max()
                if off > 0.00035 or abs(c[0]) > 0.5 or abs(c[1]) > 0.25:
                    continue
                cy, cz = hy + (i - ny // 2 + a / 2) * STEP, hz + (j - nz // 2 + b / 2) * STEP
                score = w * h ** 1.3 * (1 - 2.5 * abs(cz - hz) - 6 * abs(cy - hy)) * (1 - 300 * off)
                if best is None or score > best[0]:
                    # Clear of the highest bump under it.
                    n = Vector((-1, c[0], c[1])).normalized()
                    lift = (m @ c - p).max()
                    best = (score, c[0] * a * STEP / 2 + c[1] * b * STEP / 2 + c[2] - lift, cy, cz, n, w, h)
    if not best:
        print(f"MARK // {name}: nowhere flat")
        continue
    _, cx, cy, cz, n, w, h = best
    print(f'MARK Spot {{ file: "{name}", at: v({cx:.5f}, {cy:.4f}, {cz:.4f}), out: v({n.x:.3f}, {n.y:.3f}, {n.z:.3f}), size: Vec2::new({w}, {h}) }},')
