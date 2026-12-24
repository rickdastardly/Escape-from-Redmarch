#!/usr/bin/env python3
"""Voice every spoken line in Escape from Redmarch with Kokoro (Apache 2.0 weights, offline).

Lines come from two places:
  * assets/voices/lines.txt   id | voice | text   (narrator, camp chatter, radio, scav barks)
  * assets/tasks/*.ron        each task's `brief` (voiced by its giver) and `done` line

Writes assets/voices/<id>.ogg (Vorbis, mono, 24 kHz) and assets/voices/manifest.txt
(`id|seconds|text`), which the game embeds for subtitles and timing. Only changed lines are
re-voiced (the text is hashed into assets/voices/.cache).

Setup (once):  python3 -m venv /tmp/ttsenv && /tmp/ttsenv/bin/pip install kokoro-onnx soundfile
               model files from github.com/thewh1teagle/kokoro-onnx/releases (model-files-v1.0)
Run:           /tmp/ttsenv/bin/python -I tools/make_voices.py [--model-dir /tmp/tts]

No noise, crackle or dither is ever added: radio voices are only band-limited.
"""
import hashlib, json, os, re, subprocess, sys, tempfile

ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")
VOICES = os.path.join(ROOT, "assets", "voices")
TASKS = os.path.join(ROOT, "assets", "tasks")

# Who sounds like what. speed < 1 is slower; fx is an ffmpeg filter chain (no noise sources).
CAST = {
    "narrator": dict(voice="bm_george", speed=0.86, lang="en-gb", fx="asetrate=24000*0.94,aresample=24000,atempo=1.0638,aecho=0.8:0.5:60:0.12,loudnorm=I=-18:TP=-2"),
    "mara": dict(voice="bf_emma", speed=0.95, lang="en-gb", fx="loudnorm=I=-18:TP=-2"),
    "kestrel": dict(voice="af_heart", speed=0.97, lang="en-us", fx="highpass=f=320,lowpass=f=3300,acompressor=threshold=0.2:ratio=3,loudnorm=I=-19:TP=-2"),
    "tobi": dict(voice="bm_lewis", speed=0.92, lang="en-gb", fx="loudnorm=I=-18:TP=-2"),
    "drifter": dict(voice="am_michael", speed=0.95, lang="en-us", fx="loudnorm=I=-18:TP=-2"),
    "varley": dict(voice="bm_daniel", speed=0.86, lang="en-gb", fx="asetrate=24000*0.91,aresample=24000,atempo=1.05,loudnorm=I=-18:TP=-2"),
    "magda": dict(voice="bf_isabella", speed=0.95, lang="en-gb", fx="loudnorm=I=-18:TP=-2"),
    "tallow": dict(voice="bm_fable", speed=0.98, lang="en-gb", fx="asetrate=24000*0.96,aresample=24000,loudnorm=I=-18:TP=-2"),
    "hester": dict(voice="bf_alice", speed=0.93, lang="en-gb", fx="loudnorm=I=-18:TP=-2"),
    "quill": dict(voice="bm_lewis", speed=1.06, lang="en-gb", fx="loudnorm=I=-18:TP=-2"),
    "lammas": dict(voice="bm_george", speed=0.88, lang="en-gb", fx="loudnorm=I=-18:TP=-2"),
    "imre": dict(voice="am_eric", speed=0.94, lang="en-us", fx="loudnorm=I=-18:TP=-2"),
    "sedge": dict(voice="bf_lily", speed=0.88, lang="en-gb", fx="loudnorm=I=-18:TP=-2"),
    "crispin": dict(voice="bm_daniel", speed=1.08, lang="en-gb", fx="loudnorm=I=-18:TP=-2"),
    "strand": dict(voice="am_michael", speed=0.92, lang="en-us", fx="asetrate=24000*0.95,aresample=24000,loudnorm=I=-18:TP=-2"),
    "dessa": dict(voice="bf_isabella", speed=1.02, lang="en-gb", fx="asetrate=24000*0.97,aresample=24000,loudnorm=I=-18:TP=-2"),
    "isolde": dict(voice="bf_emma", speed=0.86, lang="en-gb", fx="asetrate=24000*0.94,aresample=24000,loudnorm=I=-18:TP=-2"),
    "barnaby": dict(voice="bm_lewis", speed=0.93, lang="en-gb", fx="asetrate=24000*0.95,aresample=24000,loudnorm=I=-18:TP=-2"),
    "katya": dict(voice="af_bella", speed=0.97, lang="en-us", fx="loudnorm=I=-18:TP=-2"),
    "dez": dict(voice="am_puck", speed=1.0, lang="en-us", fx="loudnorm=I=-18:TP=-2"),
    "scav1": dict(voice="am_fenrir", speed=1.08, lang="en-us", fx="asetrate=24000*0.93,aresample=24000,loudnorm=I=-16:TP=-1.5"),
    "scav2": dict(voice="am_onyx", speed=1.1, lang="en-us", fx="loudnorm=I=-16:TP=-1.5"),
    "sexton": dict(voice="bm_fable", speed=0.88, lang="en-gb", fx="asetrate=24000*0.86,aresample=24000,atempo=1.05,loudnorm=I=-16:TP=-1.5"),
    "scav3": dict(voice="bm_daniel", speed=1.1, lang="en-gb", fx="asetrate=24000*0.95,aresample=24000,loudnorm=I=-16:TP=-1.5"),
}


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


def main():
    model_dir = sys.argv[sys.argv.index("--model-dir") + 1] if "--model-dir" in sys.argv else "/tmp/tts"
    from kokoro_onnx import Kokoro
    import soundfile as sf

    k = Kokoro(os.path.join(model_dir, "kokoro-v1.0.onnx"), os.path.join(model_dir, "voices-v1.0.bin"))
    cache_path = os.path.join(VOICES, ".cache")
    cache = json.load(open(cache_path)) if os.path.exists(cache_path) else {}
    manifest = []
    todo = lines()
    for n, (id_, who, text) in enumerate(todo):
        cast = CAST[who]
        key = hashlib.sha1(json.dumps([text, cast]).encode()).hexdigest()
        ogg = os.path.join(VOICES, id_ + ".ogg")
        if cache.get(id_, {}).get("key") != key or not os.path.exists(ogg):
            samples, sr = k.create(text, voice=cast["voice"], speed=cast["speed"], lang=cast["lang"])
            with tempfile.NamedTemporaryFile(suffix=".wav") as tmp:
                sf.write(tmp.name, samples, sr)
                subprocess.run(["ffmpeg", "-y", "-loglevel", "error", "-i", tmp.name, "-af", cast["fx"] + ",apad=pad_dur=0.15",
                                "-ac", "1", "-ar", "24000", "-c:a", "libvorbis", "-q:a", "4", ogg], check=True)
            dur = float(subprocess.run(["ffprobe", "-v", "error", "-show_entries", "format=duration", "-of", "csv=p=0", ogg],
                                       capture_output=True, text=True, check=True).stdout.strip())
            cache[id_] = {"key": key, "dur": dur}
            print(f"[{n + 1}/{len(todo)}] {id_} ({who}) {dur:.2f}s")
        manifest.append(f"{id_}|{cache[id_]['dur']:.2f}|{text}")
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
