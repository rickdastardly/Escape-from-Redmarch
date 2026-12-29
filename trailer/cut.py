#!/usr/bin/env python3
"""Cuts the trailer: picture, words and sound, all from one file (timeline.json).

    python3 cut.py check                 what's missing or wrong, before spending time on a render
    python3 cut.py still 12.5 41.3       those moments as still.<seconds>.jpg, to look at
    python3 cut.py sound                 only the sound, as sound.wav
    python3 cut.py render [out.mp4]      the whole thing (add --quick for a small, fast draft)
    python3 cut.py captions              captions.srt, for playing it with the sound off

Needs python3 with numpy and Pillow, and ffmpeg.

Footage is whatever the game filmed: <footage>/<shot>/f_0001.png and on, or <footage>/<shot>.mp4,
with the shot's shots.txt beside it (a line for every gunshot, blast and click: "frame who"). That
list is where the gunfire comes from, so what's heard is what was fired, on the frame it was.

Times in timeline.json are seconds, or "bar:beat" counted from where the music starts ("5:2" is
bar 5, beat 2, both from 0). Moving the music moves everything pinned to it.
"""
import glob, json, math, multiprocessing, os, re, subprocess, sys
import numpy as np
from PIL import Image, ImageChops, ImageDraw, ImageEnhance, ImageFilter, ImageFont

HERE = os.path.dirname(os.path.abspath(__file__))
GAME = os.path.dirname(HERE)
T = json.load(open(os.path.join(HERE, os.environ.get('TIMELINE', 'timeline.json')), encoding='utf-8'))
QUICK = '--quick' in sys.argv
W, H = (960, 540) if QUICK else (1920, 1080)
S = W / 1920
FPS, SRC = T['fps'], 24
PIC = int(round(W / T['shape'] / 2)) * 2
TOP = (H - PIC) // 2
SR = 48000
INK, GOLD = (230, 224, 204), (199, 158, 77)
FOOT = os.path.normpath(os.path.join(HERE, os.environ.get('FOOTAGE', T['footage'])))
BEAT = 60 / T['bpm']


def when(t):
    """Seconds, from seconds or "bar:beat"."""
    if isinstance(t, (int, float)):
        return float(t)
    bar, _, beat = t.partition(':')
    return T['music']['at'] + (float(bar) * 4 + float(beat or 0)) * BEAT


def path(p):
    return os.path.join(GAME, p)


CLIPS = sorted(({**c, 'at': when(c['at'])} for c in T['clips']), key=lambda c: c['at'])
END = when(T['end'])
TITLE = when(T['title']['at'])
for a, b in zip(CLIPS, CLIPS[1:] + [{'at': TITLE}]):
    # A clip lasts till the next one unless it says when to stop.
    a['end'] = when(a['until']) if 'until' in a else b['at']

# ---- footage ---------------------------------------------------------------------------------


