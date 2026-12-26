"""Makes the chest rigs, body armour, backpacks and headgear in assets/characters/gear.glb.

    python3 tools/gear_cloth.py SHEETS                          the cloth they're cut from
    blender -b --python tools/make_gear.py -- SHEETS OUT.glb [--only a,b] [--look x.png] [--icons DIR]

Each is sewn here from sheets, pouches, straps and buckles (gear_kit.py) round a body as thick as the
thickest there is, so it sits on everybody. One mesh each and one material, in the space of the bone
it rides on: `src/ai.rs` puts them on. Shadows in the seams are in the corners' colours.
"""
import json, math, os, struct, sys
import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from gear_kit import PLAIN, Flat, Sewing, Skull, Torso, dye, mirror, over_shoulder
from gear_cloth import PRINTS
import mend_tangents

OLIVE, GREEN, TAN, COYOTE, BLACK, GREY, BROWN, CANVAS, NAVY, SAND = (dye(c) for c in ("57593f", "464f35", "9a8562", "7d6646", "2b2c2d", "5d6060", "5c4330", "84795a", "2f3845", "b09c74"))
PLASTIC, STEEL, MAG, RED, AMBER = dye("232425"), dye("6c6f72"), dye("2d2e30"), dye("7c2a22"), dye("7a4a25")

T = H = None
THINGS = {}


def thing(name, print_="plain", on="chest"):
    def keep(f):
        THINGS[name] = (f, print_, on)
        return f
    return keep


def straps(k, lane, front, back, wide, colour, off=0.8, pad=None, pad_wide=5.5, buckles=PLASTIC, cross=False, slack=0.0):
    """A pair over the shoulders, padded on top if there's a colour for it."""
    line, out = over_shoulder(T, lane, front, back, off, slack)
    for side in (1, -1):
        p, o = (line, out) if side > 0 else (mirror(line), mirror(out))
        if cross:
            # Each goes across to the other side behind you.
            u = np.linspace(0, 1, len(p))
            p = p.copy()
            p[:, 2] *= 1 - 1.75 * np.clip((u - 0.55) / 0.45, 0, 1) ** 1.3
            p[:, 1] -= 0.35 * np.exp(-((u - 0.82) / 0.08) ** 2) * (side > 0)
        k.ribbon(p, wide, o, colour, 0.3)
        if pad is not None:
            a, b = int(len(p) * 0.20), int(len(p) * 0.74)
            u = np.linspace(0, 1, b - a)
            w = pad_wide * np.clip(np.minimum(u, 1 - u) * 9 + 0.55, 0, 1)
            k.ribbon(p[a:b] + o[a:b] * 0.1, w, o[a:b], pad, 1.1, "cloth")
            k.ribbon(p[a:b] + o[a:b] * 1.15, 2.5, o[a:b], colour, 0.2, "molle")
        if buckles is not None:
            i = int(len(p) * 0.09) + 1
            k.ribbon(p[i - 1:i + 2] + o[i - 1:i + 2] * 0.25, wide + 0.9, o[i - 1:i + 2], buckles, 0.6, "hard")


def girdle(k, x, wide, colour, s0, off=0.5, clip=True, x_back=None):
    """A belt round the back, from `s0` on one side to `s0` on the other."""
    s = np.linspace(s0, 2 * T.half - s0, 34)
    xs = x + ((x_back if x_back is not None else x) - x) * np.sin(np.pi * np.linspace(0, 1, 34)) ** 0.7
    k.belt(T, list(zip(s, xs)), wide, colour, off)
    if clip:
        k.buckle(T, s0 + 1.5, x, PLASTIC, off + 0.2, wide + 0.6, 3.6, tilt=math.pi / 2)


def plate(k, colour, trim, bottom=-32, top=4, wide=14.5, thick=2.2, off=0.3, back=False, molle=True, shoulder=9.5):
    """The front or back of a carrier, with a plate in it."""
    c = T.half if back else 0.0
    rows = [(bottom, c - wide + 1.2, c + wide - 1.2), (bottom + 2, c - wide, c + wide), (top - 11, c - wide, c + wide), (top - 3, c - shoulder - 1.5, c + shoulder + 1.5), (top + 1, c - shoulder, c + shoulder)]
    k.sheet(T, rows, colour, thick, off, nu=15, lump=0.3, edge=trim)
    if molle:
        k.molle(T, c - wide + 1.5, c + wide - 1.5, bottom + 4, top - 12, trim, off + thick + 0.35)
        k.patch_of(T, c, top - 5.0, 12, 5.2, trim * 0.85, off + thick + 0.45)
    return off + thick + 0.5


def cummerbund(k, colour, trim, x0=-31, x1=-18, s0=13.5, off=0.5, thick=1.0, molle=True):
    for side in (1, -1):
        a, b = sorted((side * s0, side * (T.half - 11)))
        k.sheet(T, [(x0, a, b), (x1, a, b)], colour, thick, off, nu=12, edge=trim)
        if molle:
            k.molle(T, a + 1, b - 1, x0 + 2.6, x1 - 2.4, trim, off + thick + 0.05)


# Chest rigs ------------------------------------------------------------------------------------------

@thing("bandolier")
def bandolier(k):
    """Canvas over one shoulder, full of shells."""
    q = [(8, 2)] + [(8 - 25 * a, 2 - 30 * a) for a in np.linspace(0, 1, 22)[1:]] + [(-17 - (T.half - 9) * a, -28 + 31 * a ** 1.1) for a in np.linspace(0, 1, 26)[1:]]
    k.belt(T, q, 6.4, CANVAS, 0.7, 0.5, "web")
    top, face = over_shoulder(T, 8, 1, 2, 0.75, n=20, tuck=False)
    k.ribbon(top, 6.4, face, CANVAS, 0.5)
    for i in range(12):
        a = (i + 0.7) / 12.4
        s, x, tilt = 8 - 25 * a, 2 - 30 * a, math.atan2(-30, -25)
        d = np.array([-math.sin(tilt), math.cos(tilt)])
        z = np.array([-3.0, -2.0, -1.95, 3.0])
        p = T.at(s + d[0] * z, x + d[1] * z, np.full(4, 2.1))
        k.tube(p[:2], 1.03, PLAIN * np.array([1.15, 0.86, 0.42]), "brass", 9)
        k.tube(p[2:], 0.97, RED, "rubber", 9)
        k.pouch(T, s, x, 2.3, 2.6, 2.55, CANVAS * 0.9, 0.9, r=0.8, puff=0.4, sag=0, soft=0, tilt=tilt - math.pi / 2)
    k.pouch(T, -14, -26.5, 7.5, 7, 2.4, CANVAS, 1.0)
    k.buckle(T, 5.6, -1.2, STEEL, 1.4, 5.4, 4.2, tilt=0.87)


@thing("fishingvest")
def fishing_vest(k):
    """Somebody's fishing waistcoat: every pocket there is."""
    c, t = CANVAS * 0.95, CANVAS * 0.66
    for side in (1, -1):
        a = lambda p, q: tuple(sorted((side * p, side * q)))
        k.sheet(T, [(-38, *a(0.8, 24)), (-16, *a(0.8, 24)), (-8, *a(0.8, 17)), (0, *a(3.5, 13.5)), (8, *a(6.5, 12.5))], c, 0.5, 0.4, nu=13, edge=t)
        o = 0.9
        k.tabbed(T, side * 8.4, -30.5, 11, 11.5, 2.6, c, t, o, flap=0.36)
        k.tabbed(T, side * 8.4, -16.5, 10, 9.5, 1.9, c, t, o, flap=0.36)
        k.zipped(T, side * 8.0, -5.6, 7.5, 6.5, 1.5, c, PLASTIC, o)
        k.pouch(T, side * 19.0, -29, 8, 13, 2.0, c, o)
        line, out = over_shoulder(T, 9.5, 5, -2, 0.75)
        k.ribbon(line if side > 0 else mirror(line), 6, out if side > 0 else mirror(out), c, 0.5, "cloth")
    h = T.half
    k.sheet(T, [(-38, 23, 2 * h - 23), (-16, 23, 2 * h - 23), (-8, h - 17, h + 17), (2, h - 13.5, h + 13.5), (6, h - 12, h + 12)], c, 0.5, 0.4, nu=23, edge=t)
    k.zipped(T, h, -28, 26, 14, 1.6, c, PLASTIC, 0.9)
    k.lip(T, [(0.4, -37), (0.2, -20), (0.4, -2)], 1.0, 1.0, PLASTIC * 1.8)
    for x in (-34, -24, -14):
        k.belt(T, [(-2.4, x), (2.4, x)], 1.6, t, 1.2)
        k.buckle(T, 0, x, PLASTIC, 1.3, 1.9, 3.0, tilt=math.pi / 2)


@thing("militiarig")
def militia_rig(k):
    """Three long canvas pouches and one either side, tied behind you."""
    c, t = dye("6a6a48"), dye("545338")
    k.sheet(T, [(-32, -17, 17), (-13, -17, 17)], c, 0.5, 0.4, nu=15, edge=t)
    for s in (-9.2, 0, 9.2):
        k.tabbed(T, s, -21.5, 8.6, 21, 3.4, c, t, 0.8, flap=0.34, tab=1.6, puff=0.9)
        k.belt(T, [(s, -26), (s, -28.5)], 1.6, t, 4.9, 0.3)
        k.pouch(T, s, -27.0, 0.7, 2.2, 0.8, AMBER, 4.9, r=0.3, puff=0, sag=0, band="hard", soft=0)
    for s in (-17.4, 17.4):
        k.tabbed(T, s, -20, 6.4, 10, 3.6, c, t, 0.8, flap=0.45, tab=1.4, puff=0.8)
    girdle(k, -29, 2.4, t, 20, 0.5, clip=False, x_back=-27)
    straps(k, 9.5, -12, -26, 3.8, t, 0.7, buckles=None, cross=True)


@thing("beltkit")
def belt_kit(k):
    """Braces and a wide belt, with everything hung round your middle and a pack in the small of your back."""
    c, t = OLIVE, OLIVE * 0.72
    n = 2 * T.half
    k.belt(T, [(s, -33) for s in np.linspace(0, n, 60)], 7.5, t, 0.5, 0.9)
    k.belt(T, [(s, -33) for s in np.linspace(0, n, 60)], 4.6, t * 0.8, 1.4, 0.25)
    k.buckle(T, 0, -33, PLASTIC, 1.6, 5.2, 7.5, tilt=math.pi / 2)
    for side in (1, -1):
        for i, s in enumerate((9.0, 17.6)):
            k.tabbed(T, side * s, -31.5, 7.8, 14.5, 3.8, c, t, 1.6, clip=PLASTIC, tab=2.0)
        k.tabbed(T, side * 25.6, -32.5, 6.2, 9.5, 4.2, c, t, 1.6, flap=0.5, tab=1.4)
        k.pouch(T, side * 7.7, -7, 5.4, 7.5, 1.6, c, 1.7, puff=0.4)
        k.zipped(T, T.half - side * 6.5 if side > 0 else T.half + 6.5, -30, 11.5, 15, 5.5, c, PLASTIC, 1.5, puff=1.4)
    straps(k, 8.5, -28, -28, 3.6, t, 0.8, pad=c, pad_wide=6.2)
    k.belt(T, [(-7.5, -10), (0, -10.8), (7.5, -10)], 2.4, t, [1.3, 1.0, 1.3])
    k.buckle(T, 0, -10.8, PLASTIC, 1.2, 2.8, 4.2, tilt=math.pi / 2)


