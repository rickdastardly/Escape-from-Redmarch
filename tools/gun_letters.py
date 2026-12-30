"""The letters stamped on guns (src/marking.rs): ASCII 32 to 127 in one picture, 16 across.

    python3 tools/gun_letters.py

White where the metal is cut, black along the top edge where the cut is in shadow, and see-through
round it. `~` is the arsenals' triangle and `_` a small star.
"""
import math
import os

import numpy as np
from PIL import Image, ImageDraw, ImageFilter, ImageFont

here = os.path.dirname(os.path.abspath(__file__))
S, W, H = 4, 32, 64
font = ImageFont.truetype(os.path.join(here, "../assets/fonts/BarlowCondensed-SemiBold.ttf"), 58 * S)
sheet = Image.new("L", (16 * W * S, 8 * H * S), 0)
d = ImageDraw.Draw(sheet)
for i in range(96):
    ch = chr(32 + i)
    x, y = (i % 16 + 0.5) * W * S, (i // 16 + 0.5) * H * S
    if ch == "~":
        d.polygon([(x, y - 17 * S), (x - 13 * S, y + 17 * S), (x + 13 * S, y + 17 * S)], outline=255, width=5 * S)
    elif ch == "_":
        d.polygon([(x + math.sin(k * math.pi / 5) * (12 if k % 2 == 0 else 5) * S, y - math.cos(k * math.pi / 5) * (12 if k % 2 == 0 else 5) * S) for k in range(10)], fill=255)
    elif i < 95:
        one = Image.new("L", (W * S * 2, H * S), 0)
        ImageDraw.Draw(one).text((W * S, H * S * 0.84), ch, font=font, fill=255, anchor="ms")
        wide = font.getlength(ch)
        room = (W - 5) * S
        if wide > room:
            one = one.resize((int(one.width * room / wide), one.height))
        sheet.paste(one.crop((one.width // 2 - W * S // 2, 0, one.width // 2 + W * S // 2, H * S)), (int(x - W * S / 2), int(y - H * S / 2)))
a = np.asarray(sheet.filter(ImageFilter.GaussianBlur(S * 0.5)), float) / 255
down = np.roll(a, 3 * S, axis=0)
lit = np.clip(a * 0.12 + down * 0.88, 0, 1)
lit = np.where(a > 0.02, lit, 1.0)
small = lambda p: np.asarray(Image.fromarray((p * 255).astype("uint8")).resize((16 * W, 8 * H), Image.BOX))
lit, a = small(lit), small(a)
Image.fromarray(np.dstack([lit, lit, lit, a]), "RGBA").save(os.path.join(here, "../assets/guns/letters.png"), optimize=True)
