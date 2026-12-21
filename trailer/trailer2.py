"""Animated trailer for Escape from Redmarch, cut from real game footage (PNG sequences at 24 fps).

Usage: python3 trailer2.py | ffmpeg -f rawvideo -pix_fmt rgb24 -s 1920x1080 -r 30 -i - ...
Footage lives in Game Project/footage/<shot>/f_0001.png... (filmed with HOLDOUT_TRAILER).
Cuts are tied to the music (90 BPM, a bar is 8/3 s). Missing footage falls back to a black frame
with the shot name, so a rough cut can be checked before everything is filmed.
Writes cues.json (gunshot times) for sfx_mix2.py.
"""
import os, sys, math, glob, json
import numpy as np
from PIL import Image, ImageDraw, ImageFont, ImageFilter, ImageEnhance

GAME = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..')
FOOT = os.environ.get('FOOTAGE', GAME + '/footage/')
FONTS = GAME + '/assets/fonts/'
W, H, FPS, SRC_FPS = 1920, 1080, 30, 24
PIC_H = 804
TOP = (H - PIC_H) // 2
BAR = 8 / 3
BEAT = BAR / 4
INK = (230, 224, 204)
ACCENT = (199, 158, 77)
DUR = 63.0
PREVIEW = os.environ.get('PREVIEW')
B = lambda bar, beat=0: bar * BAR + beat * BEAT

def font(name, size):
    return ImageFont.truetype(FONTS + name, size)

# (start, length, shot, first source frame (1-based), speed, zoom0, zoom1, extra)
CLIPS = [
    # intro: the borderland
    (B(0), 4.0, 'aerial_flyover', 1, 1.0, 1.00, 1.04, {}),
    (4.0, 3.0, 'rooftops', 1, 1.0, 1.00, 1.03, {}),
    (7.0, B(4) - 7.0, 'street_push', 1, 1.0, 1.00, 1.02, {}),
    # ostinato: what you do here
    (B(4), B(1), 'forest_dawn', 1, 1.0, 1.00, 1.02, {}),
    (B(5), B(1), 'loot_shop', 33, 1.0, 1.00, 1.02, {}),
    (B(6), B(1), 'build_base', 1, 1.0, 1.00, 1.02, {}),
    (B(7), B(1), 'mara_camp', 1, 1.0, 1.00, 1.03, {}),
    # build: the scavs
    (B(8), B(1, 2), 'scav_patrol', 1, 1.0, 1.00, 1.04, {}),
    (B(9, 2), B(0, 1), 'scavs_firing', 1, 1.0, 1.02, 1.04, {}),
    # (bar 9 beat 3 is black: the music drops out)
    # the fight
    (B(10), 3.3, 'fp_ak_burst', 1, 1.0, 1.00, 1.00, {'fire': True}),
    (B(10) + 3.3, B(12, 2) - B(10) - 3.3, 'scavs_firing', 20, 1.0, 1.00, 1.03, {'fire': True}),
    (B(12, 2), 4.0, 'vss_ads', 1, 1.0, 1.00, 1.00, {'fire': True}),
    (B(12, 2) + 4.0, B(16) - B(12, 2) - 4.0, 'night_raid', 1, 1.0, 1.00, 1.03, {'fire': True}),
    (B(16), B(0, 2), 'fp_ak_burst', 49, 1.0, 1.04, 1.06, {'fire': True}),
    (B(16, 2), B(0, 2), 'scav_patrol', 60, 1.0, 1.04, 1.06, {}),
    (B(17), B(0, 2), 'scavs_firing', 70, 1.0, 1.04, 1.06, {'fire': True}),
    (B(17, 2), B(0, 2), 'night_raid', 60, 1.0, 1.04, 1.06, {'fire': True}),
    # climax: a hard cut on each big chord
    (B(18), B(0, 2), 'vss_ads', 60, 0.6, 1.04, 1.08, {'hit': True}),
    (B(18, 2), B(0, 2), 'aerial_flyover', 60, 1.0, 1.06, 1.10, {'hit': True}),
    (B(19), B(0, 2), 'street_push', 50, 1.0, 1.04, 1.08, {'hit': True}),
    (B(19, 2), B(0, 2), 'night_raid', 30, 0.6, 1.04, 1.08, {'hit': True}),
]

TEXTS = [
    (0.8, 3.7, ['2063', 'THIRTY-TWO YEARS AFTER THE WAR'], 'date'),
    (4.3, 6.8, ['REDMARCH', 'THE BORDERLAND WHERE IT BEGAN'], 'date'),
    (B(5) + 0.1, B(6) - 0.15, ['SCAVENGE'], 'wordtop'),
    (B(6) + 0.1, B(7) - 0.15, ['BUILD'], 'word'),
    (B(7) + 0.1, B(8) - 0.15, ['FIND WHO YOU CAN TRUST'], 'word'),
    (B(8) + 0.2, B(9, 2) - 0.1, ['THE SCAVS HOLD THE BORDERLAND'], 'word'),
    (B(10) + 0.05, B(10, 2), ['FIGHT FOR IT'], 'big'),
    (B(12, 2) + 4.1, B(16) - 0.15, ['HOLD WHAT YOU BUILD'], 'word'),
]
TITLE_AT = B(20)