@thing("microrig")
def micro_rig(k):
    """Three magazines and not much else."""
    c, t = BLACK * 1.2, BLACK
    k.sheet(T, [(-27, -13, 13), (-25, -14, 14), (-13, -14, 14), (-11, -13, 13)], c, 0.8, 0.4, nu=13, edge=t)
    k.mags(T, 0, -20, 3, 7.8, 12, 2.7, c, t * 1.25, 1.1, MAG)
    k.zipped(T, 0, -14.2, 25, 4.8, 1.2, c, t * 2.2, 1.1, puff=0.2)
    girdle(k, -23, 2.5, t, 13)
    straps(k, 8.5, -11, -23, 2.8, t, 0.7, cross=True)


@thing("scoutvest", "leaf")
def scout_vest(k):
    """A mesh waistcoat covered in leaf-pattern pouches."""
    t = GREEN * 0.8
    h = T.half
    for side in (1, -1):
        a = lambda p, q: tuple(sorted((side * p, side * q)))
        k.sheet(T, [(-35, *a(1.2, 25)), (-14, *a(1.2, 25)), (-6, *a(1.6, 16)), (2, *a(4.5, 13)), (8, *a(6.8, 12.5))], GREEN * 0.7, 0.4, 0.4, nu=11, edge=t, band="mesh")
        line, out = over_shoulder(T, 9.5, 4, -4, 0.7)
        k.ribbon(line if side > 0 else mirror(line), 5.6, out if side > 0 else mirror(out), PLAIN, 1.0, "cloth")
        k.tabbed(T, side * 6.6, -25, 8.4, 17, 3.3, PLAIN, t, 0.8, clip=PLASTIC, tab=2)
        k.tabbed(T, side * 15.6, -25, 8.2, 17, 3.3, PLAIN, t, 0.8, clip=PLASTIC, tab=2)
        k.zipped(T, side * 8.6, -7.8, 9.5, 9, 2.1, PLAIN, PLASTIC, 0.8)
        k.tabbed(T, side * 24.4, -27, 6.6, 9, 4.0, PLAIN, t, 0.8, flap=0.5, tab=1.4)
        k.tabbed(T, side * 24.4, -17, 6.6, 9, 4.0, PLAIN, t, 0.8, flap=0.5, tab=1.4)
    k.sheet(T, [(-35, 24.5, 2 * h - 24.5), (-14, 24.5, 2 * h - 24.5), (-6, h - 16, h + 16), (4, h - 12.5, h + 12.5)], GREEN * 0.7, 0.4, 0.4, nu=19, edge=t, band="mesh")
    k.zipped(T, h, -22, 24, 22, 4.0, PLAIN, PLASTIC, 0.8, puff=1.4)
    k.lip(T, [(0.4, -34), (0.2, -20), (0.4, -8)], 0.8, 1.3, PLASTIC * 1.6)


@thing("reconrig", "woodland")
def recon_rig(k):
    """A split-front rig in woodland, with a radio."""
    t = OLIVE * 0.75
    for side in (1, -1):
        a = lambda p, q: tuple(sorted((side * p, side * q)))
        k.sheet(T, [(-31, *a(0.8, 20)), (-29, *a(0.5, 21)), (-13, *a(0.5, 21)), (-5, *a(3.0, 13)), (-3, *a(4, 12))], PLAIN, 0.9, 0.4, nu=13, edge=t)
        k.mags(T, side * 6.4, -23.5, 2 if side > 0 else 2, 5.9, 13, 3.0, PLAIN, t, 1.3, MAG)
    k.tabbed(T, 17.6, -24, 8.0, 12.5, 3.4, PLAIN, t, 1.3, clip=PLASTIC)
    k.radio(T, -16.6, -24, 1.3, PLAIN, t, PLASTIC)
    k.zipped(T, 7.8, -9.6, 9, 8.6, 1.9, PLAIN, PLASTIC, 1.3)
    k.zipped(T, -7.8, -9.6, 9, 8.6, 1.9, PLAIN, PLASTIC, 1.3)
    k.patch_of(T, 7.8, -9.2, 6.5, 4.2, t, 3.6)
    girdle(k, -27, 3.6, t, 20)
    girdle(k, -16, 2.5, t, 20, clip=False)
    straps(k, 8.8, -4, -22, 3.0, t, 0.8, pad=PLAIN, pad_wide=5.8, cross=True)


@thing("breacherrig")
def breacher_rig(k):
    """For a shotgun: drum pouches, and shells across the chest."""
    c, t = GREY * 0.72, BLACK * 1.1
    k.sheet(T, [(-32, -19, 19), (-30, -20, 20), (-10, -20, 20), (-7, -14, 14)], c, 1.0, 0.4, nu=15, edge=t)
    k.pouch(T, 0, -11.2, 27, 7.2, 0.6, t, 1.3, puff=0, sag=0)
    k.shells(T, 0, -11.0, 10, RED, t, 1.7)
    for s in (-13.6, 0, 13.6):
        k.zipped(T, s, -23.8, 12.6, 14, 5.0, c, PLASTIC * 1.6, 1.3, puff=1.0, r=1.6)
        k.belt(T, [(s - 5.5, -23.8), (s, -23.8), (s + 5.5, -23.8)], 2.5, t, [6.7, 7.5, 6.7], 0.2, "molle")
    k.tabbed(T, 23.5, -23, 6.6, 12, 3.6, c, t, 0.9, clip=PLASTIC)
    k.tabbed(T, -23.5, -23, 6.6, 12, 3.6, c, t, 0.9, clip=PLASTIC)
    girdle(k, -27, 3.6, t, 26)
    girdle(k, -14, 2.5, t, 19, clip=False)
    straps(k, 8.8, -7, -22, 3.0, t, 0.8, pad=c, pad_wide=6.0, cross=True)


@thing("marksmanrig", "arid")
def marksman_rig(k):
    """Short pouches kept off your belly, so you can lie on it: they're all out to the sides."""
    t = TAN * 0.72
    k.sheet(T, [(-29, -21, 21), (-13, -21, 21), (-9, -13, 13)], PLAIN, 0.8, 0.4, nu=15, edge=t)
    k.zipped(T, 0, -19.5, 14.5, 15, 1.4, PLAIN, PLASTIC, 1.1, puff=0.3)
    k.patch_of(T, 0, -15.5, 10, 5, t, 2.7)
    k.belt(T, [(-6.2, -23), (0, -23), (6.2, -23)], 2.5, t, 2.7, 0.2, "molle")
    for side in (1, -1):
        for s in (11.2, 17.9, 24.6):
            k.tabbed(T, side * s, -21.5, 6.2, 13, 3.0, PLAIN, t, 1.1 if s < 20 else 0.7, flap=0.38, tab=1.6)
    girdle(k, -25, 2.5, t, 27)
    straps(k, 8.8, -9.5, -23, 2.8, t, 0.75, pad=PLAIN, pad_wide=5.4, cross=True)


@thing("assaultrig")
def assault_rig(k):
    """The big one: six magazines, two grenades, a radio, medicine and a map."""
    c, t = COYOTE, COYOTE * 0.72
    k.sheet(T, [(-34, -22, 22), (-32, -24, 24), (-12, -24, 24), (-6, -14, 14), (-3, -11, 11)], c, 1.1, 0.4, nu=17, edge=t)
    k.mags(T, 0, -24.5, 4, 6.8, 13.5, 4.0, c, t, 1.5, MAG)
    k.zipped(T, 2.5, -9.6, 17, 9.6, 2.0, c, PLASTIC, 1.5)
    k.patch_of(T, 2.5, -8.6, 11, 4.5, t, 4.1)
    k.radio(T, -17.8, -24.5, 1.4, c, t, PLASTIC)
    k.zipped(T, 18.8, -24.5, 8.6, 14, 4.4, c, PLASTIC, 1.4, puff=0.9)
    k.patch_of(T, 18.8, -23, 4.2, 4.2, dye("4c6b42"), 6.6)
    for x in (-28.5, -18.5):
        k.tabbed(T, -25.8, x, 6.2, 8.4, 4.0, c, t, 0.7, flap=0.5, tab=1.4)
    k.pouch(T, 26.2, -24, 6.0, 12.5, 2.8, c, 0.7)
    girdle(k, -29, 3.8, t, 29)
    girdle(k, -16, 2.5, t, 24, clip=False)
    straps(k, 8.6, -4, -22, 3.2, t, 0.8, pad=c, pad_wide=6.6)
    h = T.half
    k.sheet(T, [(-22, h - 11, h + 11), (-8, h - 9.5, h + 9.5)], c, 0.8, 0.8, nu=9, edge=t)
    k.molle(T, h - 9, h + 9, -20, -10, t, 1.7)


# Carriers and body armour ------------------------------------------------------------------------------

@thing("militiacarrier")
def militia_carrier(k):
    """Home-made: plate steel in a canvas cover, held on with whatever was about."""
    c, t = dye("5b5140"), dye("3d362b")
    o = plate(k, c, t, molle=False, thick=2.0, wide=14)
    plate(k, c, t, molle=False, back=True, thick=2.0, wide=14)
    k.pouch(T, 0, -13, 23, 24, 0.7, STEEL * 0.8, o - 0.7, r=1.2, puff=0.1, sag=0, band="steel", soft=0)
    for s in (-9.5, 9.5):
        for x in (-3.5, -22.5):
            k.pouch(T, s, x, 1.5, 1.5, 0.5, STEEL * 1.1, o, r=0.6, puff=0.2, sag=0, band="steel", soft=0)
    for s in (-8.4, 0, 8.4):
        k.tabbed(T, s, -28.0, 7.8, 12, 3.2, dye("6a6a48"), t, o - 0.2, flap=0.4, tab=1.6)
    for x, w in ((-27, 3.8), (-16, 3.8)):
        girdle(k, x, w, t, 13, 0.6, clip=False)
        k.pouch(T, 15, x, 2.2, w + 1.4, 0.5, STEEL, 0.8, r=0.3, puff=0, sag=0, band="steel", soft=0)
        k.pouch(T, -15, x, 2.2, w + 1.4, 0.5, STEEL, 0.8, r=0.3, puff=0, sag=0, band="steel", soft=0)
    k.belt(T, [(-14, -7), (13, -10)], 4.6, dye("6d6e6a"), o + 0.15, 0.12, "tape")
    straps(k, 8.0, 2, -1, 4.6, t, 1.0, buckles=STEEL)


@thing("raidercarrier", "night")
def raider_carrier(k):
    """A slick black carrier with three magazines on the front."""
    t = BLACK * 1.15
    o = plate(k, PLAIN, t)
    plate(k, PLAIN, t, back=True)
    k.mags(T, 0, -24, 3, 8.0, 12.5, 2.8, PLAIN, t, o, MAG)
    k.zipped(T, 0, -11.8, 21, 7.6, 1.8, PLAIN, PLASTIC * 1.8, o)
    cummerbund(k, PLAIN, t)
    k.radio(T, -19.5, -25, 1.7, PLAIN, t, PLASTIC)
    k.zipped(T, 20.5, -24.5, 8.2, 12.5, 4.0, PLAIN, PLASTIC * 1.8, 1.7)
    k.pouch(T, 0, -35.4, 17, 6.5, 2.6, PLAIN, 0.8, puff=0.9)
    straps(k, 8.0, 3, -1, 4.6, t, 1.6, pad=PLAIN, pad_wide=6.4)


