#!/usr/bin/env python3
"""Turns any .wav you drop into assets/audio/ into a trimmed, levelled .ogg the game can play.

    python tools/audio_normalize.py            convert everything waiting, then stop
    python tools/audio_normalize.py --watch    keep watching, and convert files as they arrive
    python tools/audio_normalize.py --split    also cut a take with several sounds in it into
                                               one file each (five footsteps make five files)
    python tools/audio_normalize.py --check    list the folders, what's in them and how loud

Drop a file in the folder for what it is, for example assets/audio/footsteps/metal/boot.wav. It
becomes boot.ogg beside it, and the original moves to sound_originals/footsteps/metal/ (nothing is
ever deleted). The game picks up every .ogg in a folder by itself and plays them at random, so
more files means more variety. (.flac, .aif and .mp3 work as well.)

What it does to a sound: silence before and after comes off, a rumble filter and tiny fades stop
clicks, footsteps and other sounds with a place in the world become mono, and each one is brought
to the loudness its folder asks for (RULES below) without ever clipping. Files in ambience/ and world/
are loops: their end is blended into their start.

Needs Python 3.8 or later and ffmpeg. If ffmpeg isn't installed:  pip install imageio-ffmpeg
"""
import argparse
import math
import re
import shutil
import subprocess
import sys
import time
from array import array
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
AUDIO = ROOT / "assets" / "audio"
KEPT = ROOT / "sound_originals"
KINDS = {".wav", ".flac", ".aif", ".aiff", ".mp3"}
RATE = 48000

# For each folder (the longest match wins): how loud, in dB, the loudest 50 ms should be; the
# highest any single peak may go; the longest and shortest it may run in seconds; mono or stereo;
# where the rumble filter starts, in Hz; and how far down counts as silence.
RULES = {
    "": dict(loud=-20, peak=-1.5, longest=8.0, channels=1, rumble=40),
    "footsteps": dict(loud=-20, peak=-2.0, longest=1.0, channels=1, rumble=55),
    "gear": dict(loud=-24, peak=-3.0, longest=1.2, channels=1, rumble=90),
    "impacts": dict(loud=-16, peak=-1.5, longest=2.5, channels=1, rumble=40),
    "weapons/shots": dict(loud=-9, peak=-0.8, longest=5.0, shortest=0.12, channels=2, rumble=28, hush=-58),
    # Suppressed: near the room's own hiss, so it's cut sooner.
    "weapons/shots/quiet": dict(loud=-13, peak=-1.5, longest=0.9, shortest=0.12, channels=2, rumble=28, hush=-40),
    "weapons/shots/quiet_pistol": dict(loud=-13, peak=-1.5, longest=0.9, shortest=0.12, channels=2, rumble=28, hush=-40),
    "weapons/foley": dict(loud=-20, peak=-2.0, longest=1.2, shortest=0.03, channels=1, rumble=70, hush=-40),
    "items": dict(loud=-26, peak=-4.0, longest=1.0, channels=1, rumble=90),
    "ui": dict(loud=-24, peak=-4.0, longest=4.0, channels=2, rumble=40),
    "world": dict(loud=-22, peak=-2.0, longest=30.0, channels=1, rumble=35, loop=True),
    "thunder": dict(loud=-15, peak=-1.5, longest=16.0, channels=2, rumble=26, hush=-60),
    "ambience": dict(loud=-26, peak=-3.0, longest=180.0, channels=2, rumble=30, loop=True),
}
FOLDERS = [
    "footsteps/concrete", "footsteps/dirt", "footsteps/metal", "footsteps/grass", "footsteps/litter",
    "footsteps/gravel", "footsteps/mud", "footsteps/wood", "footsteps/water",
    "gear/cloth", "gear/rattle", "weapons/shots", "weapons/foley", "impacts", "items", "ui",
    "world/fire", "world/generator", "ambience", "thunder",
]


def ffmpeg():
    exe = shutil.which("ffmpeg")
    if exe:
        return exe
    try:
        import imageio_ffmpeg
        return imageio_ffmpeg.get_ffmpeg_exe()
    except ImportError:
        sys.exit("ffmpeg isn't installed. The easy way to get it:  pip install imageio-ffmpeg")


def rule_for(folder):
    best = max((k for k in RULES if folder == k or folder.startswith(k + "/") or k == ""), key=len)
    return RULES[best]