# ------------------------------------------------------------------ footage
_files = {}
def frames(shot):
    if shot not in _files:
        _files[shot] = sorted(glob.glob(FOOT + shot + '/f_*.png'))
    return _files[shot]

_lru = {}
LIFT = {'night_raid': 1.4}   # the sundown raid is filmed dark
def grade(im):
    im = ImageEnhance.Contrast(im).enhance(1.10)
    im = ImageEnhance.Color(im).enhance(0.94)
    return im

def source(shot, idx):
    fs = frames(shot)
    if not fs:
        im = Image.new('RGB', (1600, 900), (25, 25, 25))
        ImageDraw.Draw(im).text((800, 450), f'[{shot}]', font=font('Barlow-Medium.ttf', 48), fill=(200, 60, 60), anchor='mm')
        return im
    i = max(0, min(len(fs) - 1, idx))
    key = (shot, i)
    if key not in _lru:
        if len(_lru) > 6:
            _lru.pop(next(iter(_lru)))
        im = grade(Image.open(fs[i]).convert('RGB'))
        if shot in LIFT:
            im = ImageEnhance.Brightness(im).enhance(LIFT[shot])
        _lru[key] = im
    return _lru[key]

def clip_frame(shot, first, speed, t_local):
    """Source frame at t_local seconds into the clip, blending neighbours for slow motion."""
    pos = (first - 1) + t_local * SRC_FPS * speed
    i = int(pos); k = pos - i
    a = source(shot, i)
    if speed < 0.99 and k > 0.05:
        return Image.blend(a, source(shot, i + 1), k)
    return a

def place(im, zoom):
    sw, sh = im.size
    cw = sw / zoom; ch = cw * PIC_H / W
    if ch > sh:
        ch = sh; cw = ch * W / PIC_H
    x0 = (sw - cw) / 2; y0 = (sh - ch) / 2
    return im.resize((W, PIC_H), Image.BILINEAR, box=(x0, y0, x0 + cw, y0 + ch))

def ease(u):
    return u * u * (3 - 2 * u)

yy, xx = np.mgrid[0:PIC_H, 0:W]
d = np.sqrt(((xx - W / 2) / (W / 2)) ** 2 + ((yy - PIC_H / 2) / (PIC_H / 2)) ** 2)
VIG = (np.clip(1.12 - 0.36 * d ** 2, 0.5, 1) * 256).astype(np.uint16)[..., None]
del yy, xx, d

F_DATE = font('BarlowCondensed-SemiBold.ttf', 150)
F_SUB = font('Barlow-Medium.ttf', 30)
F_WORD = font('BarlowCondensed-SemiBold.ttf', 64)
F_INFO = font('Barlow-Regular.ttf', 30)

def spaced(draw, xy, text, fnt, fill, spacing):
    widths = [draw.textlength(c, font=fnt) for c in text]
    x = xy[0] - (sum(widths) + spacing * (len(text) - 1)) / 2
    for c, w_ in zip(text, widths):
        draw.text((x, xy[1]), c, font=fnt, fill=fill, anchor='lm')
        x += w_ + spacing

def text_alpha(t, a, b, fin=0.35, fout=0.35):
    if t < a or t > b:
        return 0.0
    return min(1, (t - a) / fin, (b - t) / fout)

def overlay_text(canvas, t):
    layer = None
    for a, b, lines, style in TEXTS:
        al = text_alpha(t, a, b)
        if al <= 0:
            continue
        if layer is None:
            layer = Image.new('RGBA', (W, H), (0, 0, 0, 0)); dr = ImageDraw.Draw(layer)
        A = int(255 * al)
        if style == 'date':
            spaced(dr, (W / 2, H / 2 - 30), lines[0], F_DATE, INK + (A,), 18)
            spaced(dr, (W / 2, H / 2 + 75), lines[1], F_SUB, ACCENT + (A,), 6)
        elif style == 'big':
            s = 1 + 0.06 * (1 - min(1, (t - a) / 0.4))
            spaced(dr, (W / 2, H / 2), lines[0], font('BarlowCondensed-SemiBold.ttf', int(140 * s)), INK + (A,), 16)
        elif style == 'wordtop':
            spaced(dr, (W / 2, TOP + 90), lines[0], F_WORD, INK + (A,), 12)
        else:
            spaced(dr, (W / 2, TOP + PIC_H - 90), lines[0], F_WORD, INK + (A,), 12)
    if layer is not None:
        sh = layer.split()[3].filter(ImageFilter.GaussianBlur(10)).point(lambda v: int(v * 0.7))
        shadow = Image.new('RGBA', (W, H), (0, 0, 0, 0)); shadow.putalpha(sh)
        canvas.alpha_composite(shadow)
        canvas.alpha_composite(layer)

