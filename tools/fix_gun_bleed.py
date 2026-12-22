"""Stops a gun's texture showing thin pale lines along its seams, and can lift one that's nearly black.

    fix_gun_bleed.py check  <gun.glb>...
    fix_gun_bleed.py fix <gun.glb> [lift]

A texture is only painted where the model uses it. If the space between is a pale grey, it bleeds
in along every seam once the picture is shrunk to fit the screen. `fix` carries each painted patch's
own colour out over the gaps. `lift` (0 to 1) brings the darkest steel up to a dark grey.
"""
import io, json, struct, sys
import numpy as np
from PIL import Image, ImageDraw
from scipy import ndimage as ni


def load(path):
    b = open(path, 'rb').read()
    n = struct.unpack('<I', b[12:16])[0]
    return json.loads(b[20:20 + n]), bytearray(b[28 + n:])


def save(path, j, views):
    """Writes the glb again from its buffer views, since a picture may have changed size."""
    out = bytearray()
    for v, d in zip(j['bufferViews'], views):
        out += b'\0' * (-len(out) % 4)
        v['byteOffset'], v['byteLength'] = len(out), len(d)
        out += d
    out += b'\0' * (-len(out) % 4)
    j['buffers'] = [{'byteLength': len(out)}]
    js = json.dumps(j, separators=(',', ':')).encode()
    js += b' ' * (-len(js) % 4)
    with open(path, 'wb') as f:
        f.write(struct.pack('<4sII', b'glTF', 2, 28 + len(js) + len(out)))
        f.write(struct.pack('<I4s', len(js), b'JSON') + js + struct.pack('<I4s', len(out), b'BIN\0') + out)


def read(j, d, i):
    a = j['accessors'][i]
    v = j['bufferViews'][a['bufferView']]
    t = {5126: np.float32, 5125: np.uint32, 5123: np.uint16}[a['componentType']]
    k = {'SCALAR': 1, 'VEC2': 2}[a['type']]
    return np.frombuffer(bytes(d), t, a['count'] * k, v.get('byteOffset', 0) + a.get('byteOffset', 0)).reshape(-1, k)


def used(j, d, mat, size):
    """Which pixels of a material's texture the model shows."""
    im = Image.new('1', size)
    dr = ImageDraw.Draw(im)
    for m in j['meshes']:
        for p in m['primitives']:
            if p.get('material') == mat:
                uv = read(j, d, p['attributes']['TEXCOORD_0']) % 1.0000001 * np.array(size)
                for t in uv[read(j, d, p['indices']).ravel()].reshape(-1, 3, 2):
                    if np.ptp(t, axis=0).max() < size[0] * 0.5:
                        dr.polygon([tuple(q) for q in t], fill=1, outline=1)
    return np.array(im)


def pictures(j, d):
    """Each material's colour picture: (material, image index, the picture)."""
    for mi, m in enumerate(j.get('materials', [])):
        t = m.get('pbrMetallicRoughness', {}).get('baseColorTexture')
        if t:
            src = j['textures'][t['index']]['source']
            v = j['bufferViews'][j['images'][src]['bufferView']]
            yield mi, src, Image.open(io.BytesIO(bytes(d[v.get('byteOffset', 0):v.get('byteOffset', 0) + v['byteLength']])))


def main():
    if sys.argv[1] == 'check':
        for path in sys.argv[2:]:
            j, d = load(path)
            for mi, src, im in pictures(j, d):
                on = used(j, d, mi, im.size)
                if on.any() and not on.all():
                    g = np.asarray(im.convert('L'))
                    edge = ni.binary_dilation(on, iterations=4) & ~ni.binary_dilation(on, iterations=2)
                    near = on & ~ni.binary_erosion(on, iterations=4)
                    print(path.split('/')[-1], j['materials'][mi]['name'], im.size, im.mode, 'used %.2f' % on.mean(), 'inside', int(np.median(g[near])), 'outside', int(np.median(g[edge])))
        return
    path, lift = sys.argv[2], float(sys.argv[3]) if len(sys.argv) > 3 else 0.0
    j, d = load(path)
    views = [bytes(d[v.get('byteOffset', 0):v.get('byteOffset', 0) + v['byteLength']]) for v in j['bufferViews']]
    for mi, src, im in pictures(j, d):
        if im.mode != 'RGB':
            continue
        on = used(j, d, mi, im.size)
        px = np.asarray(im)
        # Trust the middle of each patch; its rim may already have the gap's colour in it. Patches
        # too thin to have a middle are kept whole.
        core = ni.binary_erosion(on, iterations=2)
        lab, n = ni.label(on)
        thin = np.ones(n + 1, bool)
        thin[np.unique(lab[core])] = False
        good = core | (thin[lab] & on)
        at = ni.distance_transform_edt(~good, return_distances=False, return_indices=True)
        px = px[at[0], at[1]]
        if lift:
            v = np.arange(256) / 255
            curve = v + lift * 0.16 * np.exp(-((v / 0.20) ** 2))
            px = (np.clip(curve, 0, 1) * 255).round().astype(np.uint8)[px]
        buf = io.BytesIO()
        img = j['images'][src]
        if img.get('mimeType') == 'image/jpeg':
            Image.fromarray(px).save(buf, 'JPEG', quality=93)
        else:
            Image.fromarray(px).save(buf, 'PNG')
        views[img['bufferView']] = buf.getvalue()
        print(j['materials'][mi]['name'], im.size, 'patches', n, 'thin', int(thin[1:].sum()))
    save(path, j, views)


main()
