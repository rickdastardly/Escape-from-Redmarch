"""Add cinematic layers (sub booms, riser, hall reverb) to the rendered cue and master it."""
import numpy as np
from scipy.io import wavfile
from scipy.signal import fftconvolve, butter, sosfilt

SR, x = wavfile.read('music_raw.wav')
x = x.astype(np.float32) / 32768.0
if x.ndim == 1:
    x = np.stack([x, x], 1)
n = len(x)
BAR = 4 * 60 / 90
rng = np.random.default_rng(7)

def at(sec):
    return int(sec * SR)

# hall impulse: 2.8 s decaying stereo noise, darkened
L = at(2.8)
t = np.arange(L) / SR
ir = rng.standard_normal((L, 2)).astype(np.float32) * np.exp(-t / 0.75)[:, None]
ir = sosfilt(butter(2, 5000, 'low', fs=SR, output='sos'), ir, axis=0)
ir /= np.sqrt((ir ** 2).sum(0))
wet = np.stack([fftconvolve(x[:, c], ir[:, c])[:n] for c in range(2)], 1)
y = x * 0.8 + wet * 0.35

def boom(sec, gain=0.9, f0=55, f1=28, length=2.2):
    m = at(length)
    tt = np.arange(m) / SR
    freq = f1 + (f0 - f1) * np.exp(-tt * 3)
    ph = 2 * np.pi * np.cumsum(freq) / SR
    s = np.sin(ph) * np.exp(-tt * 1.6) * gain
    click = rng.standard_normal(m) * np.exp(-tt * 40) * 0.25
    s = s + sosfilt(butter(2, 900, 'low', fs=SR, output='sos'), click)
    i = at(sec)
    e = min(n, i + m)
    y[i:e] += s[:e - i, None]

def riser(start, end, gain=0.35):
    m = at(end - start)
    tt = np.linspace(0, 1, m)
    noise = rng.standard_normal(m).astype(np.float32)
    # sweep a band by mixing progressively brighter filtered noise
    lo = sosfilt(butter(2, 600, 'low', fs=SR, output='sos'), noise)
    hi = sosfilt(butter(2, 2500, 'high', fs=SR, output='sos'), noise)
    s = (lo * (1 - tt) + hi * tt) * (tt ** 2.2) * gain
    i = at(start)
    y[i:i + m] += np.stack([s, s[::-1] * 0 + s], 1)

# booms on structural downbeats
for bar in (0, 2, 4, 10, 14, 18, 20):
    boom(bar * BAR, 0.6 if bar in (10, 20) else 0.4)
boom(18 * BAR + 2 * 60 / 90 * 1, 0.45)
boom(19 * BAR, 0.5); boom(19 * BAR + 2 * 60 / 90, 0.5)
riser(8 * BAR, 9.75 * BAR, 0.07)
# brief silence before the drop (last beat of bar 9)
g = np.ones(n, np.float32)
s0, s1 = at(9.75 * BAR + 0.12), at(10 * BAR)
g[s0:s1] = 0.04
fade = at(0.05)
g[s0 - fade:s0] = np.linspace(1, 0.04, fade)
y *= g[:, None]

# glue compression (simple RMS envelope) + limiter
env = np.sqrt(sosfilt(butter(1, 8, 'low', fs=SR, output='sos'), (y ** 2).mean(1)).clip(1e-9))
thr = 0.25
gain = np.where(env > thr, (thr / env) ** 0.5, 1.0)
y *= gain[:, None]
y /= np.abs(y).max() / 0.95
y = np.tanh(y * 1.25) / np.tanh(1.25)
# tail fade
tail = at(3)
y[-tail:] *= np.linspace(1, 0, tail)[:, None] ** 2
wavfile.write('music.wav', SR, (y * 32000).astype(np.int16))
print('length', n / SR)
