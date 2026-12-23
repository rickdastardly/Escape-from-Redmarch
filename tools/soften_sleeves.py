#!/usr/bin/env python3
"""The scanned sleeves' normal map has the weave of the cloth in it, thread by thread. That's finer than a
pixel on screen, so under a torch or headlamps it turned into speckle. This keeps the folds and seams and
takes most of the weave out; the gloves are left as they are.

  python3 tools/soften_sleeves.py <hands_normal.png> <out.png>
  tex_pipeline local --normal <out.png> --size 2048 --dir assets/characters/arms
"""
import sys
from PIL import Image, ImageFilter

im = Image.open(sys.argv[1]).convert("RGB").resize((2048, 2048))
sleeves = Image.new("L", im.size, 0)
sleeves.paste(200, (0, 952, 2048, 2048))
Image.composite(im.filter(ImageFilter.GaussianBlur(3.2)), im, sleeves.filter(ImageFilter.GaussianBlur(5))).save(sys.argv[2])