class Shot:
    """The frames of one shot, wherever they are."""
    seen = {}

    def __new__(cls, name):
        if name not in cls.seen:
            s = cls.seen[name] = super().__new__(cls)
            s.name, s.cache = name, {}
            s.files = sorted(glob.glob(f'{FOOT}/{name}/f_*.png'))
            s.film = next((f for f in (f'{FOOT}/{name}.mp4', f'{FOOT}/{name}/{name}.mp4') if os.path.exists(f)), None)
            # A shot filmed in part keeps its frames' numbers: what's before the first is that one again.
            if s.files:
                s.files = [s.files[0]] * (int(re.search(r'(\d+)\.png$', s.files[0])[1]) - 1) + s.files
            s.count = len(s.files)
            if not s.files and s.film:
                out = subprocess.run(['ffprobe', '-v', 'error', '-count_packets', '-select_streams', 'v:0', '-show_entries', 'stream=nb_read_packets,width,height', '-of', 'csv=p=0', s.film], capture_output=True, text=True).stdout
                s.w, s.h, s.count = (int(x) for x in out.strip().strip(',').split(','))
            s.cues = []
            for f in (f'{FOOT}/{name}/shots.txt', f'{FOOT}/{name}.txt'):
                if os.path.exists(f):
                    s.cues = [(int(a), b) for a, b in (l.split() for l in open(f) if l.strip())]
                    break
        return cls.seen[name]

    def frame(self, i):
        """Frame `i` (from 0), graded. A black card with the shot's name if it isn't filmed."""
        if not self.count:
            im = Image.new('RGB', (1600, 670), (12, 12, 12))
            ImageDraw.Draw(im).text((800, 335), self.name, font=font('Barlow-Medium.ttf', 48), fill=(200, 70, 60), anchor='mm')
            return im
        i = max(0, min(self.count - 1, i))
        # "skip": frame numbers (as in f_0014) to replace with the frame before, for a one-frame flash.
        if i + 1 in T.get('skip', {}).get(self.name, []):
            i = max(0, i - 1)
        if i not in self.cache:
            if len(self.cache) > 4:
                self.cache.pop(next(iter(self.cache)))
            if self.files:
                im = Image.open(self.files[i]).convert('RGB')
            else:
                raw = subprocess.run(['ffmpeg', '-v', 'error', '-ss', f'{max(0, i - 0.25) / SRC:.4f}', '-i', self.film, '-frames:v', '1', '-f', 'rawvideo', '-pix_fmt', 'rgb24', '-'], capture_output=True).stdout
                im = Image.frombytes('RGB', (self.w, self.h), raw)
            g = T.get('grade', {})
            # "haze": the darkest a hazy view gets, taken back down to black.
            a = g.get('haze', {}).get(self.name, 0)
            if a:
                im = im.point([max(0, min(255, int((v - a) * 250 / (250 - a)))) for v in range(256)] * 3)
            im = ImageEnhance.Contrast(im).enhance(g.get('contrast', 1.0) * g.get('punch', {}).get(self.name, 1.0))   # "punch": more contrast for one hazy shot
            im = ImageEnhance.Color(im).enhance(g.get('colour', 1.0))
            # "shade": how much of the colour to take out of the darkest parts, which go blue under a clear sky.
            # Then whatever's still bluest of all in the dark goes grey, so that black steel and tarmac stay black.
            if g.get('shade') and self.name not in g.get('moonlit', []):
                grey = im.convert('L')
                im = Image.composite(grey.convert('RGB'), im, grey.point([int(255 * g['shade'] * max(0.0, 1 - v / 110)) for v in range(256)]))
                r, green, b = im.split()
                blue = ImageChops.subtract(b, ImageChops.lighter(r, green)).point([min(255, v * 40) for v in range(256)])
                dark = grey.point([int(230 * max(0.0, min(1.0, (150 - v) / 50))) for v in range(256)])
                im = Image.composite(grey.convert('RGB'), im, ImageChops.multiply(blue, dark))
            lift = g.get('lift', {}).get(self.name)
            self.cache[i] = ImageEnhance.Brightness(im).enhance(lift) if lift else im
        return self.cache[i]


for c in CLIPS:
    # "land": ["blast", "13:0"] starts the shot wherever puts that noise on that moment.
    if 'land' in c:
        what, t = c['land']
        f = next((f for f, who in Shot(c['shot']).cues if who == what), None)
        if f is not None:
            c['from'] = max(1, round(f - (when(t) - c['at']) * SRC * c.get('speed', 1.0)))


def font(name, size):
    return ImageFont.truetype(os.path.join(HERE, 'fonts', name), max(1, int(round(size * S))))


def ease(u):
    u = max(0.0, min(1.0, u))
    return u * u * (3 - 2 * u)


def source_at(c, t):
    """Which source frame (from 0, with a fraction) clip `c` shows at time `t`."""
    return c.get('from', 1) - 1 + (t - c['at']) * SRC * c.get('speed', 1.0)


# ---- picture ---------------------------------------------------------------------------------
yy, xx = np.mgrid[0:PIC, 0:W]
SHADE = np.clip(1.12 - 0.36 * (((xx - W / 2) / (W / 2)) ** 2 + ((yy - PIC / 2) / (PIC / 2)) ** 2), 0.5, 1)
SHADE = (SHADE * 256).astype(np.uint16)[..., None]
del yy, xx


