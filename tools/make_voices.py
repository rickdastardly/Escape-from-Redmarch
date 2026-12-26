#!/usr/bin/env python3
"""Voice every spoken line in Escape from Redmarch, offline, in two passes.

Kokoro (Apache 2.0) decides who somebody is: a blend of its voices, pitched to suit, says a few of that
person's own lines. Pocket TTS (Kyutai, CC-BY-4.0 weights) then performs every line as that person,
hearing the whole thought at once, so stress, pace and breath come from what's being said. Each take is
listened back to, and one that drops, swaps or invents a word is thrown away and said again.

Lines come from two places:
  * assets/voices/lines.txt   id | voice | text   (narrator, camp chatter, radio, scav barks)
  * assets/tasks/*.ron        each task's `brief` (voiced by its giver) and `done` line

Writes assets/voices/<id>.ogg (Vorbis, mono, 24 kHz) and assets/voices/manifest.txt
(`id|seconds|text`), which the game embeds for subtitles and timing. Only changed lines are
re-voiced (the text is hashed into assets/voices/.cache).

Setup (once):  python3 -m venv /tmp/ttsenv && /tmp/ttsenv/bin/pip install kokoro-onnx sherpa-onnx soundfile
               model files from github.com/thewh1teagle/kokoro-onnx/releases (model-files-v1.0),
               sherpa-onnx-pocket-tts-2026-01-26 and sherpa-onnx-moonshine-base-en-int8 from
               github.com/k2-fsa/sherpa-onnx/releases (tts-models, asr-models), unpacked in --actor-dir
Run:           /tmp/ttsenv/bin/python -I tools/make_voices.py [--model-dir /tmp/tts] [--actor-dir /tmp/ptts] [--only a,b]

No noise, crackle or dither is ever added: radio voices are only band-limited.
"""
import hashlib, json, os, re, subprocess, sys, tempfile

ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")
VOICES = os.path.join(ROOT, "assets", "voices")
TASKS = os.path.join(ROOT, "assets", "tasks")