@thing("assaultcarrier", "arid")
def assault_carrier(k):
    """Plates, a collar, shoulders and a flap to the groin."""
    t = TAN * 0.72
    o = plate(k, PLAIN, t, thick=2.6)
    plate(k, PLAIN, t, thick=2.6, back=True)
    cummerbund(k, PLAIN, t, -32, -15, thick=1.7)
    k.mags(T, 0, -24.5, 3, 8.2, 12.5, 3.2, PLAIN, t, o, MAG)
    k.zipped(T, 0, -11.5, 22, 7.8, 2.0, PLAIN, PLASTIC, o)
    k.tabbed(T, 20.5, -25, 8.2, 13, 4.0, PLAIN, t, 2.4, clip=PLASTIC)
    k.zipped(T, -20.5, -25, 8.6, 14, 4.6, PLAIN, PLASTIC, 2.4, puff=1)
    k.patch_of(T, -20.5, -24, 4.4, 4.4, dye("4c6b42"), 7.8)
    # The flap.
    k.sheet(T, [(-45, -6.5, 6.5), (-42, -9, 9), (-33, -11, 11)], PLAIN, 1.6, 1.0, nu=11, edge=t)
    k.molle(T, -7.5, 7.5, -41, -37, t, 2.8)
    straps(k, 8.2, 3, -1, 5.0, t, 1.8, pad=PLAIN, pad_wide=7.5)
    collar(k, PLAIN, t)
    h = T.half
    k.zipped(T, h, -20, 20, 20, 3.4, PLAIN, PLASTIC, o, puff=1.1)


def collar(k, c, t, high=5.5):
    """Armour round the neck, open at the throat."""
    a = np.linspace(-2.55, 2.55, 27)
    rows = []
    for x, r, lean in ((14.5, 1.0, 0), (17.0, 1.02, 0), (14.5 + high + 4, 1.13, 0), (14.5 + high + 4.4, 1.22, 0), (17.0, 1.18, 0), (14.0, 1.22, 0)):
        y, z = -1.0 - 9.6 * r * np.cos(a), 10.4 * r * np.sin(a)
        fall = 5.0 * np.clip((np.abs(a) - 1.4) / 1.15, 0, 1) ** 1.3
        rows.append(np.stack([x - fall, y, z], -1))
    p = np.array(rows)
    out = np.stack([np.zeros_like(a), -np.cos(a), np.sin(a)], -1)
    side = np.array([-1, -1, -0.2, 0.6, 1, 1])[:, None, None]
    d = np.r_[0, np.cumsum(np.linalg.norm(np.diff(p[:, 13], axis=0), axis=1))]
    run = np.r_[0, np.cumsum(np.linalg.norm(np.diff(p[4], axis=0), axis=1))]
    up = np.array([0, 0, 1.0, 1.0, 0, 0])[:, None, None] * np.array([1.0, 0, 0])
    k.patch(p, k.stuff(np.repeat(run[None], 6, 0), np.repeat(d[:, None], 27, 1), "cloth"), c, out=out[None] * side + up)
    q = (p[2] + p[3]) / 2 + [0.1, 0, 0]
    k.ribbon(q, 1.7, np.tile([1.0, 0, 0], (27, 1)) + 0.01 * out, t, 0.25, "tape")


@thing("softvest")
def soft_vest(k):
    """Thin, plain and out of sight under a coat."""
    c, t = NAVY * 0.9, NAVY * 0.62
    for back in (False, True):
        m = T.half if back else 0.0
        k.sheet(T, [(-36, m - 16, m + 16), (-34, m - 17, m + 17), (-12, m - 17, m + 17), (-4, m - 12, m + 12), (4, m - 11, m + 11)], c, 1.0, 0.35, nu=17, lump=0.3, edge=t)
    for x in (-29, -18):
        for side in (1, -1):
            a, b = side * 12.5, side * (T.half - 13)
            k.belt(T, [(s, x) for s in np.linspace(a, b, 9)], 5.0, t, 1.45, 0.3)
            k.pouch(T, side * 12.6, x, 5.5, 5.0, 0.4, t * 0.9, 1.5, r=0.4, puff=0, sag=0, band="velcro", soft=0)
    straps(k, 8.6, 3, 0, 6.0, c, 0.7, buckles=None)


@thing("policevest")
def police_vest(k):
    """A town constable's, with the town's name long gone from it."""
    c, t = BLACK * 1.35, BLACK * 0.95
    for back in (False, True):
        m = T.half if back else 0.0
        k.sheet(T, [(-35, m - 16.5, m + 16.5), (-33, m - 17.5, m + 17.5), (-12, m - 17.5, m + 17.5), (-4, m - 12, m + 12), (5, m - 11, m + 11)], c, 1.5, 0.35, nu=17, lump=0.4, edge=t)
        k.patch_of(T, m, -7 if not back else -9, 17, 5.2, dye("8c9091"), 2.15)
        k.belt(T, [(m - 16.5, -13.6), (m, -13.6), (m + 16.5, -13.6)], 2.0, dye("a7abab"), 2.0, 0.12, "tape")
    for side in (1, -1):
        k.sheet(T, [(-33, *sorted((side * 16, side * (T.half - 16)))), (-15, *sorted((side * 16, side * (T.half - 16))))], c, 0.9, 0.5, nu=9, edge=t)
    k.tabbed(T, 9, -25, 8, 9.5, 2.8, c, t, 1.9, tab=1.8)
    k.tabbed(T, -9, -25, 8, 9.5, 2.8, c, t, 1.9, tab=1.8)
    k.radio(T, -12.2, -12.5, 1.5, c, t, PLASTIC)
    k.lip(T, [(0, -34), (0.1, -25), (0, -15)], 2.0, 1.2, PLASTIC * 1.6)
    straps(k, 8.8, 4, 0, 6.4, c, 0.9, buckles=None)


@thing("flakvest")
def flak_vest(k):
    """An old quilted flak jacket."""
    c, t = dye("4e5138"), dye("35382a")
    h = T.half
    for side in (1, -1):
        a = lambda p, q: tuple(sorted((side * p, side * q)))
        k.sheet(T, [(-38, *a(0.6, 25)), (-14, *a(0.6, 25)), (-6, *a(0.6, 18)), (2, *a(3.8, 14.5)), (9, *a(6.5, 13.5))], c, 1.5, 0.4, nu=15, lump=0.3, edge=t)
        for s in (5, 10, 15, 20):
            k.belt(T, [(side * s, x) for x in np.linspace(-37, -17, 9)], 0.7, t, 1.95 + 0.25, 0.10, "tape")
        k.tabbed(T, side * 11.5, -30, 12.5, 11, 1.8, c, t, 2.0, flap=0.34)
        line, out = over_shoulder(T, 9.8, 5, -2, 0.9)
        line, out = (line, out) if side > 0 else (mirror(line), mirror(out))
        k.ribbon(line, 8.2, out, c, 1.4, "cloth")
    k.sheet(T, [(-38, 24.5, 2 * h - 24.5), (-14, 24.5, 2 * h - 24.5), (-6, h - 18, h + 18), (5, h - 14, h + 14)], c, 1.5, 0.4, nu=23, lump=0.3, edge=t)
    for s in np.linspace(-20, 20, 9):
        k.belt(T, [(h + s, x) for x in np.linspace(-37, -13, 9)], 0.7, t, 2.2, 0.10, "tape")
    k.belt(T, [(0, x) for x in np.linspace(-37, 0, 12)], 5.0, c * 0.92, 2.15, 0.35)
    for x in np.linspace(-35, -3, 6):
        k.pouch(T, 1.4, x, 1.3, 1.3, 0.3, STEEL * 0.8, 2.35, r=0.6, puff=0.1, sag=0, band="steel", soft=0)


@thing("slickplates")
def slick_plates(k):
    """Two plates and a pair of straps, to go under a rig."""
    c, t = GREY * 0.8, GREY * 0.55
    plate(k, c, t, wide=13, thick=2.1, molle=False)
    plate(k, c, t, wide=13, thick=2.1, molle=False, back=True)
    k.patch_of(T, 0, -2.2, 10, 4.6, t, 2.6)
    girdle(k, -23, 7.0, t, 12.5, 0.6, clip=False)
    girdle(k, -23, 3.0, c, 12.5, 0.95, clip=False)
    straps(k, 7.6, 3, -1, 4.4, t, 1.1, buckles=None)


@thing("siegearmour")
def siege_armour(k):
    """Everything covered: plates, sides, shoulders, neck and groin."""
    c, t = dye("4d5548"), dye("31352c")
    o = plate(k, c, t, thick=3.0, wide=15.5, shoulder=10.5)
    plate(k, c, t, thick=3.0, wide=15.5, back=True, shoulder=10.5)
    cummerbund(k, c, t, -33, -13, s0=14.5, thick=2.2)
    k.sheet(T, [(-46, -7, 7), (-42, -10, 10), (-33, -13, 13)], c, 2.0, 1.2, nu=13, edge=t)
    k.molle(T, -8.5, 8.5, -42, -37, t, 3.5)
    straps(k, 8.4, 3, -1, 5.5, t, 2.0, pad=c, pad_wide=8.5)
    collar(k, c, t, 6.5)


# Backpacks -------------------------------------------------------------------------------------------

BACK = -13.6


class Bag:
    """The main bag of a pack: `h` tall from `x0`, `w` wide, standing `d` off your back."""

    def __init__(self, k, x0, w, h, d, colour, r=3.5, puff=1.8, taper=0.12, band="cloth", sag=0.9, y=BACK):
        self.k, self.x0, self.w, self.h, self.d, self.y = k, x0, w, h, d, y
        self.back = Flat((0, y, 0), (0, 0, 1)).facing((0, -1, 0))
        self.off = k.pouch(self.back, 0, x0 + h / 2, w, h, d, colour, 0.0, r=r, puff=puff, sag=sag, taper=taper, band=band)
        self.front = Flat((x0, y - d, 0), (0, 0, 1)).facing((0, -1, 0))

    def side(self, way):
        """The left or the right of it, `s` measured back from the middle."""
        return Flat((self.x0, self.y - self.d / 2, way * self.w * 0.485), (0, 1, 0)).facing((0, 0, way))

    def top(self):
        return Flat((self.x0 + self.h - 0.8, self.y - self.d / 2, 0), (0, 0, 1), up=(0, -1, 0)).facing((1, 0, 0))

    def around(self, x, wide, colour, sag=0.4, thick=0.25, clip=None, at=None):
        """A strap round the outside of it, at height `x` or down it at `at`."""
        k, w, d = self.k, self.w / 2, self.d
        if at is None:
            t = np.linspace(-1, 1, 23)
            z = np.sign(t) * np.minimum(np.abs(t) * 1.6, 1) * (w + 0.7)
            y = self.y - (d + 1.6 + sag) * np.clip((1 - np.abs(t)) * 2.67, 0, 1) ** 0.55
            p = np.stack([np.full(23, self.x0 + x), y, z], 1)
            out = np.stack([0 * t, -np.clip((1 - np.abs(t)) * 3, 0, 1) ** 2, np.sign(t) * np.abs(t) ** 3], 1)
        else:
            t = np.linspace(0, 1, 17)
            y = self.y - (d + 1.5 + sag) * np.sin(np.pi * np.clip(t * 1.0, 0, 1)) ** 0.35
            p = np.stack([self.x0 + self.h * (1.02 - 1.04 * t), y, np.full(17, float(at))], 1)
            out = np.stack([np.cos(np.pi * t) ** 5, -np.sin(np.pi * t) ** 0.7, 0 * t], 1)
        k.ribbon(p, wide, out, colour, thick)
        if clip is not None:
            i = len(p) // 2
            k.ribbon(p[i - 1:i + 2] + out[i - 1:i + 2] * 0.2, wide + 0.8, out[i - 1:i + 2], clip, 0.6, "hard")