def db(x):
    return 20 * math.log10(max(x, 1e-9))


def undb(x):
    return 10 ** (x / 20)


def read(path, rule):
    """The sound as interleaved floats, at one rate, with the rumble gone."""
    cmd = [ffmpeg(), "-v", "error", "-i", str(path), "-af", f"highpass=f={rule['rumble']}", "-ac", str(rule["channels"]), "-ar", str(RATE), "-f", "f32le", "-"]
    out = subprocess.run(cmd, capture_output=True)
    if out.returncode or not out.stdout:
        raise ValueError(out.stderr.decode(errors="replace").strip() or "there's no sound in it")
    x = array("f")
    x.frombytes(out.stdout[: len(out.stdout) // 4 * 4])
    if sys.byteorder == "big":
        x.byteswap()
    return x


def write(path, x, channels):
    tmp = path.with_suffix(".part")
    cmd = [ffmpeg(), "-v", "error", "-y", "-f", "f32le", "-ar", str(RATE), "-ac", str(channels), "-i", "-", "-map_metadata", "-1", "-c:a", "libvorbis", "-q:a", "5", "-f", "ogg", str(tmp)]
    if sys.byteorder == "big":
        x = x[:]
        x.byteswap()
    out = subprocess.run(cmd, input=x.tobytes(), capture_output=True)
    if out.returncode:
        tmp.unlink(missing_ok=True)
        raise ValueError(out.stderr.decode(errors="replace").strip())
    tmp.replace(path)


def levels(x, step):
    """The loudness (mean square) of each `step` samples."""
    return [sum(v * v for v in x[i:i + step]) / step for i in range(0, len(x) - step + 1, step)] or [0.0]


BLOCK = 0.0025


def pieces(x, channels, rule, split):
    """Where each sound in a take starts and ends, in samples."""
    step = int(RATE * BLOCK) * channels
    e = levels(x, step)
    top = max(e)
    if top < 1e-9:
        return []
    # Anything this quiet is the room, not the sound: `hush` dB down, or just over the hiss.
    hush = rule.get("hush", -50)
    floor = sorted(e)[len(e) // 50]
    quiet = max(top * undb(hush) ** 2, min(floor * 2.5, top * undb(hush + 14) ** 2))
    starts = [0]
    if split:
        # A new sound: a jump to within 14 dB of the loudest, after a lull.
        starts, last, lull = [], -10**9, int(0.22 / BLOCK)
        near = top * undb(-14) ** 2
        for i, v in enumerate(e):
            if v > near:
                if i - last > lull:
                    starts.append(i)
                last = i
    else:
        starts = [next(i for i, v in enumerate(e) if v >= max(quiet, top * undb(-36) ** 2))]
    out = []
    for n, s in enumerate(starts):
        until = starts[n + 1] if n + 1 < len(starts) else len(e)
        # Back to where it began to rise, no more than 60 ms.
        a = s
        while a > 0 and s - a < 0.06 / BLOCK and e[a - 1] > quiet and (n == 0 or a > starts[n - 1]):
            a -= 1
        # On until it has died away, and stayed quiet a third of a second.
        b, i = s, s
        while i < until and i - b < 0.33 / BLOCK:
            if e[i] > quiet:
                b = i
            i += 1
        b += 1
        b = min(b + int(0.04 / BLOCK), until - (int(0.01 / BLOCK) if n + 1 < len(starts) else 0), a + int(rule["longest"] / BLOCK))
        if b - a >= rule.get("shortest", 0.02) / BLOCK:
            out.append((a * step, min(b * step, len(x))))
    return out


def shape(x, channels, rule):
    """Fades, or a loop, and the right loudness."""
    frames = len(x) // channels
    if rule.get("loop"):
        n = min(int(RATE * 1.5), frames // 4)
        for i in range(n):
            k = i / n
            up, down = math.sqrt(k), math.sqrt(1 - k)
            for c in range(channels):
                x[i * channels + c] = x[i * channels + c] * up + x[(frames - n + i) * channels + c] * down
        x = x[: (frames - n) * channels]
        frames -= n
    else:
        rise = int(RATE * 0.0008)
        fall = min(int(RATE * 0.35), max(int(RATE * 0.01), frames // 4))
        for i in range(min(rise, frames)):
            for c in range(channels):
                x[i * channels + c] *= i / rise
        for i in range(min(fall, frames)):
            k = (i / fall) ** 1.5
            for c in range(channels):
                x[(frames - 1 - i) * channels + c] *= k
    # The loudest 50 ms sets the level (the whole of it, for a loop).
    e = levels(x, int(RATE * 0.0125) * channels)
    span = len(e) if rule.get("loop") else 4
    loud = max(sum(e[i:i + span]) / min(span, len(e)) for i in range(max(1, len(e) - span + 1)))
    gain = undb(rule["loud"]) / max(math.sqrt(loud), 1e-9)
    top = undb(rule["peak"])
    knee = top * 0.7
    for i, v in enumerate(x):
        v *= gain
        a = abs(v)
        if a > knee:
            # Peaks are rounded over, never cut flat.
            v = math.copysign(knee + (top - knee) * math.tanh((a - knee) / (top - knee)), v)
        x[i] = v
    return x


def name_for(path, folder, n, many):
    stem = re.sub(r"[^a-z0-9]+", "_", path.stem.lower()).strip("_") or "sound"
    if many:
        stem = f"{stem}_{n + 1}"
    out, k = folder / f"{stem}.ogg", 2
    while out.exists():
        out, k = folder / f"{stem}_v{k}.ogg", k + 1
    return out


def convert(path, folder, split):
    """One dropped file into one or more .ogg files in `folder`. Returns what was made."""
    rule = rule_for(folder.relative_to(AUDIO).as_posix())
    x = read(path, rule)
    ch = rule["channels"]
    cuts = [(0, len(x))] if rule.get("loop") else pieces(x, ch, rule, split)
    if not cuts:
        raise ValueError(f"there's nothing in it as long as {rule.get('shortest', 0.02)} s")
    made = []
    for n, (a, b) in enumerate(cuts):
        out = name_for(path, folder, n, len(cuts) > 1)
        y = shape(x[a:b], ch, rule)
        write(out, y, ch)
        made.append((out, len(y) / ch / RATE))
    return made


def settled(path):
    """Whether a file has finished being copied in."""
    a = path.stat()
    time.sleep(0.25)
    b = path.stat()
    return a.st_size == b.st_size and a.st_mtime == b.st_mtime and b.st_size > 0


def sweep(split, bad):
    for path in sorted(p for p in AUDIO.rglob("*") if p.suffix.lower() in KINDS and p.is_file()):
        rel = path.relative_to(ROOT)
        if bad.get(path) == path.stat().st_mtime or not settled(path):
            continue
        try:
            made = convert(path, path.parent, split)
        except ValueError as why:
            print(f"  skipped  {rel}: {why}")
            bad[path] = path.stat().st_mtime
            continue
        home = KEPT / path.parent.relative_to(AUDIO)
        home.mkdir(parents=True, exist_ok=True)
        keep, k = home / path.name, 2
        while keep.exists():
            keep, k = home / f"{path.stem}_{k}{path.suffix}", k + 1
        shutil.move(str(path), str(keep))
        for out, secs in made:
            print(f"  made     {out.relative_to(ROOT)}  ({secs:.2f} s)")


def check():
    for folder in sorted({p.parent for p in AUDIO.rglob("*.ogg")} | {AUDIO / f for f in FOLDERS}):
        rel = folder.relative_to(AUDIO).as_posix()
        rule = rule_for(rel)
        files = sorted(folder.glob("*.ogg"))
        print(f"{rel}: {len(files)}")
        for f in files:
            x = read(f, dict(rule, rumble=10))
            e = levels(x, int(RATE * 0.05) * rule["channels"])
            print(f"    {f.name:32} {len(x) / rule['channels'] / RATE:6.2f} s   loudest {10 * math.log10(max(max(e), 1e-12)):6.1f} dB   peak {db(max(abs(v) for v in x)):5.1f} dB")


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--watch", action="store_true", help="keep watching for new files")
    ap.add_argument("--split", action="store_true", help="cut a take with several sounds into one file each")
    ap.add_argument("--check", action="store_true", help="list what's there and how loud it is")
    args = ap.parse_args()
    for f in FOLDERS:
        (AUDIO / f).mkdir(parents=True, exist_ok=True)
    if args.check:
        return check()
    bad = {}
    print(f"Looking in {AUDIO}")
    sweep(args.split, bad)
    while args.watch:
        time.sleep(1.0)
        sweep(args.split, bad)


if __name__ == "__main__":
    try:
        main()
    except KeyboardInterrupt:
        pass
