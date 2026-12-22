"""Re-dye the Rocketbox soldiers for Redmarch: nobody in the borderland wears another country's flag,
name tapes or fresh digital camouflage.

    python3 tools/dress_soldiers.py <folder with the original glbs> assets/characters

The originals come from tools/rocketbox_to_glb.py. Flags, badges and tapes are painted over with
cloth from beside them, the camouflage's hard little squares are softened and its colours swapped
for field dyes, and the tan boots go brown. The other scavs' clothes come out of the box laundered:
they get thirty years of wear, with stains, grubby cuffs and mud up the legs. Run it on originals only: twice over is too dark.
"""
import io, json, struct, sys
import cv2
import numpy as np

SRC, OUT = sys.argv[1:3]

# Cloth dyes, sRGB, light and dark side of the pattern: (whole uniform, trousers or None).
DYES = {
    "soldier_01": (((116, 104, 80), (78, 69, 51)), None),
    "soldier_03": (((98, 100, 95), (58, 62, 60)), None),
    "soldier_05": (((112, 108, 79), (75, 74, 53)), ((96, 87, 73), (64, 58, 49))),
}
# Patches to paint over, in thousandths of the texture: x0, y0, x1, y1, and where to copy from.
PATCHES = {
    ("soldier_01", "body"): [(134, 520, 212, 636, 0, 128), (790, 524, 872, 636, 0, 122), (464, 352, 538, 378, 0, 30), (464, 574, 484, 642, 26, 0), (552, 922, 586, 956, -70, 0)],
    ("soldier_03", "body"): [(140, 496, 216, 596, -84, 30), (780, 500, 862, 598, 84, 28), (464, 352, 538, 378, 0, 30), (464, 574, 484, 642, 26, 0), (552, 928, 588, 966, -70, 0)],
    ("soldier_05", "body"): [(126, 500, 212, 616, 0, 122), (790, 504, 876, 618, 0, 120), (396, 540, 462, 572, 0, -46), (534, 538, 610, 572, 0, -46), (484, 582, 522, 624, 44, 28)],
    ("soldier_05", "head"): [(850, 572, 932, 610, 0, 44)],
    ("soldier_01", "helmet"): [(600, 540, 672, 582, 0, -60)],
    ("soldier_03", "helmet"): [(600, 540, 672, 582, 0, -60)],
}
# The boots' outlines on the left of the sheet; the right is its mirror image.
BOOT = {
    "soldier_01": [[(244, 760), (262, 712), (290, 700), (304, 730), (300, 868), (345, 868), (404, 925), (404, 1000), (206, 1000), (214, 930), (246, 868)], [(28, 408), (252, 408), (252, 494), (28, 494)]],
    "soldier_03": [[(244, 800), (256, 745), (290, 722), (304, 760), (300, 862), (345, 868), (404, 925), (404, 1000), (206, 1000), (214, 930), (244, 868)], [(28, 0), (250, 0), (250, 60), (28, 60)]],
    "soldier_05": [[(226, 860), (240, 790), (284, 700), (318, 768), (316, 848), (392, 898), (420, 972), (404, 1000), (222, 1000), (228, 900)]],
}


