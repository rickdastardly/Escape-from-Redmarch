"""Stained gunstock wood, drawn from scratch: its colour (as a picture has it) and how rough it is, its
grain running along x. It carries on over all four edges. For build_family.py and wear_guns.py.
"""
import numpy as np


def streaks(rng, w, h, along, across, lo=0.0):
    """Soft streaks along x that carry on over the edges: noise, blurred `along` by `across` pixels.
    Even, with a spread of 1."""
    fx, fy = np.fft.fftfreq(w)[None, :], np.fft.fftfreq(h)[:, None]
    keep = np.exp(-2 * np.pi ** 2 * ((fx * along) ** 2 + (fy * across) ** 2))
    if lo:
        keep *= 1 - np.exp(-2 * np.pi ** 2 * (fy * lo) ** 2)
    n = np.fft.ifft2(np.fft.fft2(rng.standard_normal((h, w))) * keep).real
    return (n - n.mean()) / n.std()


def wood(dark, light, plies):
    """Stained wood with its grain along the length of it: birch ply, this many layers of it glued
    up, or solid if that's none."""
    w, h = 2048, 1024
    y, x = np.mgrid[0:h, 0:w].astype(np.float32)
    tau = 2 * np.pi
    rng = np.random.default_rng(5)
    # Growth rings (or the cut across the layers), wandering as it goes.
    drift = streaks(rng, w, h, 260, 90) * (7 if plies else 26) + streaks(rng, w, h, 90, 40) * 2
    figure = streaks(rng, w, h, 420, 5, 40)
    fibre, pores = streaks(rng, w, h, 60, 0.9), streaks(rng, w, h, 34, 0.7)
    cloud = streaks(rng, w, h, 130, 70)
    if plies:
        v = (y + drift) / h * plies
        ply, f = np.floor(v).astype(int) % plies, v % 1
        # Every other layer is turned, so it's end grain that shows: darker, and it drinks the stain.
        tone = 0.56 + np.where(ply % 2, -0.08, 0.06) + rng.uniform(-0.09, 0.09, plies)[ply]
        glue = np.exp(-(np.minimum(f, 1 - f) / 0.13) ** 2)
        t = tone + figure * 0.05 + fibre * 0.05 + cloud * 0.06
    else:
        rings = 0.5 + 0.5 * np.sin(tau * (y + drift * 3) / h * 9)
        glue = np.zeros((h, w))
        t = 0.30 + 0.34 * rings ** 1.6 + figure * 0.09 + fibre * 0.07 + cloud * 0.07
    t = np.clip(t, 0, 1)[..., None]
    rgb = np.array(dark) * (1 - t) + np.array(light) * t
    hole = np.clip(pores - 1.25, 0, 1)
    rgb = rgb * (1 - 0.22 * glue - 0.40 * hole)[..., None]
    # Handled more in some places than others.
    worn = np.clip(0.5 + 0.28 * cloud, 0, 1)
    rgb = rgb * (0.88 + 0.18 * worn[..., None])
    return np.clip(rgb, 0, 1).astype(np.float32), np.clip(0.38 + 0.14 * (1 - worn) + 0.10 * glue + 0.25 * hole, 0, 1).astype(np.float32)
