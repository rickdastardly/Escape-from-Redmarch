#!/usr/bin/env python3
"""Voice every spoken line in Escape from Redmarch, offline, with voices taken from real people.

Everybody you meet takes after a recording of a real person who gave it for exactly this: the CSTR VCTK
corpus (CC BY 4.0) and the voice donations gathered by Kyutai (CC0). Chatterbox (Resemble AI, MIT) says
the lines as that person. Every take is listened back to by Moonshine (MIT), and marked for how natural
it sounds by UTMOS22 (MIT); one that drops a word or sounds like a machine is said again.

Lines come from:
  * assets/voices/lines.txt   id | voice | text   (narrator, camp chatter, trailer)
  * assets/voices/barks.txt   what the people who fight you shout and mutter
  * assets/tasks/*.ron        each task's `brief` (voiced by its giver) and `done` line

Writes assets/voices/<id>.ogg (Vorbis, mono, 24 kHz) and assets/voices/manifest.txt
(`id|seconds|text`), which the game embeds for subtitles and timing. Only changed lines are
re-voiced (the text is hashed into assets/voices/.cache), and a run that's stopped carries on.

Setup (once):  a Python 3.11 with chatterbox-tts sherpa-onnx soundfile librosa, and one folder with
                 chatterbox/   the model, huggingface.co/ResembleAI/chatterbox
                 vctk/ don/    `vctk` and `voice-donations` from huggingface.co/kyutai/tts-voices,
                               the *_enhanced.wav files
                 sherpa-onnx-moonshine-base-en-int8/   github.com/k2-fsa/sherpa-onnx/releases (asr-models)
                 SpeechMOS/ utmos.pt                   github.com/tarepan/SpeechMOS
Run:           python tools/make_voices.py --kit <folder> [--only a,b]

Takes about 5 GB of memory, and on four cores two minutes for each minute of speech.
No noise, crackle or dither is ever added: radio voices are only band-limited.
"""
import difflib, hashlib, json, os, re, subprocess, sys, tempfile

ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")
VOICES = os.path.join(ROOT, "assets", "voices")
TASKS = os.path.join(ROOT, "assets", "tasks")

# Who sounds like what. `ref` is the person they take after; `feel` how much they put into it (0.5 is
# someone talking, 1 someone shouting), `pause` the breath between two thoughts in seconds, `tone` an
# ffmpeg chain. The voices are left as they are: only a little rumble and unevenness is taken out.
NEAR = "highpass=f=65,acompressor=threshold=0.14:ratio=2:attack=12:release=180:makeup=1.2"
RADIO = "highpass=f=320,lowpass=f=3400,acompressor=threshold=0.2:ratio=3"


def person(ref, feel=0.6, pause=0.36, tone=NEAR, level=-18, **more):
    return dict(ref=ref, feel=feel, pause=pause, tone=tone, level=level, **more)


CAST = {
    "narrator": person("vctk/p245_023", 0.5, 0.55, NEAR + ",aecho=0.9:0.5:60:0.08"),
    "mara": person("vctk/p231_023"),
    "kestrel": person("vctk/p333_023", tone=RADIO, level=-19),
    "drifter": person("don/Allen", 0.65, 0.42),
    "varley": person("vctk/p252_023", 0.5, 0.45),
    "magda": person("vctk/p267_023"),
    "tallow": person("vctk/p281_023", 0.7),
    "hester": person("vctk/p265_023"),
    "quill": person("vctk/p302_023", 0.7, 0.28),
    "lammas": person("vctk/p274_023", 0.5, 0.5),
    "imre": person("don/thepolishdane"),
    "sedge": person("vctk/p288_023", 0.55, 0.45),
    "crispin": person("vctk/p226_023", 0.7, 0.3),
    "strand": person("vctk/p364_023"),
    "dessa": person("vctk/p238_023", 0.7, 0.3),
    "isolde": person("vctk/p276_023", 0.5, 0.45),
    "barnaby": person("vctk/p270_023"),
    "katya": person("don/3973"),
    "dez": person("vctk/p374_023", 0.7, 0.3),
    "wynn": person("vctk/p287_023"),
    "tam": person("vctk/p304_023", 0.5, 0.45),
    "rowan": person("vctk/p257_023"),
    "posy": person("vctk/p303_023", 0.75, 0.28),
    "stall_a": person("vctk/p244_023", 0.7),
    "stall_b": person("vctk/p271_023", 0.7),
    "stall_c": person("vctk/p283_023", 0.7),
    "stall_d": person("vctk/p286_023", 0.7),
    "sexton": person("vctk/p237_023", 0.8, 0.45, level=-16),
}

