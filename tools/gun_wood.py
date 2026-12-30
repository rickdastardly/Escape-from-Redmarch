"""Puts right the wood on guns whose stocks came nearly black, or shining like metal. In place.

    python3 tools/gun_wood.py

Safe to run again: it lifts the wood to a set brightness and leaves everything else.
"""
import io
import json
import os
import struct

import numpy as np
from PIL import Image, ImageFilter

GUNS = os.path.join(os.path.dirname(os.path.abspath(__file__)), "../assets/guns")
# How much red light oiled walnut and birch give back.
WOOD = {"garand": 0.062, "kar98": 0.058, "m870": 0.060, "mosin": 0.074, "no4": 0.060, "ppsh": 0.066, "thompson": 0.064}


def lin(a):
    return np.where(a <= 0.04045, a / 12.92, ((a + 0.055) / 1.055) ** 2.4)


def srgb(a):
    return np.where(a <= 0.0031308, a * 12.92, 1.055 * np.maximum(a, 0) ** (1 / 2.4) - 0.055)


class Glb:
    def __init__(self, name):
        self.path = os.path.join(GUNS, name + ".glb")
        b = open(self.path, "rb").read()
        n = struct.unpack("<I", b[12:16])[0]
        self.j = json.loads(b[20:20 + n])
        self.parts = []
        for v in self.j["bufferViews"]:
            o = 28 + n + v.get("byteOffset", 0)
            self.parts.append(b[o:o + v["byteLength"]])

    def image(self, i):
        return Image.open(io.BytesIO(self.parts[self.j["images"][i]["bufferView"]]))

    def put(self, i, im, quality=None):
        f = io.BytesIO()
        if quality:
            im.convert("RGB").save(f, "JPEG", quality=quality, subsampling=0, optimize=True)
        else:
            im.save(f, "PNG", optimize=True)
        self.parts[self.j["images"][i]["bufferView"]] = f.getvalue()
        self.j["images"][i]["mimeType"] = "image/jpeg" if quality else "image/png"

    def save(self):
        data = b""
        for v, p in zip(self.j["bufferViews"], self.parts):
            data += b"\0" * (-len(data) % 4)
            v["byteOffset"], v["byteLength"], v["buffer"] = len(data), len(p), 0
            data += p
        data += b"\0" * (-len(data) % 4)
        self.j["buffers"] = [{"byteLength": len(data)}]
        head = json.dumps(self.j, separators=(",", ":")).encode()
        head += b" " * (-len(head) % 4)
        with open(self.path, "wb") as f:
            f.write(struct.pack("<4sII", b"glTF", 2, 28 + len(head) + len(data)))
            f.write(struct.pack("<I4s", len(head), b"JSON") + head + struct.pack("<I4s", len(data), b"BIN\0") + data)


def source(g, t):
    return g.j["textures"][t["index"]]["source"]


def wood():
    for name, want in WOOD.items():
        g, seen = Glb(name), set()
        for m in g.j["materials"]:
            p = m.get("pbrMetallicRoughness", {})
            if "baseColorTexture" not in p or source(g, p["baseColorTexture"]) in seen:
                continue
            i = source(g, p["baseColorTexture"])
            seen.add(i)
            im = g.image(i)
            c = np.asarray(im.convert("RGB"), np.float32) / 255
            r, gr, b = c[..., 0], c[..., 1], c[..., 2]
            on = (r > b * 1.40 + 0.01) & (r > gr * 1.10)
            if on.mean() < 0.15:
                continue
            mask = Image.fromarray((on * 255).astype(np.uint8)).filter(ImageFilter.MedianFilter(5)).filter(ImageFilter.GaussianBlur(1.5))
            mask = np.asarray(mask, np.float32)[..., None] / 255
            l = lin(c)
            was = l[on][:, 0].mean()
            gain = 1.0
            for _ in range(20):
                out = l * gain / (1 + l * (gain - 1) / 0.40)
                gain *= want / out[on][:, 0].mean()
            out = l * gain / (1 + l * (gain - 1) / 0.40)
            done = srgb(l + (out - l) * mask)
            new = Image.fromarray((np.clip(done, 0, 1) * 255 + 0.5).astype(np.uint8))
            if im.mode == "RGBA":
                new.putalpha(im.getchannel("A"))
            g.put(i, new, None if im.mode == "RGBA" else 93)
            shine = ""
            if "metallicRoughnessTexture" in p:
                k = source(g, p["metallicRoughnessTexture"])
                q = np.asarray(g.image(k).convert("RGB"), np.float32)
                mk = np.asarray(Image.fromarray((mask[..., 0] * 255).astype(np.uint8)).resize((q.shape[1], q.shape[0])), np.float32) / 255
                if q[..., 2][mk > 0.9].mean() > 60:
                    q = q.copy()
                    q[..., 2] *= 1 - mk
                    q[..., 1] = q[..., 1] * (1 - mk) + np.maximum(q[..., 1], 110) * mk
                    g.put(k, Image.fromarray(q.astype(np.uint8)), 93)
                    shine = ", and no longer metal"
            print(f"{name}: wood {was:.3f} to {want:.3f}{shine}")
        g.save()


wood()