def picture(c, t):
    shot, f = Shot(c['shot']), source_at(c, t)
    im = shot.frame(int(f))
    if c.get('speed', 1.0) < 0.99 and f % 1 > 0.05:
        im = Image.blend(im, shot.frame(int(f) + 1), f % 1)   # slow motion: between two frames
    if 'dark' in c:   # "dark": [how bright, from this frame, back to normal by that one], for eyes that can't see yet
        low, a, b = c['dark']
        im = ImageEnhance.Brightness(im).enhance(low + (1 - low) * min(1, max(0, (f - a) / (b - a))))
    z0, z1 = c.get('zoom', [1.0, 1.0])
    z = z0 + (z1 - z0) * ease((t - c['at']) / max(0.01, c['end'] - c['at']))
    w, h = im.size
    cw = min(w / z, h / z * W / PIC)
    ch = cw * PIC / W
    # Zooming in on the middle, or on `centre` (across, down), without going over the edge.
    cx, cy = c.get('centre', [0.5, 0.5])
    left, top = min(max(cx * w - cw / 2, 0), w - cw), min(max(cy * h - ch / 2, 0), h - ch)
    im = im.resize((W, PIC), Image.BILINEAR, box=(left, top, left + cw, top + ch))
    im = Image.fromarray((np.asarray(im, np.uint16) * SHADE >> 8).astype(np.uint8))
    if c.get('hit'):   # a white flash that dies away on the cut
        im = Image.blend(im, Image.new('RGB', im.size, (255, 244, 225)), 0.55 * math.exp(-(t - c['at']) * 10))
    fade = c.get('fade', 0)
    if fade and t - c['at'] < fade:
        im = Image.blend(Image.new('RGB', im.size), im, (t - c['at']) / fade)
    return im


def spaced(d, x, y, text, f, fill, gap):
    gap *= S
    ws = [d.textlength(ch, font=f) for ch in text]
    x -= (sum(ws) + gap * (len(text) - 1)) / 2
    for ch, w in zip(text, ws):
        d.text((x, y), ch, font=f, fill=fill, anchor='lm')
        x += w + gap


def words(canvas, t):
    layer = None
    for w in T['words']:
        a, b = when(w['at']), when(w['until'])
        k = min(1, (t - a) / 0.35, (b - t) / 0.35)
        if k <= 0:
            continue
        layer = layer or Image.new('RGBA', (W, H), (0, 0, 0, 0))
        d, ink = ImageDraw.Draw(layer), INK + (int(255 * k),)
        if w.get('big'):
            spaced(d, W / 2, H / 2, w['text'], font('BarlowCondensed-SemiBold.ttf', 150), ink, 18)
        else:
            y = TOP + 90 * S if w.get('top') else TOP + PIC - 90 * S
            spaced(d, W / 2, y, w['text'], font('BarlowCondensed-SemiBold.ttf', 64), ink, 12)
    if layer:
        dark = Image.new('RGBA', (W, H), (0, 0, 0, 0))
        dark.putalpha(layer.split()[3].filter(ImageFilter.GaussianBlur(10 * S)).point(lambda v: int(v * 0.7)))
        canvas.alpha_composite(dark)
        canvas.alpha_composite(layer)


def title(t):
    u, c = t - TITLE, Image.new('RGBA', (W, H), (0, 0, 0, 255))
    d, s = ImageDraw.Draw(c), 1 + 0.06 * math.exp(-u * 5)
    k, m = int(255 * min(1, max(0, u / 0.25))), T['title']
    k = int(k * min(1, max(0, (when(m['until']) - t) / 0.5)))
    if k > 0:
        spaced(d, W / 2, H / 2 - 135 * S, m['over'], font('BarlowCondensed-Medium.ttf', 52 * s), GOLD + (k,), 26)
        spaced(d, W / 2, H / 2 - 10 * S, m['name'], font('BarlowCondensed-SemiBold.ttf', 210 * s), INK + (k,), 22)
        k2 = int(k * min(1, max(0, (u - 2.2) / 0.6)))
        if k2 > 0:
            spaced(d, W / 2, H / 2 + 135 * S, m['line'], font('BarlowCondensed-SemiBold.ttf', 54), INK + (k2,), 10)
            spaced(d, W / 2, H / 2 + 195 * S, m['small'], font('Barlow-Regular.ttf', 30), (170, 166, 150, k2), 1)
    return c


def render(t):
    if t >= TITLE:
        return title(t).convert('RGB')
    im = Image.new('RGBA', (W, H), (0, 0, 0, 255))
    c = next((c for c in CLIPS if c['at'] <= t < c['end']), None)
    if c:
        im.paste(picture(c, t), (0, TOP))
    words(im, t)
    return im.convert('RGB')


# ---- sound -----------------------------------------------------------------------------------
_heard = {}


