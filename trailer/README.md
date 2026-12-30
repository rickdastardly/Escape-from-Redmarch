# Making the trailer

What it should be (the idea, the beats, the script) is in the concept document. This folder is the
machinery: two data files say everything, and two programs do the work.

| File | What it is |
|---|---|
| `shots.ron` | Every shot: time of day, camera, who's in it, what happens on which frame |
| `timeline.json` | The edit: which shot is on screen when, the words, the voices, the music, the sounds |
| `cut.py` | Reads `timeline.json`, checks it, and renders the picture and the sound together |
| the game itself | Films `shots.ron` (`src/trailer.rs`) |
| `war-theme.flac`, `fonts/` | The music, written for this game, and the lettering |

Changing either data file never needs a compile.

There can be more than one edit. `TIMELINE=say10.json python3 trailer/cut.py …` cuts that one in place
of `timeline.json`. (Its song isn't in this folder: `say10.json` looks for it in `../song` beside
the project.)

In `shots.ron`, a scav with `fight: true` stands in the open and shoots, where the camera can see
him. With `free: true` in its place he fights as he would in the game: behind cover, leaning out,
coming round the side. `leash: Some(4.0)` keeps him within that many metres of where he was put (or,
with `free`, has him pick his cover from no further away than that), and
`chief: Some(0)` makes him one of the city chiefs, in all they wear.

`bags` stacks sandbags for them to fight over. In first person against `free` ones, the gun follows
whoever's showing, and only fires during `fire` while somebody is. `hold: [(LeanRight, 36, 56)]` holds
any of the game's keys between two saved frames, to step, lean, crouch and run.

You can be shown doing things, too: `goggles`, `glasses`, `swap`, `reload` and `jump` each take the saved
frame it happens on, `gym` puts you at a piece of training kit, `skills: true` opens the journal
and lets them climb, and `wires` strings tripwires. `build_fort` puts a fort up piece by piece; film
it on its own, since any shot in the same run with `base: true` stands a house in front of it.

## 1. Film

The game films itself, one PNG a frame at 24 a second, and quits when it's done. Time in the game
stands still while each frame is drawn, so a slow computer gives the same footage as a fast one.

```sh
HOLDOUT_TRAILER=hook_rounds,hook_payoff   # which shots, or "all"
HOLDOUT_TRAILER_OUT=footage               # where: footage/<shot>/f_0001.png …
HOLDOUT_SKIP_MENU=1 HOLDOUT_DEV_KIT=1     # straight in, with every gun
```

Set those and start the game from its own folder. In Windows PowerShell:

```powershell
cd C:\path\to\EscapeFromRedmarch
$env:HOLDOUT_TRAILER="hook_rounds,hook_payoff"; $env:HOLDOUT_TRAILER_OUT="footage"
$env:HOLDOUT_SKIP_MENU="1"; $env:HOLDOUT_DEV_KIT="1"; $env:HOLDOUT_TRAILER_PREVIEW="1"
.\EscapeFromRedmarch.exe
```

