# Trailer, music and releases: handoff notes

This covers how the trailer was made and how a Windows release is published. `HANDOFF.md` covers the game itself.

## Trailer

The trailer is cut from real game footage, filmed frame by frame by the game itself (`src/trailer.rs`). `trailer/README.md` has the whole recipe. In short:

1. `trailer/shots.ron` says what every shot is. The game films them with `HOLDOUT_TRAILER=<shots>` and quits.
2. `trailer/timeline.json` is the edit, and `python3 trailer/cut.py render trailer.mp4` renders picture and sound together. Gunfire is laid on the frames it was fired on.

`media/EscapeFromRedmarch-trailer.mp4` is the trailer for build 30 (68 s). Earlier ones are in the history.

Style rules from the game's owner: no film grain, noise or dithering, and no old or grainy shots. Use only fresh, moving footage.

### Music (`media/redmarch-war-theme.mp3`, `trailer/redmarch-war-theme.mid`)

The music is an original orchestral cue at 90 BPM in D minor (a bar is 2.667 s). It has 4 intro bars, 4 ostinato bars, 2 build bars with a drop-out on the last beat, 8 full bars, 2 climax bars and a final hit. It's free to use anywhere because no third-party music is involved.

```sh
python3 trailer/compose.py          # writes music.mid
fluidsynth -ni -g 0.3 -r 48000 -R 1 -C 0 -F music_raw.wav /usr/share/sounds/sf2/FluidR3_GM.sf2 music.mid
python3 trailer/master.py           # sub booms, riser, hall reverb, compression -> music.wav
```

The FluidR3_GM soundfont is MIT licensed (Debian/Ubuntu package `fluid-soundfont-gm`).

## Windows release

1. Build the exe **with ray tracing in it**: `cargo build --release --features rtx --target x86_64-pc-windows-gnu`. Strip it with `x86_64-w64-mingw32-strip` and call it `EscapeFromRedmarch.exe`. Give it a number in `src/menu.rs` (`BUILD`, and what's new in `NEWS`).
2. Gather the assets with `tools/pack_tree.sh <folder>` (it needs the built 4K textures: see `tools/tex_pipeline`; `tools/ktx_tight.py` makes those smaller without changing them). It leaves out what the game doesn't use and packs the rest for the graphics card.
3. Before anything ships, run it with `HOLDOUT_MEMREPORT=1` and keep "reserved" under 5 GB, so it runs well on a card with 8 GB.
4. Put `EscapeFromRedmarch.exe`, `assets/`, `CREDITS.md`, `PATCH_NOTES.md`, `README.txt` and `licenses/` in a folder called `EscapeFromRedmarch/`, and zip that as `EscapeFromRedmarch-Windows.zip`. GitHub takes files of up to 2 GiB on a release, and build 34 came within 20 MB of it, so weigh it first.
5. Build the setup program (`cd installer && cargo build --release --target x86_64-pc-windows-gnu`) as `EscapeFromRedmarch-Setup.exe`, and the launcher (`cd launcher`, the same command) as `Launcher.exe`. Zip that with `launcher/film/trailer.ivf` and `trailer.ogg` as `launcher/trailer.ivf` and `launcher/trailer.ogg`, and call it `EscapeFromRedmarch-Launcher.zip`. Run `tools/make_notes.py` first, so the launcher has this build's patch notes in it.
6. Make a GitHub release with a tag such as `demo-build-31`, paste in that build's patch notes, and tick "Set as a pre-release" until its files are there, so nobody is sent to an empty release. Untick it once they are. The setup program fetches the launcher from whichever release is latest, and the launcher fetches the game from there, so that release needs **all four files under exactly those names**, `SHA256.txt` among them, and `launcher.txt` beside them, which is a copy of `launcher/edition.txt`.
7. Attach the files, either by hand (edit the release and drop them in) or by pushing them: `.github/workflows/release.yml` does it when a branch called `release-files` is pushed. That branch has no history in common with `main` and holds `release.txt` (the release's tag), `SHA256.txt`, `EscapeFromRedmarch-Setup.exe`, `EscapeFromRedmarch-Launcher.zip`, `launcher.txt`, the zip in pieces of under 50 MB (`split -b 48M -d -a 3 EscapeFromRedmarch-Windows.zip pieces/EscapeFromRedmarch-Windows.zip.`), and a copy of the workflow. Delete the branch once the release has its files, so nobody clones 1.7 GB they don't need. Never commit the zip to `main`. The same workflow then adds the Mac and Linux downloads, from the last builds that `mac.yml` and `linux.yml` made and played, so let those finish first.

   For a new launcher and nothing else, put `launcher/edition.txt` up by one, build it, and push `release-files` with the tag of the release that's already out, the new setup program and launcher, `launcher.txt` and `SHA256.txt` (keeping the game's own line in it), and no pieces. Launchers see the higher number, fetch about 14 MB and start again; nobody downloads the game.

## Website

A separate static website (HTML/CSS/JS, with the trailer, gallery, controls, patch notes and download button) exists outside this repository. To point it at a new build, edit its `build.json`: name, date, size, SHA-256, and the release download URL.
