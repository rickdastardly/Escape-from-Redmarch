#!/usr/bin/env python3
"""Makes the pickup's sounds from nothing: assets/audio/world/truck (loops) and assets/audio/vehicle.

    python tools/make_truck_sounds.py [folder for the .wav files]

Then `tools/audio_normalize.py` would level them; this does its own levelling and writes .ogg with
ffmpeg. An engine is a row of small explosions going down a pipe, so that's how it's made: a tired
straight six fires three times a turn, no two cylinders alike, into an exhaust that rings and a
silencer that takes the top off, with the valve gear ticking and the intake hissing over it. Loops
are worked out round a circle (every filter is a multiplication in the frequency domain), so they
join up exactly.
"""
import os
import subprocess
import sys

import numpy as np

HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
RATE = 48000
rng = np.random.default_rng(6)


def freqs(n):
    return np.fft.rfftfreq(n, 1 / RATE)


def shape(x, f):
    """Multiply the spectrum of a loop by f(Hz)."""
    return np.fft.irfft(np.fft.rfft(x) * f(freqs(len(x))), len(x))


def low(hz, order=2):
    return lambda f: 1 / np.sqrt(1 + (f / hz) ** (2 * order))


def high(hz, order=2):
    return lambda f: 1 - 1 / np.sqrt(1 + (f / max(hz, 1)) ** (2 * order))


def band(lo, hi, order=2):
    a, b = high(lo, order), low(hi, order)
    return lambda f: a(f) * b(f)


def bell(hz, q):
    return lambda f: 1 / np.sqrt(1 + (q * (f / hz - hz / np.maximum(f, 1))) ** 2)


def noise(n):
    return rng.standard_normal(n)


def pipe(metres, keep, dull):
    """An exhaust: each pulse comes back off the open end upside down, duller each time."""
    delay = 2 * metres / 420.0

    def f(hz):
        back = -keep * np.exp(-((hz / dull) ** 1.0)) * np.exp(-2j * np.pi * hz * delay)
        return 1 / (1 - back)

    return f


def engine(revs, secs, load):
    """A loop of the engine at these revs. `load` is how hard it's pulling, 0 to 1."""
    turns = 2 * round(revs / 60 * secs / 2)
    n = int(turns / (revs / 60) * RATE)
    fires = turns * 3
    # Each cylinder has its own strength and timing, and every bang differs a little from the last.
    own = np.array([1.0, 0.86, 1.07, 0.93, 1.12, 0.80])
    late = np.array([0.0, 0.05, -0.04, 0.03, -0.05, 0.06])
    pulses, breath, ticks = np.zeros(n), np.zeros(n), np.zeros(n)
    gap = n / fires
    t = np.arange(int(0.030 * RATE)) / RATE
    # A sharp rise as the valve opens, then a tail that goes a little below nothing.
    rise, fall = 0.0011, 0.0052 - 0.0016 * load
    bang = (1 - np.exp(-t / rise)) * np.exp(-t / fall) - 0.32 * np.exp(-((t - 0.011) / 0.005) ** 2)
    hush = np.exp(-t / 0.006)
    for k in range(fires):
        c = k % 6
        at = (k + late[c] + rng.normal(0, 0.012 + 0.02 * (1 - load))) * gap
        hard = own[c] * (1 + rng.normal(0, 0.07 + 0.07 * (1 - load)))
        i = (int(at) + np.arange(len(t))) % n
        pulses[i] += bang * hard
        breath[i] += hush * hard * noise(len(t))
        j = (int(at + gap * 0.42) + np.arange(260)) % n
        ticks[j] += np.exp(-np.arange(260) / 38.0) * noise(260) * (0.7 + 0.6 * (c % 2))
    ring = pipe(2.6, 0.62, 900.0)
    ex = np.fft.irfft(np.fft.rfft(pulses) * ring(freqs(n)), n)
    out = shape(ex, lambda f: (0.5 * low(260 + 420 * load, 2)(f) + 0.9 * bell(122, 1.8)(f) + 0.75 * bell(236, 2.2)(f) + 0.3 * bell(430, 2.5)(f)) * high(46, 2)(f))
    out /= np.std(out)
    roar = shape(breath, band(220, 1100 + 900 * load, 2))
    roar /= np.std(roar)
    tick = shape(ticks, band(1400, 3600, 2))
    tick /= np.std(tick)
    # The block shakes the cab: a low hum with the firing in it.
    hum = shape(pulses, band(35, 95, 2))
    hum /= np.std(hum)
    x = out + (0.16 + 0.20 * load) * roar + (0.07 - 0.04 * load) * tick + 0.25 * hum
    return np.tanh(x * 0.55)