# The people who shoot at you: eight of them, each with a full set of lines.
FIGHTERS = {
    "a": "vctk/p256_023",
    "b": "vctk/p292_023",
    "c": "vctk/p278_023",
    "d": "vctk/p263_023",
    "e": "vctk/p243_023",
    "f": "vctk/p334_023",
    "g": "vctk/p284_023",
    "h": "vctk/p326_023",
}
# A shout carries across a street: less chest, more edge, and a little of it back off the houses.
SHOUT = "highpass=f=150,equalizer=f=2600:t=q:w=0.8:g=3.5,acompressor=threshold=0.09:ratio=4:attack=3:release=90:makeup=2,aecho=0.95:0.35:95|210:0.12|0.06"
for name, ref in FIGHTERS.items():
    CAST["shout_" + name] = person(ref, 1.0, tone=SHOUT, level=-14, shout=True)
    CAST["talk_" + name] = person(ref, 0.65, level=-19)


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


class Ear:
    """Hears what was said (Moonshine), and how much it sounds like a person (UTMOS22, 1 to 5)."""

    def __init__(self, kit, threads):
        import sherpa_onnx as so
        import torch

        m = os.path.join(kit, "sherpa-onnx-moonshine-base-en-int8") + "/"
        self.ear = so.OfflineRecognizer.from_moonshine(preprocessor=m + "preprocess.onnx", encoder=m + "encode.int8.onnx", uncached_decoder=m + "uncached_decode.int8.onnx",
                                                       cached_decoder=m + "cached_decode.int8.onnx", tokens=m + "tokens.txt", num_threads=threads)
        sys.path.insert(0, os.path.join(kit, "SpeechMOS"))
        from speechmos.utmos22.strong.model import UTMOS22Strong

        self.judge = UTMOS22Strong()
        self.judge.load_state_dict(torch.load(os.path.join(kit, "utmos.pt"), map_location="cpu", weights_only=True))
        self.judge.eval()

    def heard(self, a, sr):
        s = self.ear.create_stream()
        s.accept_waveform(sr, a)
        self.ear.decode_stream(s)
        return s.result.text

    def natural(self, a, sr):
        import librosa, numpy as np, torch

        a = librosa.resample(np.asarray(a, np.float32), orig_sr=sr, target_sr=16000)
        a = a / max(float(np.sqrt((a * a).mean())), 1e-5) * 0.06
        with torch.no_grad():
            return float(self.judge(torch.from_numpy(a)[None], 16000)[0])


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


