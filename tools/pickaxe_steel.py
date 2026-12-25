"""pickaxe_steel.py <original folder> <out folder>: the scanned pickaxe's head is caked in the same dust
as its handle, and reads as wood. This gives it dark, rusty steel with worn points, and the handle the
colour of ash wood. (The scan is Poly Haven's `picke_dirty_01`, CC0.)"""
import sys

import numpy as np
from PIL import Image, ImageFilter

src, out = sys.argv[1:3]
diff = np.asarray(Image.open(src + "/diff.jpg").convert("RGB")).astype(np.float32) / 255
arm = np.asarray(Image.open(src + "/arm.jpg").convert("RGB")).astype(np.float32) / 255
soft = lambda a, r: np.asarray(Image.fromarray((np.clip(a, 0, 1) * 255).astype(np.uint8)).filter(ImageFilter.GaussianBlur(r))).astype(np.float32) / 255
k = diff.shape[1] / 1024
# Steel is where the scan's metal map has anything at all near by.
steel = np.clip((soft((arm[..., 2] > 0.22) & (arm[..., 0] > 0.55), 9 * k) - 0.10) * 8, 0, 1)[..., None]
light = diff.mean(2, keepdims=True)
detail = light / np.maximum(soft(light[..., 0], 24 * k)[..., None], 0.05)
rust = np.clip((soft(arm[..., 2] < 0.2, 3 * k)[..., None] - 0.35) * 1.6, 0, 1)
shine = np.clip((soft(arm[..., 2], 5 * k)[..., None] - 0.45) * 2.2, 0, 1)
iron = np.array([0.30, 0.30, 0.31]) * (1 - rust) + np.array([0.33, 0.20, 0.13]) * rust
iron = (iron + 0.22 * shine) * np.clip(detail, 0.45, 1.7) ** 1.3
wood = np.clip(diff * [1.10, 0.92, 0.68], 0, 1) ** 1.12
Image.fromarray((np.clip(wood * (1 - steel) + iron * steel, 0, 1) * 255).astype(np.uint8)).save(out + "/diff.jpg", quality=94)
rough = arm[..., 1:2] * (1 - steel) + (0.42 + 0.38 * rust - 0.12 * shine) * steel
metal = (1 - 0.75 * rust) * 0.9 * steel
Image.fromarray((np.clip(np.concatenate([arm[..., :1], rough, metal], 2), 0, 1) * 255).astype(np.uint8)).save(out + "/arm.jpg", quality=94)
