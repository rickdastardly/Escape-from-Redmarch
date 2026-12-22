# Escape from Redmarch

*2063. Thirty-two years after the war began in the borderland of Redmarch.*

A first-person survival game about scavenging, base building and combat, written in Rust with the Bevy engine. You come up out of a shelter in the Hollow Pines with a pistol, a hatchet and a pickaxe. You search Market Row for supplies, build somewhere to hold, take on tasks from the survivors and fight the scavs who run the streets.

**Status:** early development. The first territory (the Hollow Pines and Market Row) is playable.

![Trailer still](media/trailer_still.jpg)

## Trailer

[`media/EscapeFromRedmarch-trailer.mp4`](media/EscapeFromRedmarch-trailer.mp4) is 63 seconds, 1080p, and everything in it is captured in game. The music is an original score written for the game.

## Download and play (Windows)

1. Download **`EscapeFromRedmarch-Windows.zip`** from the [latest release](../../releases/latest). It is the complete game in one file.
2. Unzip it anywhere and run `EscapeFromRedmarch.exe` from the `EscapeFromRedmarch` folder. Keep the `assets` folder next to the exe.
3. The exe isn't code-signed yet, so Windows SmartScreen may warn you. Choose **More info**, then **Run anyway**.

You need Windows 10 or 11 (64-bit) and a graphics card with DirectX 12 or Vulkan. If it runs slowly, open Esc > Settings and pick the Medium or Low quality preset. Saves, settings and logs go in folders next to the game.

## Features so far

- **Scavenge:** search shops, cottages, cars, safes and bodies. Locked cabinets and crates open with keys, or by breaking the lock if you don't mind the whole street hearing it. Supply drops come down under a parachute every other day.
- **Fight:** eight guns, nineteen attachments, real magazines and visible reloads. Bullets drop and go through thin cover. Scavs fight from cover, flank you, rush you while you reload and come in after you. Armour, helmets and wounds work per body part.
- **Survive:** bandages, tourniquets, splints and medicine; food, water, cooking and sleep; what you carry changes how you move.
- **Build:** sixteen base pieces in timber, stone or steel, plus a generator, floodlights, a raid-warning radio, tripwire cans and a gun rack. Raiders come at night.
- **Grow:** twenty skills, eight weapon masteries and fifty levels, all earned by doing.
- **Story:** a voiced intro, jobs from Mara and Corwin, trading, the Sexton on Market Row, a task log (J) and a map (M). The villages are Ashcombe and Thornby.
- **Map:** a rotating mini map drawn from the world, with scavs you've spotted and marks you place yourself.

## Controls

| Key | Action |
|---|---|
| WASD, Shift, C, Space | Move, sprint, crouch, jump |
| Left / right mouse | Fire or swing / aim down sights |
| R, B | Reload, fire mode |
| 1 / 2 / 3 / 4 / 5, H | Primary, sidearm, hatchet, pickaxe, secondary, holster |
| E | Interact, search, talk |
| Tab | Inventory and crafting |
| G | Build mode (wheel picks a piece, R rotates, LMB places, X demolishes) |
| J, M, K | Task log, map, weapon modding bench |
| F5 / F9 | Save / load |
| F1 | Show controls in game |
| Esc | Pause and settings |

You can rebind every key in Esc > Settings > Controls.

## Building from source

You need Rust 1.97 or newer. The game uses Bevy 0.20.1.

```sh
cargo run --release              # play
cargo run --release --features rtx   # with the optional ray-traced lighting (Bevy Solari)
cargo test                       # unit tests
```

The large KTX2 textures (`assets/textures/pbr`, `ground`, `sky` and others) aren't in the repository. `tools/tex_pipeline` downloads the free source scans and builds them (see `HANDOFF.md`), or you can copy them from the `assets` folder of the Windows download.

Linux also needs `libasound2-dev libudev-dev libwayland-dev libxkbcommon-dev`. The crate is still named `holdout` (the game's working title), so the binary is `holdout`. Release builds are renamed to `EscapeFromRedmarch.exe`.

To cross-compile the Windows build from Linux:

```sh
rustup target add x86_64-pc-windows-gnu    # plus the mingw-w64 toolchain
CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc \
  cargo build --release --target x86_64-pc-windows-gnu --features rtx
```

Then zip the exe with the `assets` folder, `CREDITS.md`, `PATCH_NOTES.md` and a short README.

## Repository layout

| Path | What it is |
|---|---|
| `src/` | The game (see the source map in `HANDOFF.md`) |
| `assets/` | Models, textures, characters, guns, sounds, voices, fonts, icons and task files |
| `tools/` | Python and Blender scripts that convert and prepare assets |
| `trailer/` | The trailer's edit, music and sound scripts |
| `media/` | The trailer video and its music |
| `tests/` | Test data |
| `HANDOFF.md` | Detailed development notes: architecture, systems, known issues and next steps |
| `PATCH_NOTES.md` | Changes per demo build, newest first |
| `CREDITS.md` | Third-party assets and their licences |

## Credits and licences

The environment scans are CC0 from Poly Haven and ambientCG. Characters are Microsoft Rocketbox (MIT), and some gun models are CC-BY from Sketchfab, credited by author. The fonts are Barlow (SIL Open Font License). See `CREDITS.md` for the full list.
