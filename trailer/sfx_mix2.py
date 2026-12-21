"""Mix synthesised gunfire (on the trailer's shot cues) into the music; write trailer2_audio.wav."""
import os, sys
import numpy as np
from scipy.io import wavfile
from scipy.signal import butter, sosfilt
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import trailer2 as T, json

SR, m = wavfile.read('music.wav')
m = m.astype(np.float32) / 32768
n = int(T.DUR * SR)
m = np.pad(m, ((0, max(0, n - len(m))), (0, 0)))[:n]
rng = np.random.default_rng(3)

def lp(x, f): return sosfilt(butter(2, f, 'low', fs=SR, output='sos'), x)
def hp(x, f): return sosfilt(butter(2, f, 'high', fs=SR, output='sos'), x)

def gunshot(seed):
    r = np.random.default_rng(seed)
    L = int(1.4 * SR); t = np.arange(L) / SR
    noise = r.standard_normal(L).astype(np.float32)
    crack = hp(noise, 2500) * np.exp(-t / 0.006) * 1.0
    body = lp(noise, 1800) * np.exp(-t / 0.05) * 1.4
    thump = np.sin(2 * np.pi * (70 + 60 * np.exp(-t * 40)) * t) * np.exp(-t / 0.09) * 0.9
    tail = lp(r.standard_normal(L), 900) * np.exp(-t / 0.35) * 0.18 * (1 - np.exp(-t / 0.03))
    s = crack + body + thump + tail
    s /= np.abs(s).max()
    # tiny stereo spread on the tail
    return np.stack([s, s * 0.9 + tail * 0.3], 1).astype(np.float32)

out = m.copy() * 0.95
k = 0
for c, cg in json.load(open('cues.json')):
    if True:
        i = int(c * SR)
        g = gunshot(k); k += 1
        e = min(n, i + len(g))
        out[i:e] += g[:e - i] * 0.55 * cg
        # a ducking dip in the music under the shot
        d = min(n, i + int(0.25 * SR))
        out[i:d] -= m[i:d] * 0.35 * np.linspace(1, 0, d - i)[:, None]

peak = np.abs(out).max()
out = np.tanh(out / peak * 1.3) / np.tanh(1.3)
wavfile.write('trailer2_audio.wav', SR, (out * 30000).astype(np.int16))
print('gunshots', k)
