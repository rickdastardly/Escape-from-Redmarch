"""lift_icons.py [folder]: brighten inventory pictures of dark things (black guns, black optics) so
they read on the dark tiles. Pictures that are light enough already are left alone, so it can be run
again after `render_icons.py` without harm."""
import glob, os, sys
import numpy as np
from PIL import Image

WANT = 92.0   # average brightness of the thing itself, 0 to 255
folder = sys.argv[1] if len(sys.argv) > 1 else 'assets/icons'
for f in sorted(glob.glob(folder + '/*.png')):
    im = Image.open(f).convert('RGBA')
    a = np.asarray(im).copy()
    solid = a[..., 3] > 128
    if not solid.any():
        continue
    rgb = a[..., :3].astype(np.float32) / 255
    mean = lambda g: (rgb[solid] ** g).mean() * 255
    if mean(1.0) > WANT - 4:
        continue
    lo, hi = 0.4, 1.0
    for _ in range(20):
        g = (lo + hi) / 2
        lo, hi = (g, hi) if mean(g) > WANT else (lo, g)
    a[..., :3] = (rgb ** g * 255 + 0.5).astype(np.uint8)
    Image.fromarray(a).save(f)
    print(f'{os.path.basename(f)}: gamma {g:.2f}')