def sound(p):
    if p not in _heard:
        raw = subprocess.run(['ffmpeg', '-v', 'error', '-i', path(p), '-f', 'f32le', '-ac', '2', '-ar', str(SR), '-'], capture_output=True, check=True).stdout
        _heard[p] = np.frombuffer(raw, np.float32).reshape(-1, 2)
    return _heard[p]


def said(v):
    """A voice's sound: all of it, or the `part` between two times, with the ends softened."""
    s = sound(v['file'])
    if 'part' in v:
        s = s[int(v['part'][0] * SR): int(v['part'][1] * SR)].copy()
        n = int(0.02 * SR)
        s[:n] *= np.linspace(0, 1, n)[:, None]
        s[-n:] *= np.linspace(1, 0, n)[:, None]
    return s


def pick(pattern, n):
    """One of the files a pattern matches, a different one each time."""
    all_ = sorted(glob.glob(path(pattern)))
    return os.path.relpath(all_[n * 7 % len(all_)], GAME) if all_ else None


def cues():
    """Everything the footage says was fired, thrown or pressed while it's on screen."""
    out, n = [], 0
    for c in CLIPS:
        for f, who in Shot(c['shot']).cues:
            t = c['at'] + (f - c.get('from', 1)) / (SRC * c.get('speed', 1.0))
            if not c['at'] - 0.001 <= t < c['end']:
                continue
            kind = c.get('gun', who) if who != 'blast' else 'blast'
            rule = T['cues'].get(kind) or T['cues'].get(who)
            if rule:
                n += 1
                out.append((t, pick(rule['file'], n), rule['gain'] * c.get('loud', 1.0), rule.get('duck', 0)))
    return out


def mix():
    out = np.zeros((int(END * SR), 2), np.float32)
    duck = np.ones(len(out), np.float32)

    def lay(p, t, gain, till=None, fade=0.0):
        s, i = sound(p) if isinstance(p, str) else p, int(t * SR)
        s = s[: max(0, len(out) - i)]
        if till is not None:
            s = s[: max(0, int((till - t) * SR))]
        s = s * gain
        n = min(len(s), int(fade * SR))
        if n:
            s[-n:] *= np.linspace(1, 0, n)[:, None]
        return s, i

    def dip(t, secs, how):
        i, j = int(t * SR), min(len(out), int((t + secs) * SR))
        if j > i:
            duck[i:j] = np.minimum(duck[i:j], 1 - how * np.linspace(1, 0, j - i) ** 0.5)

    voices = [(when(v['at']), said(v), v.get('gain', 1.0)) for v in T['voices']]
    for t, p, _ in voices:
        # Down just before they speak, held there, and up again once they've finished.
        i, j = max(0, int((t - 0.12) * SR)), min(len(out), int((t + len(p) / SR + 0.45) * SR))
        k = np.arange(j - i) / SR
        curve = np.clip(np.minimum(k / 0.12, (j - i) / SR / 0.45 - k / 0.45), 0, 1)
        duck[i:j] = np.minimum(duck[i:j], 1 - T['music']['under_voice'] * curve * curve * (3 - 2 * curve))
    shots = cues()
    for t, _, _, d in shots:
        dip(t, 0.25, d)
    m, i = lay(T['music']['file'], T['music']['at'], T['music']['gain'])
    out[i:i + len(m)] += m * duck[i:i + len(m), None]
    for s in T['sounds']:
        x, i = lay(s['file'], when(s['at']), s.get('gain', 1.0), when(s['until']) if 'until' in s else None, s.get('fade', 0.0))
        out[i:i + len(x)] += x
    for t, p, g, _ in shots:
        x, i = lay(p, t, g)
        out[i:i + len(x)] += x
    for t, p, g in voices:
        x, i = lay(p, t, g)
        out[i:i + len(x)] += x
    peak = float(np.abs(out).max()) or 1.0
    return np.tanh(out / peak * 1.25) / math.tanh(1.25) * 0.94


def save_sound(p):
    subprocess.run(['ffmpeg', '-y', '-v', 'error', '-f', 'f32le', '-ac', '2', '-ar', str(SR), '-i', '-', p], input=mix().astype(np.float32).tobytes(), check=True)


# ---- the rest --------------------------------------------------------------------------------


def planned():
    """How many frames shots.ron asks for, by shot."""
    text = open(os.path.join(HERE, 'shots.ron'), encoding='utf-8').read()
    return {n: int(f) for n, f in re.findall(r'name: "(\w+)".*?frames: (\d+)', text, re.S)}


