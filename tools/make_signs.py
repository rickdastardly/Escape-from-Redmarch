"""Shop sign boards for the high street: painted boards with lettering, 1536x128 (12:1).
Clean and flat (no noise or grit): a soft fade towards the edges is the only wear.

    python3 tools/make_signs.py assets/signs
"""
import sys, os
from PIL import Image, ImageDraw, ImageFont

OUT = sys.argv[1]
BOLD = "/usr/share/fonts/truetype/dejavu/DejaVuSansCondensed-Bold.ttf"
SERIF = "/usr/share/fonts/truetype/dejavu/DejaVuSerif-Bold.ttf"
W, H = 1536, 128

SIGNS = [
    # file, text, board colour, letter colour, font, extra
    ("market", "MINI MARKET", (22, 58, 44), (236, 226, 196), BOLD, None),
    ("groceries", "GROCERIES  &  NEWS", (120, 28, 24), (240, 232, 210), BOLD, None),
    ("pharmacy", "PHARMACY", (240, 240, 236), (18, 120, 70), BOLD, "cross"),
    ("chemist", "CHEMIST", (16, 90, 60), (240, 240, 236), BOLD, "cross"),
    ("cafe", "CAFE  ·  BAKERY", (36, 30, 26), (226, 196, 140), SERIF, None),
    ("coffee", "COFFEE HOUSE", (60, 38, 28), (236, 222, 196), SERIF, None),
    ("auto", "AUTO REPAIR", (24, 40, 78), (240, 200, 60), BOLD, None),
    ("tyres", "TYRES  &  EXHAUSTS", (30, 30, 32), (236, 236, 230), BOLD, None),
    # The stalls at the market places.
    ("stall_scrap", "SCRAP  &  TOOLS", (66, 52, 34), (236, 214, 160), BOLD, None),
    ("stall_food", "PROVISIONS", (34, 62, 40), (240, 230, 200), SERIF, None),
    ("stall_guns", "GUNS  &  ROUNDS", (26, 28, 30), (226, 190, 96), BOLD, None),
    ("stall_medicine", "MEDICINE  &  ARMOUR", (232, 230, 220), (20, 104, 66), BOLD, "cross"),
    ("stall_curios", "KEYS  &  CURIOS", (84, 28, 34), (240, 216, 160), SERIF, None),
    ("garage", "GARAGE  -  MOT", (70, 72, 74), (250, 250, 245), BOLD, None),
]

os.makedirs(OUT, exist_ok=True)
for name, text, bg, fg, font_path, extra in SIGNS:
    im = Image.new("RGB", (W, H), bg)
    d = ImageDraw.Draw(im)
    # Thin inset border in the letter colour, slightly faded.
    edge = tuple(int(f * 0.7 + b * 0.3) for f, b in zip(fg, bg))
    d.rectangle([8, 8, W - 9, H - 9], outline=edge, width=4)
    size = 84
    font = ImageFont.truetype(font_path, size)
    while d.textlength(text, font=font) > W * 0.78 and size > 30:
        size -= 4
        font = ImageFont.truetype(font_path, size)
    tw = d.textlength(text, font=font)
    x = (W - tw) / 2
    if extra == "cross":
        # A pharmacy cross at each end.
        for cx in (90, W - 90):
            c = (18, 150, 80) if bg[0] > 128 else (240, 240, 236)
            d.rectangle([cx - 14, 26, cx + 14, H - 26], fill=c)
            d.rectangle([cx - 38, H / 2 - 14, cx + 38, H / 2 + 14], fill=c)
    asc, desc = font.getmetrics()
    y = (H - (asc + desc)) / 2 + 2
    d.text((x, y), text, font=font, fill=fg)
    # Sun fade: a smooth lightening towards the top, nothing high-frequency.
    fade = Image.linear_gradient("L").resize((W, H)).transpose(Image.FLIP_TOP_BOTTOM)
    fade = fade.point(lambda v: int(v * 0.16))
    white = Image.new("RGB", (W, H), (235, 232, 222))
    im = Image.composite(white, im, fade)
    im.save(os.path.join(OUT, name + ".png"), optimize=False)
    print("sign", name)