def harness(k, cloth, web, lane=8.5, wide=6.0, low=-27, top=2, chest=True, hips=None, soft=True):
    """The straps of a pack: padded, over the shoulders and back under the arms."""
    line, out = over_shoulder(T, lane, -13, top, 0.75, tuck=False)
    for side in (1, -1):
        p, o = (line, out) if side > 0 else (mirror(line), mirror(out))
        u = np.linspace(0, 1, len(p))
        k.ribbon(p, wide * np.clip(u * 5 + 0.5, 0, 1), o, cloth, 1.2 if soft else 0.5, "cloth" if soft else "web")
        if soft:
            k.ribbon(p[1:] + o[1:] * 1.25, 2.4, o[1:], web, 0.15)
        s = np.linspace(0, 1, 16)
        k.belt(T, [(side * (lane + (T.half - 13 - lane) * a), -12.4 + (low + 12.4) * a ** 0.8) for a in s], 2.4, web, 0.8)
        k.buckle(T, side * (lane + 0.8), -14.0, PLASTIC, 1.0, 3.2, 3.4)
    if chest:
        k.belt(T, [(s, -8) for s in np.linspace(-lane, lane, 7)], 2.0, web, 1.0)
        k.buckle(T, 0, -8, PLASTIC, 1.1, 2.4, 4.2, tilt=math.pi / 2)
    if hips is not None:
        for side in (1, -1):
            k.sheet(T, [(-37, *sorted((side * 15, side * (T.half - 9)))), (-31, *sorted((side * 15, side * (T.half - 9))))], hips, 1.4, 0.4, nu=9, edge=web)
        k.belt(T, [(s, -34) for s in np.linspace(-16, 16, 13)], 3.6, web, 0.6)
        k.buckle(T, 0, -34, PLASTIC, 0.7, 4.4, 6.0, tilt=math.pi / 2)


def bedroll(k, x, y, wide, r, colour, web):
    z = np.linspace(-wide / 2, wide / 2, 9)
    k.tube(np.stack([x + 0 * z, y + 0 * z, z], 1), r * (1 + 0.03 * np.sin(z)), colour, "cloth", 14)
    for side in (1, -1):
        for f in (0.2, 0.55, 0.85):
            k.tube([[x, y, side * (wide / 2 + 0.05)], [x, y, side * (wide / 2 + 0.18)]], r * f, colour * (0.6 + 0.3 * f), "cloth", 14)
        z = side * wide * 0.28
        a = np.linspace(0, 2 * np.pi, 15)
        out = np.stack([np.cos(a), np.sin(a), 0 * a], 1)
        k.ribbon(np.array([x, y, z]) + out * (r + 0.1), 2.2, out, web, 0.22)


@thing("drawstring", on="pack")
def drawstring(k):
    """A sack on two bits of cord."""
    c = dye("7d3a2e")
    b = Bag(k, -27, 27, 34, 9, c, r=4, puff=2.6, taper=0.30, sag=2.4)
    k.pouch(b.back, 0, 8.5, 9, 5, 5.5, c * 0.92, 1.5, r=2, puff=0.5, taper=-0.5)
    k.tube(np.array([[6.4, BACK - 4.5 + 4.4 * math.cos(a), 5.4 * math.sin(a)] for a in np.linspace(0, 6.283, 17)]), 0.4, CANVAS * 1.3, "tape", 6)
    for side in (1, -1):
        line, out = over_shoulder(T, 9.5, -14, 2, 0.5, tuck=False)
        p = np.concatenate([line, T.at(np.linspace(10, T.half - 14, 12), np.linspace(-15, -31, 12), 0.5)])
        k.tube(p if side > 0 else mirror(p), 0.36, CANVAS * 1.3, "tape", 6)


@thing("daypack", on="pack")
def day_pack(k):
    """For a walk, once."""
    c, d = dye("2f5a63"), dye("26292b")
    b = Bag(k, -30, 28, 42, 12, c, r=5, puff=2.4, taper=0.18)
    k.zipped(b.front, 0, 12, 22, 18, 4.5, d, PLASTIC * 2, 0.4, r=2.5, puff=1.2)
    k.lip(b.back, [(-14.2, 0), (-13.2, 9), (-9, 12.3), (9, 12.3), (13.2, 9), (14.2, 0)], 7.5, 1.1, PLASTIC * 1.6)
    for side in (1, -1):
        k.pouch(b.side(side), 0, 9, 9, 15, 1.6, d, 0.0, band="mesh")
        k.tube(np.stack([[-19, -10], [BACK - 6.0] * 2, [side * 16.0] * 2], 1), 3.2, dye("9fb4b8") if side > 0 else dye("5a2d24"), "hard", 12)
    k.ribbon(np.array([[11.5, BACK - 2, -2.6], [15, BACK - 2.6, -1.5], [15, BACK - 2.6, 1.5], [11.5, BACK - 2, 2.6]]), 2.2, np.array([[0.3, 0, -1.0], [1, 0, -0.5], [1, 0, 0.5], [0.3, 0, 1]]), d, 0.3)
    harness(k, d, PLASTIC, chest=False)


@thing("schoolbag", on="pack")
def school_bag(k):
    """Some kid's, badges and all."""
    c, d = dye("8a2f2b"), dye("31456b")
    b = Bag(k, -27, 27, 35, 12, c, r=4, puff=1.8, taper=0.06)
    k.zipped(b.front, 0, 10, 22, 14, 4.2, d, PLASTIC * 2, 0.5, r=2, puff=1.0)
    k.lip(b.back, [(-13.7, -6), (-13.4, 4), (-9, 7.4), (9, 7.4), (13.4, 4), (13.7, -6)], 8, 1.1, STEEL)
    k.tube([[-13, BACK - 18.6, 5], [-13, BACK - 19.0, 5]], 2.0, dye("d6b23a"), "hard", 14)
    k.tube([[-16.5, BACK - 18.7, -4.4], [-16.5, BACK - 19.1, -4.4]], 1.5, dye("5f8f5a"), "hard", 14)
    k.belt(b.front, [(-9, 25), (0, 25.6), (9, 25)], 2.0, dye("a7abab"), 1.9, 0.12, "tape")
    k.ribbon(np.array([[7, BACK - 2, -2.6], [10, BACK - 2.6, -1.5], [10, BACK - 2.6, 1.5], [7, BACK - 2, 2.6]]), 2.0, np.array([[0.3, 0, -1.0], [1, 0, -0.5], [1, 0, 0.5], [0.3, 0, 1]]), d, 0.3)
    harness(k, d, PLASTIC, chest=False, wide=5.5)


@thing("tacsling", "night", on="pack")
def tac_sling(k):
    """One wide strap across you and a bag behind."""
    t = BLACK * 1.15
    b = Bag(k, -22, 24, 32, 10, PLAIN, r=4, puff=1.4, taper=0.25)
    k.molle(b.front, -9, 9, 5, 9.5, t, 1.7)
    k.zipped(b.front, 0, 19, 17, 11, 2.8, PLAIN, PLASTIC * 1.8, 0.8, r=1.6)
    k.patch_of(b.front, 0, 19.5, 9, 5, t, 4.4)
    k.lip(b.back, [(-12, -8), (-11, 5), (-7, 9.6), (7, 9.6), (11, 5), (12, -8)], 6.5, 1.1, PLASTIC * 1.8)
    line, out = over_shoulder(T, 8.5, 0, 0, 0.75, tuck=False)
    k.ribbon(line, 7.0, out, PLAIN, 1.2, "cloth")
    q = [(8.5, 1)] + [(8.5 - 25 * a, 1 - 24 * a) for a in np.linspace(0, 1, 14)[1:]] + [(-16.5 - (T.half - 27) * a, -23 - 2 * a) for a in np.linspace(0, 1, 9)[1:]]
    k.belt(T, q, 5.5, PLAIN, 0.8, 0.9, "cloth")
    k.belt(T, q, 2.4, t, 1.72, 0.2, "molle")
    k.buckle(T, -6, -13, PLASTIC, 1.9, 4.2, 5.5, tilt=2.35)


@thing("satchel", on="pack")
def satchel(k):
    """Old canvas and leather, on one strap."""
    c, l = CANVAS * 0.92, dye("4e3220")
    b = Bag(k, -31, 33, 24, 10, c, r=2.5, puff=1.6, taper=-0.04, sag=1.2)
    k.pouch(b.back, 0, -12.6, 33.6, 14, 11.2, c * 0.95, 0.0, r=2.2, puff=0.6, sag=0.2)
    for s in (-9, 9):
        k.belt(b.back, [(s, -6.2), (s, -13), (s, -24)], 2.4, l, [11.6, 12.1, 12.1], 0.3, "tape")
        k.pouch(b.back, s, -20.5, 3.4, 2.6, 0.4, STEEL * 1.1, 12.2, r=0.4, puff=0, sag=0, band="brass", soft=0)
    line, out = over_shoulder(T, 8, 0, -13, 0.7, tuck=False)
    k.ribbon(line, 4.2, out, l, 0.4, "tape")
    q = [(8, 1)] + [(8 - 25 * a, 1 - 26 * a) for a in np.linspace(0, 1, 14)[1:]] + [(-17 - (T.half - 31) * a, -25 - 1 * a) for a in np.linspace(0, 1, 9)[1:]]
    k.belt(T, q, 4.2, l, 0.7, 0.4, "tape")


@thing("patrolpack", "woodland", on="pack")
def patrol_pack(k):
    """Three days of somebody else's army."""
    t = OLIVE * 0.75
    b = Bag(k, -33, 31, 46, 14, PLAIN, r=4, puff=2.0, taper=0.08)
    k.zipped(b.front, 0, 11.5, 25, 18, 5.5, PLAIN, PLASTIC, 0.4, r=2.4, puff=1.2)
    k.zipped(b.front, 0, 30, 21, 13, 3.6, PLAIN, PLASTIC, 0.6, r=2.0)
    k.molle(b.front, -10, 10, 7.5, 15.5, t, 7.4)
    k.patch_of(b.front, 0, 31, 10, 5.5, t, 5.2)
    k.lip(b.back, [(-15.4, -8), (-15, 6), (-10, 13.1), (10, 13.1), (15, 6), (15.4, -8)], 9, 1.1, PLASTIC)
    for side in (1, -1):
        f = b.side(side)
        k.tabbed(f, 0, 11, 11, 18, 4.2, PLAIN, t, 0.0, clip=PLASTIC)
        k.molle(f, -5, 5, 25, 34, t, 0.7)
    b.around(24, 2.5, t, 0.3)
    harness(k, PLAIN, t)


@thing("medicpack", on="pack")
def medic_pack(k):
    """Everything in clear pockets, and a green square on the back."""
    c, t = dye("4a5a4c"), dye("2c342d")
    b = Bag(k, -32, 31, 43, 15, c, r=3.5, puff=1.4, taper=0.04)
    k.zipped(b.front, 0, 10, 26, 15, 4.8, c, dye("c9cdc9"), 0.4, r=2, puff=1.0)
    k.zipped(b.front, 0, 28, 26, 15, 3.0, c, dye("c9cdc9"), 0.4, r=2, puff=0.6)
    k.patch_of(b.front, 0, 28.5, 12, 12, dye("2f7d49"), 4.2)
    k.pouch(b.front, 0, 28.5, 8.6, 2.8, 0.2, dye("e4e8e2"), 4.45, r=0.1, puff=0, sag=0, band="tape", soft=0)
    k.pouch(b.front, 0, 28.5, 2.8, 8.6, 0.2, dye("e4e8e2"), 4.45, r=0.1, puff=0, sag=0, band="tape", soft=0)
    k.belt(b.front, [(-12, 18.8), (0, 19), (12, 18.8)], 1.8, dye("c3c8c5"), 2.0, 0.15, "tape")
    for side in (1, -1):
        f = b.side(side)
        k.zipped(f, 0, 12, 11, 19, 3.6, c, dye("c9cdc9"), 0.0)
        k.tube([[-12 + 21, BACK - 7, side * 17.6], [-12 + 9.5, BACK - 7, side * 17.6]] if side > 0 else [[-4, BACK - 7, side * 17.6], [6, BACK - 7, side * 17.6]], 2.2, dye("d8d5c8"), "tape", 12)
    harness(k, c, t)