def smooth(x, a, b):
    t = np.clip((x - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def paint_over(im, rects):
    s = im.shape[0] / 1000
    for x0, y0, x1, y1, dx, dy in rects:
        x0, y0, x1, y1, dx, dy = (int(round(v * s)) for v in (x0, y0, x1, y1, dx, dy))
        w, h = x1 - x0, y1 - y0
        f = max(3, int(5 * s))
        m = np.zeros((h, w), np.float32)
        m[f:-f, f:-f] = 1
        m = cv2.GaussianBlur(m, (0, 0), f / 2)[..., None]
        src = im[y0 + dy:y1 + dy, x0 + dx:x1 + dx].astype(np.float32)
        im[y0:y1, x0:x1] = im[y0:y1, x0:x1] * (1 - m) + src * m
    return im


def dye(im, name, kind):
    """Swap the cloth's colours; `im` is RGB 0..255."""
    f = im.astype(np.float32)
    r, g, b = f[..., 0], f[..., 1], f[..., 2]
    lum = 0.3 * r + 0.59 * g + 0.11 * b
    # Skin, leather and hair are clearly redder than they are green; the cloth isn't.
    cloth = (1 - smooth(r / (g + 1), 1.05, 1.13)) * smooth(lum, 26, 44)
    size = im.shape[0] / 2048
    cloth = cv2.GaussianBlur(cloth, (0, 0), 1.2 * size)
    if kind == "head":
        # The face and hair: only the collar and cap, below and right of these lines.
        h, w = lum.shape
        yy, xx = np.mgrid[0:h, 0:w] / np.float32(h)
        inside = (yy > 0.6) & ((xx < 0.11) | (xx < 0.17) & (yy > 0.755) | (xx < 0.31) & (yy > 0.8))
        cloth *= ((yy > 0.455) & ((xx < 0.19) | (yy > 0.54)) & ~inside).astype(np.float32)
    wide = 22 * size
    fold = cv2.GaussianBlur(lum * cloth, (0, 0), wide) / (cv2.GaussianBlur(cloth, (0, 0), wide) + 1e-3)
    soft = cv2.medianBlur(np.clip(lum, 0, 255).astype(np.uint8), max(3, int(9 * size) | 1)).astype(np.float32)
    soft = cv2.GaussianBlur(soft, (0, 0), 1.5 * size)
    pat = soft / (fold + 8)
    fine = (lum + 12) / (soft + 12)
    k = smooth(pat, 0.72, 1.25)[..., None]
    shade = np.clip(fold / 105.0, 0.35, 1.35) * (0.80 + 0.20 * pat) * (0.55 + 0.45 * fine)
    whole, legs = DYES[name]

    def colour(d):
        light, dark = (np.array(c, np.float32) for c in d)
        return (dark + (light - dark) * k) * shade[..., None]

    new = colour(whole)
    if legs and kind == "body":
        h, w = lum.shape
        yy, xx = np.mgrid[0:h, 0:w] / np.float32(h)
        leg = ((yy < 0.445) & ((xx < 0.31) | (xx > 0.695)))[..., None]
        new = np.where(leg, colour(legs), new)
    c = cloth[..., None]
    f = f * (1 - c) + new * c
    if kind == "body":
        s = im.shape[0] / 1000
        m = np.zeros(lum.shape, np.uint8)
        for shape in BOOT[name]:
            p = np.array(shape, np.float32)
            for q in (p, np.stack([1000 - p[:, 0], p[:, 1]], 1)):
                cv2.fillPoly(m, [np.int32(q * s)], 255)
        m = cv2.GaussianBlur(m, (0, 0), 1.5 * size)[..., None] / 255.0
        # (Bare skin runs up to them on some.)
        m *= 1 - smooth(r / (g + 1), 1.36, 1.46)[..., None]
        f = f * (1 - m) + lum[..., None] * np.array([0.56, 0.45, 0.35], np.float32) * m
    return np.clip(f, 0, 255).astype(np.uint8)


def cloud(shape, sigma, seed):
    """Soft blotches, 0 to 1. (Drawn small and enlarged: no fine speckle.)"""
    k = max(1, int(sigma / 4))
    n = np.random.default_rng(seed).standard_normal((shape[0] // k + 2, shape[1] // k + 2)).astype(np.float32)
    n = cv2.GaussianBlur(n, (0, 0), sigma / k)
    n = (n - n.mean()) / (n.std() + 1e-6)
    return np.clip(cv2.resize(n, (shape[1], shape[0]), interpolation=cv2.INTER_CUBIC) * 0.5 + 0.5, 0, 1)


def wear(im, name, kind):
    """Years of wear on ordinary clothes."""
    if name == "scav_tracksuit" and kind == "body":
        # A sports brand's mark on the chest.
        im = paint_over(im, [(486, 478, 590, 526, -92, 4)])
    if name == "mara" and kind == "body":
        im = paint_over(im, [(430, 470, 570, 625, 0, 140)])
    # Mara and Corwin have a roof and a washtub.
    care = 0.6 if name in ("mara", "corwin") else 1.0
    f = im.astype(np.float32)
    h, w = f.shape[:2]
    s = h / 2048
    seed = sum(map(ord, name))
    lum = (f @ np.array([0.3, 0.59, 0.11], np.float32))[..., None]
    yy, xx = np.mgrid[0:h, 0:w] / np.float32(h)
    blot = smooth(cloud((h, w), 70 * s, seed), 0.45, 0.95) * 0.7 + smooth(cloud((h, w), 22 * s, seed + 1), 0.6, 1.0) * 0.5
    if kind == "head":
        f = lum + (f - lum) * 0.86
        dirt = np.clip(0.22 * blot + 0.05, 0, 1) * care
    else:
        hands = ((yy > 0.835) & ((xx < 0.25) | (xx > 0.75))).astype(np.float32)
        side = (xx < 0.31) | (xx > 0.69)
        # Mud up the legs, grime at the cuffs, and boots that have never been cleaned.
        mud = side * (yy < 0.42) * smooth(yy, 0.17, 0.42) * 0.55 + side * (yy > 0.42) * smooth(yy, 0.66, 0.82) * 0.25
        mud = mud + ((yy > 0.70) & (xx > 0.2) & (xx < 0.8)) * 0.3
        if name == "mara":
            # Her sheet is laid out the other way up.
            hands = (side * (yy < 0.52)).astype(np.float32)
            mud = side * smooth(yy, 0.74, 1.0) * 0.5
        dirt = np.clip(0.10 + 0.42 * blot + mud * (0.6 + 0.8 * blot), 0, 0.82) * (1 - 0.55 * hands) * care
        fade = (1 - (0.48 - 0.30 * hands) * care)[..., None]
        f = lum + (f - lum) * fade
        # White goes grey sooner than dark things get lighter.
        f *= (1 - 0.34 * lum / 255) * np.array([0.93, 0.90, 0.84], np.float32) * (1 + 0.08 * hands[..., None])
    earth = (0.30 * lum + 26) * np.array([1.12, 0.94, 0.70], np.float32)
    f = f * (1 - dirt[..., None]) + earth * dirt[..., None]
    f *= smooth(lum[..., 0], 0, 6)[..., None]
    return np.clip(f, 0, 255).astype(np.uint8)


def main():
    for name in [*DYES, "scav_flannel", "scav_hoodie", "scav_tracksuit", "scav_woodsman", "scav_worker", "mara", "corwin"]:
        raw = open(f"{SRC}/{name}.glb", "rb").read()
        n = struct.unpack("<I", raw[12:16])[0]
        g = json.loads(raw[20:20 + n])
        blob = raw[20 + n + 8:]
        parts = []
        images = {im["bufferView"]: im for im in g["images"]}
        at = 0
        for i, v in enumerate(g["bufferViews"]):
            data = blob[v.get("byteOffset", 0):v.get("byteOffset", 0) + v["byteLength"]]
            im = images.get(i)
            if im and "_color" in im["name"]:
                kind = next((k for k in ("body", "head", "helmet", "equipment") if k in im["name"]), None)
                if kind and not (kind == "head" and name in ("soldier_01", "soldier_03")):
                    px = cv2.cvtColor(cv2.imdecode(np.frombuffer(data, np.uint8), cv2.IMREAD_COLOR), cv2.COLOR_BGR2RGB)
                    if name in DYES:
                        px = dye(paint_over(px, PATCHES.get((name, kind), [])), name, kind)
                    else:
                        px = wear(px, name, kind)
                    ok, enc = cv2.imencode(".jpg", cv2.cvtColor(px, cv2.COLOR_RGB2BGR), [cv2.IMWRITE_JPEG_QUALITY, 92])
                    data = enc.tobytes()
                    im["mimeType"] = "image/jpeg"
            at += -at % 4
            parts.append((at, data))
            v["byteOffset"], v["byteLength"] = at, len(data)
            at += len(data)
        body = bytearray(at + (-at % 4))
        for o, d in parts:
            body[o:o + len(d)] = d
        g["buffers"][0]["byteLength"] = len(body)
        js = json.dumps(g, separators=(",", ":")).encode()
        js += b" " * (-len(js) % 4)
        with open(f"{OUT}/{name}.glb", "wb") as f:
            f.write(struct.pack("<4sII", b"glTF", 2, 12 + 8 + len(js) + 8 + len(body)) + struct.pack("<I4s", len(js), b"JSON") + js + struct.pack("<I4s", len(body), b"BIN\0") + bytes(body))
        print(name, len(raw), "->", 28 + len(js) + len(body))


main()
