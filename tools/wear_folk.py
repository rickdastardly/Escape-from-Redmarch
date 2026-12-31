"""Years without a washing machine, for the townspeople: the colour goes out of their clothes, white
goes grey, and there's dirt in the folds, at the hems and down the front.

    python3 tools/wear_folk.py <folder with the clean ones> assets/characters

Run it on clean ones only (tools/rocketbox_to_glb.py makes them): twice over is too dark.
"""
import glob, json, os, struct, sys
import cv2
import numpy as np

SRC, OUT = sys.argv[1:3]
# How far gone each one is, and what colour their things have turned.
CARE = {
    "folk_doctor": (0.75, (1.0, 0.98, 0.92)), "folk_nurse": (0.7, (0.96, 0.98, 0.95)), "folk_fitter": (1.0, (0.98, 0.92, 0.80)),
    "folk_runner": (0.9, (1.0, 0.97, 0.90)), "folk_denim": (1.0, (0.98, 0.96, 0.88)), "folk_wood": (1.1, (0.98, 0.94, 0.80)),
}


def smooth(x, a, b):
    t = np.clip((x - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def cloud(shape, sigma, seed):
    """Soft blotches, 0 to 1."""
    k = max(1, int(sigma / 4))
    n = np.random.default_rng(seed).standard_normal((shape[0] // k + 2, shape[1] // k + 2)).astype(np.float32)
    n = cv2.GaussianBlur(n, (0, 0), sigma / k)
    n = (n - n.mean()) / (n.std() + 1e-6)
    return np.clip(cv2.resize(n, (shape[1], shape[0]), interpolation=cv2.INTER_CUBIC) * 0.5 + 0.5, 0, 1)


def wear(im, name, kind):
    f = im.astype(np.float32)
    h, w = f.shape[:2]
    s, seed = h / 2048, sum(map(ord, name))
    care, turned = CARE.get(name, (0.9, (1.0, 0.97, 0.90)))
    r, g, b = f[..., 0], f[..., 1], f[..., 2]
    lum = 0.3 * r + 0.59 * g + 0.11 * b
    # Big soft clouds broken up by smaller and smaller ones, so no patch has an edge to it.
    n = sum(cloud((h, w), z * s, seed + k) * a for k, (z, a) in enumerate(((130, 0.42), (55, 0.26), (22, 0.18), (9, 0.14))))
    blot = smooth(n, 0.38, 0.78)
    L = lum[..., None]
    if kind == "head":
        # A tired face: a little grey, a little weather, nothing over the eyes.
        d = np.clip(0.13 * blot * care, 0, 1)[..., None]
        f = L + (f - L) * 0.88
        return np.clip(f * (1 - d) + L * np.array([0.52, 0.44, 0.34], np.float32) * d, 0, 255).astype(np.uint8)
    # Hands and the like are redder than green, bright, and smooth.
    skin = smooth(r / (g + 1), 1.18, 1.30) * smooth(lum, 88, 118) * smooth(r - b, 28, 50) * smooth(b, 60, 85)
    skin = cv2.GaussianBlur(cv2.morphologyEx(skin, cv2.MORPH_OPEN, np.ones((max(3, int(13 * s)),) * 2)), (0, 0), 3 * s)
    # The folds hold it: where it's darker than what's round it.
    near = cv2.GaussianBlur(lum, (0, 0), 14 * s)
    fold = smooth((near - lum) / (near + 20), 0.03, 0.28)
    # And what sticks out has been rubbed pale.
    rub = smooth((lum - near) / (near + 20), 0.05, 0.25) * smooth(cloud((h, w), 40 * s, seed + 2), 0.4, 0.8)
    cloth = L + (f - L) * (1 - 0.46 * care)
    cloth *= (1 - 0.40 * care * smooth(L, 90, 235)) * np.array(turned, np.float32)
    dirt = np.clip(0.10 + 0.40 * blot + 0.34 * fold * (0.4 + blot), 0, 0.8) * care
    earth = (0.30 * L + 24) * np.array([1.10, 0.94, 0.72], np.float32)
    cloth = cloth * (1 - dirt[..., None]) + earth * dirt[..., None]
    cloth = cloth * (1 + 0.16 * rub[..., None])
    hands = f * 0.9 * (1 - 0.14 * blot[..., None])
    k = skin[..., None]
    f = cloth * (1 - k) + hands * k
    f *= smooth(L, 0, 6)
    return np.clip(f, 0, 255).astype(np.uint8)


for path in sorted(glob.glob(f"{SRC}/folk_*.glb")):
    name = os.path.basename(path)[:-4]
    raw = open(path, "rb").read()
    n = struct.unpack("<I", raw[12:16])[0]
    g, blob = json.loads(raw[20:20 + n]), raw[28 + n:]
    images = {im["bufferView"]: im for im in g["images"]}
    body = bytearray()
    for i, v in enumerate(g["bufferViews"]):
        data = blob[v.get("byteOffset", 0):v.get("byteOffset", 0) + v["byteLength"]]
        im = images.get(i)
        kind = im and next((k for k in ("body", "head", "helmet") if k + "_color" in im["name"]), None)
        if kind:
            px = cv2.cvtColor(cv2.imdecode(np.frombuffer(data, np.uint8), cv2.IMREAD_COLOR), cv2.COLOR_BGR2RGB)
            data = cv2.imencode(".jpg", cv2.cvtColor(wear(px, name, kind), cv2.COLOR_RGB2BGR), [cv2.IMWRITE_JPEG_QUALITY, 92])[1].tobytes()
        body += b"\0" * (-len(body) % 4)
        v["byteOffset"], v["byteLength"] = len(body), len(data)
        body += data
    body += b"\0" * (-len(body) % 4)
    g["buffers"][0]["byteLength"] = len(body)
    js = json.dumps(g, separators=(",", ":")).encode()
    js += b" " * (-len(js) % 4)
    with open(f"{OUT}/{name}.glb", "wb") as f:
        f.write(struct.pack("<4sII", b"glTF", 2, 28 + len(js) + len(body)) + struct.pack("<I4s", len(js), b"JSON") + js + struct.pack("<I4s", len(body), b"BIN\0") + bytes(body))
    print(name, len(raw), "->", 28 + len(js) + len(body))
