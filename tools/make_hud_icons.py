"""Clean white HUD symbols (heart, bolt, drop, runner, weight, hammer) on transparent,
drawn at 4x and scaled down so the edges are smooth. Run: python3 tools/make_hud_icons.py"""
from PIL import Image, ImageDraw
import math, os

S = 256  # draw size; saved at 64
OUT = os.path.join(os.path.dirname(__file__), "..", "assets", "icons", "hud")


def save(img, name):
    img.resize((64, 64), Image.LANCZOS).save(os.path.join(OUT, name + ".png"))


def heart():
    im = Image.new("RGBA", (S, S), (0, 0, 0, 0)); d = ImageDraw.Draw(im)
    pts = []
    for i in range(361):
        t = math.radians(i)
        x = 16 * math.sin(t) ** 3
        y = 13 * math.cos(t) - 5 * math.cos(2 * t) - 2 * math.cos(3 * t) - math.cos(4 * t)
        pts.append((S / 2 + x * 7.2, S / 2 - y * 7.2 - 6))
    d.polygon(pts, fill="white")
    # A medical cross cut out of the heart reads as "health", not "love".
    w, l = 22, 70
    c = (S / 2, S / 2 - 4)
    d.rectangle([c[0] - w / 2, c[1] - l / 2, c[0] + w / 2, c[1] + l / 2], fill=(0, 0, 0, 0))
    d.rectangle([c[0] - l / 2, c[1] - w / 2, c[0] + l / 2, c[1] + w / 2], fill=(0, 0, 0, 0))
    save(im, "health")


def bolt():
    im = Image.new("RGBA", (S, S), (0, 0, 0, 0)); d = ImageDraw.Draw(im)
    d.polygon([(150, 18), (58, 142), (118, 142), (96, 238), (198, 104), (136, 104), (168, 18)], fill="white")
    save(im, "energy")


def drop():
    im = Image.new("RGBA", (S, S), (0, 0, 0, 0)); d = ImageDraw.Draw(im)
    cx, cy, r = S / 2, 158, 72
    d.ellipse([cx - r, cy - r, cx + r, cy + r], fill="white")
    d.polygon([(cx, 18), (cx - r * 0.93, cy - r * 0.37), (cx + r * 0.93, cy - r * 0.37)], fill="white")
    # A soft highlight so it reads as water.
    d.arc([cx - r + 22, cy - r + 22, cx + r - 22, cy + r - 22], 120, 190, fill=(0, 0, 0, 0), width=12)
    save(im, "hydration")


def runner():
    im = Image.new("RGBA", (S, S), (0, 0, 0, 0)); d = ImageDraw.Draw(im)
    W = 26
    def limb(a, b):
        d.line([a, b], fill="white", width=W)
        for p in (a, b):
            d.ellipse([p[0] - W / 2, p[1] - W / 2, p[0] + W / 2, p[1] + W / 2], fill="white")
    d.ellipse([150, 22, 196, 68], fill="white")              # head
    limb((150, 84), (118, 150))                               # body
    limb((150, 84), (190, 120)); limb((190, 120), (222, 104))  # front arm
    limb((150, 84), (106, 98)); limb((106, 98), (80, 128))     # back arm
    limb((118, 150), (170, 180)); limb((170, 180), (160, 236)) # front leg
    limb((118, 150), (86, 196)); limb((86, 196), (36, 196))    # back leg
    save(im, "stamina")


def weight():
    im = Image.new("RGBA", (S, S), (0, 0, 0, 0)); d = ImageDraw.Draw(im)
    d.ellipse([88, 22, 168, 102], outline="white", width=24)
    d.polygon([(60, 92), (196, 92), (232, 234), (24, 234)], fill="white")
    save(im, "weight")


def hammer():
    im = Image.new("RGBA", (S, S), (0, 0, 0, 0)); d = ImageDraw.Draw(im)
    d.polygon([(52, 60), (150, 28), (196, 74), (164, 106), (130, 84), (96, 118)], fill="white")
    d.line([(124, 104), (226, 222)], fill="white", width=30)
    save(im, "build")


for f in (heart, bolt, drop, runner, weight, hammer):
    f()
print("ok")