@thing("mountainpack", on="pack")
def mountain_pack(k):
    """A climber's: tall, narrow, and rope over the top."""
    c, d = dye("b0592a"), dye("2c3033")
    b = Bag(k, -38, 29, 55, 15, c, r=5, puff=2.4, taper=0.05)
    k.pouch(b.back, 0, 18.5, 27, 7.5, 16, d, 0.0, r=3, puff=1.6)
    k.zipped(b.front, 0, 30, 17, 24, 2.2, d, PLASTIC * 2, 0.9, r=2.5, puff=0.7)
    for s in (-10.5, 10.5):
        b.around(0, 2.0, d, 0.9, at=s, clip=PLASTIC)
    # An ice axe and a coil of rope.
    k.tube([[-33, BACK - 18.5, 6.5], [8, BACK - 19.0, 5.2]], 0.75, dye("7f5a34"), "rubber", 8)
    k.tube([[9, BACK - 19, -1.5], [9.8, BACK - 19, 5], [7.6, BACK - 19, 11.5]], [0.45, 0.9, 0.35], STEEL, "steel", 8)
    for i in range(7):
        a = np.linspace(0, 6.283, 25)
        k.tube(np.stack([24 + 0.6 * np.sin(a * 2 + i) + (i % 2) * 1.0, BACK - 8 + (6.0 + 0.5 * (i % 3)) * np.cos(a), (-3 + i) * 1.1 + 10.5 * np.sin(a)], 1), 0.55, dye("3f7f86") * (0.8 + 0.08 * i), "web", 6)
    for side in (1, -1):
        k.pouch(b.side(side), 0, 9, 10, 16, 2.0, d, 0.0, band="mesh")
    harness(k, d, PLASTIC * 1.3, hips=d)


@thing("scoutraid", "leaf", on="pack")
def scout_raid(k):
    """Slim, quiet and covered in little pockets."""
    t = GREEN * 0.75
    b = Bag(k, -34, 30, 48, 14, PLAIN, r=4, puff=2.0, taper=0.12)
    k.tabbed(b.back, 0, 8, 27, 16, 14.6, PLAIN, t, 0, flap=0.95, tab=2.2, clip=PLASTIC, puff=1)
    for s in (-7.2, 7.2):
        k.tabbed(b.front, s, 11, 13, 16, 5.0, PLAIN, t, 0.4, clip=PLASTIC, r=1.4)
    k.molle(b.front, -10, 10, 22.5, 27, t, 2.0)
    for side in (1, -1):
        f = b.side(side)
        k.tabbed(f, 0, 9, 11.5, 14, 4.6, PLAIN, t, 0, clip=PLASTIC)
        k.tabbed(f, 0, 25, 10.5, 12, 3.6, PLAIN, t, 0, clip=PLASTIC)
    bedroll(k, -37.5, BACK - 8, 32, 4.4, GREEN * 0.9, t)
    harness(k, PLAIN, t)


@thing("framepack", on="pack")
def frame_pack(k):
    """An aluminium frame with as much lashed to it as you can stand up under."""
    c, t, a = COYOTE * 0.9, COYOTE * 0.6, dye("8b8f90")
    y = BACK - 1.0
    for side in (1, -1):
        p = np.array([[-46, y, 13.5], [-30, y, 14], [0, y, 14], [20, y, 13], [26, y, 10], [27.5, y, 0]])
        k.tube(p if side > 0 else mirror(p), 1.1, a, "steel", 10)
    for x in (-44, -28, -4, 14):
        k.tube([[x, y, -13.8], [x, y, 13.8]], 0.9, a, "steel", 8)
    b = Bag(k, -31, 34, 46, 17, c, r=4.5, puff=2.6, taper=0.04, y=y - 1.2)
    k.pouch(b.back, 0, 16.5, 33, 8.5, 18.5, c * 0.93, 0.0, r=3, puff=1.8)
    for s in (-8.6, 8.6):
        k.tabbed(b.front, s, 14, 15, 21, 6.0, c, t, 0.6, clip=PLASTIC, r=2)
    for s in (-11.5, 11.5):
        b.around(0, 2.5, t, 1.6, at=s)
    for side in (1, -1):
        f = b.side(side)
        k.tabbed(f, 0, 11, 13, 18, 5.5, c, t, 0.0, clip=PLASTIC, r=1.5)
        k.tabbed(f, 0, 32, 11, 16, 4.0, c, t, 0.0, clip=PLASTIC, r=1.5)
    bedroll(k, -38, y - 9, 40, 6.0, OLIVE * 0.9, t)
    bedroll(k, 25.5, y - 10, 34, 4.6, dye("5b6266"), t)
    harness(k, c, t, hips=c, wide=6.6)


@thing("trapperpack", on="pack")
def trapper_pack(k):
    """A canvas rucksack with leather straps, a pan on the side and somebody's blanket."""
    c, l = dye("6f6a4b"), dye("55371f")
    b = Bag(k, -33, 32, 42, 15, c, r=5, puff=3.0, taper=0.20, sag=2.0)
    k.pouch(b.back, 0, 4.5, 27, 13, 16.5, c * 0.92, 0.0, r=3, puff=1.4)
    for s in (-7.5, 7.5):
        k.belt(b.back, [(s, 10.5), (s, 4), (s, -8)], 2.6, l, [16.6, 18.4, 17.4], 0.35, "tape")
        k.pouch(b.back, s, -5, 3.8, 3.0, 0.5, PLAIN, 17.9, r=0.5, puff=0, sag=0, band="brass", soft=0)
        k.tabbed(b.front, s, 8.5, 13, 14, 4.8, c, l, 1.0, r=2, puff=1.4)
    bedroll(k, 13.2, BACK - 8.5, 38, 5.2, dye("70392f"), l)
    k.tube([[-20, BACK - 7.5, 16.6], [-20, BACK - 7.5, 17.4], [-20, BACK - 7.5, 19.0]], [6.5, 8.2, 8.8], dye("2a2a2b"), "steel", 18)
    k.tube([[-12, BACK - 7.5, 18.6], [3, BACK - 7.5, 18.4]], 0.9, dye("2a2a2b"), "steel", 8)
    k.tabbed(b.side(-1), 0, 12, 11, 15, 4.2, c, l, 0.0)
    harness(k, l * 1.2, l, soft=False, wide=4.6, chest=False)


@thing("rolltop", on="pack")
def roll_top(k):
    """Waterproof, rolled shut at the top."""
    c, d = dye("3f4a52"), dye("1f2224")
    b = Bag(k, -35, 30, 48, 14, c, r=4, puff=1.8, taper=0.0, band="cloth")
    k.tube(np.array([[16.5, BACK - 7, z] for z in np.linspace(-16, 16, 7)]), 3.0, c * 0.9, "cloth", 12)
    for s in (-9, 9):
        b.around(0, 2.4, d, 1.2, at=s, clip=PLASTIC)
    for x in (12, 26):
        b.around(x, 2.4, d, 0.6)
    k.zipped(b.front, 0, 19, 13, 21, 1.6, c * 1.1, dye("c96a2c"), 1.2, r=2, puff=0.5)
    k.belt(b.front, [(-13, 38), (0, 38), (13, 38)], 1.6, dye("c3c8c5"), 2.1, 0.12, "tape")
    for side in (1, -1):
        k.pouch(b.side(side), 0, 9, 10, 15, 1.8, d, 0.0, band="mesh")
    harness(k, d, PLASTIC * 1.2, hips=d)


# Hats, helmets, headsets, masks and glasses -------------------------------------------------------------
#
# `H` is measured like the chest, but from the nose (0 round, about 16 to an ear, 31 at the back) and up
# from the ears: the eyes are at -0.5, the brow at 3 and the crown at 15.7.

def brow(front, ear, back, soft=1.0):
    """How low something comes: at the front, over the ears and behind."""
    def f(s):
        a = abs(s) / 31.416
        return float(np.interp(a, [0, 0.22, 0.42, 0.60, 0.78, 1], [front, front * 0.9 + ear * 0.1, ear * 0.9 + front * 0.1, ear, back * 0.8 + ear * 0.2, back]))
    return f


def rim(k, line, wide, colour, off, thick=0.3, band="tape", drop=0.0):
    s = np.linspace(-31.4, 31.4, 45)
    k.belt(H, [(a, line(a) + drop) for a in s], wide, colour, off, thick, band)


def chin(k, colour, ear=0.0, off=0.6):
    """The strap under your jaw."""
    for side in (1, -1):
        for s in (11.5, 19.5):
            k.belt(H, [(side * s, ear + 2.5), (side * (15.0 + (s - 15) * 0.35), -6.5)], 1.5, colour, off)
    a = np.linspace(-1, 1, 15)
    p = np.stack([5.8 - 8.0 * (1 - a * a) ** 0.55, 4.6 * (1 - a * a) + 0.4, 8.6 * a], 1)
    k.ribbon(p, 1.6, p - [6.5, 0, 0], colour, 0.25)
    k.buckle(H, 15.2, -6.3, PLASTIC, off + 0.2, 2.2, 2.6)


@thing("tankercap", on="head")
def tanker_cap(k):
    """Black leather and horsehair, from inside something with tracks."""
    c = dye("2f2a26")
    low = brow(3.6, -6.5, -7.5)
    k.dome(H, low, c, 0.4, 1.0, shape=lambda S, X: 0.25 * np.cos(S * 0.8))
    for s in (-18, -12, -6, 0, 6, 12, 18):
        k.belt(H, [(s * 0.9 + (s > 0) * 0, x) for x in np.linspace(4.5 if abs(s) < 14 else 1, 13.2, 8)], 1.9 * 1.0, c * 1.25, 1.35, 0.9, "tape")
    rim(k, low, 1.6, c * 1.5, 1.45, 0.3, drop=0.6)
    for side in (1, -1):
        k.pouch(H, side * 16, -1.2, 7.4, 8.2, 1.9, c * 1.2, 1.2, r=2.6, puff=0.7, sag=0)
        k.belt(H, [(side * 13.5, -5.5), (side * 9, -9)], 1.6, c * 1.4, 0.9)


@thing("riothelmet", on="head")
def riot_helmet(k):
    """A town policeman's, with the visor up."""
    c = dye("1f2833")
    low = brow(3.4, -5.0, -8.0)
    k.dome(H, low, c, 1.4, 0.7, "hard")
    rim(k, low, 1.5, BLACK, 2.0, 0.35, "rubber", 0.6)
    k.belt(H, [(s, 7.6) for s in np.linspace(-31.4, 31.4, 45)], 1.8, dye("9aa4a8"), 2.12, 0.1, "tape")
    # The visor.
    s, t = np.meshgrid(np.linspace(-15, 15, 19), np.linspace(0, 1, 9))
    p = H.at(s, 4.2 + 7.6 * t, 3.0 + 1.7 * np.sin(t * 2.6))
    k.patch(p, k.stuff(s, t, "hard"), dye("7e8d92"), out=H.at(s, 4.2 + 7.6 * t, 9) - p)
    k.patch(p * 1.0, k.stuff(s, t, "hard"), dye("5c696d"), out=p - H.at(s, 4.2 + 7.6 * t, 9))
    k.belt(H, [(a, 4.2) for a in np.linspace(-15, 15, 17)], 0.9, BLACK, 2.95, 0.3, "rubber")
    for side in (1, -1):
        k.pouch(H, side * 15.4, 6.2, 3.4, 3.4, 2.6, BLACK * 1.3, 1.9, r=1.4, puff=0.2, sag=0, band="hard", soft=0)
    chin(k, BLACK * 1.2)