# Who sounds like what. Everybody's voice is their own: a blend of two or three of Kokoro's, so that no
# two people you meet are the same actor with a different hat on. speed < 1 is slower; `tone` is an
# ffmpeg filter chain that goes before the levels (no noise sources).
NEAR = "highpass=f=70,equalizer=f=220:t=q:w=1:g=1.5,equalizer=f=3400:t=q:w=1.2:g=2,acompressor=threshold=0.12:ratio=2.5:attack=8:release=140:makeup=1.4"
DEEP = "asetrate=24000*0.94,aresample=24000,atempo=1.0638,"
CAST = {
    "narrator": dict(voice="bm_george:0.7+bm_fable:0.3", speed=0.84, tone=DEEP + NEAR + ",aecho=0.8:0.5:60:0.12", level=-18),
    "mara": dict(voice="bf_emma:0.75+bf_alice:0.25", speed=0.93, tone=NEAR, level=-18),
    "kestrel": dict(voice="af_heart:0.8+af_nicole:0.2", speed=0.96, tone="highpass=f=320,lowpass=f=3300,acompressor=threshold=0.2:ratio=3", level=-19),
    "tobi": dict(voice="bm_lewis:0.7+am_puck:0.3", speed=0.92, tone=NEAR, level=-18),
    "drifter": dict(voice="am_michael:0.6+am_onyx:0.4", speed=0.93, tone=NEAR, level=-18),
    "varley": dict(voice="bm_daniel:0.6+bm_george:0.4", speed=0.86, tone="asetrate=24000*0.92,aresample=24000,atempo=1.04," + NEAR, level=-18),
    "magda": dict(voice="bf_isabella:0.6+af_sarah:0.4", speed=0.95, tone="asetrate=24000*0.96,aresample=24000," + NEAR, level=-18),
    "tallow": dict(voice="bm_fable:0.75+am_adam:0.25", speed=0.96, tone="asetrate=24000*0.96,aresample=24000," + NEAR, level=-18),
    "hester": dict(voice="bf_alice:0.65+af_kore:0.35", speed=0.91, tone=NEAR, level=-18),
    "quill": dict(voice="bm_lewis:0.5+am_echo:0.5", speed=1.05, tone=NEAR, level=-18),
    "lammas": dict(voice="bm_george:0.85+am_liam:0.15", speed=0.84, tone=NEAR, level=-18),
    "imre": dict(voice="am_eric:0.65+bm_fable:0.35", speed=0.90, tone=NEAR, level=-18),
    "sedge": dict(voice="bf_lily:0.7+bf_emma:0.3", speed=0.86, tone=NEAR, level=-18),
    "crispin": dict(voice="bm_daniel:0.55+bm_lewis:0.45", speed=1.04, tone=NEAR, level=-18),
    "strand": dict(voice="am_michael:0.45+am_fenrir:0.55", speed=0.90, tone="asetrate=24000*0.95,aresample=24000," + NEAR, level=-18),
    "dessa": dict(voice="bf_isabella:0.55+af_jessica:0.45", speed=1.0, tone="asetrate=24000*0.97,aresample=24000," + NEAR, level=-18),
    "isolde": dict(voice="bf_emma:0.5+bf_isabella:0.5", speed=0.88, tone="asetrate=24000*0.94,aresample=24000," + NEAR, level=-18),
    "barnaby": dict(voice="bm_lewis:0.6+bm_fable:0.4", speed=0.93, tone="asetrate=24000*0.95,aresample=24000," + NEAR, level=-18),
    "katya": dict(voice="af_bella:0.6+af_nova:0.4", speed=0.98, tone=NEAR, level=-18),
    "dez": dict(voice="am_puck:0.7+am_echo:0.3", speed=1.0, tone=NEAR, level=-18),
    "wynn": dict(voice="bm_george:0.55+bm_daniel:0.45", speed=0.92, tone="asetrate=24000*1.02,aresample=24000," + NEAR, level=-18),
    "tam": dict(voice="am_onyx:0.5+bm_fable:0.5", speed=0.86, tone="asetrate=24000*0.93,aresample=24000," + NEAR, level=-18),
    "rowan": dict(voice="af_nicole:0.35+bf_alice:0.65", speed=0.93, tone=NEAR, level=-18),
    "posy": dict(voice="bf_lily:0.45+af_heart:0.55", speed=1.0, tone="asetrate=24000*0.98,aresample=24000," + NEAR, level=-18),
    "stall_a": dict(voice="bf_isabella:0.6+bf_lily:0.4", speed=0.95, tone=NEAR, level=-18),
    "stall_b": dict(voice="bm_daniel:0.45+am_eric:0.55", speed=0.92, tone="asetrate=24000*0.96,aresample=24000," + NEAR, level=-18),
    "stall_c": dict(voice="bf_emma:0.4+af_nova:0.6", speed=1.0, tone=NEAR, level=-18),
    "stall_d": dict(voice="bm_lewis:0.55+am_michael:0.45", speed=0.95, tone=NEAR, level=-18),
    "sexton": dict(voice="bm_fable:0.6+am_onyx:0.4", speed=0.86, tone="asetrate=24000*0.86,aresample=24000,atempo=1.05," + NEAR, level=-16),
}

# The people who shoot at you: eight of them, each with a full set of lines.
FIGHTERS = {
    "a": ("am_fenrir:0.8+am_onyx:0.2", 0.93),
    "b": ("am_onyx:0.7+am_adam:0.3", 0.99),
    "c": ("bm_daniel:0.7+bm_lewis:0.3", 0.96),
    "d": ("bm_lewis:0.75+am_fenrir:0.25", 1.04),
    "e": ("am_eric:0.6+am_echo:0.4", 0.92),
    "f": ("am_liam:0.7+am_puck:0.3", 1.03),
    "g": ("bm_fable:0.6+bm_daniel:0.4", 0.90),
    "h": ("am_adam:0.65+am_michael:0.35", 0.95),
}
# A shout: pushed up and forward, squeezed hard, and coming back off the houses.
SHOUT = "asetrate=24000*{p},aresample=24000,highpass=f=190,equalizer=f=1100:t=q:w=0.9:g=3,equalizer=f=2900:t=q:w=0.8:g=7,acompressor=threshold=0.05:ratio=8:attack=2:release=70:makeup=4,asoftclip=type=tanh:threshold=0.75,aecho=0.9:0.4:95|210:0.16|0.09"
LOW = "asetrate=24000*{p},aresample=24000," + NEAR
for name, (blend, pitch) in FIGHTERS.items():
    CAST["shout_" + name] = dict(voice=blend, speed=1.16, tone=SHOUT.format(p=round(pitch * 1.06, 3)), level=-14, shout=True)
    CAST["talk_" + name] = dict(voice=blend, speed=0.98, tone=LOW.format(p=pitch), level=-19)


