"""The L1A1's furniture came with its wood and plastic marked as part metal and quite shiny, so it
mirrored the sky. This makes both plain, dull surfaces and leaves the steel fittings alone.
Run once on a fresh export from build_slr.py: python3 tools/slr_furniture.py assets/guns/slr.glb"""
import io, json, struct, sys
import numpy as np
from PIL import Image

path = sys.argv[1]
b = open(path, 'rb').read()
n = struct.unpack('<I', b[12:16])[0]
j, data = json.loads(b[20:20 + n]), b[28 + n:]
mat = next(m for m in j['materials'] if m['name'] == 'L1A1_SLR_Furniture')
assert not mat.get('extras', {}).get('dull'), 'already done'
mat.setdefault('extras', {})['dull'] = True
img = j['textures'][mat['pbrMetallicRoughness']['metallicRoughnessTexture']['index']]['source']
views = j['bufferViews']
parts = [data[v.get('byteOffset', 0):v.get('byteOffset', 0) + v['byteLength']] for v in views]
at = j['images'][img]['bufferView']
orm = np.array(Image.open(io.BytesIO(parts[at])).convert('RGB')).astype(np.float32) / 255
# Steel is marked as nearly all metal, wood and plastic as something less.
steel = np.clip((orm[..., 2] - 0.78) / 0.1, 0, 1)
orm[..., 1] = orm[..., 1] * steel + (0.56 + 0.4 * orm[..., 1]) * (1 - steel)
orm[..., 2] *= steel
out = io.BytesIO()
Image.fromarray((orm * 255 + 0.5).astype(np.uint8)).save(out, 'JPEG', quality=92, subsampling=0)
parts[at], j['images'][img]['mimeType'] = out.getvalue(), 'image/jpeg'
blob = b''
for v, p in zip(views, parts):
    blob += b'\0' * (-len(blob) % 4)
    v['byteOffset'], v['byteLength'] = len(blob), len(p)
    blob += p
blob += b'\0' * (-len(blob) % 4)
j['buffers'][0]['byteLength'] = len(blob)
head = json.dumps(j, separators=(',', ':')).encode()
head += b' ' * (-len(head) % 4)
with open(path, 'wb') as f:
    f.write(struct.pack('<4sII', b'glTF', 2, 28 + len(head) + len(blob)) + struct.pack('<I4s', len(head), b'JSON') + head + struct.pack('<I4s', len(blob), b'BIN\0') + blob)
print('dulled', path, len(blob))