def tyres(secs):
    n = int(secs * RATE)
    x = shape(noise(n), lambda f: band(50, 360, 2)(f) + 0.09 * band(450, 1700, 2)(f))
    # The road isn't even.
    slow = shape(noise(n), low(3.5, 3))
    slow = 1 + 0.35 * slow / np.max(np.abs(slow))
    return x / np.std(x) * slow


def skid(secs):
    n = int(secs * RATE)
    scrub = shape(noise(n), band(320, 2400, 2))
    scrub /= np.std(scrub)
    # Rubber sticking and letting go: two rough notes that wander.
    cry = sum(shape(noise(n), bell(hz, q)) * g for hz, q, g in [(690, 26, 1.0), (930, 30, 0.7), (1380, 26, 0.35)])
    cry /= np.std(cry)
    stutter = shape(noise(n), band(14, 60, 2))
    stutter = 1 + 0.5 * stutter / np.max(np.abs(stutter))
    return (0.75 * scrub + 0.8 * cry) * stutter


def line(secs):
    return np.arange(int(secs * RATE)) / RATE


def ring(t, parts):
    """Metal struck: (Hz, seconds to die away, how loud)."""
    return sum(g * np.sin(2 * np.pi * hz * t + rng.uniform(0, 6)) * np.exp(-t / d) for hz, d, g in parts)


def puff(t, at, d, lo, hi, g):
    x = shape(noise(len(t)), band(lo, hi, 1))
    e = np.where(t >= at, np.exp(-np.maximum(t - at, 0) / d) * (1 - np.exp(-np.maximum(t - at, 0) / 0.0006)), 0)
    return g * x / np.std(x) * e


def later(x, secs):
    k = int(secs * RATE)
    return np.concatenate([np.zeros(k), x[: len(x) - k]])


def door_shut():
    t = line(0.55)
    boom = ring(t, [(62, 0.07, 1.0), (97, 0.05, 0.8), (151, 0.045, 0.5), (238, 0.03, 0.3)]) * (1 - np.exp(-t / 0.002))
    latch = later(puff(t, 0, 0.010, 900, 5200, 0.5) + ring(t, [(1730, 0.02, 0.12), (2450, 0.015, 0.1)]), 0.024)
    rattle = later(puff(t, 0, 0.05, 600, 2600, 0.12), 0.06)
    return boom + puff(t, 0, 0.022, 90, 900, 0.8) + latch + rattle


def door_open():
    t = line(0.75)
    click = puff(t, 0, 0.007, 1200, 6000, 0.6) + ring(t, [(1480, 0.02, 0.16), (2210, 0.02, 0.12), (310, 0.03, 0.3)])
    # A dry hinge.
    pitch = 410 + 130 * np.sin(np.pi * np.clip((t - 0.13) / 0.5, 0, 1))
    phase = 2 * np.pi * np.cumsum(pitch) / RATE
    grain = 0.5 + 0.5 * np.sign(np.sin(2 * np.pi * np.cumsum(46 + 22 * t) / RATE))
    grain = np.convolve(grain, np.ones(120) / 120, "same")
    squeak = (np.sin(phase) + 0.5 * np.sin(2.01 * phase) + 0.25 * np.sin(3.02 * phase)) * grain
    squeak *= np.exp(-(((t - 0.36) / 0.13) ** 2)) * 0.10
    return click + later(puff(t, 0, 0.03, 120, 900, 0.4), 0.05) + squeak