def barks():
    """The fighters' lines, from assets/voices/barks.txt: every kind has a pool of things to say, dealt
    round the eight so that each has their own. Ids are bark_<who>_<kind>_<n>."""
    kind, takes, pools = None, 0, {}
    for raw in open(os.path.join(VOICES, "barks.txt"), encoding="utf-8"):
        raw = raw.strip()
        if raw.startswith("["):
            kind, takes = raw.strip("[]").split()
            pools[kind] = (int(takes), [])
        elif raw and not raw.startswith("#"):
            pools[kind][1].append(raw)
    out = []
    for k, (kind, (takes, pool)) in enumerate(pools.items()):
        for w, who in enumerate(FIGHTERS):
            for n in range(takes):
                text = pool[(w * takes + n + k) % len(pool)]
                out.append((f"bark_{who}_{kind}_{n + 1}", ("talk_" if kind == "chat" else "shout_") + who, text))
    return out


# Task givers by name, mapped to the cast.
SPEAKER = {"corwin": "drifter"}


def lines():
    out = []
    with open(os.path.join(VOICES, "lines.txt"), encoding="utf-8") as f:
        for raw in f:
            raw = raw.strip()
            if not raw or raw.startswith("#"):
                continue
            id_, who, text = [p.strip() for p in raw.split("|", 2)]
            out.append((id_, who, text))
    out += barks()
    # Task briefings: `id: "mh_first_light"`, `giver: "mara"`, `brief: "..."`, `done: "..."`.
    if os.path.isdir(TASKS):
        for name in sorted(os.listdir(TASKS)):
            if not name.endswith(".ron"):
                continue
            src = open(os.path.join(TASKS, name), encoding="utf-8").read()
            for block in re.findall(r"\(\s*id:\s*\"[^\"]+\".*?\n\s*\),", src, re.S):
                tid = re.search(r"id:\s*\"([^\"]+)\"", block).group(1)
                giver = re.search(r"giver:\s*\"([^\"]+)\"", block).group(1)
                ti = re.search(r"turn_in:\s*\"([^\"]+)\"", block)
                who = {"brief": giver, "done": ti.group(1) if ti else giver}
                for key in ("brief", "done"):
                    m = re.search(key + r":\s*\"((?:[^\"\\]|\\.)*)\"", block)
                    if m and m.group(1).strip():
                        out.append((f"task_{tid}_{key}", SPEAKER.get(who[key], who[key]), m.group(1).replace('\\"', '"')))
    return out


def blend(k, voice):
    """'a:0.7+b:0.3' as one of Kokoro's styles."""
    parts = [p.split(":") for p in voice.split("+")]
    return sum(k.get_voice_style(n) * float(w) for n, w in parts)


def sentences(text):
    parts = re.findall(r"[^.!?]+[.!?]+[\"\u201d']?|[^.!?]+$", text)
    return [p.strip() for p in parts if re.search(r"\w", p)]


def thoughts(text):
    """A line cut where a speaker would stop for breath: a sentence or three at a time."""
    out = []
    for s in sentences(text):
        if out and len(out[-1]) + len(s) < 170:
            out[-1] += " " + s
        else:
            out.append(s)
    return out or [text]


def split_tone(tone):
    """A cast member's tone as (what makes the voice theirs, what the place and the levels do)."""
    m = re.match(r"((?:asetrate=[^,]+,aresample=\d+,)(?:atempo=[^,]+,)?)(.*)", tone)
    return (m.group(1).rstrip(","), m.group(2)) if m else ("", tone)


