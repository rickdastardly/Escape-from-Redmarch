"""Compose an original epic war cue for the Escape from Redmarch trailer.

90 BPM, D minor, ~58 s. Writes music.mid; render with fluidsynth + FluidR3_GM.
Layout (bars of 4/4, 2.667 s each):
  0-3   intro: drone, choir, braams, lone timpani
  4-7   strings ostinato + war drums
  8-9   build: snare roll, rising strings, cut on last beat
  10-17 full: horn/trombone theme, choir, 16th strings, heavy drums
  18-19 climax, half time
  20    final hit and ring out
"""
import mido

TPB = 480
BPM = 90
mid = mido.MidiFile(ticks_per_beat=TPB)
BAR = 4 * TPB

def track(name, ch, prog, vol=100, rev=70, pan=64):
    t = mido.MidiTrack(); mid.tracks.append(t)
    t.append(mido.MetaMessage('track_name', name=name))
    if ch != 9:
        t.append(mido.Message('program_change', channel=ch, program=prog))
    t.append(mido.Message('control_change', channel=ch, control=7, value=vol))
    t.append(mido.Message('control_change', channel=ch, control=91, value=rev))
    t.append(mido.Message('control_change', channel=ch, control=10, value=pan))
    return {'t': t, 'ch': ch, 'ev': []}

def note(tr, start, dur, pitch, vel):
    tr['ev'].append((int(start), 1, pitch, vel))
    tr['ev'].append((int(start + dur), 0, pitch, 0))

def cc(tr, start, ctl, val):
    tr['ev'].append((int(start), 2, ctl, val))

def flush(tr):
    ev = sorted(tr['ev'], key=lambda e: (e[0], e[1]))
    now = 0
    for t, kind, a, b in ev:
        d = t - now; now = t
        if kind == 2:
            tr['t'].append(mido.Message('control_change', channel=tr['ch'], control=a, value=b, time=d))
        elif kind == 1:
            tr['t'].append(mido.Message('note_on', channel=tr['ch'], note=a, velocity=b, time=d))
        else:
            tr['t'].append(mido.Message('note_off', channel=tr['ch'], note=a, velocity=0, time=d))

meta = mido.MidiTrack(); mid.tracks.insert(0, meta)
meta.append(mido.MetaMessage('set_tempo', tempo=mido.bpm2tempo(BPM)))

# D minor progression: i - VI - III - VII  (Dm, Bb, F, C), one chord per bar
PROG = [(50, 53, 57), (46, 50, 53), (53, 57, 60), (48, 52, 55)]  # roots around D3
ROOT = [38, 34, 41, 36]  # bass roots

strings_lo = track('Low strings', 0, 48, 112, 60, 50)    # String Ensemble 1
strings_os = track('Ostinato', 1, 48, 105, 45, 78)
choir = track('Choir', 2, 52, 92, 100, 64)               # Choir Aahs
horns = track('Horns', 3, 60, 108, 80, 56)               # French horn
bones = track('Trombones', 4, 57, 105, 70, 72)           # Trombone
tuba = track('Tuba', 5, 58, 112, 60, 60)                 # Tuba
timp = track('Timpani', 6, 47, 120, 70, 64)              # Timpani
hits = track('Orchestra hit', 7, 55, 88, 90, 64)         # Orchestra hit
cellos = track('Cellos', 8, 42, 110, 55, 40)             # Cello
drums = track('Drums', 9, 0, 120, 60, 64)                # GM percussion
taiko = track('Taiko', 10, 116, 122, 70, 64)             # Taiko drum
strem = track('Tremolo', 11, 44, 100, 80, 70)            # Tremolo strings

def b(bar, beat=0.0):
    return bar * BAR + beat * TPB

