"""Give the scanned BMW an ordinary registration in place of its author's web address.

python3 tools/number_plate.py <baseColor.png from the download> <out.png> ["REG"]

Run it before `tex_pipeline local` packs the car's textures. The plate lies on its side in the
texture and mirrored. The new one gets rusty bolts and a little grime.
"""
import sys
from PIL import Image, ImageDraw, ImageFont

PLATE = (1279, 491, 1347, 844)  # inside the black border, in the 4096 px texture
src, out, reg = sys.argv[1], sys.argv[2], (sys.argv + ["417 KDR"])[3]
im = Image.open(src).convert("RGBA")
alpha = im.getchannel("A")
x0, y0, x1, y1 = PLATE
w, h = y1 - y0, x1 - x0
plate = Image.new("RGB", (w, h), (178, 175, 163))
draw = ImageDraw.Draw(plate)
font = ImageFont.truetype("assets/fonts/BarlowCondensed-SemiBold.ttf", 68)
box = draw.textbbox((0, 0), reg, font=font)
draw.text(((w - box[2] - box[0]) / 2, (h - box[3] - box[1]) / 2), reg, font=font, fill=(28, 28, 30))
for x in (26, w - 26):
    draw.ellipse((x - 5, 7, x + 5, 17), fill=(96, 62, 40))
grime = im.crop((x0 - 260, y0 + 1900, x0 - 260 + h, y0 + 1900 + w)).convert("L").rotate(90, expand=True).resize((w // 4, h // 4)).resize((w, h), Image.BILINEAR)
plate = Image.composite(plate, Image.new("RGB", (w, h), (92, 78, 62)), grime.point(lambda v: min(255, 150 + v)))
im.paste(plate.transpose(Image.FLIP_TOP_BOTTOM).rotate(-90, expand=True), (x0, y0))
im.putalpha(alpha)
im.save(out)