TITLE_BG = None
def title_frame(t):
    global TITLE_BG
    u = t - TITLE_AT
    if TITLE_BG is None:
        TITLE_BG = ImageEnhance.Brightness(place(source('rooftops', 71), 1.1).filter(ImageFilter.GaussianBlur(6))).enhance(0.35)
    canvas = Image.new('RGBA', (W, H), (0, 0, 0, 255))
    canvas.paste(Image.blend(Image.new('RGB', TITLE_BG.size), TITLE_BG, min(1, u / 1.5)), (0, TOP))
    dr = ImageDraw.Draw(canvas)
    a1 = int(255 * min(1, max(0, u / 0.25)))
    if a1:
        s = 1 + 0.08 * math.exp(-u * 5)
        spaced(dr, (W / 2, H / 2 - 135), 'ESCAPE FROM', font('BarlowCondensed-Medium.ttf', int(52 * s)), ACCENT + (a1,), 26)
        spaced(dr, (W / 2, H / 2 - 10), 'REDMARCH', font('BarlowCondensed-SemiBold.ttf', int(210 * s)), INK + (a1,), 22)
    a2 = int(255 * min(1, max(0, (u - 2.6) / 0.6)))
    if a2:
        spaced(dr, (W / 2, H / 2 + 135), 'FREE WINDOWS DEMO OUT NOW', font('BarlowCondensed-SemiBold.ttf', 54), INK + (a2,), 10)
        spaced(dr, (W / 2, H / 2 + 195), 'Early development build. Captured in game.', F_INFO, (170, 166, 150, a2), 1)
    return canvas

def render(t):
    if t >= TITLE_AT:
        img = title_frame(t)
    else:
        img = Image.new('RGBA', (W, H), (0, 0, 0, 255))
        clip = next((c for c in CLIPS if c[0] <= t < c[0] + c[1]), None)
        if clip:
            start, length, shot, first, speed, z0, z1, extra = clip
            u = (t - start) / length
            pic = place(clip_frame(shot, first, speed, t - start), z0 + (z1 - z0) * ease(u))
            arr = (np.asarray(pic, np.uint16) * VIG >> 8).astype(np.uint8)
            pic = Image.fromarray(arr)
            if extra.get('hit'):
                dt = t - start
                fl = 0.85 * math.exp(-dt * 9)
                pic = Image.blend(pic, Image.new('RGB', pic.size, (255, 244, 225)), fl)
                sx = int(10 * math.exp(-dt * 8) * math.sin(dt * 80))
                if sx:
                    pic = pic.transform(pic.size, Image.AFFINE, (1, 0, -sx, 0, 1, 0), Image.BILINEAR)
            if t < 0.8:
                pic = Image.blend(Image.new('RGB', pic.size), pic, t / 0.8)
            img.paste(pic, (0, TOP))
        overlay_text(img, t)
    if t > DUR - 2.0:
        img = Image.blend(Image.new('RGBA', (W, H), (0, 0, 0, 255)), img, max(0.0, (DUR - t) / 2.0))
    return img.convert('RGB')

# Firing windows per shot, in source frames (first, last, step), from the game thread's notes.
BURSTS = {
    'fp_ak_burst': [(21, 27, 3), (65, 71, 3)],
    'vss_ads': [(35, 35, 1)],
}

DISTANT = {'scavs_firing': 0.6, 'night_raid': 0.75}   # quieter gunfire for shots seen from afar

def shot_frames(shot):
    """Gunshot frames: the game's shots.txt beside the footage if present, else BURSTS."""
    p = FOOT + shot + '/shots.txt'
    if os.path.exists(p):
        import re
        return [int(x) for x in re.findall(r'\d+', open(p).read())]
    return [f for a, b, step in BURSTS.get(shot, []) for f in range(a, b + 1, step)]

def flash_cues():
    """[time, gain] for every gunshot frame that is on screen."""
    cues = []
    for start, length, shot, first, speed, z0, z1, extra in CLIPS:
        for f in shot_frames(shot):
            t = start + (f - first) / (SRC_FPS * speed)
            if start <= t < start + length:
                cues.append([round(t, 3), DISTANT.get(shot, 1.0)])
    return sorted(cues)

if __name__ == '__main__':
    if PREVIEW:
        for s in PREVIEW.split(','):
            render(float(s)).save(f'p2_{float(s):05.1f}.jpg', quality=85)
        sys.exit()
    if os.environ.get('CUES'):
        json.dump(flash_cues(), open('cues.json', 'w'))
        print(open('cues.json').read())
        sys.exit()
    out = sys.stdout.buffer
    n = int(DUR * FPS)
    for i in range(n):
        out.write(render(i / FPS).tobytes())
        if i % 150 == 0:
            print(f'frame {i}/{n}', file=sys.stderr)
