# Escape from Redmarch

*2063. Thirty-two years after the war began in the borderland of Redmarch.*

A first-person survival game about scavenging, base building and combat, written in Rust with the Bevy engine. You come up out of a shelter in the Hollow Pines with a pistol, a hatchet and a pickaxe. You search towns for supplies, build somewhere to hold, take on tasks from the survivors and fight the scavs who run the streets.

**Status:** early development, demo build 28.2. The first of eight territories, the Hollow Pines, is playable: four kilometres across, with a city, five towns and sixteen villages.

![Trailer still](media/trailer_still.jpg)

## Trailer

[`media/EscapeFromRedmarch-trailer.mp4`](media/EscapeFromRedmarch-trailer.mp4) is 63 seconds, 1080p, and everything in it is captured in game. The music is an original score written for the game.

## Download and play (Windows)

### [Download the installer](../../releases/latest/download/EscapeFromRedmarch-Setup.exe) (4 MB)

That's the only file you need. Run it and it downloads the whole game (1.7 GB), checks it, and puts it on your Start menu. Run it again later to update (it keeps your saves), or to remove the game.

If you'd rather do it by hand, [the complete game is also there as one zip](../../releases/latest/download/EscapeFromRedmarch-Windows.zip). Unzip it anywhere and run `EscapeFromRedmarch.exe`. Keep the `assets` folder next to the exe.

Neither exe is code-signed yet, so Windows SmartScreen may warn you. Choose **More info**, then **Run anyway**.

You need Windows 10 or 11 (64-bit) and a graphics card with DirectX 12 or Vulkan. 8 GB of graphics memory is plenty for everything at its best. With less, the game loads smaller textures by itself. It also watches its own frame rate and turns down what costs most, and you can choose a quality preset in Esc > Settings.

## Features so far

- **Explore:** the city of Pinewick, five towns, sixteen villages, farms, sawmills, filling stations, churches, a depot and a fort, in four kilometres of forest, meadow and lakes. Over a thousand buildings, all of them open to walk into and search, and every town built in its own brick, stone and plaster.
- **Scavenge:** search shops, houses, sheds, cars, safes and bodies. Locked cabinets and crates open with keys, or by breaking the lock if you don't mind the whole street hearing it. Supply drops come down under a parachute every other day.
- **Fight:** eight guns, twenty-two parts to fit, and real magazines that go in and out by hand, round by round if you have to. Bullets drop and go through thin cover. Scavs fight from cover, flank you, rush you while you reload and come in after you. Armour, helmets and wounds work per body part.
- **Move:** crouch to any height, walk as quietly as you like, lean, climb and lie down. What you carry changes all of it.
- **Drive:** ten old pickups stand by the roads. They need fuel and repairs, carry what you can't, and tell every scav for a hundred metres that you're coming.
- **Survive:** bandages, tourniquets, splints and medicine; food, water, cooking and sleep.
- **Build:** twenty-one base pieces in timber, stone or steel, with a generator, floodlights, a raid-warning radio, tripwire cans and a gun rack. Raiders come at night.
- **Grow:** twenty skills, eight weapon masteries and fifty levels, all earned by doing.
- **Take on work:** 126 voiced tasks from Mara, Corwin and Varley, a trade with each of them, and the Sexton to deal with on Market Row.
- **Find your way:** a mini map and a full map, both drawn from the world, with scavs you've spotted and marks you place yourself.

## Controls

| Key | Action |
|---|---|
| WASD, Shift, Space | Move, sprint, jump or climb |
| C, V | Crouch (hold and roll the wheel to choose how low), lie down |
| Caps Lock | Quiet walking (hold and roll the wheel to choose how quiet) |
| Q, E | Lean |
| Left / right mouse | Fire or swing / aim down sights |
| R, B, T, Y | Reload, fire mode, check the magazine, check the chamber |
| 1 / 2 / 3 | Primary, secondary, sidearm |
| 4 to 8 | Whatever you put there: point at it in the inventory and press the number |
| 9 / 0, H | Hatchet, pickaxe, holster |
| F | Use, search, talk, get in and out of a pickup |
| N | Drop your backpack |
| Tab | Inventory and crafting |
| G | Build mode (wheel picks a piece, R rotates, LMB places, X demolishes) |
| J, M, K | Task log, map, weapon modding bench |
| F5 / F9 | Save / load |
| F1 | Show controls in game |
| Esc | Pause and settings |

You can change every key in Esc > Settings > Controls.

## Building from source

You need Rust 1.97.1 or newer. The game uses Bevy 0.20.1.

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

`tools/pack_tree.sh <folder>` gathers the assets a build ships with. Zip them with the exe, `CREDITS.md`, `PATCH_NOTES.md` and a short README as `EscapeFromRedmarch-Windows.zip`: that's the name the setup program looks for in the latest release.

## Repository layout

| Path | What it is |
|---|---|
| `src/` | The game (see the source map in `HANDOFF.md`) |
| `assets/` | Models, textures, characters, guns, sounds, voices, fonts, icons and task files |
| `tools/` | Python and Blender scripts that convert and prepare assets |
| `trailer/` | The trailer's edit, music and sound scripts |
| `media/` | The trailer video and its music |
| `installer/` | The Windows setup program, a small Rust project of its own |
| `tests/` | Test data |
| `docs/MAP.md` | How the big map works, and how to add places to it |
| `HANDOFF.md` | Detailed development notes: architecture, systems, known issues and next steps |
| `PATCH_NOTES.md` | Changes per demo build, newest first |
| `CREDITS.md` | Third-party assets and their licences |

## Credits and licences

The environment scans are CC0 from Poly Haven and ambientCG. Characters are Microsoft Rocketbox (MIT), and some gun models are CC-BY from Sketchfab, credited by author. The fonts are Barlow (SIL Open Font License). See `CREDITS.md` for the full list.
