"""What you say to yourself: assets/voices/yourself.txt in two voices, as `you_a_<line>.ogg` and
`you_b_<line>.ogg`, and their lines in the manifest.

    python3 tools/make_yourself.py <folder with the two models> [a|b] [lines...]

Said by Kyutai's Pocket TTS (CC-BY-4.0) through sherpa-onnx, after two of the game's own voices.
Each line is said a good few times. Moonshine listens, and the liveliest that says the right words is kept.
"""
import glob
import os
import re
import subprocess
import sys
import tempfile

import numpy as np
import sherpa_onnx as so
import soundfile as sf

HERE = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "assets", "voices")
KIT, WHO, ONLY = sys.argv[1], (sys.argv[2:] or ["a", "b"])[0], sys.argv[3:]
AFTER = os.environ["AFTER"].split() if "AFTER" in os.environ else {"a": ["bark_d_chat_3", "bark_d_chat_4", "bark_d_chat_1"], "b": ["market_a_1", "market_a_2", "market_a_3"]}[WHO]
CLOSE = "highpass=f=75,equalizer=f=220:t=q:w=1:g=1.5,acompressor=threshold=0.1:ratio=3:attack=6:release=140:makeup=1.6"
TAKES = 7
D = glob.glob(KIT + "/sherpa-onnx-pocket-tts*/")[0]
M = glob.glob(KIT + "/sherpa-onnx-moonshine*/")[0]
part = {k: D + f for k, f in dict(lm_flow="lm_flow.onnx", lm_main="lm_main.onnx", encoder="encoder.onnx", decoder="decoder.onnx", text_conditioner="text_conditioner.onnx", vocab_json="vocab.json", token_scores_json="token_scores.json").items()}
tts = so.OfflineTts(so.OfflineTtsConfig(model=so.OfflineTtsModelConfig(pocket=so.OfflineTtsPocketModelConfig(**part), num_threads=2)))
ear = so.OfflineRecognizer.from_moonshine(preprocessor=M + "preprocess.onnx", encoder=M + "encode.int8.onnx", uncached_decoder=M + "uncached_decode.int8.onnx", cached_decoder=M + "cached_decode.int8.onnx", tokens=M + "tokens.txt", num_threads=2)


def hear(a, sr):
    s = ear.create_stream()
    s.accept_waveform(sr, a)
    ear.decode_stream(s)
    return s.result.text


def plain(t):
    return re.sub(r"[^a-z ]", "", t.lower().replace("’", "'")).split()


def pitch(a, sr):
    w, h, out = int(sr * 0.04), int(sr * 0.01), []
    for i in range(0, len(a) - w, h):
        x = a[i : i + w]
        if np.sqrt((x * x).mean()) < 0.02:
            continue
        c = np.fft.irfft(np.abs(np.fft.rfft((x - x.mean()) * np.hanning(w), 2 * w)) ** 2)[:w]
        lo, hi = int(sr / 400), int(sr / 60)
        k = lo + int(np.argmax(c[lo:hi]))
        if c[k] > 0.45 * c[0]:
            out.append(sr / k)
    f = np.array(out)
    if len(f) < 6:
        return 0.0, 0.0
    st = 12 * np.log2(f / np.median(f))
    return float(np.std(st[np.abs(st) < 10])), float(np.median(f))


after, rate = [], 0
for n in AFTER:
    a, rate = sf.read(f"{HERE}/{n}.ogg", dtype="float32")
    after += [a if a.ndim == 1 else a.mean(1), np.zeros(int(rate * 0.15), np.float32)]
after = np.concatenate(after)
_, usual = pitch(after, rate)
for row in open(f"{HERE}/yourself.txt"):
    name, text = row.strip().split("|")
    if ONLY and name not in ONLY:
        continue
    best = None
    for seed in range(TAKES * 2):
        # Enough goes at it, if one of them came out word for word.
        if seed >= TAKES and best[1] >= 0.99:
            break
        g = so.GenerationConfig()
        g.reference_audio, g.reference_sample_rate, g.num_steps = after, rate, 6
        g.extra = {"temperature": str(0.65 + 0.05 * (seed % TAKES)), "seed": str(11 + seed)}
        o = tts.generate(text, g)
        a, sr = np.array(o.samples, np.float32), o.sample_rate
        loud = np.flatnonzero(np.abs(a) > 0.012 * np.abs(a).max())
        a = a[max(0, loud[0] - int(0.03 * sr)) : loud[-1] + int(0.16 * sr)]
        want, got = plain(text), plain(hear(a, sr))
        right = sum(w in got for w in want) / len(want) - 0.15 * max(0, len(got) - len(want))
        lively, f = pitch(a, sr)
        slow = len(a) / sr / (0.35 + 0.30 * len(want))
        score = right * 6 + min(lively, 4) * 0.5 - abs(np.log2((f or usual) / usual)) * 3 - max(0, slow - 1.4) * 2
        if best is None or score > best[0]:
            best = (score, right, a, sr, " ".join(got))
    out = f"{HERE}/you_{WHO}_{name}.ogg"
    with tempfile.NamedTemporaryFile(suffix=".wav") as t:
        sf.write(t.name, best[2], best[3])
        subprocess.run(["ffmpeg", "-y", "-loglevel", "error", "-i", t.name, "-af", f"{CLOSE},loudnorm=I=-20:TP=-1.5,afade=t=in:d=0.01,apad=pad_dur=0.1", "-ar", "24000", "-ac", "1", "-c:a", "libvorbis", "-q:a", "5", out], check=True)
    secs = sf.info(out).duration
    print(f"{name:12} {best[1]:.2f} {best[0]:.2f}  {text}  /  {best[4]}", flush=True)
    rows = [r for r in open(f"{HERE}/manifest.txt").read().splitlines() if r.split("|")[0] != f"you_{WHO}_{name}"]
    open(f"{HERE}/manifest.txt", "w").write("\n".join([*rows, f"you_{WHO}_{name}|{sf.info(out).duration:.2f}|{text}"]) + "\n")