class Company:
    """Chatterbox, saying many lines at once: on a processor that's ten times quicker than one by one."""

    def __init__(self, kit, threads):
        import torch
        from pathlib import Path
        from chatterbox.tts import ChatterboxTTS

        torch.set_num_threads(threads)
        self.kit, self.people = kit, {}
        self.model = m = ChatterboxTTS.from_local(Path(kit, "chatterbox"), "cpu")
        self.rate = m.sr
        m.t3.tfmr.config._attn_implementation = "sdpa"
        flow = m.s3gen.flow.decoder
        guess, paint = flow.estimator.forward, flow.forward

        def quick(*a, **k):
            with torch.autocast("cpu", dtype=torch.bfloat16):
                x = guess(*a, **k)
            return x.float()

        def six(*a, **k):
            k["n_timesteps"] = 6
            return paint(*a, **k)

        flow.estimator.forward, flow.forward = quick, six

    def meet(self, ref):
        """Learn a voice from its recording."""
        import librosa, numpy as np, soundfile as sf, torch

        if ref in self.people:
            return self.people[ref]
        a, sr = sf.read(os.path.join(self.kit, ref + "_enhanced.wav"), dtype="float32")
        a = a if a.ndim < 2 else a.mean(1)
        a = trimmed(librosa.resample(a, orig_sr=sr, target_sr=24000), 24000)[: 24000 * 12]
        with tempfile.NamedTemporaryFile(suffix=".wav") as f, torch.inference_mode():
            sf.write(f.name, a * (0.1 / np.sqrt((a * a).mean())), 24000)
            self.model.prepare_conditionals(f.name, exaggeration=0.5)
        c = self.people[ref] = self.model.conds
        # Four seconds is enough to colour the sound, and halves the work.
        n = min(100, c.gen["prompt_token"].shape[1])
        c.gen.update(prompt_token=c.gen["prompt_token"][:, :n], prompt_token_len=torch.tensor([n]), prompt_feat=c.gen["prompt_feat"][:, : 2 * n])
        return c

    def speak(self, jobs):
        """Speech tokens for each of [dict(ref, text, feel, heat, seed)]."""
        import torch
        import torch.nn.functional as F
        from transformers import DynamicCache
        from chatterbox.tts import punc_norm
        from chatterbox.models.t3.modules.cond_enc import T3Cond

        t3, steer, rows = self.model.t3, 0.35, []
        start, stop = t3.hp.start_speech_token, t3.hp.stop_speech_token
        with torch.inference_mode():
            for j in jobs:
                c = self.meet(j["ref"]).t3
                c = T3Cond(speaker_emb=c.speaker_emb, cond_prompt_speech_tokens=c.cond_prompt_speech_tokens, emotion_adv=j["feel"] * torch.ones(1, 1, 1))
                t = self.model.tokenizer.text_to_tokens(punc_norm(j["text"]))
                t = F.pad(F.pad(torch.cat([t, t]), (1, 0), value=t3.hp.start_text_token), (0, 1), value=t3.hp.stop_text_token).long()
                e, _ = t3.prepare_input_embeds(t3_cond=c, text_tokens=t, speech_tokens=start * torch.ones_like(t[:, :1]), cfg_weight=steer)
                b = t3.speech_emb(torch.tensor([[start]])) + t3.speech_pos_emb.get_fixed_embedding(0)
                rows.append(torch.cat([e, torch.cat([b, b])], 1))
            long = max(r.shape[1] for r in rows)
            x = torch.cat([F.pad(r, (0, 0, long - r.shape[1], 0)) for r in rows])
            mask = torch.cat([F.pad(torch.ones(2, r.shape[1]), (long - r.shape[1], 0)) for r in rows]).long()
            pos, past = (mask.cumsum(1) - 1).clamp(min=0), DynamicCache()
            live, out = list(range(len(jobs))), [[] for _ in jobs]
            dice = [torch.Generator().manual_seed(j["seed"]) for j in jobs]
            most = [int(40 + len(j["text"]) * 3.2) for j in jobs]
            for i in range(max(most) + 1):
                h = t3.tfmr(inputs_embeds=x, attention_mask=mask, position_ids=pos, past_key_values=past, use_cache=True).last_hidden_state[:, -1]
                odds, nxt, keep = t3.speech_head(h), [], []
                for k, q in enumerate(live):
                    l = odds[2 * k] + steer * (odds[2 * k] - odds[2 * k + 1])
                    u = torch.tensor(sorted(set(out[q] + [start])))
                    l[u] = torch.where(l[u] < 0, l[u] * 1.2, l[u] / 1.2)
                    p = torch.softmax(l / jobs[q]["heat"], 0)
                    w = int(torch.multinomial(torch.where(p < 0.05 * p.max(), 0, p), 1, generator=dice[q]))
                    if w != stop and i < most[q]:
                        out[q].append(w)
                        nxt.append(w)
                        keep.append(k)
                if not keep:
                    break
                if len(keep) < len(live):
                    ix = torch.tensor([r for k in keep for r in (2 * k, 2 * k + 1)])
                    past.batch_select_indices(ix)
                    mask, pos, live = mask[ix], pos[ix], [live[k] for k in keep]
                e = t3.speech_emb(torch.tensor(nxt))[:, None] + t3.speech_pos_emb.get_fixed_embedding(i + 1)
                x, pos = e.repeat_interleave(2, 0), pos[:, -1:] + 1
                mask = torch.cat([mask, torch.ones(len(mask), 1, dtype=torch.long)], 1)
        return out

    def sound(self, ref, tokens):
        import torch

        t = torch.tensor([t for t in tokens if t < 6561])
        if len(t) < 5:
            return None
        with torch.inference_mode():
            w, _ = self.model.s3gen.inference(speech_tokens=t, ref_dict=self.meet(ref).gen)
        # Chatterbox marks what it makes, inaudibly, as made by a machine. That's kept.
        return self.model.watermarker.apply_watermark(w.squeeze(0).numpy(), sample_rate=self.rate)


def seed(text, ref):
    return int(hashlib.sha1(f"{text}{ref}".encode()).hexdigest()[:6], 16)


def rehearse(company, ear, bits, done, at_once=12, rounds=5):
    """The best take of every (who, thought) in `bits`, put in `done`, as (score, words right, sound).
    Lines heard often get a few takes to choose from, long ones another only if the first was poor."""
    best, good = {}, {}
    for n in range(rounds):
        left = []
        for b in bits:
            who, text = b
            shout = CAST[who].get("shout")
            wanted = 3 if shout else 2 if len(text) < 60 else 1
            if good.get(b, 0) < wanted:
                left.append(b)
        if not left:
            break
        left.sort(key=lambda b: len(b[1]))
        for i in range(0, len(left), at_once):
            some = left[i:i + at_once]
            jobs = [dict(ref=CAST[w]["ref"], text=t, feel=CAST[w]["feel"], heat=0.8 - 0.05 * n, seed=seed(t, CAST[w]["ref"]) + n) for w, t in some]
            for b, tokens in zip(some, company.speak(jobs)):
                a = company.sound(CAST[b[0]]["ref"], tokens)
                if a is None:
                    continue
                a, sr, shout = trimmed(a, company.rate), company.rate, CAST[b[0]].get("shout")
                want = spoken(b[1])
                near = difflib.SequenceMatcher(None, want, spoken(ear.heard(a, sr)), autojunk=False).ratio()
                human, pace = ear.natural(a, sr), len(want) / (len(a) / sr)
                odd = max(0.0, 6.0 - pace) * 0.15 + max(0.0, pace - (24.0 if shout else 19.5)) * 0.1
                score = min(near, 0.96) * 5 + human * 0.8 - odd + min(liveliness(a, sr), 3.5) * (0.3 if shout else 0.15)
                if b not in best or score > best[b][0]:
                    best[b] = (score, near, human, a)
                good[b] = good.get(b, 0) + (near > (0.8 if shout else 0.92) and human > (3.2 if shout else 3.9) and odd < 0.15)
        print(f"  take {n + 1}: {len(left)} thoughts", flush=True)
    done.update(best)