@thing("airbornehelmet", "woodland", on="head")
def airborne_helmet(k):
    """An old paratrooper's, in a cloth cover, with a band round it for whatever you can push under it."""
    low = brow(3.6, -1.5, -3.6)
    k.dome(H, low, PLAIN, 1.3, 0.9, shape=lambda S, X: 0.10 * np.sin(S * 1.3) * np.sin(X * 1.1))
    rim(k, low, 1.0, OLIVE * 0.7, 2.1, 0.35, drop=0.35)
    k.belt(H, [(s, 5.4 - 1.4 * abs(s) / 31.4) for s in np.linspace(-31.4, 31.4, 45)], 1.7, OLIVE * 0.62, 2.2, 0.22)
    k.pouch(H, 11.5, 6.0, 3.2, 5.6, 0.8, dye("c5bb9c"), 2.1, r=0.4, puff=0, sag=0, soft=0.3)
    chin(k, OLIVE * 0.7, -1.5)


@thing("highcuthelmet", "night", on="head")
def high_cut(k):
    """Cut up over the ears for a headset, with rails and a mount on the front."""
    t = BLACK * 1.2
    low = brow(3.8, 4.2, -4.0)
    k.dome(H, low, PLAIN, 1.2, 1.1)
    rim(k, low, 0.9, t, 2.2, 0.3, "rubber", 0.35)
    k.pouch(H, 0, 7.0, 4.6, 5.0, 1.0, PLASTIC * 1.2, 2.2, r=0.5, puff=0, sag=0, band="hard", soft=0)
    k.pouch(H, 0, 7.4, 2.2, 2.6, 1.6, PLASTIC * 0.8, 2.2, r=0.3, puff=0, sag=0, band="hard", soft=0)
    for side in (1, -1):
        k.pouch(H, side * 16.5, 6.0, 12.5, 2.4, 1.0, PLASTIC * 1.2, 2.2, r=0.5, puff=0.1, sag=0, band="hard", soft=0, tilt=-side * 0.12)
        k.pouch(H, side * 16.5, 6.0, 11.0, 0.8, 1.25, PLASTIC * 0.7, 2.2, r=0.2, puff=0, sag=0, band="hard", soft=0, tilt=-side * 0.12)
        k.patch_of(H, side * 13.5, 10.6, 6.4, 4.4, t, 2.35)
    k.patch_of(H, 31.4, 5.4, 8.5, 5.0, t, 2.35)
    k.pouch(H, 31.4, 0.4, 7.0, 3.4, 1.8, PLAIN, 2.2, puff=0.3)
    chin(k, t, 2.0)


@thing("bunkerhelmet", on="head")
def bunker_helmet(k):
    """Titanium, and a face plate you look out of a slot in. Nobody will ask you anything."""
    c = dye("4a5040")
    low = brow(3.8, -7.0, -8.5)
    k.dome(H, low, c, 1.8, 1.3, "steel")
    rim(k, low, 1.5, BLACK, 3.0, 0.4, "rubber", 0.6)
    # The plate, slot and all.
    for a, b in ((-11.0, -2.1), (0.4, 6.4)):
        s, t = np.meshgrid(np.linspace(-13.5, 13.5, 19), np.linspace(0, 1, 7))
        o = 4.0 + 0.5 * np.sin(np.pi * t)
        p = H.at(s, a + (b - a) * t, o)
        out = H.at(s, a + (b - a) * t, o + 1) - p
        k.patch(p, k.stuff(s, t, "steel"), c * 1.05, out=out)
        k.patch(p - out * 0.6, k.stuff(s, t, "steel"), c * 0.6, out=-out)
        for e in (a, b):
            k.belt(H, [(q, e) for q in np.linspace(-13.5, 13.5, 17)], 0.9, c * 0.85, 3.7, 0.7, "steel")
    k.pouch(H, 0, -0.85, 25.0, 2.7, 0.4, dye("0e1210"), 3.3, r=0.2, puff=0, sag=0, band="hard", soft=0)
    for side in (1, -1):
        k.belt(H, [(side * 13.2, -11), (side * 13.2, -2), (side * 13.2, 6.4)], 1.6, c * 0.85, 3.8, 0.6, "steel")
        k.pouch(H, side * 15.8, 5.2, 4.2, 4.2, 1.6, STEEL * 0.8, 3.0, r=1.8, puff=0.3, sag=0, band="steel", soft=0)
        for x in (-8.5, -5.0):
            k.pouch(H, side * 5.0, x, 3.4, 0.7, 0.2, BLACK * 0.5, 4.45, r=0.1, puff=0, sag=0, band="hard", soft=0)


def fur(S, X):
    return 0.45 * np.sin(S * 2.1 + 3 * np.sin(X * 1.7)) * np.sin(X * 2.3 + 2 * np.sin(S * 0.9)) + 0.3 * np.sin(S * 3.7 + X)


@thing("furhat", on="head")
def fur_hat(k):
    """Rabbit, probably, with the flaps tied up."""
    c, f = dye("4b4a45"), dye("6e6357")
    k.dome(H, brow(5, 5, 5), c, 1.0, 0.8, shape=lambda S, X: 1.4 * np.clip((X - 9) / 5, 0, 1))
    s, t = np.meshgrid(np.linspace(-31.416, 31.416, 73), np.linspace(0, 1, 9))
    top = 8.8 + 1.6 * np.clip(np.abs(s) / 31.4 * 3, 0, 1) + 0 * t
    low = np.interp(np.abs(s), [0, 9, 16, 31.4], [3.4, 3.2, 0.6, -1.5])
    x = low + (top - low) * t
    w = fur(s, x)
    w[:, -1] = w[:, 0]
    o = 0.7 + 2.0 * np.sin(np.pi * np.clip(t * 0.94 + 0.03, 0, 1)) ** 0.5 + 0.55 * w * np.sin(np.pi * t)
    p = H.at(s, x, o)
    k.patch(p, k.stuff(s, x, "cloth"), f[None, None] * (1 + 0.45 * w[..., None]), out=H.at(s, x, o + 1) - p)
    k.tube(H.at(np.array([-2.0, 0, 2.0]), np.array([14.2, 14.6, 14.2]), np.array([2.6, 3.0, 2.6])), 0.35, c * 0.6, "tape", 6)
    k.pouch(H, 0, 6.4, 3.0, 3.4, 0.5, dye("b08a3c"), 2.9, r=1.0, puff=0.2, sag=0, band="brass", soft=0)


@thing("beanie", on="head")
def beanie(k):
    """Wool. Warm. Stops nothing."""
    c = dye("3b3d42")
    k.dome(H, brow(2.9, -0.4, -3.4), c, 0.25, 0.45, nu=72, nv=11, shape=lambda S, X: 0.16 * np.cos(S * 2 * np.pi / 62.83 * 36) + 0.25 * np.clip((X - 11) / 4, 0, 1) ** 2)
    low = brow(2.7, -0.7, -3.7)
    s = np.linspace(-31.416, 31.416, 73)
    x = np.array([low(a) for a in s])
    rows = [(x, 0.3), (x - 0.1, 0.8), (x + 2.4, 1.05), (x + 4.4, 0.95), (x + 4.7, 0.5)]
    rib = 0.14 * np.cos(np.arange(73) * np.pi)
    p = np.array([H.at(s, a, o + rib) for a, o in rows])
    out = np.array([H.at(s, a, o + 1) - H.at(s, a, o) for a, o in rows])
    k.patch(p, k.stuff(np.repeat(s[None], 5, 0), np.repeat(np.array([[0], [0.8], [3.2], [5.4], [6.2]]), 73, 1), "cloth"), c * 1.12, out=out)


def brim(k, line, reach, colour, trim, droop, off=0.9):
    s = np.linspace(-31.416, 31.416, 61)
    r = np.array([reach(a) for a in s])
    x = np.array([line(a) for a in s])
    out = np.stack([np.zeros(61), np.cos(s / 10), np.sin(s / 10)], 1)
    base = H.at(s, x, off)
    rows, up = [], []
    for f, lift in ((0, 0.12), (0.5, 0.2), (1, 0.12), (1, -0.12), (0.5, -0.05), (0, -0.12)):
        p = base + out * (r * f)[:, None]
        p[:, 0] += lift - droop * (f ** 1.5) * r / 6 * (1 + 0.25 * np.cos(s / 10 * 4))
        rows.append(p), up.append(np.tile([1.0 if lift > 0 else -1.0, 0, 0], (61, 1)))
    k.patch(np.array(rows), k.stuff(np.repeat(s[None] * 1.5, 6, 0), np.repeat(np.array([[0], [3], [6], [6.2], [9], [12.0]]), 61, 1), "cloth"), colour, out=np.array(up))
    e = rows[2] - [0.12, 0, 0]
    keep = r > 0.6
    k.ribbon(e[keep], 0.7, out[keep], trim, 0.15, "tape")


@thing("boonie", "arid", on="head")
def boonie(k):
    """A bush hat: sun off your neck, and it breaks up your outline."""
    low = brow(3.8, 3.2, 1.0)
    k.dome(H, low, PLAIN, 0.7, 0.4, shape=lambda S, X: 0.9 * np.clip((X - 9.5) / 3, 0, 1))
    k.belt(H, [(s, low(s) + 1.6) for s in np.linspace(-31.4, 31.4, 45)], 2.0, TAN * 0.75, 1.15, 0.25, "molle")
    brim(k, low, lambda s: 6.2, PLAIN, TAN * 0.7, 1.7)


@thing("ballcap", on="head")
def ball_cap(k):
    """Faded, sweated through, and somebody's favourite."""
    c = dye("55604a")
    low = brow(3.6, 2.6, -0.5)
    k.dome(H, low, c, 0.6, 0.4, shape=lambda S, X: 0.8 * np.clip((X - 8) / 4, 0, 1) * np.clip(np.cos(S / 10) + 0.6, 0, 1))
    brim(k, low, lambda s: 7.4 * np.clip(np.cos(s / 10 * 1.35), 0, 1) ** 0.6 if abs(s) < 11.6 else 0.0, c * 0.85, c * 0.6, 1.3, 0.8)
    k.patch_of(H, 0, 7.8, 6.6, 4.4, c * 0.6, 1.6)
    for s in np.arange(-26.2, 32, 10.47):
        k.belt(H, [(s, x) for x in np.linspace(low(s) + 0.5, 14.8, 8)], 0.45, c * 0.7, 1.5, 0.12, "tape")
    k.tube(H.at(np.zeros(2), np.full(2, 15.7), np.array([1.2, 2.4])), 0.6, c * 0.8, "cloth", 8)