def check():
    bad, note, plan = [], [], planned()
    t = 0.0
    for c in CLIPS:
        s, name = Shot(c['shot']), f"{c['at']:6.2f}  {c['shot']}"
        if c['end'] <= c['at']:
            bad.append(f'{name}: ends before it starts')
        if c['at'] - t > 0.02:
            note.append(f'{t:6.2f}  black for {c["at"] - t:.2f} s')
        t = c['end']
        need = int(source_at(c, c['end'] - 1 / FPS)) + 1
        if not s.count:
            ask = plan.get(c['shot'])
            enough = 'no such shot in shots.ron' if ask is None else f'uses {need} of the {ask} frames asked for' if need <= ask else f'needs frame {need}, and shots.ron only asks for {ask}'
            bad.append(f'{name}: not filmed ({enough})')
        elif need > s.count:
            bad.append(f'{name}: needs frame {need}, only {s.count} filmed')
    if TITLE - t > 0.02:
        note.append(f'{t:6.2f}  black for {TITLE - t:.2f} s')
    for v in T['voices']:
        if not os.path.exists(path(v['file'])):
            bad.append(f"{when(v['at']):6.2f}  {v['file']}: no such recording")
            continue
        long, room = len(said(v)) / SR, when(v['until']) - when(v['at'])
        (bad if long > room + 0.05 else note).append(f"{when(v['at']):6.2f}  {os.path.basename(v['file'])}: {long:.2f} s of {room:.2f}")
    for p in [T['music']['file']] + [s['file'] for s in T['sounds']]:
        if not os.path.exists(path(p)):
            bad.append(f'{p}: missing')
    for k, r in T['cues'].items():
        if not glob.glob(path(r['file'])):
            bad.append(f"cues.{k}: nothing matches {r['file']}")
    print(f'{END:.1f} s, {len(CLIPS)} clips, {len(cues())} sounds from the footage')
    print('\n'.join(note))
    print('\nTO FIX\n' + '\n'.join(bad) if bad else '\nnothing to fix')
    return not bad


def captions():
    stamp = lambda t: f'{int(t // 3600):02}:{int(t // 60 % 60):02}:{int(t % 60):02},{int(t % 1 * 1000):03}'
    with open('captions.srt', 'w', encoding='utf-8') as f:
        for i, v in enumerate(sorted(T['voices'], key=lambda v: when(v['at'])), 1):
            f.write(f"{i}\n{stamp(when(v['at']))} --> {stamp(when(v['until']))}\n{v['words']}\n\n")


def drawn(i):
    return render(i / FPS).tobytes()


def film(out):
    save_sound('sound.wav')
    enc = subprocess.Popen(['ffmpeg', '-y', '-v', 'error', '-f', 'rawvideo', '-pix_fmt', 'rgb24', '-s', f'{W}x{H}', '-r', str(FPS), '-i', '-', '-i', 'sound.wav', '-c:v', 'libx264', '-preset', 'veryfast' if QUICK else 'slow', '-crf', '24' if QUICK else '16', '-pix_fmt', 'yuv420p', '-c:a', 'aac', '-b:a', '256k', '-movflags', '+faststart', '-shortest', out], stdin=subprocess.PIPE)
    n = int(END * FPS)
    # Five seconds at a time, shared between the processors.
    with multiprocessing.Pool(int(os.environ.get('JOBS', 0)) or None) as pool:
        for a in range(0, n, FPS * 5):
            for im in pool.imap(drawn, range(a, min(n, a + FPS * 5)), 5):
                enc.stdin.write(im)
            print(f'{min(n, a + FPS * 5) / FPS:.0f} of {END:.0f} s', file=sys.stderr)
    enc.stdin.close()
    enc.wait()


if __name__ == '__main__':
    args = [a for a in sys.argv[1:] if a != '--quick']
    what = args[0] if args else ''
    if what == 'check':
        sys.exit(0 if check() else 1)
    elif what == 'still':
        for a in args[1:]:
            render(float(a)).save(f'still.{a}.jpg', quality=88)
    elif what == 'sound':
        save_sound('sound.wav')
    elif what == 'captions':
        captions()
    elif what == 'render':
        film(args[1] if len(args) > 1 else 'trailer.mp4')
    else:
        print(__doc__)