def main():
    def arg(name, other):
        return sys.argv[sys.argv.index(name) + 1] if name in sys.argv else other

    import numpy as np
    import soundfile as sf

    kit, only = arg("--kit", "/tmp/voices"), [x for x in arg("--only", "").split(",") if x]
    threads = int(arg("--threads", "4"))
    cache_path = os.path.join(VOICES, ".cache")
    cache = json.load(open(cache_path)) if os.path.exists(cache_path) else {}
    todo, work = lines(), []

    def key(who, text):
        return hashlib.sha1(json.dumps([text, CAST[who], "company 1"]).encode()).hexdigest()

    for id_, who, text in todo:
        if only and not any(id_.startswith(o) for o in only):
            continue
        if cache.get(id_, {}).get("key") != key(who, text) or not os.path.exists(os.path.join(VOICES, id_ + ".ogg")):
            work.append((id_, who, text))
    if work:
        company, ear = Company(kit, threads), Ear(kit, threads)
    for i in range(0, len(work), 30):
        some, said = work[i:i + 30], {}
        cuts = {id_: [text] if CAST[who].get("shout") else thoughts(text) for id_, who, text in some}
        rehearse(company, ear, list(dict.fromkeys((who, t) for id_, who, _ in some for t in cuts[id_])), said)
        for id_, who, text in some:
            cast, out, sr = CAST[who], [], company.rate
            for t in cuts[id_]:
                if out:
                    dice = seed(t, who) % 1000 / 1000 - 0.5
                    out.append(np.zeros(int(sr * cast["pause"] * (1 + dice * 0.5)), np.float32))
                a = said[(who, t)][3]
                # Everyone's as loud as everyone else before the room's put round them.
                out.append(a * (0.09 / max(float(np.sqrt((a * a).mean())), 1e-4)))
            ogg = os.path.join(VOICES, id_ + ".ogg")
            with tempfile.NamedTemporaryFile(suffix=".wav") as tmp:
                sf.write(tmp.name, np.concatenate(out).clip(-1, 1), sr)
                subprocess.run(["ffmpeg", "-y", "-loglevel", "error", "-i", tmp.name, "-af", f"{cast['tone']},loudnorm=I={cast['level']}:TP=-1.5,apad=pad_dur=0.15",
                                "-ac", "1", "-ar", "24000", "-c:a", "libvorbis", "-q:a", "4", ogg], check=True)
            dur = float(subprocess.run(["ffprobe", "-v", "error", "-show_entries", "format=duration", "-of", "csv=p=0", ogg],
                                       capture_output=True, text=True, check=True).stdout.strip())
            cache[id_] = {"key": key(who, text), "dur": dur}
            worst = [min(said[(who, t)][k] for t in cuts[id_]) for k in (1, 2)]
            print(f"[{i + some.index((id_, who, text)) + 1}/{len(work)}] {id_} ({who}) {dur:.2f}s, words {worst[0]:.2f}, natural {worst[1]:.2f}", flush=True)
        # So a run that's stopped carries on from here.
        json.dump(cache, open(cache_path, "w"), indent=0)
    # Drop voices for lines that no longer exist.
    keep = {i for i, _, _ in todo}
    for f in os.listdir(VOICES):
        if f.endswith(".ogg") and f[:-4] not in keep:
            os.remove(os.path.join(VOICES, f))
    cache = {i: v for i, v in cache.items() if i in keep}
    json.dump(cache, open(cache_path, "w"), indent=0)
    path = os.path.join(VOICES, "manifest.txt")
    old = {l.split("|")[0]: l.split("|")[1] for l in open(path, encoding="utf-8") if "|" in l} if os.path.exists(path) else {}
    old.update({i: f"{v['dur']:.2f}" for i, v in cache.items()})
    manifest = [f"{id_}|{old[id_]}|{text}" for id_, _, text in todo if id_ in old]
    open(path, "w", encoding="utf-8").write("\n".join(manifest) + "\n")
    print(f"{len(manifest)} lines")


if __name__ == "__main__":
    main()
