#!/usr/bin/env python3
"""Pulls the back of the armour carrier in worn.glb up against the man wearing it. Run it once, after
tools/render_loadout.py has made worn.glb.

    python3 tools/snug_carrier.py [cm]
"""
import json
import pathlib
import struct
import sys

import numpy as np

FILE = pathlib.Path(__file__).resolve().parent.parent / "assets/characters/worn.glb"
cm = float(sys.argv[1]) if len(sys.argv) > 1 else 2.5
raw = bytearray(FILE.read_bytes())
n = struct.unpack("<I", raw[12:16])[0]
doc = json.loads(raw[20 : 20 + n])
start = 28 + n
for m in doc["meshes"]:
    if m["name"] != "armorcarrier":
        continue
    for p in m["primitives"]:
        a = doc["accessors"][p["attributes"]["POSITION"]]
        v = doc["bufferViews"][a["bufferView"]]
        assert v.get("byteStride", 12) == 12
        at = start + v.get("byteOffset", 0) + a.get("byteOffset", 0)
        pos = np.frombuffer(raw, "<f4", a["count"] * 3, at).reshape(-1, 3).copy()
        # Y is forwards, in centimetres. All of it behind him, none of it at his sides.
        k = np.clip((-pos[:, 1] + 1.0) / 9.0, 0.0, 1.0)
        pos[:, 1] += cm * k * k * (3.0 - 2.0 * k)
        raw[at : at + pos.nbytes] = pos.astype("<f4").tobytes()
        a["min"], a["max"] = pos.min(0).tolist(), pos.max(0).tolist()
text = json.dumps(doc, separators=(",", ":")).encode()
text += b" " * (-len(text) % 4)
body = raw[20 + n :]
out = raw[:12] + struct.pack("<I", len(text)) + raw[16:20] + text + body
out[8:12] = struct.pack("<I", len(out))
FILE.write_bytes(out)