# ---------- intro, bars 0-3 ----------
for bar in range(4):
    c = bar % 4
    note(strings_lo, b(bar), BAR, ROOT[0] - 12 + 12, 70 + bar * 8)
    note(strings_lo, b(bar), BAR, ROOT[0] + 7, 60 + bar * 8)
    note(cellos, b(bar), BAR, ROOT[0], 80)
    for p in PROG[0] if bar < 2 else PROG[1 if bar == 2 else 3]:
        note(choir, b(bar), BAR, p + 12, 55 + bar * 10)
    note(timp, b(bar), TPB, 38, 110)
    if bar == 3:
        for k in range(8):
            note(timp, b(bar, 2 + k * 0.25), TPB // 4, 38, 60 + k * 8)
# braams: low brass swells on bars 0 and 2
for bar, chord in ((0, (26, 38, 45, 50)), (2, (22, 34, 41, 46))):
    for p in chord:
        note(tuba if p < 36 else bones, b(bar), 2 * BAR - TPB, p + (12 if p < 30 else 0), 115)
    cc(bones, b(bar), 11, 40); cc(tuba, b(bar), 11, 40)
    for k in range(1, 16):
        cc(bones, b(bar) + k * TPB // 4, 11, min(127, 40 + k * 6))
        cc(tuba, b(bar) + k * TPB // 4, 11, min(127, 40 + k * 6))
    note(drums, b(bar), TPB, 49, 90)  # crash
    note(taiko, b(bar), TPB, 36, 127)

# ---------- ostinato, bars 4-9 ----------
OST = [0, 0, 3, 0, 2, 0, -2, 0]  # semitone offsets from chord root, 8ths
def ostinato(bar, chord_i, sixteenth=False, vel=90):
    root = PROG[chord_i][0]
    pat = OST
    step = 0.25 if sixteenth else 0.5
    n = int(4 / step)
    for k in range(n):
        p = root + pat[k % len(pat)] + (12 if sixteenth and k % 4 == 2 else 0)
        note(strings_os, b(bar, k * step), TPB * step * 0.6, p, vel - (0 if k % 4 == 0 else 15))

def war_drums(bar, heavy=False):
    # taiko pattern: 1 . . a 3 . 4 &
    for beat, v in ((0, 127), (1.75, 100), (2, 120), (3, 110), (3.5, 105)):
        note(taiko, b(bar, beat), TPB // 2, 36, v)
    for beat in (0, 2):
        note(drums, b(bar, beat), TPB // 2, 35, 120)  # bass drum
    for beat in (1, 3):
        note(drums, b(bar, beat), TPB // 2, 41, 110)  # low floor tom
        if heavy:
            note(drums, b(bar, beat), TPB // 2, 38, 115)  # snare
    if heavy:
        for k in range(8):
            note(drums, b(bar, k * 0.5), TPB // 4, 45 if k % 2 else 43, 80)
    note(timp, b(bar), TPB, ROOT[0] if True else 38, 115)

for bar in range(4, 10):
    ci = (bar - 4) % 4
    ostinato(bar, ci, sixteenth=(bar >= 6), vel=85 + (bar - 4) * 6)
    note(cellos, b(bar), BAR, ROOT[ci], 95)
    note(strings_lo, b(bar), BAR, ROOT[ci] + 12, 80)
    for p in PROG[ci]:
        note(choir, b(bar), BAR, p + 12, 70 + (bar - 4) * 6)
    if bar < 8:
        war_drums(bar, heavy=False)
# build bars 8-9: snare roll crescendo, rising tremolo, stop on bar 9 beat 4
for k in range(28):
    note(drums, b(8, k * 0.25), TPB // 4, 38, 50 + k * 2)
for k in range(24):
    note(drums, b(9, k * 0.125), TPB // 8, 38, 105 + min(22, k))
for k in range(8):
    note(strem, b(8, k), TPB, 62 + k, 80 + k * 5)
note(taiko, b(8), TPB, 36, 127); note(taiko, b(9), TPB, 36, 127)
for beat in (0, 1, 2):
    note(timp, b(9, beat), TPB // 2, 38, 100 + beat * 10)

# ---------- full section, bars 10-17 ----------
THEME = [  # (bar offset, beat, length in beats, pitch) horn melody in D minor
    (0, 0, 3, 62), (0, 3, 1, 65), (1, 0, 2, 64), (1, 2, 2, 62),
    (2, 0, 3, 65), (2, 3, 1, 67), (3, 0, 4, 69),
    (4, 0, 3, 70), (4, 3, 1, 69), (5, 0, 2, 67), (5, 2, 2, 65),
    (6, 0, 3, 69), (6, 3, 1, 67), (7, 0, 2, 64), (7, 2, 2, 62),
]
for bar in range(10, 18):
    ci = (bar - 10) % 4
    ostinato(bar, ci, sixteenth=True, vel=110)
    note(cellos, b(bar), BAR, ROOT[ci], 110)
    note(tuba, b(bar), BAR, ROOT[ci], 105)
    note(strings_lo, b(bar), BAR, ROOT[ci] + 12, 100)
    for p in PROG[ci]:
        note(choir, b(bar), BAR, p + 12, 100)
        note(bones, b(bar), BAR - TPB // 2, p, 95)
    war_drums(bar, heavy=True)
    note(hits, b(bar), TPB, PROG[ci][0] + 12, 100)
    note(drums, b(bar), TPB, 49, 100)
for bo, beat, ln, p in THEME:
    note(horns, b(10 + bo, beat), ln * TPB * 0.95, p, 118)
    note(horns, b(10 + bo, beat), ln * TPB * 0.95, p - 12, 105)

# ---------- climax, bars 18-19: half time, big chords ----------
CLIMAX = [(46, 50, 53, 58), (48, 52, 55, 60)]
for i, bar in enumerate((18, 19)):
    for beat in (0, 2):
        for p in CLIMAX[i]:
            note(bones, b(bar, beat), TPB * 1.8, p, 120)
            note(horns, b(bar, beat), TPB * 1.8, p + 12, 120)
            note(choir, b(bar, beat), TPB * 1.9, p + 12, 115)
        note(taiko, b(bar, beat), TPB, 36, 127)
        note(drums, b(bar, beat), TPB, 35, 127)
        note(drums, b(bar, beat), TPB, 49, 115)
        note(hits, b(bar, beat), TPB, CLIMAX[i][0] + 12, 115)
        note(timp, b(bar, beat), TPB, 38, 127)
    ostinato(bar, 1 + 2 * i, sixteenth=True, vel=115)
    note(tuba, b(bar), BAR, CLIMAX[i][0] - 12, 115)
for k in range(8):
    note(drums, b(19, 3 + k * 0.125), TPB // 8, 38, 110 + k * 2)

# ---------- final hit, bar 20 ----------
for p in (38, 50, 53, 57, 62):
    note(bones, b(20), BAR * 1.5, p, 127)
    note(horns, b(20), BAR * 1.5, p + 12, 120)
    note(choir, b(20), BAR * 2, p + 12, 120)
    note(strings_lo, b(20), BAR * 2, p, 115)
note(tuba, b(20), BAR * 1.5, 26, 127)
note(taiko, b(20), TPB, 36, 127)
note(drums, b(20), TPB, 35, 127)
note(drums, b(20), TPB * 4, 49, 127)
note(drums, b(20), TPB * 4, 57, 120)
note(timp, b(20), TPB, 38, 127)
note(hits, b(20), TPB, 50, 120)
# a silent note to hold the file open for the reverb tail
note(cellos, b(22, 3), 10, 20, 1)

for tr in (strings_lo, strings_os, choir, horns, bones, tuba, timp, hits, cellos, drums, taiko, strem):
    flush(tr)
mid.save('music.mid')
print('bars:', 21, 'seconds per bar:', 4 * 60 / BPM)