def spoken(text):
    """What a line comes to when it's only heard."""
    t = text.lower().replace("\u2019", "'").replace("'", "")
    ones = "zero one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen seventeen eighteen nineteen".split()
    tens = "twenty thirty forty fifty sixty seventy eighty ninety".split()

    def say(m):
        n = int(m.group())
        if n < 20:
            return ones[n]
        if n < 100:
            return tens[n // 10 - 2] + (" " + ones[n % 10] if n % 10 else "")
        if n % 100 == 0 and n < 1000:
            return ones[n // 100] + " hundred"
        return say(re.match(r"\d+", str(n // 100))) + " " + (say(re.match(r"\d+", str(n % 100))) if n % 100 else "")

    return re.sub(r"[^a-z]", "", re.sub(r"\d+", say, t))


class Actor:
    """Pocket TTS to say it, and Moonshine to hear whether it was said."""

    def __init__(self, folder, threads):
        import sherpa_onnx as so

        self.so = so
        d, m = os.path.join(folder, "sherpa-onnx-pocket-tts-2026-01-26") + "/", os.path.join(folder, "sherpa-onnx-moonshine-base-en-int8") + "/"
        pocket = so.OfflineTtsPocketModelConfig(lm_flow=d + "lm_flow.onnx", lm_main=d + "lm_main.onnx", encoder=d + "encoder.onnx", decoder=d + "decoder.onnx",
                                                text_conditioner=d + "text_conditioner.onnx", vocab_json=d + "vocab.json", token_scores_json=d + "token_scores.json")
        self.tts = so.OfflineTts(so.OfflineTtsConfig(model=so.OfflineTtsModelConfig(pocket=pocket, num_threads=threads)))
        self.ear = so.OfflineRecognizer.from_moonshine(preprocessor=m + "preprocess.onnx", encoder=m + "encode.int8.onnx", uncached_decoder=m + "uncached_decode.int8.onnx",
                                                       cached_decoder=m + "cached_decode.int8.onnx", tokens=m + "tokens.txt", num_threads=threads)

    def take(self, text, who, seed, heat):
        import numpy as np

        g = self.so.GenerationConfig()
        g.reference_audio, g.reference_sample_rate = who
        g.num_steps = 5
        g.extra = {"temperature": str(heat), "seed": str(seed)}
        o = self.tts.generate(text, g)
        return np.array(o.samples, np.float32), o.sample_rate

    def heard(self, a, sr):
        s = self.ear.create_stream()
        s.accept_waveform(sr, a)
        self.ear.decode_stream(s)
        return s.result.text


def liveliness(a, sr):
    """How far the pitch travels, in semitones: under 1.5 is someone reading a list."""
    import numpy as np

    w, h, f = int(sr * 0.04), int(sr * 0.015), []
    for i in range(0, len(a) - w, h):
        x = a[i:i + w]
        if np.sqrt((x * x).mean()) < 0.02:
            continue
        x = (x - x.mean()) * np.hanning(w)
        c = np.fft.irfft(np.abs(np.fft.rfft(x, 2 * w)) ** 2)[:w]
        lo, hi = int(sr / 400), int(sr / 60)
        k = lo + int(np.argmax(c[lo:hi]))
        if c[k] > 0.45 * c[0]:
            f.append(sr / k)
    if len(f) < 8:
        return 0.0
    st = 12 * np.log2(np.array(f) / np.median(f))
    return float(np.std(st[np.abs(st) < 9]))


def trimmed(a, sr):
    import numpy as np

    loud = np.flatnonzero(np.abs(a) > 0.012 * max(float(np.abs(a).max()), 0.1) / 0.5)
    return a[max(0, loud[0] - int(sr * 0.03)):loud[-1] + int(sr * 0.10)] if len(loud) else a


def perform(actor, who, text, cast, picky):
    """The best of a few takes of each thought, with a breath between them. Also gives how closely the
    worst of them matched the script."""
    import difflib
    import numpy as np

    shout, out, worst = cast.get("shout"), [], 1.0
    bits = [text] if shout else thoughts(text)
    for i, bit in enumerate(bits):
        want, best, good = spoken(bit), None, 0
        base = int(hashlib.sha1(f"{bit}{cast['voice']}".encode()).hexdigest()[:6], 16)
        # Short lines are cheap, and they're the ones heard most.
        enough = 2 if len(bit) < 90 else 1
        for n in range(6):
            a, sr = actor.take(bit, who, base + n, (0.95 if shout else 0.85) - 0.06 * n)
            if not len(a):
                continue
            a = trimmed(a, sr)
            near = difflib.SequenceMatcher(None, want, spoken(actor.heard(a, sr)), autojunk=False).ratio()
            pace = len(want) / (len(a) / sr)
            odd = max(0.0, 6.0 - pace) * 0.08 + max(0.0, pace - (24.0 if shout else 19.5)) * 0.05
            score = min(near, 0.97) * 4 - odd + min(liveliness(a, sr), 3.5) * 0.10
            if best is None or score > best[0]:
                best = (score, near, a, sr)
            good += near > picky and odd < 0.1
            if good >= enough:
                break
        worst = min(worst, best[1])
        a, sr = best[2], best[3]
        # Everyone's as loud as everyone else before the room's put round them.
        out.append(a * (0.09 / max(float(np.sqrt((a * a).mean())), 1e-4)))
        if i + 1 < len(bits):
            dice = (base % 1000) / 1000 - 0.5
            out.append(np.zeros(int(sr * (0.36 + dice * 0.16) / cast["speed"]), np.float32))
    return np.concatenate(out).clip(-1, 1), sr, worst


def introduce(k, cast, texts, folder, name):
    """Ten seconds or so of someone being themselves, for the actor to take after."""
    import numpy as np
    import soundfile as sf

    style, out, n = blend(k, cast["voice"]), [], 0.0
    for t in sorted(texts, key=lambda t: (("?" in t) + ("!" in t) + ("," in t), len(t)), reverse=True):
        for p in sentences(t)[:3]:
            a, sr = k.create(p, voice=style, speed=min(max(cast["speed"], 0.6), 1.6), lang=cast.get("lang", "en-gb"))
            loud = np.flatnonzero(np.abs(a) > 0.008)
            if len(loud):
                out += [a[max(0, loud[0] - 400):loud[-1] + 900].astype(np.float32), np.zeros(int(sr * 0.22), np.float32)]
                n += len(out[-2]) / sr
        if n > 9:
            break
    raw, ref = os.path.join(folder, name + "_raw.wav"), os.path.join(folder, name + ".wav")
    sf.write(raw, np.concatenate(out), sr)
    shift = split_tone(cast["tone"])[0]
    subprocess.run(["ffmpeg", "-y", "-loglevel", "error", "-i", raw, "-af", (shift + "," if shift else "") + "loudnorm=I=-20:TP=-2", "-ar", "24000", "-ac", "1", ref], check=True)
    return sf.read(ref, dtype="float32")


def main():
    def arg(name, other):
        return sys.argv[sys.argv.index(name) + 1] if name in sys.argv else other

    model_dir, only = arg("--model-dir", "/tmp/tts"), [x for x in arg("--only", "").split(",") if x]
    from kokoro_onnx import Kokoro
    import soundfile as sf

    k = Kokoro(os.path.join(model_dir, "kokoro-v1.0.onnx"), os.path.join(model_dir, "voices-v1.0.bin"))
    cache_path = os.path.join(VOICES, ".cache")
    cache = json.load(open(cache_path)) if os.path.exists(cache_path) else {}
    manifest, people, actor = [], {}, None
    todo = lines()
    said = {}
    for _, who, text in todo:
        said.setdefault(who, []).append(text)
    refs = tempfile.mkdtemp(prefix="cast_")
    for n, (id_, who, text) in enumerate(todo):
        cast = CAST[who]
        key = hashlib.sha1(json.dumps([text, cast, "actor 1"]).encode()).hexdigest()
        ogg = os.path.join(VOICES, id_ + ".ogg")
        if only and not any(id_.startswith(o) for o in only):
            if id_ in cache:
                manifest.append(f"{id_}|{cache[id_]['dur']:.2f}|{text}")
            continue
        if cache.get(id_, {}).get("key") != key or not os.path.exists(ogg):
            actor = actor or Actor(arg("--actor-dir", "/tmp/ptts"), int(arg("--threads", "3")))
            if who not in people:
                people[who] = introduce(k, cast, said[who], refs, who)
            samples, sr, near = perform(actor, people[who], text, cast, 0.93)
            with tempfile.NamedTemporaryFile(suffix=".wav") as tmp:
                sf.write(tmp.name, samples, sr)
                subprocess.run(["ffmpeg", "-y", "-loglevel", "error", "-i", tmp.name, "-af", f"{split_tone(cast['tone'])[1]},loudnorm=I={cast['level']}:TP=-1.5,apad=pad_dur=0.15",
                                "-ac", "1", "-ar", "24000", "-c:a", "libvorbis", "-q:a", "4", ogg], check=True)
            dur = float(subprocess.run(["ffprobe", "-v", "error", "-show_entries", "format=duration", "-of", "csv=p=0", ogg],
                                       capture_output=True, text=True, check=True).stdout.strip())
            cache[id_] = {"key": key, "dur": dur}
            print(f"[{n + 1}/{len(todo)}] {id_} ({who}) {dur:.2f}s, {near:.2f}", flush=True)
            # So a run that's stopped carries on from here.
            json.dump(cache, open(cache_path, "w"), indent=0)
        manifest.append(f"{id_}|{cache[id_]['dur']:.2f}|{text}")
    if only:
        return
    # Drop voices for lines that no longer exist.
    keep = {i for i, _, _ in todo}
    for f in os.listdir(VOICES):
        if f.endswith(".ogg") and f[:-4] not in keep:
            os.remove(os.path.join(VOICES, f))
    cache = {i: v for i, v in cache.items() if i in keep}
    json.dump(cache, open(cache_path, "w"), indent=0)
    open(os.path.join(VOICES, "manifest.txt"), "w", encoding="utf-8").write("\n".join(manifest) + "\n")
    print(f"{len(manifest)} lines")


if __name__ == "__main__":
    main()