def starter():
    """The starter motor heaving the engine over, then it catches."""
    t = line(0.95)
    push = 0.5 + 0.5 * np.sin(2 * np.pi * np.cumsum(8.2 + 4.0 * t) / RATE)
    whirr = 2 * np.pi * np.cumsum(265 + 95 * push + 60 * t) / RATE
    x = (np.sin(whirr) + 0.6 * np.sin(2 * whirr) + 0.4 * np.sin(3 * whirr) + 0.25 * np.sin(5 * whirr)) * (0.55 + 0.45 * (1 - push))
    x += 0.8 * shape(noise(len(t)), band(300, 3200, 1)) / 0.35 * (0.4 + 0.6 * push) * 0.35
    thump = np.sin(2 * np.pi * np.cumsum(np.full(len(t), 58.0)) / RATE) * push**3
    gate = np.clip(t / 0.02, 0, 1) * np.clip((0.80 - t) / 0.05, 0, 1)
    caught = later(engine(1500, 1.0, 0.7)[: len(t)] * np.exp(-t / 0.35), 0.74)
    return (0.32 * x + 0.7 * thump) * gate + puff(t, 0, 0.012, 300, 3000, 0.7) + 1.1 * caught


def crash():
    t = line(1.1)
    x = puff(t, 0, 0.045, 60, 700, 1.4) + puff(t, 0.004, 0.09, 700, 5200, 0.55)
    x += ring(t, [(71, 0.13, 1.0), (133, 0.10, 0.7), (217, 0.12, 0.45), (389, 0.16, 0.28), (642, 0.13, 0.2), (1130, 0.09, 0.12)])
    # Bits settling.
    for k in range(7):
        at = 0.09 + 0.11 * k * (0.7 + 0.6 * rng.random())
        x += later(puff(t, 0, 0.02, 900, 6000, 0.22 * 0.8**k), at)
    return x


def pour():
    """Petrol glugging out of a can."""
    t = line(2.0)
    x = shape(noise(len(t)), band(500, 2600, 1))
    x = 0.28 * x / np.std(x)
    at = 0.05
    while at < 1.75:
        hz = rng.uniform(170, 260)
        d = np.maximum(t - at, 0)
        x += np.where(t >= at, np.sin(2 * np.pi * (hz * d + 420 * d * d)) * np.exp(-d / 0.05) * (1 - np.exp(-d / 0.006)), 0) * rng.uniform(0.5, 0.9)
        at += rng.uniform(0.10, 0.19)
    return x * np.clip(t / 0.08, 0, 1) * np.clip((2.0 - t) / 0.25, 0, 1)


def loud(x):
    """The loudest 50 ms, in dB."""
    k = int(0.05 * RATE)
    p = np.convolve(x**2, np.ones(k) / k, "valid")
    return 10 * np.log10(p.max() + 1e-12)


def save(path, x, db, tmp):
    x = x * 10 ** ((db - loud(x)) / 20)
    top = np.abs(x).max()
    if top > 0.82:
        x = np.tanh(x / 0.82) * 0.82
    wav = os.path.join(tmp, os.path.basename(path) + ".wav")
    raw = (np.clip(x, -1, 1) * 32767).astype("<i2").tobytes()
    out = os.path.join(HERE, "assets/audio", path + ".ogg")
    os.makedirs(os.path.dirname(out), exist_ok=True)
    subprocess.run(["ffmpeg", "-y", "-loglevel", "error", "-f", "s16le", "-ar", str(RATE), "-ac", "1", "-i", "-", wav], input=raw, check=True)
    subprocess.run(["ffmpeg", "-y", "-loglevel", "error", "-i", wav, "-c:a", "libvorbis", "-q:a", "5", out], check=True)
    print(f"{path}: {len(x) / RATE:.2f} s, loudest {loud(x):.1f} dB, peak {np.abs(x).max():.2f}")


def main():
    tmp = sys.argv[1] if len(sys.argv) > 1 else "/tmp/truck_sounds"
    os.makedirs(tmp, exist_ok=True)
    save("world/truck/idle", engine(800, 4.5, 0.12), -20, tmp)
    save("world/truck/pull", engine(2200, 4.0, 0.95), -17, tmp)
    save("world/truck/tyres", tyres(5.0), -24, tmp)
    save("world/truck/skid", skid(3.0), -20, tmp)
    save("vehicle/door_open", door_open(), -22, tmp)
    save("vehicle/door_shut", door_shut(), -17, tmp)
    save("vehicle/starter", starter(), -18, tmp)
    save("vehicle/crash", crash(), -13, tmp)
    save("vehicle/pour", pour(), -24, tmp)


if __name__ == "__main__":
    main()
