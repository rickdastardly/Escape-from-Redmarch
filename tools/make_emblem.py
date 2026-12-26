"""make_emblem.py: the game's badge and icon, for the game, the launcher, the setup program and the
website, cut from the picture `tools/make_icon.py` draws (installer/art/face.jpg).

    python3 tools/make_emblem.py [folder]     writes installer/art/{emblem.png,icon.png,icon.ico} and
                                              art/icon.ico; with a folder, the website's icons there
"""
import os
import shutil
import sys

from PIL import Image, ImageChops, ImageDraw, ImageEnhance, ImageFilter

S = 1024
HERE = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")
ART = os.path.join(HERE, "installer", "art")
GOLD, INK = (203, 160, 76), (17, 17, 16)
FACE = Image.open(os.path.join(ART, "face.jpg")).convert("RGB")


def close(half, x=0.5, y=0.475):
    """The picture, cut in to `half` its width either side of a point."""
    return FACE.crop([round(v * FACE.width) for v in (x - half, y - half, x + half, y + half)]).resize((S, S), Image.LANCZOS)


def mask(shape):
    m = Image.new("L", (S * 2, S * 2))
    shape(ImageDraw.Draw(m))
    return m.resize((S, S), Image.LANCZOS)


def dim(im, much=0.45):
    """Darker toward the corners."""
    v = Image.new("L", (64, 64))
    v.putdata([int(255 * (1 - much * min(1.0, ((x / 31.5 - 1) ** 2 + (y / 31.5 - 1) ** 2) / 1.7) ** 1.5)) for y in range(64) for x in range(64)])
    return ImageChops.multiply(im, v.resize((S, S), Image.BICUBIC).convert("RGB"))


def badge():
    """Round, with a gold rim and a dark one inside it."""
    out = Image.new("RGBA", (S, S))
    for r, c in [(0.497, GOLD), (0.470, INK), (0.455, None)]:
        m = mask(lambda d: d.ellipse([2 * S * (0.5 - r), 2 * S * (0.5 - r), 2 * S * (0.5 + r), 2 * S * (0.5 + r)], fill=255))
        out.paste(Image.new("RGB", (S, S), c) if c else dim(close(0.46), 0.3), (0, 0), m)
    return out


def tile(size):
    """A square with its corners off. The smaller it is the closer in it goes, so it's still two lenses
    and a filter at sixteen pixels."""
    half = 0.475 if size > 64 else 0.42 if size > 32 else 0.36
    im = dim(close(half, y=0.475 if size > 32 else 0.50))
    if size <= 48:
        im = ImageEnhance.Contrast(ImageEnhance.Brightness(im).enhance(1.18)).enhance(1.12)
    out = Image.new("RGBA", (S, S))
    rim = 0 if size <= 32 else 14
    square = lambda i, r: mask(lambda d: d.rounded_rectangle([i * 2, i * 2, 2 * (S - i) - 1, 2 * (S - i) - 1], r * 2, fill=255))
    if rim:
        out.paste(Image.new("RGB", (S, S), (118, 84, 44)), (0, 0), square(0, 190))
    out.paste(im, (0, 0), square(rim, 190 - rim))
    out = out.resize((size, size), Image.LANCZOS)
    return out.filter(ImageFilter.UnsharpMask(0.6, 70, 0)) if size <= 48 else out


badge().resize((512, 512), Image.LANCZOS).save(os.path.join(ART, "emblem.png"))
tile(256).save(os.path.join(ART, "icon.png"))
sizes = [256, 128, 64, 48, 32, 24, 16]
tile(256).save(os.path.join(ART, "icon.ico"), sizes=[(s, s) for s in sizes], append_images=[tile(s) for s in sizes[1:]])
shutil.copyfile(os.path.join(ART, "icon.ico"), os.path.join(HERE, "art", "icon.ico"))
if len(sys.argv) > 1:
    tile(180).save(os.path.join(sys.argv[1], "icon-180.png"))
    tile(32).save(os.path.join(sys.argv[1], "icon-32.png"))
