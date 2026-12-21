# Trailer, music and releases: handoff notes

This covers how the trailer was made and how a Windows release is published. `HANDOFF.md` covers the game itself.

## Trailer (`media/EscapeFromRedmarch-trailer.mp4`)

The trailer is 63 s, 1920x1080 at 30 fps, H.264/AAC with a 2.39:1 letterbox. Every shot is real game footage, filmed frame by frame with the game's trailer capture mode (`src/trailer.rs`).

### 1. Film footage

The capture mode steps game time at a fixed 24 fps and saves every frame as a PNG, so it works even when the renderer is very slow (a software renderer manages about 10 s a frame).

```sh
HOLDOUT_LITE=1 HOLDOUT_SKIP_MENU=1 HOLDOUT_DEV_KIT=1 \
HOLDOUT_TRAILER=street_push,rooftops HOLDOUT_TRAILER_OUT=footage \
  cargo run --release
# writes footage/<shot>/f_0001.png ... (1600x900), then quits
```

- The scripted shots are fp_ak_burst, scavs_firing, vss_ads, street_push, rooftops, forest_dawn, build_base, night_raid, aerial_flyover, scav_patrol, loot_shop and mara_camp. `all` films every shot.
- `HOLDOUT_TRAILER_PREVIEW=1` saves one frame per shot so you can check framing. In preview the terrain can come out black from too few warm-up frames, but real filming is fine.
- In the software renderer the game uses 12 to 13 GB of RAM. Film at most 3 shots per run, or it may run out of memory. On a real GPU you can film everything in one run.
- In camera shots (not first person), scavs only fire when the player stands nearby as a decoy. Shots with gunfire come with a list of the frames where shots are fired, so the gunfire sound can be synced.

### 2. Music (`media/redmarch-war-theme.mp3`, `trailer/redmarch-war-theme.mid`)

The music is an original orchestral cue at 90 BPM in D minor (a bar is 2.667 s). It has 4 intro bars, 4 ostinato bars, 2 build bars with a drop-out on the last beat, 8 full bars, 2 climax bars and a final hit. It's free to use anywhere because no third-party music is involved.

```sh
python3 trailer/compose.py          # writes music.mid
fluidsynth -ni -g 0.3 -r 48000 -R 1 -C 0 -F music_raw.wav /usr/share/sounds/sf2/FluidR3_GM.sf2 music.mid
python3 trailer/master.py           # sub booms, riser, hall reverb, compression -> music.wav
```

The FluidR3_GM soundfont is MIT licensed (Debian/Ubuntu package `fluid-soundfont-gm`).

### 3. Edit and render

`trailer/trailer2.py` holds the edit. `CLIPS` lists (start, length, shot, first frame, speed, zoom in, zoom out), and the cuts land on the music's bars. `TEXTS` holds the title cards, and `BURSTS` holds the gunfire frames for each shot. Paths at the top point to the footage and font folders.

```sh
CUES=1 python3 trailer/trailer2.py         # gunshot times -> cues.json
python3 trailer/sfx_mix2.py                # music + synthesised gunfire -> trailer2_audio.wav
python3 trailer/trailer2.py | ffmpeg -f rawvideo -pix_fmt rgb24 -s 1920x1080 -r 30 -i - \
  -i trailer2_audio.wav -c:v libx264 -crf 20 -pix_fmt yuv420p -c:a aac -b:a 192k \
  -af loudnorm=I=-14:TP=-1 -movflags +faststart -shortest trailer.mp4
PREVIEW=2,12,30 python3 trailer/trailer2.py   # stills at those seconds, for checking
```

Python needs numpy, scipy, Pillow and mido. A shot with no footage yet renders as a grey card with its name, so you can rough-cut before filming is finished.

Style rules from the game's owner: no film grain, noise or dithering, and no old or grainy screenshots. Use only fresh footage.

## Windows release

1. Build the Windows exe (see README, "Building from source") and strip it with `x86_64-w64-mingw32-strip`.
2. Make a folder called `EscapeFromRedmarch/` holding `EscapeFromRedmarch.exe`, the `assets/` folder, `CREDITS.md`, `PATCH_NOTES.md`, `README.txt` and `licenses/Barlow-OFL.txt`. Zip it as `EscapeFromRedmarch-demo-windows.zip`.
3. The zip is about 300 MB, which is over GitHub's 100 MB file limit, so never commit it. Publish it as a **GitHub Release asset** (up to 2 GB a file) with a tag such as `demo-build-15`, and paste the build's patch notes into the release notes.
4. Add a new entry at the top of `PATCH_NOTES.md` for each build.

## Website

A separate static website (HTML/CSS/JS, with the trailer, gallery, controls, patch notes and download button) exists outside this repository. To point it at a new build, edit its `build.json`: name, date, size, SHA-256, and the release download URL.