def headset(k, cup, trim, band, w, h, d, mic=True, off=0.5):
    """Two cups and a band over the top."""
    a = np.linspace(0.22, np.pi - 0.22, 25)
    lat = np.where(a < np.pi / 2, a, np.pi - a)
    s = np.where(a < np.pi / 2, 15.7, -15.7)
    p = H.at(s, lat * 10, 0.8)
    out = H.at(s, lat * 10, 1.8) - p
    k.ribbon(p, 2.4, out, band, 0.7, "cloth")
    k.ribbon(p[3:-3] + out[3:-3] * 0.75, 1.6, out[3:-3], trim, 0.15, "tape")
    for side in (1, -1):
        k.pouch(H, side * 15.8, -1.6, w + 0.6, h + 0.6, 1.5, BLACK, off, r=2.6, puff=0.3, sag=0, band="rubber", soft=0)
        k.pouch(H, side * 15.8, -1.6, w, h, d, cup, off + 1.2, r=1.9, puff=0.5, sag=0, band="hard", soft=0)
        k.pouch(H, side * 15.8, -1.6, w * 0.55, h * 0.6, 0.4, trim, off + 1.2 + d + 0.25, r=0.8, puff=0.1, sag=0, band="hard", soft=0)
        k.tube(H.at(np.full(3, side * 13.6), np.array([-6.0, 0.5, 4.8]), np.array([off + 2.2, off + 2.2, 1.1])), 0.25, STEEL, "steel", 6)
        k.pouch(H, side * 15.8, h / 2 - 1.2, 2.6, 1.2, 1.0, PLASTIC, off + 1.2 + d * 0.7, r=0.3, puff=0, sag=0, band="hard", soft=0)
    if mic:
        s = np.linspace(-14, -3.5, 9)
        k.tube(H.at(s, -3.5 - 4.2 * np.linspace(0, 1, 9) ** 0.7, np.linspace(off + 2.4, 1.6, 9)), 0.22, PLASTIC, "rubber", 6)
        k.tube(H.at(np.array([-4.2, -2.0]), np.array([-7.7, -7.8]), np.full(2, 1.7)), 0.62, BLACK, "rubber", 8)


@thing("patrolheadset", on="head")
def patrol_headset(k):
    headset(k, dye("565b45"), dye("2a2c25"), BLACK * 1.2, 6.6, 8.2, 2.0)


@thing("crewheadset", on="head")
def crew_headset(k):
    """Off a tank. Heavy, leaky and very loud."""
    headset(k, dye("3a3a38"), dye("77705a"), dye("4e3b2a"), 7.6, 8.8, 2.6, mic=False)
    q = np.linspace(0, 1, 12)
    k.tube(H.at(np.full(12, 17.0), -5 - 6 * q, 1.5 + 1.0 * np.sin(q * 3)), 0.35, BLACK, "rubber", 6)


@thing("raidheadset", on="head")
def raid_headset(k):
    headset(k, dye("8a7556"), dye("2d2d2c"), dye("6d5a3f"), 6.0, 7.6, 1.6)
    for side in (1, -1):
        k.tube(H.at(np.full(3, side * 18.2), np.array([1.2, 4.0, 7.6]), np.full(3, 2.6)), [0.4, 0.3, 0.22], PLASTIC, "rubber", 6)


@thing("balaclava", on="head")
def balaclava(k):
    """Everybody in Redmarch has one."""
    c = dye("27292b")
    k.dome(H, brow(2.4, 1.0, 1.0), c, 0.15, 0.25, nu=48)
    s = np.linspace(8.2, 54.6, 40)
    x, S = np.meshgrid(np.linspace(-3.4, 3.2, 5), s, indexing="ij")
    p = H.at(S, x, 0.42)
    k.patch(p, k.stuff(S, x, "cloth"), c, out=H.at(S, x, 2) - p)
    neckband(k, c, -2.6, 0.45, 0.10)
    k.belt(H, [(-8.6, 2.2), (0, 2.5), (8.6, 2.2), (9.8, 0), (8.6, -2.9), (0, -3.2), (-8.6, -2.9), (-9.8, 0), (-8.6, 2.2)], 0.9, c * 1.3, 0.42, 0.14, "tape")


def neckband(k, colour, top, off, fold, rows=9, drop=5.0, full=0.0):
    """Cloth from under your eyes down round your neck."""
    s = np.linspace(-31.416, 31.416, 61)
    face = [(top - (top + 7.5) * t, off) for t in np.linspace(0, 1, 5)]
    # (Out over the lips and chin.)
    p = [H.at(s, np.full(61, x), o + 0.8 * np.exp(-(s / 4.5) ** 2 - ((x + 7.0) / 2.4) ** 2)) for x, o in face]
    a = s / 10
    for i, t in enumerate(np.linspace(0, 1, rows - 4)):
        r = 8.3 + full + 0.8 * t
        q = np.stack([1.6 - drop * (t + 0.15) + 1.6 * np.cos(a) * (1 - t) * -1, 0.2 - 2.0 * t + r * np.cos(a) * 1.02, r * np.sin(a)], 1)
        p.append(q)
    p = np.array(p)
    if fold:
        m = np.array([np.zeros(61), np.cos(a), np.sin(a)]).T
        i = np.arange(len(p))[:, None]
        w = np.sin(i * 2.4 + 2.0 * np.sin(a)[None]) * 0.7 + np.sin(i * 1.3 + 3 * np.cos(a)[None] + 1) * 0.5
        p[1:] += (m[None] * (w * fold)[..., None])[1:]
    mid = np.stack([p[..., 0], 0 * p[..., 0] - 0.5, 0 * p[..., 0]], -1)
    x = np.r_[0, np.cumsum(np.linalg.norm(np.diff(p[:, 30], axis=0), axis=1))]
    k.patch(p, k.stuff(np.repeat(s[None], len(p), 0), np.repeat(x[:, None], 61, 1), "cloth"), colour, out=p - mid)


@thing("shemagh", on="head")
def shemagh(k):
    """A checked scarf, wound twice and tucked in."""
    c = dye("8f8468")
    neckband(k, c, -2.6, 0.9, 0.55, rows=13, drop=7.5, full=2.6)
    neckband(k, c * 0.8, -5.5, 1.7, 0.7, rows=13, drop=5.5, full=3.6)
    k.pouch(H, 24, -8.4, 7, 5, 2.2, c * 0.9, 1.6, r=1.6, puff=0.8)


@thing("bandana", on="head")
def bandana(k):
    """A square of cotton over your nose."""
    c = dye("7a2f2a")
    k.sheet(H, [(-14.5, -3.0, 3.0), (-11, -8.5, 8.5), (-7, -13.5, 13.5), (-3.2, -16, 16), (-2.0, -16, 16)], c, 0.35, 0.45, nu=17, lump=0.8)
    for side in (1, -1):
        k.belt(H, [(side * 15.4, -2.8), (side * 24, -2.6), (side * 31.0, -3.4)], 2.2, c * 0.9, 0.7, 0.3, "cloth")
    k.pouch(H, 31.4, -3.4, 3.4, 3.0, 1.2, c * 0.85, 0.9, r=0.9)


@thing("respirator", on="head")
def respirator(k):
    """A builder's, for dust. It's something."""
    k.pouch(H, 0, -6.0, 10.5, 9.5, 2.6, dye("44494c"), 0.2, r=2.4, puff=1.2, sag=0, taper=0.35, band="rubber", soft=0)
    k.pouch(H, 0, -6.8, 3.6, 3.6, 0.9, PLASTIC, 3.7, r=1.2, puff=0.2, sag=0, band="hard", soft=0)
    for side in (1, -1):
        a = H.at(side * 6.4, -7.0, 1.6)
        d = H.at(side * 7.6, -7.4, 5.0) - a
        d /= np.linalg.norm(d)
        k.tube([a, a + d * 1.4], 2.2, PLASTIC, "hard", 12)
        k.tube([a + d * 1.4, a + d * 3.4], 3.7, dye("8a4a72"), "hard", 16)
        k.tube([a + d * 3.4, a + d * 3.7], 3.0, dye("b8b2ac"), "mesh", 16)
        k.belt(H, [(side * 5, -5.2), (side * 15, -4.0), (side * 31.2, -4.4)], 1.4, BLACK * 1.2, 0.5)
        k.belt(H, [(side * 5, -4.6), (side * 14, 3.0), (side * 31.2, 5.0)], 1.4, BLACK * 1.2, 0.5)


@thing("gasmask", on="head")
def gas_mask(k):
    """Grey rubber, two round windows and a tin on the front."""
    c = dye("3d4240")
    k.sheet(H, [(-12.5, -5, 5), (-10, -9, 9), (-4, -12.5, 12.5), (2, -12.5, 12.5), (6.5, -9.5, 9.5)], c, 1.0, 0.4, "rubber", nu=17, lump=0.6, edge=c * 0.8)
    for side in (1, -1):
        a = H.at(side * 4.0, -0.3, 0.9)
        d = H.at(side * 3.4, -0.6, 4.0) - a
        d /= np.linalg.norm(d)
        k.tube([a, a + d * 1.5], 3.05, STEEL * 0.8, "steel", 18)
        k.tube([a + d * 1.5, a + d * 1.62], 2.5, dye("11181a"), "hard", 18)
        for x, y in ((4.5, 7.0), (-0.5, -0.5), (-7.5, -5.5)):
            k.belt(H, [(side * 10.5, x), (side * 20, (x + y) / 2), (side * 31.2, y)], 1.5, BLACK * 1.2, 0.7)
    a, d = H.at(0, -7.2, 1.2), np.array([-0.45, 0.89, 0.0])
    k.tube([a, a + d * 2.0], 3.1, PLASTIC, "hard", 14)
    k.tube([a + d * 2.0, a + d * 2.3, a + d * 7.2, a + d * 7.5], [4.6, 4.9, 4.9, 4.5], dye("525a45"), "steel", 20)
    k.tube([a + d * 4.4, a + d * 4.8], 5.05, dye("3f4636"), "steel", 20)


@thing("faceguard", on="head")
def face_guard(k):
    """Painted steel mesh from cheek to cheek. Somebody's drawn teeth on it."""
    c = dye("50564a")
    k.sheet(H, [(-11.5, -4.5, 4.5), (-9, -9.5, 9.5), (-4, -12.5, 12.5), (-1.8, -12.5, 12.5)], c, 0.7, 0.8, "steel", nu=15, lump=0.8, edge=BLACK)
    for i in range(9):
        s = (i - 4) * 1.55
        k.pouch(H, s, -6.2 + 0.05 * s * s, 1.25, 2.6, 0.12, dye("d6d2c2"), 1.95 + 0.5 * math.cos(s / 6), r=0.3, puff=0, sag=0, band="tape", soft=0)
    for side in (1, -1):
        k.belt(H, [(side * 12, -3), (side * 20, -2), (side * 31.2, -2)], 2.0, BLACK * 1.2, 0.7)
        k.belt(H, [(side * 12, -2.4), (side * 17, 4), (side * 31.2, 6.5)], 1.6, BLACK * 1.2, 0.7)
        for x in (-7.8, -4.0):
            k.pouch(H, side * 9.6, x, 2.4, 0.6, 0.2, BLACK * 0.6, 1.6, r=0.1, puff=0, sag=0, band="hard", soft=0)


