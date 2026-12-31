# Escape from Redmarch

*2063. Thirty-two years after the war began in the borderland of Redmarch.*

A first-person survival game about scavenging, base building and combat, written in Rust with the Bevy engine. You come up out of a shelter in the Hollow Pines with a pistol, a hatchet and a pickaxe. You search towns for supplies, take on tasks from the survivors, choose which of seven factions to cross, and build something of your own: a base, a following, and the ground to keep them on.

**Status:** early development, demo build 34. The whole of Redmarch is there: twelve territories, sixteen kilometres across, with eight cities five to ten minutes' drive apart.

![A fight in the street](media/trailer_still.jpg)

## Trailer

[`media/EscapeFromRedmarch-trailer.mp4`](media/EscapeFromRedmarch-trailer.mp4) is just over a minute long, and everything in it is captured in game. The music is an original score written for the game.

| | |
|---|---|
| ![Early morning in the Hollow Pines](media/shots/woods.jpg) | ![Port Merrow](media/shots/harbour.jpg) |
| ![A street in Pinewick](media/shots/street.jpg) | ![The cathedral at Saint Orrin](media/shots/orrin.jpg) |
| ![At the wheel](media/shots/drive.jpg) | ![Fort Aldous](media/shots/aldous.jpg) |

## Download and play (Windows)

### [Download the installer](../../releases/latest/download/EscapeFromRedmarch-Setup.exe) (5 MB)

That's the only file you need. Run it and it puts the launcher on your Start menu. The launcher downloads the game (2 GB), checks it, and keeps it up to date, with the news, the patch notes and the trailer in it. Your saves stay. Run the installer again to mend the launcher, or to remove the game.

If you'd rather do it by hand, [the complete game is also there as one zip](../../releases/latest/download/EscapeFromRedmarch-Windows.zip). Unzip it anywhere and run `EscapeFromRedmarch.exe`. Keep the `assets` folder next to the exe.

Neither exe is code-signed yet, so Windows SmartScreen may warn you. Choose **More info**, then **Run anyway**.

You need Windows 10 or 11 (64-bit) and a graphics card with DirectX 12 or Vulkan. 8 GB of graphics memory is plenty for everything at its best. With less, the game loads smaller textures by itself. It also watches its own frame rate and turns down what costs most, and you can choose a quality preset in Esc > Settings.

## Mac and Linux

**Mac** (Apple silicon, macOS 12 or newer): [download the disk image](../../releases/latest/download/EscapeFromRedmarch-Mac.dmg), open it and drag the game onto Applications. It isn't signed by Apple yet, so the first time your Mac will refuse to open it: go to **System Settings > Privacy & Security** and choose **Open Anyway**. The first start can take a minute or two before anything shows.

**Linux** (64-bit, Ubuntu 22.04 or anything as new, with Vulkan drivers): [download the installer](../../releases/latest/download/EscapeFromRedmarch-Linux.tar.gz), then:

```sh
tar xzf EscapeFromRedmarch-Linux.tar.gz
cd EscapeFromRedmarch-Linux
./install.sh
```

It fetches the rest of the game and puts it in your menu.

## Features so far

- **Explore:** eight cities, from Cinderbrook's foundries to Port Merrow's docks, Saint Orrin's walls and Queenswell's terraces, with towns, villages, farms, forts and ruins between them in sixteen kilometres of forest, fen, coast and hills. Every building is open to walk into and search, and every place is built in its own brick, stone and plaster.
- **Scavenge:** search shops, houses, sheds, cars, safes and bodies. Break up a burnt out car with a pickaxe for metal, or send somebody who lives with you to look further away. Locked cabinets and crates open with keys, or by breaking the lock if you don't mind the whole street hearing it. Supply drops come down under a parachute every other day.
- **Fight:** forty-seven guns, from a TT-33 to an MG3, each with ten to eighteen places for parts and its own serial number. Real magazines go in and out by hand, round by round if you have to. Guns get hot, wear out and jam. Bullets drop and go through thin cover. Scavs fight from cover, drop flat, climb walls, flank you, rush you while you reload and come in after you. Armour, helmets and wounds work per body part.
- **Move:** crouch to any height, walk as quietly as you like, lean, climb and lie down. What you carry changes all of it.
- **Take sides:** seven factions fight over the country and remember what you do to them. Win people over, start a faction of your own with its name and banner, take ground and hold it.
- **Drive:** forty-four trucks of five kinds stand by the roads. They need fuel and repairs, carry what you can't in the back, on the roof and in the cab, and tell every scav for a hundred metres that you're coming.
- **Weather:** rain, storms and misty mornings. Rain hides the noise you make, and nobody sees as far in it.
- **Survive:** bandages, tourniquets, splints, medicine and five injectors; food, water, cooking and sleep.
- **Build:** thirty-four base pieces, from timber to iron-bound, stone, steel and armour plate, with a generator, floodlights, a raid-warning radio, tripwire cans and a gun rack. Raiders come at night.
- **Grow:** thirty-one skills, eight weapon masteries and fifty levels, all earned by doing.
- **Take on work:** three hundred and seventy-four tasks from people across the map, new jobs off the radio every day and week, eleven named bosses, and a trade with each of them.
- **Trade:** twenty-four markets with five traders in each, where prices change by the day, you sell straight out of your truck, and there is a notice board for everything else.
- **Find your way:** a full map, and a mini map if you want one, both drawn from the world, with scavs you've spotted and marks you place yourself.

## Controls

| Key | Action |
|---|---|
| WASD, Shift, Space | Move, sprint, jump or climb |
| C, X | Crouch (hold and roll the wheel to choose how low), lie down |
| Mouse wheel, Caps Lock | How fast and how quietly you walk; silent or loud at a tap |
| Q, E | Lean |
| Alt+A, Alt+D | Lean bit by bit, and stay there |
| Left / right / middle mouse | Fire or swing / aim down sights / look around (hold) |
| Alt, aiming | Hold your breath (with the wheel, a sight's low or high power) |
| Alt+W | Fire blind, over what you're behind (lean for the side) |
| R, B | Reload (hold and roll the wheel to choose the magazine), fire mode |
| Alt+B, Ctrl+T | Check the fire mode; light, laser or both |
| Alt+T, Shift+T | Check the magazine or clear a jam, check the chamber |
| T, L | Weapon light or laser, look over your gun |
| 1 / 2 / 3 | Sidearm, gun on your sling, gun on your back |
| 4 to 8 | Whatever you put there: point at it in the inventory and press the number. Hold a medicine's number and roll the wheel to choose the wound |
| V, 0, H | Hatchet, pickaxe, holster |
| F | Use, search, talk, get in and out of a pickup |
| Z, twice | Drop your backpack |
| N, P | Night goggles up or down, field glasses (hold) |
| O | The time, how you are, your slots and your task |
| Tab | Inventory and crafting |
| G | Build mode (wheel picks a piece, R rotates, LMB places, X takes a piece down and gives everything back, U mends or upgrades) |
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
