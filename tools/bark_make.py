"""Bark for the firs, from Poly Haven's bark_brown_02 (CC0): the broad light and dark bands it was
photographed with are evened out, and it is greyed towards spruce."""
from PIL import Image, ImageFilter, ImageChops
import sys, numpy as np
src, out = sys.argv[1], sys.argv[2]
im = Image.open(f'{src}/bb2_diff.jpg').convert('RGB')
n = im.width
# Broad shading: a heavy blur, done small and wrapped so the edges still meet.
s = np.asarray(im.resize((256, 256), Image.LANCZOS), np.float32)
t = np.tile(s, (3, 3, 1)).astype(np.uint8)
b = np.asarray(Image.fromarray(t).filter(ImageFilter.GaussianBlur(20)), np.float32)[256:512, 256:512]
lum = b @ np.float32([.3, .59, .11])
gain = (lum.mean() / lum) ** 0.8
g = np.asarray(Image.fromarray(np.tile(gain, (3, 3))).resize((n * 3, n * 3), Image.BICUBIC).crop((n, n, 2 * n, 2 * n)), np.float32)[..., None]
a = np.asarray(im, np.float32) * g
grey = (a @ np.float32([.3, .59, .11]))[..., None]
a = grey + (a - grey) * 0.5                       # half the colour
a = a * np.float32([0.80, 0.74, 0.68])            # spruce: grey-brown, darker
Image.fromarray(np.clip(a, 0, 255).astype(np.uint8)).save(f'{out}/diff.jpg', quality=90)
Image.open(f'{src}/bb2_nor_gl.jpg').save(f'{out}/nor.jpg', quality=92)
Image.open(f'{src}/bb2_arm.jpg').save(f'{out}/arm.jpg', quality=88)