def glasses(k, frame, lens, w, h, gap, off=1.3, x=-0.4, wrap=0.0, r=1.0, one=False):
    if one:
        k.pouch(H, 0, x, w * 2 + gap, h, 0.9, lens, off, r=r, puff=0.15, sag=0, band="hard", soft=0)
        k.belt(H, [(s, x + h / 2) for s in np.linspace(-w - gap / 2, w + gap / 2, 9)], 0.7, frame, off + 0.65, 0.35, "hard")
    for side in (1, -1):
        s = side * (gap / 2 + w / 2)
        if not one:
            k.pouch(H, s, x, w + 0.6, h + 0.6, 0.55, frame, off, r=r, puff=0, sag=0, band="hard", soft=0)
            k.pouch(H, s, x, w, h, 0.72, lens, off, r=r, puff=0.1, sag=0, band="hard", soft=0)
        k.belt(H, [(side * (gap / 2 + w), x + h * 0.3), (side * 11, x + h * 0.3), (side * 15.6, 0.2), (side * 18.4, -1.6)], 0.7, frame, [off, 0.8, 0.45, 0.4], 0.4, "hard")
    if not one:
        k.belt(H, [(-gap / 2 - 0.2, x + 0.5), (0, x + 0.8), (gap / 2 + 0.2, x + 0.5)], 0.6, frame, off + 0.1, 0.45, "hard")


@thing("sunglasses", on="head")
def sunglasses(k):
    glasses(k, dye("1d1d1e"), dye("0f1113"), 5.0, 3.9, 1.5)


@thing("shootingglasses", on="head")
def shooting_glasses(k):
    glasses(k, dye("26282a"), dye("b07a1e"), 6.0, 4.4, 0.6, one=True, r=1.4)


@thing("ballisticgoggles", on="head")
def ballistic_goggles(k):
    """Padded, sealed and strapped on."""
    c = dye("6d5f45")
    k.pouch(H, 0, -0.2, 17.0, 7.4, 2.0, c, 0.3, r=2.2, puff=0.2, sag=0, band="rubber", soft=0)
    k.pouch(H, 0, -0.1, 14.6, 5.4, 2.5, dye("1a2226"), 0.3, r=1.8, puff=0.25, sag=0, band="hard", soft=0)
    k.belt(H, [(s, 0.3 + 1.6 * math.sin((s - 8) / 46.8 * math.pi)) for s in np.linspace(8, 54.8, 30)], 3.0, BLACK * 1.2, 0.8, 0.3)


@thing("weldgoggles", on="head")
def weld_goggles(k):
    """Two dark windows and a bit of elastic."""
    for side in (1, -1):
        a = H.at(side * 3.8, -0.4, 0.4)
        d = H.at(side * 3.9, -0.5, 3.4) - a
        d /= np.linalg.norm(d)
        k.tube([a, a + d * 1.9], 3.0, dye("5b3a22"), "tape", 14)
        k.tube([a + d * 1.9, a + d * 2.9], 2.85, PLAIN * 0.8, "brass", 18)
        k.tube([a + d * 2.9, a + d * 2.98], 2.35, dye("10190f"), "hard", 18)
    k.belt(H, [(-1.2, -0.2), (0, 0), (1.2, -0.2)], 1.0, dye("5b3a22"), 1.4, 0.4, "tape")
    k.belt(H, [(s, 0.2 + 1.4 * math.sin((s - 6.5) / 49.8 * math.pi)) for s in np.linspace(6.5, 56.3, 30)], 2.0, dye("3a3a38"), 0.7, 0.3)


@thing("nightgoggles", on="head")
def night_goggles(k):
    """Two tubes on an arm off a plate on your forehead, swung down in front of your eyes."""
    k.pouch(H, 0, 4.3, 4.8, 3.8, 1.1, BLACK * 1.3, 0.35, r=0.9, puff=0.1, sag=0, band="hard", soft=0)
    k.belt(H, [(s, 3.9 - 2.4 * math.sin((s - 2.5) / 57.8 * math.pi)) for s in np.linspace(2.5, 60.3, 34)], 2.2, BLACK * 1.2, 0.45, 0.3)
    tops = []
    for side in (1, -1):
        a = H.at(side * 3.4, -0.4, 2.2)
        d = H.at(side * 3.4, -0.6, 5.2) - a
        d /= np.linalg.norm(d)
        k.tube([a, a + d * 1.5], 1.75, BLACK * 0.9, "rubber", 18)
        k.tube([a + d * 1.4, a + d * 4.4], 1.5, dye("3b3f33"), "hard", 20)
        k.tube([a + d * 4.3, a + d * 6.6], 1.95, dye("34382d"), "hard", 22)
        k.tube([a + d * 6.5, a + d * 7.1], 2.05, BLACK * 0.8, "rubber", 22)
        k.tube([a + d * 7.05, a + d * 7.13], 1.6, dye("16301f"), "hard", 20)
        # What it hangs from.
        up = H.at(side * 3.4, 2.2, 2.2) - H.at(side * 3.4, -0.4, 2.2)
        up = up - d * np.dot(up, d)
        up /= np.linalg.norm(up)
        foot = a + d * 2.9
        k.tube([foot + up * 1.1, foot + up * 2.7], 0.75, PLASTIC * 1.1, "hard", 12)
        tops.append(foot + up * 2.4)
    # The bridge they hang from, and the arm from that to the plate.
    mid = (tops[0] + tops[1]) * 0.5
    k.tube([tops[0], mid, tops[1]], 0.7, PLASTIC * 1.2, "hard", 12)
    top = H.at(0, 4.3, 1.4)
    k.tube([top, top + (H.at(0, 4.3, 4.2) - top) * 0.8, mid], 0.62, PLASTIC * 1.25, "hard", 12)


def shade(v, n, t):
    """How much of the sky each corner sees past the rest of it."""
    from mathutils.bvhtree import BVHTree
    from mathutils import Vector
    tree = BVHTree.FromPolygons(v.tolist(), t.tolist())
    r = np.random.default_rng(3)
    d = r.normal(size=(28, 3))
    d /= np.linalg.norm(d, axis=1, keepdims=True)
    key, back = np.unique(np.round(np.c_[v, n], 2), axis=0, return_inverse=True)
    out = np.empty(len(key))
    for i, q in enumerate(key):
        o, m = q[:3] + q[3:] * 0.12, q[3:]
        w = m + d * 0.98
        w /= np.linalg.norm(w, axis=1, keepdims=True)
        out[i] = sum(tree.ray_cast(Vector(o), Vector(a), 7.0)[0] is None for a in w) / len(w)
    return (0.30 + 0.70 * out[back.ravel()] ** 0.8)[:, None]


def make(names):
    out = {}
    for i, name in enumerate(names):
        f, print_, on = THINGS[name]
        k = Sewing(100 + sorted(THINGS).index(name))
        f(k)
        v, n, uv, c, t = k.done()
        out[name] = (v, n, uv, np.clip(c * shade(v, n, t), 0, 1.6), t, print_, on)
        print("GEAR", name, len(v), "corners", len(t), "triangles", "from", np.round(v.min(0), 1), "to", np.round(v.max(0), 1), flush=True)
    return out


def write(made, sheets, path):
    """One file: a mesh for each, a material for each print, and one set of bumps between them."""
    blob, views, accs = bytearray(), [], []

    def view(b, target=None):
        blob.extend(b"\0" * (-len(blob) % 4))
        views.append({"buffer": 0, "byteOffset": len(blob), "byteLength": len(b), **({"target": target} if target else {})})
        blob.extend(b)
        return len(views) - 1

    def acc(a, kind, comp, target=34962, **k):
        accs.append({"bufferView": view(a.tobytes(), target), "componentType": comp, "count": len(a), "type": kind, **k})
        return len(accs) - 1

    meshes, prints = [], sorted({m[5] for m in made.values()}, key=PRINTS.index)
    for name, (v, n, uv, c, t, print_, _) in made.items():
        # (Colours over 1 don't fit in a byte: these are halves.)
        rgba = np.c_[c, np.ones(len(c))].astype("<f4")
        v = v.astype("<f4")
        at = {"POSITION": acc(v, "VEC3", 5126, min=v.min(0).tolist(), max=v.max(0).tolist()), "NORMAL": acc(n.astype("<f4"), "VEC3", 5126), "TEXCOORD_0": acc(uv.astype("<f4"), "VEC2", 5126), "TANGENT": acc(tangents(v, n, uv, t).astype("<f4"), "VEC4", 5126), "COLOR_0": acc(rgba, "VEC4", 5126)}
        meshes.append({"name": name, "primitives": [{"attributes": at, "indices": acc(t.astype("<u4").ravel(), "SCALAR", 5125, 34963), "material": prints.index(print_)}]})
    images = [{"mimeType": "image/png", "name": n, "bufferView": view(open(f"{sheets}/gear_{n}.png", "rb").read())} for n in ["normal", "rough"] + prints]
    mats = [{"name": "gear_" + p, "doubleSided": True, "normalTexture": {"index": 0}, "pbrMetallicRoughness": {"baseColorTexture": {"index": 2 + i}, "metallicRoughnessTexture": {"index": 1}}} for i, p in enumerate(prints)]
    j = {"asset": {"version": "2.0", "generator": "tools/make_gear.py"}, "scene": 0, "scenes": [{"nodes": list(range(len(meshes)))}], "nodes": [{"mesh": i, "name": m["name"]} for i, m in enumerate(meshes)],
         "meshes": meshes, "materials": mats, "images": images, "samplers": [{"magFilter": 9729, "minFilter": 9987, "wrapS": 10497, "wrapT": 10497}], "textures": [{"source": i, "sampler": 0} for i in range(len(images))],
         "accessors": accs, "bufferViews": views, "buffers": [{"byteLength": len(blob) + (-len(blob) % 4)}]}
    text = json.dumps(j, separators=(",", ":")).encode()
    text += b" " * (-len(text) % 4)
    blob.extend(b"\0" * (-len(blob) % 4))
    with open(path, "wb") as f:
        f.write(struct.pack("<4sII", b"glTF", 2, 28 + len(text) + len(blob)) + struct.pack("<I4s", len(text), b"JSON") + text + struct.pack("<I4s", len(blob), b"BIN\0") + blob)


def tangents(v, n, uv, t):
    a, b, c = v[t[:, 0]].astype(float), v[t[:, 1]].astype(float), v[t[:, 2]].astype(float)
    d1, d2, e1, e2 = b - a, c - a, uv[t[:, 1]] - uv[t[:, 0]], uv[t[:, 2]] - uv[t[:, 0]]
    r = e1[:, 0] * e2[:, 1] - e2[:, 0] * e1[:, 1]
    r = np.sign(r)[:, None] / np.maximum(np.abs(r), 1e-9)[:, None]
    s, w = (d1 * e2[:, 1:] - d2 * e1[:, 1:]) * r, (d2 * e1[:, :1] - d1 * e2[:, :1]) * r
    S, W = np.zeros_like(n), np.zeros_like(n)
    for k in range(3):
        np.add.at(S, t[:, k], s), np.add.at(W, t[:, k], w)
    S -= n * (n * S).sum(1, keepdims=True)
    size = np.linalg.norm(S, axis=1, keepdims=True)
    S = np.where(size > 1e-9, S / np.maximum(size, 1e-9), np.cross(n, [0.0, 0.0, 1.0]))
    hand = np.where((np.cross(n, S) * W).sum(1) < 0, -1.0, 1.0)
    return mend_tangents.mended(np.c_[S, hand], n)[0]


if __name__ == "__main__":
    argv = sys.argv[sys.argv.index("--") + 1:]
    arg = lambda a: argv[argv.index(a) + 1] if a in argv else None
    T, H = Torso(), Skull()
    names = [n for n in THINGS if not arg("--only") or n in arg("--only").split(",")]
    made = make(names)
    write(made, argv[0], argv[1])
    if arg("--look"):
        import gear_look
        gear_look.look(made, argv[0], arg("--look"))
    if arg("--icons"):
        import gear_look
        gear_look.icons(made, argv[0], arg("--icons"))
