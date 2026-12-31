"""Breathing, made from noise: what it sounds like in your own head when you've run too far.

    python3 tools/make_breath.py assets/audio/gear/breath

Air through a mouth is hiss shaped by the space it goes through. Going in it's higher and tighter and
stops short; coming out it's lower, starts at once and trails away. Four of each, no two the same, and a
long one for letting go of a breath you've held.
"""
import os
import subprocess
import sys

import numpy as np

OUT = sys.argv[1]
RATE = 44100
r = np.random.default_rng(1931)


def air(secs, peaks, low, high, tilt):
    """Hiss through a mouth: `peaks` are (Hz, how wide, how loud)."""
    n = int(secs * RATE)
    f = np.fft.rfftfreq(n, 1 / RATE)
    spec = np.fft.rfft(r.normal(0, 1, n))
    shape = 0.12 + sum(a / (1 + ((f - c) / (w / 2)) ** 2) for c, w, a in peaks)
    shape *= 1 / (1 + (low / np.maximum(f, 1)) ** 4) / (1 + (f / high) ** 4) * (np.maximum(f, 200) / 1000) ** tilt
    x = np.fft.irfft(spec * shape, n)
    # It never flows quite evenly.
    k = np.cumsum(r.normal(0, 1, n // 900 + 3))
    k -= np.linspace(k[0], k[-1], len(k))
    flow = np.interp(np.arange(n), np.arange(len(k)) * 900, k / (abs(k).max() + 1e-6))
    return x * (1 + 0.16 * flow)


def write(name, x, loud):
    x = x / np.sqrt(np.mean(x ** 2)) * loud
    x = np.tanh(x * 1.2) / 1.2
    raw = (np.clip(x, -1, 1) * 32767).astype("<i2").tobytes()
    subprocess.run(["ffmpeg", "-y", "-loglevel", "error", "-f", "s16le", "-ar", str(RATE), "-ac", "1", "-i", "-", "-c:a", "libvorbis", "-q:a", "4", "-map_metadata", "-1", os.path.join(OUT, name + ".ogg")], input=raw, check=True)


os.makedirs(OUT, exist_ok=True)
for i in range(4):
    k = r.uniform(0.93, 1.08)
    secs = r.uniform(0.42, 0.52)
    x = air(secs, [(980 * k, 420, 1.0), (1850 * k, 600, 0.75), (3300 * k, 1300, 0.5)], 420, 6500, -0.35)
    t = np.linspace(0, 1, len(x))
    x *= np.sin(np.pi * t ** 1.45) ** 1.3
    write(f"in{i + 1}", x, 0.085)
    secs = r.uniform(0.55, 0.70)
    x = air(secs, [(560 * k, 320, 1.0), (1180 * k, 480, 0.55), (2500 * k, 1000, 0.22)], 220, 4200, -0.6)
    t = np.linspace(0, 1, len(x))
    x *= np.clip(t / 0.09, 0, 1) ** 0.7 * np.exp(-3.4 * np.clip(t - 0.09, 0, None)) * np.clip((1 - t) / 0.15, 0, 1)
    write(f"out{i + 1}", x, 0.105)
x = air(1.25, [(520, 300, 1.0), (1100, 460, 0.5), (2400, 900, 0.2)], 200, 4000, -0.6)
t = np.linspace(0, 1, len(x))
x *= np.clip(t / 0.05, 0, 1) * np.exp(-3.0 * np.clip(t - 0.05, 0, None)) * np.clip((1 - t) / 0.2, 0, 1)
write("letgo1", x, 0.10)