(Close that PowerShell window afterwards, or the game keeps filming whenever it's started from it.)

More switches:

- `HOLDOUT_TRAILER_PREVIEW=1`: one frame from the middle of each shot. Always do this first.
- `HOLDOUT_TRAILER_WIDE=1`: only the 1600×670 strip the trailer shows. Not for `loot_shop`, which
  needs the whole screen.
- `HOLDOUT_TRAILER_SHOTS=path`: another shots file.
- `name:40` in the list of shots stops that one after 40 frames.
- `HOLDOUT_TRAILER_FPS=6`: six pictures a second of game time in place of 24, to look a shot over quickly.
- `HOLDOUT_LITE=1`: for a computer with no graphics card. Leave it out on a gaming PC. Without a
  card, film no more than three shots a run: they pile up in memory.
  `HOLDOUT_ANISO=1 HOLDOUT_SHADOW_FAR=60 HOLDOUT_SHADOW_MAP=1024 HOLDOUT_FOG_STEPS=24` cuts the wait
  there from 40 seconds a frame to 15 on the high street, and looks the same under the overcast sky.
  Film from the source `assets`, not the packed ones: those draw half as fast without a card.

Beside the frames, `shots.txt` lists every noise and the frame it was made on (`31 player`,
`71 blast`, `78 mag_in`). `cut.py` puts the sounds there. Keep it with the frames.

To save room, a filmed shot can be kept as `footage/<shot>.mp4` with its list as
`footage/<shot>.txt`:

```sh
ffmpeg -framerate 24 -i footage/night_raid/f_%04d.png -c:v libx264 -crf 10 -pix_fmt yuv444p footage/night_raid.mp4
cp footage/night_raid/shots.txt footage/night_raid.txt
```

## 2. Cut

Needs Python 3 with `numpy` and `Pillow`, and `ffmpeg`.

```sh
python3 trailer/cut.py check               # what's missing, too short, or overruns
python3 trailer/cut.py still 12.5 41.3     # those moments as pictures
python3 trailer/cut.py render --quick draft.mp4
python3 trailer/cut.py render trailer.mp4
python3 trailer/cut.py captions            # captions.srt
```

`check` works before anything is filmed: it compares what the edit wants with what `shots.ron`
asks for. A shot that isn't filmed is a black card with its name on it.

### timeline.json

Times are seconds (`9.5`) or `"bar:beat"` from where the music starts (`"13:2"`), counted from 0.
At 90 beats a minute a beat is 0.667 s and a bar is 2.667 s. Beats can be split (`"4:0.3"`).

**`clips`**, in order. Each lasts until the next one begins.

- `at`, `shot`: when, and which.
- `until`: stop early, and leave black.
- `from`: the first frame used, from 1.
- `land`: `["blast", "13:0"]` picks `from` so that noise in `shots.txt` falls on that moment. If
  the shot has no such noise, `from` is used.
- `speed`: 0.5 is half speed. Below 1 the frames are blended, so it stays smooth.
- `zoom`: `[1.0, 1.04]`, from and to. `centre`: `[0.5, 0.8]`, what to zoom in on, across and down.
- `hit`: a white flash that dies away on the cut. `fade`: seconds up from black.
- `loud`: how loud this clip's own noises are. `gun`: a different entry in `cues` for its gunfire.

**`words`**: `at`, `until`, `text`; `big` puts it in the middle, `top` at the top.

**`voices`**: `until` is the latest it may still be talking, and `check` says if it overruns. `words`
is what the captions say. The music drops under each one by `music.under_voice`.

**`sounds`**: anything laid by hand. **`cues`**: which recording each noise in `shots.txt` plays; a
`*` takes a different one each time. `duck` is how far the music dips under it.

**`grade`**: contrast and colour for everything, and `lift` to brighten one shot
(`{"night_raid": 1.15}`). `punch` gives one hazy shot more contrast (`{"aerial_flyover": 1.25}`).

**`skip`**: frames to replace with the one before, per shot, for a one-frame flash such as a tracer
passing right by the camera (`{"scavs_firing": [14, 42, 62]}`, numbered as in `f_0014.png`).

## 3. Voices

Corwin's lines are `trailer_1` to `trailer_4` in `assets/voices/lines.txt`. Change the words there,
then run `tools/make_voices.py` (its first lines say how to set it up). It only records what changed.

## Rules

- Moving footage from the game only, and none of it older than build 26.
- No film grain, noise or dithering, filmed or added.
- Preview a shot before filming it, and look at `still`s before a full render.
- If a shot isn't ready, leave its black card. Don't fill the gap with another.
- A camera on a rail hides any tree within 3.5 m of its path by itself.
- Scavs won't shoot at the camera. Give the shot a `decoy` just out of frame and they'll shoot at that.
- Night is nearly black on camera. Use sundown (`time: 0.75`).
