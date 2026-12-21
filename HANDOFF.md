# Escape from Redmarch: handoff notes

The game was called Holdout until 20 Dec 2026; the crate, the source and the save file are still named `holdout`. The demo exe is `EscapeFromRedmarch.exe`, in `builds/EscapeFromRedmarch-demo-windows.zip`.

Single-player, first-person survival base-builder in Rust on **Bevy 0.20.1**. The look is meant to be gritty and realistic, like Escape from Tarkov, and the code is laid out so multiplayer can be added later.

## Where things stand

| Area | Status |
|---|---|
| Compiles | **Yes**, with and without `--features rtx`. Only dead-code warnings. |
| Unit tests | **16 pass**, including scav callouts, modular gun kit rules, grid inventory stacking and rotation, taking items across containers, equipping a bigger backpack, save file round trip (with task progress), synthesised sounds, embedded 3D models, and every task file parsing with its links (givers, prerequisites, items) checked. |
| Launched | **Yes**, in a software renderer (Mesa lavapipe under Xvfb): the screenshot tour runs to the end with no panics, in both raster and ray-traced mode. Not yet played on a real GPU. |
| Screenshots | `HOLDOUT_SHOWCASE=shots cargo run` produces the tour. Software rendering is slow and grainy, so judge final colour on real hardware. |

### Session 5 (20 Dec 2026, evening): Escape from Redmarch, demo build 13

* **Name and story.** Megan chose *Escape from Redmarch*. The story plan (eight territories, ~600 tasks: 250 main and 350 side, three endings, free roam afterwards, hundreds of towns and eight large lootable cities) is the story design document "Escape from Redmarch: story, map and tasks".
* **Tasks** (`story.rs`, `assets/tasks/*.ron`): tasks are data. Each file is a list of `TaskDef` (id, title, Main/Side, giver, requires, brief, objectives, optional turn_in, done line, rewards). Objectives: Reach, Have, Deliver, Kill (optionally near a spot), Build, Craft, Search, Gather, Survive nights, Talk. `track` updates progress from kills, opened containers, inventory gains, `Built`/`Crafted` messages and position; `talk` hands in or offers tasks. Narrator and Kestrel (radio) tasks start by themselves. Saved in `SaveFile.tasks` and `tracked`. The test `task_files_parse_and_link` checks every file. Hollow Pines has 70 (30 main, 40 side). To add a territory: write `assets/tasks/<name>.ron` and add it to `story::TERRITORIES`.
* **People** (`story::PEOPLE`): Mara at (18, -30), Corwin at (26, 58), each with a camp. Their talk point is an `Interactable` with `Interact::Talk`. Models are Rocketbox `Female_Adult_08` / `Male_Adult_05` in `assets/characters/`.
* **Voices** (`voice.rs`, `tools/make_voices.py`): Kokoro TTS lines in `assets/voices/*.ogg`; `manifest.txt` (id, seconds, subtitle) is compiled in. `Say::line(id, who)` plays a dialogue line with a subtitle (a new one cuts the old); `Say { at: Some(pos) }` plays a positional callout. `barks` makes scavs call out (spotted, lost you, hit, man down). Regenerate after editing `assets/voices/lines.txt` or task briefs: `/tmp/ttsenv/bin/python -I tools/make_voices.py` (needs the Kokoro ONNX model files).
* **Cinematics** (`cinema.rs`): the intro reel (8 narrated shots, title card), the menu reel and the loading drift are lists of `Shot`s (camera and look-at, eased) over the real world with letterbox bars. Dev: `HOLDOUT_CINE_AT=<secs>` pins the reel clock, `HOLDOUT_START_AT=x,z,yaw` starts play elsewhere, `HOLDOUT_DEV_TASKS=id,id` marks tasks done.
* **Task log and map** (`journal.rs`): J opens the log, M the map (Hollow Pines relief with places, camps, the followed objective and you, plus the eight territories).
* **Shelter** (`shelter.rs`): the bunker entrance you start at.
* **Type** (`fonts.rs`): Barlow and Barlow Condensed (OFL) are embedded; `fonts::title`, `fonts::with`.
* The modding bench moved to **K**; the lake surface is a disc now.
* **Building kit, first pass (demo build 14)** (`street.rs`): each plot gets a `Look` (wall material and texture scale, optional pitched roof covering, fascia paint, window frame paint, roller shutters). Bricks and renders are handed out in turn so neighbours never match; `pitched_roof` adds slopes, gables (`gable_mesh`), ridge tiles and a chimney. New Poly Haven sets are fetched with `tools/ph_tex.sh <id>...` and registered in `textures.rs`. Roofs use the matte (no normal map) treatment; textures with high-contrast specks read as grain from the air, so avoid them (brick_wall_005 and roof_slates_02 were tried and dropped). Next: per-territory palettes, then a town generator built on the same kit.
* **Villages and the village generator** (`village.rs`, end of `street::spawn_street`): `village::VILLAGES` lists every village. Each has a lane (a polyline), a track out towards the clearing, a level shelf (`r`, easing out over 16 m) and its buildings (`Cottage`: where along the lane, which side, width, floors, brick or render, and use: cottage, shop or garage). Ashcombe, at about (-108, -22) west of the shelter, is laid out by hand. Thornby, at about (122, 34) in the east, comes from `village::generate(&THORNBY)`: a `Spec` gives a seed, centre, heading, lane length and bend, and the generator puts buildings down both sides wherever they fit (clear of the lane, the track and each other), makes the one nearest the middle the village shop and, in bigger places, one end a garage. A seed always gives the same village (SplitMix64, not `rand`). To add a village, add a `Spec` and push `generate(&SPEC)` onto `VILLAGES`; the tests check it stands clear of the lake, Market Row and the other villages and stays on the map. The terrain is flattened per village (`terrain.village_ys`), paths are painted as mud, trees, rocks and scav spawns keep off, each village gets a scav camp in its lane, and it is labelled on the M map. Cottages use `street::Kind::House` (pitched roofs, painted front doors, garden walls with a gate gap).
* **Trailer filming** (`trailer.rs`): `HOLDOUT_TRAILER=shot,shot|all HOLDOUT_TRAILER_OUT=dir` films scripted shots as 24 fps PNG sequences (the game clock steps exactly 1/24 s a frame, so slow rendering still gives smooth motion). Shots are data in `PLANS`. `HOLDOUT_TRAILER_PREVIEW=1` saves one frame a shot (the first few frames of a shot can render the ground black; real takes are fine). Each shot also gets `shots.txt`, one "frame who" line per gunshot, for lining up sound. Camera moves hide trees within 3.5 m of their path. In camera shots, scavs only fire at the player, so put the player off-frame with `decoy`. Village buildings are skipped while filming to save memory. Footage goes to `footage/<shot>/`.
* **Muzzle flashes and campfire flames**: flashes are additive glow sprites (a star face plus two side fins) for the player and scavs (`weapons::spawn_muzzle_flash`); campfires use crossed flame cards instead of the old cone.
* Memory note: the game uses about 12 GB of RAM in the software renderer here. Don't run a build or a debugger next to it.

### Session 4 (20 Dec 2026): real guns and textured arms

* **Modular AKM** (`guns.rs`, `assets/guns/ak_kit.glb`). Built by `tools/build_ak_kit.py` from suspensy's AKMN and AKMN ZENITCO (Sketchfab, **CC-BY-4.0: the credit must stay in the game**, see the F1 help and `assets/textures/CREDITS.md`). Real scale, 2k PBR textures, 46k to 84k triangles depending on parts. Both source models share the receiver, so every part from either fits one base. Each glTF node is one part named `slot/option`. A `GunKit` component on the scene root picks an option per slot (`AK_SLOTS`), and `apply_kits` shows only those nodes. Slots: muzzle (slant brake or none), handguard (wood or LIDER with rails), foregrip (RK-1, LIDER only), top rail (B-13), sight (micro red dot, B-13 only), pistol grip (bakelite or RK-3), stock (wood, PT-1 or none), magazine (steel or US Palm).
* **Modding bench:** press M with the rifle out. The gun turns side-on, the arms hide, Up/Down picks a slot and Left/Right swaps the part. Not saved yet, and parts aren't inventory items yet.
* **Scavs** carry the same kit with a random build.
* **First-person arms** are the Rocketbox soldier's own sleeves and gloves with the 2k body textures, posed on each weapon by `tools/pose_arms.py` (analytic two-bone IK to grip points, curled fingers, one subdivision level), exported as `assets/characters/arms_{rifle,pistol,tool}.glb` in that weapon's view-model space. Re-run it for a new gun: add a pose with the grip and handguard points. Needs the Rocketbox body textures (sparse clone, see the script).
* The pistol is still the Quaternius low-poly model; it needs a realistic replacement. The `ak-47.zip` Megan supplied (ikagogava, CC-BY-4.0, 95k triangles, one texture set, no named parts) is unused for now.

### Session 3 (19 Dec 2026): realism pass

Megan's feedback was that it looked low-res and low-budget. The blocky procedural vegetation and props are gone:

* **Scanned 3D models (`models.rs`).** Poly Haven CC0 glTF models are embedded in the binary and parsed with the `gltf` crate at startup (no asset server, so the world is still populated synchronously). Mossy rocks (13 shapes, 2k textures) for boulders and ore (ore is the same rock, rust-tinted), ferns, grass, stumps, fallen logs, dead branches, a stone fire pit for campfires, a wooden supply crate (replaces the duffle bag) and an old military crate. Credits in `assets/textures/CREDITS.md`.
* **New trees (`trees.rs`).** Procedural firs built like game trees: a tapered trunk with Poly Haven fir bark, and whorls of drooping branches covered in alpha-tested cards that show photographed fir twigs from Poly Haven's `fir_tree_01` atlas. About 3,000 triangles per tree, 10 variants. The scanned trees themselves are 8 to 17 million triangles each, far too heavy to scatter. Felled trees fall with their needles and leave a scanned stump.
* **Streamed grass (`grass.rs`).** Grass clumps are merged into one mesh per 16 m chunk and only chunks within 60 m of the camera exist (a whole map of grass ran out of memory). Chunks are seeded by position, so grass is the same when you come back.
* **Draw distance.** Small clutter uses `VisibilityRange` (branches 45 m, ferns 70 m, stumps 120 m, logs 160 m).
* **Exposure.** Daytime exposure is EV 13.8 (was 13, which overexposed anything with a real-world albedo) and the sky light is 1.8×. The terrain colour was raised to match (`detail_material(..., 1.7)` in `terrain.rs`).
* **RTX:** alpha-tested materials (needles, grass, ferns) are now left out of the ray-traced scene, because Solari doesn't read alpha masks and would treat every card as a solid square. They still render; they just don't cast ray-traced shadows.
* **Clear image.** Megan disliked the film grain: the grain overlay (`hud.rs`) and chromatic aberration are gone, and the vignette is much lighter (`sky.rs`). RTX mode can still look speckled because Solari has no denoiser yet.
* **Scavs are real people now.** Three soldier models from Microsoft Rocketbox (MIT licence, realistic, about 15k triangles, with motion-captured idle, walk, run and crouch clips), converted to glTF and loaded through Bevy's asset server from `assets/characters/`. `ai::animate` picks idle, walk or run from the scav's ground speed and scales playback to match. Their gun is slung on the chest and follows the chest bone. Rocketbox has no weapon-holding or death animations, so the arms swing freely and the body still tips over stiffly when killed.
* **Guns.** The first-person AK and pistol, and the scavs' guns, are Quaternius models (CC0) at real size with Poly Haven worn wood and plain PBR steel (`models::gun_parts`, `GunMaterials`). The AK is tipped 2 degrees so the front post shows above the receiver when aiming. Gloves and sleeves are still simple shapes.
* **Assets on disk.** The characters are the first assets loaded at runtime instead of embedded, so `assets/` must sit next to the game (true for `cargo run`; set `BEVY_ASSET_ROOT` when running the exe from elsewhere). Bevy's `jpeg` feature is on for their textures.
* **Testing:** `HOLDOUT_LITE=1` thins the forest for quick test renders. Showcase shot 8 is a scav close-up, and the showcase now stops scavs noticing the camera (their hits used to flinch it skywards).
* Not changed yet: the tent and building pieces are still procedural.

### Session 2 (19 Dec 2026): what changed

* **Fixed the white-out.** Bevy applies fog *after* exposure, so the fog colour is in display units (about 0 to 1), not physical ones. The old code multiplied it by `2^ev100`, which painted everything white. `sky::update_lighting` now scales fog by how bright the scene looks at the current exposure. Density lowered to 0.0055.
* **Fixed phantom water.** The water level was checked everywhere, so low ground like the spawn clearing counted as lake (wading slowdown, "Drink" prompt). `Terrain::water_at(x, z)` now only returns the water level inside the lake basin.
* **HUD:** the `·` separator isn't in Bevy's default font (it showed as boxes), so it's `|` now. Text shadows are a tight 1 px. Film grain is about half as strong.
* **Iron sights:** the rifle's rear sight is now a notch with a thin front post, so aiming down sights shows the target instead of a black block.
* **Campfires** are 9,000 lm (was 2,500, which only lit the fire pit).
* **RTX mode (`rtx.rs`)**: see below.
* **Sound (`audio.rs`)**: see below.
* **Save and load (`save.rs`)**: see below.
* Showcase: `HOLDOUT_SHOTS=1,5` takes only some shots, `HOLDOUT_WARMUP=150` waits longer before the first (needed for RTX in software), and it waits for the last screenshot to be written before quitting.

### Real textures (Poly Haven, `textures.rs`)

Terrain, boulders and ore, campfire stones, building walls and floors, and foundations now use photo-scanned CC0 textures from Poly Haven (colour, normal and AO/roughness maps at 1k). See `assets/textures/CREDITS.md`.

* The JPEGs are compiled into the binary with `include_bytes!` and decoded with the `image` crate at startup, then given a full mip chain with `procgen::image_with_mips` (Bevy doesn't make mips for loaded images).
* Terrain and rocks keep their vertex colours; `detail_material` scales the photo so its average brightness matches the old procedural texture.
* Procedural meshes now get box-projected UVs and tangents, so any of them can take a texture.
* Trees, grass, logs, crates, tents and weapons still use flat colours. Good next candidates: `pine_bark` and `bark_brown_02` for trunks and logs (logs need UVs that don't stretch with their scale), `forest_leaves_02` and `leafy_grass` for a second terrain layer (needs a splat-map shader), `rusty_metal_02` for crates and weapons.

### Windows release builds

* Release builds on Windows use the GUI subsystem (`#![cfg_attr(..., windows_subsystem = "windows")]` in `main.rs`), so no console window opens. `LogPlugin::custom_layer` writes the log to `logs/redmarch.log` next to the exe, and a panic hook writes `logs/crash.txt` with a backtrace. Debug builds keep the console.
* SmartScreen still warns ("unknown publisher") because the exe isn't code signed. See the build 16 notes in the project thread for the options (Microsoft Store, paid signing).

### RTX mode (`--features rtx`, F8)

Hardware ray-traced lighting through **Bevy Solari**: direct light, soft shadows and multi-bounce global illumination, replacing shadow maps, SSAO and the environment map. It needs a GPU with hardware ray queries (NVIDIA RTX, AMD RX 6000+, Intel Arc).

* It starts **off** (Solari has no denoiser); F8 toggles it; `HOLDOUT_RTX=1` starts with it on. Without the feature, or on an unsupported GPU, F8 just says so.
* Every opaque shadow-casting mesh gets a `RaytracingMesh3d` that points at a stripped copy (Solari needs exactly position, normal, UV and tangent with u32 indices). The visible mesh keeps its vertex colours. Grass, view models and ghosts are left out.
* Solari ignores point lights, so each campfire gets an invisible emissive sphere only the ray tracer sees.
* Renderer swap (build 16): Solari forces every material **deferred**. `RtxPlugin::finish` puts the forward renderer back unless RTX starts on, and `apply_camera` swaps `DefaultOpaqueRendererMethod` on F8 and touches every `StandardMaterial` and `TerrainMaterial` (`iter_mut`), which re-prepares them and re-specialises every mesh. The camera gets the deferred prepass when RTX goes on and keeps it after (harmless with forward materials). Switching off also strips `RaytracingMesh3d`/`SkipRt` and clears the mesh cache, so the BLASes are freed.
* Ray budget (build 16): `solari::lighting()` uses ReSTIR with 2 primary and 1 secondary light samples, 1 bounce and a 12,000-cell world cache budget (Bevy's defaults are tuned for a desktop 4080 with DLSS-RR). Megan's laptop is an RTX 3070 Laptop GPU.
* Mesh slabs are capped at 96 MiB (`MeshAllocatorSettings`), because Solari binds each slab whole and lavapipe (and some drivers) cap a binding at 128 MiB. Before that, F8 quit here with a validation error.
* View models are kept out of the ray traced scene by checking ancestors for `PlayerCamera`/`ViewRoot`/`ViewModel` (glb parts arrive before `no_view_shadows` marks them). `HOLDOUT_RT_STATS=1` logs ray-tracing mesh copies over 5,000 vertices and running totals (lite world: ~1,100 meshes, ~690k vertices).
* Known limits: no denoiser yet, so it's grainy; distance fog isn't applied in RT mode (the atmosphere's aerial perspective still is); bounce light off vertex-coloured meshes is untinted.
* **Next:** DLSS Ray Reconstruction (Bevy's `dlss` feature). It needs NVIDIA's DLSS SDK, and in this environment its `bindgen` dependency didn't compile, so it was left out rather than shipped untested.

### Sound (`audio.rs`)

Every sound is synthesised into WAV in memory at startup (bevy `wav` feature), so there are no audio files yet. Swap any handle in `Sounds` for a recorded sample later.

* Your shots are loud and dry. Scav shots are now sent as `Gunshot { by_player: false }`, placed in 3D, quieter with distance, and past 70 m switch to a muffled far crack with a long echo. (They are placed 1 m from the listener in the true direction and use our own distance curve, because rodio's inverse-square falloff makes gunfire inaudible past ~20 m.)
* Footsteps follow the head bob (softer crouched, louder sprinting, splashes in water); reloads, dry fire, swings, hits on wood, stone, dirt and flesh, building, getting hurt.
* Wind loops all the time; crickets fade in at night.
* Gameplay code requests sounds with the `Sfx` message.
* Untested by ear: the build machine had no audio device. Levels will need tuning.

### Save and load (`save.rs`)

F5 saves, F9 loads, autosave every 3 minutes while playing. The last save loads automatically on start (`HOLDOUT_NEW=1` for a fresh world; never during the showcase). The file is RON at `saves/holdout.ron`, written to a temp file then renamed.

Kept: day and time, player position and look, health, energy and hydration, the whole inventory (with loaded rounds), respawn point, and every player-built piece with its damage and storage contents. `Structure` now carries its `Plan` so pieces can be rebuilt exactly. Not kept: trees, rocks, loot crates and scavs, which start fresh.

## Controls

All keyboard keys can be rebound in Settings (Esc > Settings > Controls); they're saved in `saves/settings.ron`. Defaults:

| Key | Action |
|---|---|
| Esc | Pause menu (resume, save, settings, quit); closes the inventory or the modding bench |
| WASD | Move |
| Shift | Sprint |
| C (and Left Ctrl, optional) | Crouch |
| Space | Jump |
| Mouse / RMB | Look / aim down sights |
| LMB | Fire or swing |
| R | Reload (rotates the held item in the inventory; rotates the piece in build mode) |
| B | Rifle fire mode |
| 1 / 2 / 3 / 4 / 5 | Primary / sidearm / hatchet / pickaxe / secondary |
| H | Holster |
| K | Modding bench for the rifle (Up/Down slot, Left/Right part) |
| E | Interact / search / talk (E or Enter accepts a task offer, Esc declines) |
| J | Task log |
| M | Map of Redmarch |
| Tab | Inventory and crafting |
| G | Build mode (mouse wheel or [ ] to pick a piece, LMB to place, X to demolish) |
| F1 | Help |
| F5 / F9 | Quick save / load (autosaves every 3 minutes; Continue on the main menu loads) |
| F7 | Switch graphics between high and low (dev key; Settings has the same option) |
| F8 | Ray-traced lighting on or off (`--features rtx` builds) |
| F12 | Screenshot |

## Source map (`src/`)

| File | What it does |
|---|---|
| `main.rs` | App setup, shared types (`UiMode`, `Looting`, `Notify`, `Interactable`, `WorldRng`), startup ordering (`StartupSet::World → Player → Late`) |
| `items.rs` | Item definitions; Tarkov-style `Grid` containers (items have width and height, stacks, rotation); `Inventory` with pockets, rig and backpack; container swapping; `RECIPES`; loot tables; `LootBox`. Plain logic with no rendering, so it can be shared with a server later. |
| `physics.rs` | Spatial-hash colliders (vertical cylinders and yaw-rotated boxes), capsule push-out, walking on box tops (`floor_under`), raycasts, ray-vs-capsule/sphere. There is no physics engine. |
| `terrain.rs` | Noise heightfield, 400×400 m with raised edges, a lake and a flattened spawn clearing. Vertex-coloured PBR ground with a detail albedo and normal map. Height and normal sampling, terrain raycast. |
| `procgen.rs` | Mesh builder and the remaining procedural meshes and textures (the old pine, birch, rock, grass and fern meshes are no longer used). |
| `models.rs` | Embedded Poly Haven glTF models: parsing, `parts` (one mesh per node) and `whole` (merged), PBR materials with alpha-masked foliage. |
| `trees.rs` | Procedural firs: bark trunk plus twig cards from the Poly Haven fir atlas. |
| `grass.rs` | Grass streamed in 16 m merged chunks around the camera. |
| `world.rs` | Scatters about 2,600 firs, scanned boulders and ore, logs, stumps, ferns and branches, fibre plants, 3 scav camps (tent, fire, weapon crates) and loot stashes. Resource nodes deplete (trees fall and leave stumps) and regrow after 300 s. Campfires flicker. |
| `sky.rs` | Bevy procedural `Atmosphere`, one directional light that is the sun by day and the moon by night, cascaded shadows, exposure that follows the time of day, fog scaled to physical light units. Camera post stack: HDR, AgX, SSAO, TAA, subtle bloom, desaturated colour grading, vignette, chromatic aberration. The day is 32 minutes and nights run at 2× speed. |
| `player.rs` | First-person controller (stamina, crouch, jump, wading, head bob, recoil recovery), vitals (health, energy, hydration), interaction raycast and E actions (loot, gather fibre, doors, workbench, sleeping bag, drinking from the lake). On death your body becomes a lootable container with all your gear and you respawn with a starter kit. |
| `guns.rs` | Modular gun kits (`GunKit`, `AK_SLOTS`), the modding bench, textured first-person arms. |
| `weapons.rs` | View models: modular AKM kit and Quaternius pistol, procedural hatchet and pickaxe, textured soldier arms. ADS with an FOV change, sway, kick, recoil climb, spread, magazines stored on the item, reload, auto/semi. Hitscan against scavs (head ×2.6), colliders and terrain. Tracers, impact particles, muzzle flash and light. Melee harvesting goes through `world::harvest_hit`. |
| `ai.rs` | Scavs: animated Rocketbox soldiers (idle/walk/run by speed) with a slung gun. Vision cone, line of sight and awareness build-up; they hear gunshots. States are Idle, Patrol, Engage (strafe, burst fire with spread) and Search. They die into a lootable body. A director respawns scavs and sends a raid at your base at 23:00 once there are 4+ player-built pieces. Raiders damage structures that block them. |
| `building.rs` | 3 m grid: foundations (level with neighbours), walls, doorways, windows and floors snap to cell edges; doors with a hinge. Free-placed campfire, storage box (6×5 loot grid), workbench and sleeping bag. Green/red ghost preview, costs, demolish with a 50% refund, structure HP, `StructureDamage` messages. An abandoned cabin near spawn has a workbench. `spawn_prefab_base` builds a walled base. |
| `hud.rs` | Sparse HUD: survival bars, approximate magazine readout ("About half"), clock, notifications, interaction prompt, dot only on tools, film grain, hurt overlay, killed-in-action screen, help. |
| `inventory_ui.rs` | Tab screen: gear column (backpack and rig slots, vitals), grids for pockets, rig and backpack, and a loot panel or crafting list. Click to pick up or place, R to rotate, right-click to use or equip, shift-click to quick-move. A bigger backpack moves your items across and puts the old pack on your cursor. |
| `rtx.rs` | Optional RTX mode: Bevy Solari ray-traced lighting, mesh conversion for the ray tracer, campfire light proxies, F8 toggle. |
| `audio.rs` | Synthesised sound effects and ambience, 3D gunshots with distance falloff, footsteps. |
| `save.rs` | F5/F9 save and load to `saves/holdout.ron`, autosave. The main menu's Continue loads it. |
| `settings.rs` | `Settings` (display mode, resolution, vsync, shadows, AO+TAA, RTX, FOV, brightness, sensitivity, volume) and `Binds` (rebindable keys per `Action`), saved to `saves/settings.ron` and applied live. |
| `menu.rs` | Intro card, main menu over the live world, loading screen with tips, pause menu, settings window with key rebinding. Pauses virtual time while open. `HOLDOUT_SKIP_MENU=1` (or the showcase) starts straight in play. |
| `street.rs` | The high street, about 90 m south of spawn (+Z, down on the mini map) along a dirt track: 13 buildings (shops, pharmacies, flats, garages, cafes) with searchable shelves, cabinets and boxes, covered cars, bins, a scav checkpoint with weapon crates, street lights. Flattened into the terrain; two scav camp points. |
| `minimap.rs` | Mini map (relief, street, hostiles within 110 m, your base) and the red hit-direction markers round the crosshair. |
| `terrain_mat.rs` + `shaders/terrain.wesl` | Splat terrain material: four ambientCG 2k layers (grass, forest floor, mossy rock, gravel dirt) blended by vertex weights with anti-tiling and triplanar rock. |
| `story.rs` | Tasks (data in `assets/tasks/`), people and their camps, progress tracking, offers and hand-ins, the HUD tracker and the ! / ? markers. |
| `journal.rs` | Task log (J) and map (M). |
| `voice.rs` | Voiced lines with subtitles, and scav callouts. |
| `cinema.rs` | Intro, menu and loading camera reels, letterbox, captions and title card. |
| `fonts.rs` | Embedded Barlow type. |
| `shelter.rs` | The bunker entrance at the start. |
| `showcase.rs` | F12 screenshots, plus the `HOLDOUT_SHOWCASE` scripted tour. It stages a base, gives you gear, keeps the player invulnerable, and shoots forest, scav camp with ADS, base at evening, lake, camp at night, inventory and build mode. |

## Session 4b (20 Dec): street, menus, settings, NPCs

* **High street** (`street.rs`): the first lootable point of interest, a short walk south of spawn (down on the mini map) along a worn track. New loot tables `Medical` (pharmacies) and `Industrial` (garages).
* **Front end** (`menu.rs`, `settings.rs`): intro, main menu, loading screen, pause, settings with graphics options and key rebinding. `UiMode::Menu` pauses virtual time.
* **Scavs** now draw from eight Rocketbox characters with 2k body and head textures: three soldiers and five civilians in tracksuits, work gear and a woodsman's outfit.
* **Terrain**: rock layer is now ambientCG Rock036 (the old one looked like a brick wall), forest floor Ground078, mud is gravel dirt.

## Overnight runs (20 Dec)

Hourly improvement runs while Megan sleeps; player-facing notes are in `PATCH_NOTES.md`.

* **Run 1, shop interiors** (`street.rs`): every ground floor gets a painted plaster skin, ceiling, skirting, a floor by kind (`Kit::floors`, indexed by `Kind as usize`), dead strip lights, window frames with glass in about half (`Builder::pane`, no shadow, solid), door frames and an open glass door. `furnish()` lays out each kind (shop aisles and counter with till, pharmacy/cafe back counter, cafe sofas, flats front room, garage barrels and toolbox) and `stock()` fills shelving with goods (`SHELF_LEVELS`). Floor clutter avoids a `taken` list of footprints.
  * **Indoor light**: each room has a `LightProbe` with a small uniform cube map (`indoor_cubemap`) whose intensity follows the sun (`interior_light`, about 40% of outdoor ambient, dark at night). Bevy uses at most 8 probes per view; the nearest win.
  * `models::whole` now follows the glTF node tree (children were misplaced before) and skips glass primitives.
  * New items (`Cash`, `Wristwatch`, `GoldChain`, `Batteries`, `CircuitBoard`, `IntelFolder`; categories `Valuable`, `Electronics`) and loot tables `Till` and `Desk`.
* **Run 2, item pictures** (`icons.rs`, `tools/render_icons.py`): every `ItemId` has a PNG in `assets/icons/` at 96 px per grid cell, embedded and decoded at startup (`icons::icon(id)`). Rendered in Blender 4.0 with Eevee (no sampling noise; needs `libegl1` and `DISPLAY=:99`) from Poly Haven models fetched to a scratch folder, plus shapes modelled in the script. A test checks each picture matches its item's grid size. Tiles draw the picture, rotated with `UiTransform` when the item is turned, with the short name and count on top. To add an item: add it to `ITEMS` in the script, render, halve the size, add it to the `icons!` list. Demo build 4.
* **Run 3, looting feel** (`inventory_ui.rs`): TAKE ALL (`on_take_all`, found items only), drag and drop (`on_cell_drag_start` picks up on `PointerDragStart`; `drop_dragged` places on mouse release at `InvUi.hover`, else back home; `place_held` is shared with click-to-place), `ItemId::weight` and `Inventory::weight` with `OVERWEIGHT_KG` (40; building resources are deliberately light) shown in the gear panel and slowing movement in `player::movement`, `SfxKind::ItemPick/ItemPlace`, and `loot_labels` keeping container prompts at Search / Loot (n) / empty.
* **Run 4, street dressing** (`street.rs`, `ai.rs`): sign quads on the shop boards (`SIGN_PNGS` embedded from `assets/signs/`, `sign_for(kind, nth)`; regenerate with `tools/make_signs.py`), road paint boxes (`road_paint`, dashed centre line, edge lines, zebra at x = -9), `trash_bag` and `rusty_can` decor, weed tufts from the small `grass_medium_01` clumps, dumped tyres laid flat in stacks with one collider, and `ai::follow_hands` hides a dead scav's gun (it's already in their loot). Demo build 5.
* **Run 5, building fronts** (`street.rs`, `models.rs`): per-building render tints (`Kit.renders`), stepped rooflines (parapet of random height in the wall finish, coping, two cornice bands, string course), pilasters and a fascia cornice, upper windows cut with `wall_pieces` (sill, lintel, uPVC or aluminium frame with transom, glass, curtains on `Kit.curtains`, a `dark_room` backing; 30% boarded), drainpipes on the corner pilaster, `wall_lamp`, `aircon`, striped awnings (64x4 generated stripe texture, repeat sampler, `boxed` UVs at 0.6 m), and cafe tables (`cafe_table`/`cafe_chair`, one collider per table). `models::build` now also drops see-through (glTF BLEND) parts of models that have no alpha map of their own (fan grilles, lamp glass). Showcase shot 14 = cafe front.
* **Run 6, red dot** (`guns.rs`, `weapons.rs`, `ai.rs`): new `optic` slot (`none`/`reddot`, needs `mount/b13`). The sight is built in code by `build_red_dots` from Bevy primitives (annulus extrusions, cylinders, cuboids; emissive LED disc facing +Z, blend lens) under a `red_dot_mount()` child named `optic/reddot` at `RAIL_TOP`; `KitExtra` keeps `apply_kits` from treating it as the kit scene having spawned. `ads_pose(kind, dot)` raises the eye to `DOT_LINE` when `GunKit::has_dot()`. Demo build 6.
* **Run 7, examine and item menu** (`inventory_ui.rs`, `items.rs`, `weapons.rs`): right-click opens `InvUi.menu` (`menu_actions` per item: Examine, Use, Unload, Take, Discard; `on_menu`), with a full-screen `Dismiss` catcher behind it; `use_item` holds the old right-click logic. `InvUi.examine` draws `examine_window` (icon up to 120 px per cell, `ItemId::lore`, `examine_stats` using `weapons::gun_info` and `effects`, `used_in` from `RECIPES` and `Piece::cost`, fitted kit parts for the rifle in hand). Esc closes popups before the inventory. Showcase shots 15 (examine) and 16 (menu).
* **Run 8, loot by container** (`items.rs`, `street.rs`, `inventory_ui.rs`): new `LootTable`s `Groceries`, `MedCabinet`, `Tools`, `Wardrobe`, `Suitcase` and `Stash`; `shelf_table` stocks shop and cafe shelves from Groceries and pharmacies from Medical. New container props (Poly Haven): a medicine cabinet or kitchen cupboard on the first back-wall slot (`cupboard`, pharmacy/cafe), a sideboard and a suitcase in flats, a tool chest in garages, and a scav stash (wooden military crate) in garages without a weapon crate plus one at the checkpoint. `Rarity` (`ItemId::rarity`: Rare = gold chain, intel, rifle, raid pack; Uncommon = watch, circuit board, pistol, medkit, packs, 7.62) makes search slower (+0.4 s / +1 s), tints tile borders (gold for rare), and `search_loot` notifies "Rare find" with a pickup sound. Test `every_container_table_turns_things_up`. Showcase shots 17 (pharmacy) and 18 (medicine cabinet open). Demo build 7.
* **Run 9, backs and sides of the buildings** (`street.rs`): the upper-window code is now `upper_windows(face, out, xs, size)` and is used for the front and, through `back_at` (the back face's own frame: x as `wall_pieces` sees it, z into the building), for evenly spaced smaller windows on the back. `side_walls` cuts two small windows per upper floor into each side wall and carries the string course and roof band round the sides and back. `back_dressing` adds a plinth sunk 1 m into the ground, a low parapet with coping, the back door (frame, a painted steel leaf swung out towards the corner with kick plate and push bar, `Kit.steel`), a step, concrete canopy and `security_light`, `drainpipe()` (shared with the front) plus a soil stack on flats and cafes, a cafe kitchen extract duct, an aircon on shop and pharmacy backs, and a yard: searchable metal bin with bags, `crate_stack`, gas bottles (`small_lpg_tank`) at cafes and flats, tyres, drum, jerrycan and `stepladder` at garages. The yard is at street level (`ground = -0.18` below the floor). Showcase shot 19 = back alley where the track comes in.
* **Run 10, searching feel** (`inventory_ui.rs`, `hud.rs`, `showcase.rs`): the "?" tile being searched shows a ring of `RING_DOTS` `SearchDot`s that `search_bar` lights in turn (the thin `SearchBar` is no longer spawned); unsearched tiles keep a dim "?". `search_loot` sets `FreshFind { uid, t }` when an item turns up, `grid_node_hidden` lays a `FreshGlow` over that tile, and `fresh_glow` fades it out over 0.8 s (gold for rare). The F1 help overlay now shows only in `UiMode::Play`. Showcase shot 20 = a search caught halfway (`freeze_search` runs before `search_loot` and pins the state). Demo build 8.
* **Run 11, weathering** (`street.rs`, `tools/make_weather.py`): two decal textures (`assets/textures/weather/streaks.png`, `base.png`: white with the stain in alpha, tiling in u, built from wide Gaussians and blurred so there is no fine detail) become `Kit.streaks` and `Kit.grime` (alpha blend, matte, no shadow). `Builder::stain` lays a quad just off a face with its own u offset. Streaks go under every upper window sill (front, back, sides; stopping above the band below) and under the roof band or parapet on every face; grime rises 0.9 m from the yard on the backs (split round the back door) and sides, laid over the plinth (z -0.036). Regenerate with `python3 tools/make_weather.py`. The plinth is now `Kit.plinth` (the plaster photo painted dark) because the concrete photo read as speckled up close.
* **Character view (20 Dec, Megan's ask at 1:25 PM)** (`items.rs`, `inventory_ui.rs`, `weapons.rs`, `settings.rs`, `icons.rs`): `Inventory.slots: [Option<Item>; 5]` indexed by `Slot` (Primary, Secondary, Sidearm, Axe, Pick; `Slot::accepts`: rifles in primary/secondary, pistol, hatchet, pickaxe), `#[serde(default)]` so old saves load. `Inventory::add` fills an empty slot that takes the item first, `stow` is grids only; `find`/`find_mut`/`first_of`/`weight`/`drain_all` include slots; `equip`/`unequip`/`equip_from_grids`. Number keys draw a slot (Action::Rifle = primary on 1, Pistol = sidearm on 2, Hatchet 3, Pickaxe 4, new Action::Secondary on 5); an empty slot first takes a matching item from the grids. The inventory's left column is now CHARACTER (470 px): a portrait (`assets/icons/character.png`, `tools/render_portrait.py`, Rocketbox soldier in its idle pose, `icons::portrait()`) beside `gear_slot`s for the five slots plus rig and backpack (`GearSlot`). Click/drag onto a slot (`drop_on_gear`), click/drag off (`pick_from_slot`, `held_slot` returns a fumbled drag), right-click an equipped item for `slot_actions` (examine, hold/put away, unload, unequip, discard); grid weapons and tools get Equip (`equip_from`). Tooltips cover slots (`hover_gear`). Both rifles share the one `GunKit` on the view model for now. Test `weapons_and_tools_go_to_their_slots`. Showcase shot 21 = character view. The mini map (`minimap.rs`, `MapRoot`, `show_in_play`) hides outside Play/Dead so the wider inventory never sits under it. Shipped in demo build 9 (1:50 PM) with run 11.

* **Megan's 2 PM asks (20 Dec), demo build 10 at 2:50 PM** (`building.rs`, `hud.rs`, `items.rs`, `player.rs`, `weapons.rs`, `world.rs`, `inventory_ui.rs`, `icons.rs`, `models.rs`):
  * **Building**: it "didn't work" because the cost notice went to the notification feed under the mini map, the player starts with no materials, LMB also fired and R also reloaded. `BuildState.fail` holds the last failure for `hud::build_panel` (bottom centre: title, keys from `settings::key_name`, 10 `BuildCard`s, `BuildCost`, `BuildStatus`); `BuildAssets.ghost_short` (amber) when unaffordable. Cheaper pieces, harvests 5..9. `weapons::not_building` gates melee; `aim_and_fire` returns early in build mode; `animate_view_model` lowers the weapon. `HOLDOUT_DEV_KIT=1` gives a raid pack and 200 wood/100 stone etc. (`items::starter_for_run`).
  * **Survival panel** (`hud.rs`): `Bar(i)` rows with icons from `assets/icons/hud/` (`tools/make_hud_icons.py`), gradient fill, `BarTrail` damage trail, state words, pulse when low, `LoadText`. Notifications moved to top 246 (under the mini map).
  * **Weight** (`items::Load`, `LoadTier`): comfy = 35 kg + pack/rig `load_bearing()`, heavy = comfy+20, max = comfy+40; `speed()`, `stamina_drain()`, `can_sprint()` used in `player::movement`. `inventory_ui::load_label`/`load_meter`. Test `load_is_forgiving_and_packs_help`.
  * **Packs and rigs**: new `ItemId`s AssaultPack, FieldRucksack, DuffelBag, TacticalVest, PlateCarrier, ArmorCarrier (appended, so saves still load); `ItemId::armour()` scales damage in `player.rs`. Loot in Military, Civilian (duffel) and Scav tables. Icons rendered by `tools/render_icons.py` from Sketchfab models (`sketchfab:<name>` sources, `SKETCHFAB_DIR`).
  * **Sketchfab downloads**: 31 models Megan approved, in `Game Project/incoming/sketchfab/<name>/` (model.glb + info.json with author and licence), listed in `docs/MODEL_SHORTLIST.md`. Downloading needs her API token (not stored anywhere persistent) and `api.sketchfab.com` in the environment allowlist. Credit each one in CREDITS.md and the F1 help when it goes in.
  * **Gear on the character**: `tools/render_loadout.py` renders `assets/icons/loadout/base.png` (Rocketbox soldier_05, plain ACU) and one 320x680 layer per gear piece with the body as a holdout (`primary`, `secondary`, `sidearm`, `hatchet`, `pickaxe`, each pack and rig). `icons::loadout_layer`/`worn_layer`; the CHARACTER portrait (160x340) stacks base, secondary, primary, backpack, pickaxe, rig, sidearm, hatchet. Test `character_layers_line_up`. The sling bag has no layer.
  * **Tools and pistol**: Poly Haven `hatchet`, `picke_dirty_01` and `service_pistol` (`models::parts_placed`, `service_pistol_place/_muzzle`, `PistolSlide`); the pickaxe has its own hip pose leaning forward. Scavs still use the old Quaternius pistol.
  * Scheduled improvement task turned off at Megan's request (14:47); she'll set a new one up later.
  * **Next**: bring in the downloaded guns (start with AK-74M, AKS-74U, MR-133, VSS, and the Makarov as the PM pistol): normalise each in Blender to the AK kit frame (rear sight at origin, -Z forward) so `ARMS_RIFLE` fits, per-gun stats/ammo/loot/icons.

* **New guns and vest refit (20 Dec), demo build 11 at 3:40 PM** (`arsenal.rs`, `weapons.rs`, `items.rs`, `audio.rs`, `hud.rs`, `inventory_ui.rs`, `icons.rs`, `tools/build_gun.py`, `tools/render_loadout.py`, `tools/render_icons.py`):
  * **Gun pipeline**: `tools/build_gun.py preview|export` (Blender) takes a Sketchfab glb from `Game Project/incoming/sketchfab/` and writes `assets/guns/<name>.glb` in grip space: metres, +Y up, muzzle -Z, origin at the top-centre of the pistol grip, bore centred on x = 0. Each `GUNS` spec gives grip and sight points read off the `preview` side view (cm grid), bore height, parts to drop and `flip` for guns modelled backwards. Then add a `GunModel` to `arsenal::MODELS` (sight height, muzzle point); `grip()` and `ads_pose()` place it so `ARMS_RIFLE`/`ARMS_PISTOL` hold the grip and aiming puts the sight line on the eye. Test `aiming_puts_the_sight_line_on_the_eye`.
  * **New guns**: `HandKind` Ak74m, Aks74u, Mr133, Vss, Makarov; `GunStats` gained `auto`, `pellets`, `pellet_spread`, `per_shell` (the MR-133 fires 8 pellets with falloff and reloads shell by shell). Items appended: Ammo545, Ammo12g, Ammo9x39, Ammo9x18 and the five guns; `items::GUNS`, `is_long_gun`/`is_handgun` for slots, loot and recipes. `audio` adds `shotgun` and `suppressed` shots. The gun glbs load at runtime, so the demo zip needs `assets/guns/*.glb`. `HOLDOUT_DEV_KIT=1` carries the AK-74M and VSS; `=2` puts the AKS-74U, MR-133 and PM (in hand) in the slots.
  * **Vests** (`render_loadout.py`): arms posed 11 degrees out (`ARMS_OUT`), straps laid over the shoulders by raycasting onto the body (`strap_onto_shoulders`), anything inside the body pushed out (`push_out_of_body`). The plate carrier is now 00amza's vest pack (`keep="Vest_Vest_0"`); Megan rejected the old one's hoop round the neck and wants straps clearly over the shoulders.
  * **Next**: per-gun arm poses (left hand on the MR-133 pump), per-gun slung layers in the character view, modding for the new guns, more guns (the Saiga-9 needs a ~5 degree tilt fix; the M1911 download is field-stripped).

* **Film grain removed (20 Dec), demo build 12 at 4 PM** (`sky.rs`, `settings.rs`, `menu.rs`, `rtx.rs`, `world.rs`, `terrain_mat.rs`, `shaders/terrain.wesl`, `procgen.rs`): no `ScreenSpaceAmbientOcclusion` anywhere (it re-noises every frame and leans on TAA; it crawled like grain in motion), `DebandDither::Disabled` on the camera, `vis_range` margins are zero-width (Bevy's crossfade is a 4x4 ordered dither), `Settings.rtx` is never loaded as on (Solari has no denoiser), terrain normal strength 0.6 and roughness >= 0.85, and the dead `grain_texture` is deleted. The settings row is now "Anti-aliasing" (TAA/FXAA); F7 toggles it. Don't add any of these back.

## Known issues and things to tune

1. **Lighting on real hardware.** The fog fix was tuned in a software renderer. If fog is too strong or too faint, change the `0.03` factor and clamp in `sky::update_lighting`, or the density in `camera_components`.
2. **View-model clipping.** The view models are children of the single world camera (near plane 0.03). If they clip into walls, use the two-camera `RenderLayers` approach from Bevy's `examples/camera/first_person_view_model.rs`.
3. **Performance.** About 2,600 trees at roughly 3,000 triangles each, plus ferns, branches and streamed grass. If it's slow, lower the tree count or card count in `trees.rs`, the grass `RADIUS` or `CLUMPS_PER_CHUNK` in `grass.rs`, or the shadow cascade distance (150 m). The game uses about 5.5 GB of RAM in the software renderer; on a real GPU most of that is in video memory.
4. **Mouse lock.** It is applied when `UiMode` changes (`player::cursor_lock`). Locking from the first frame may need a click on some platforms.
5. **Small known gaps:** scav bodies never despawn; the raid check is `hour == 23` (it could be skipped at very high time speeds); foundations don't destroy the walls on top of them; door open/closed state isn't saved; `Piece::is_edge` and a few fields are unused; in the showcase, scavs can still shoot the "invulnerable" player, which tints night shots red.

## Suggested next steps

1. Play it on the real machine (`cargo run --release --features rtx`), tune fog, exposure and sound levels.
2. DLSS Ray Reconstruction for the RTX mode (denoising and upscaling).
3. Realism, next: rifle-holding and death animations for the scavs (Mixamo has free ones, but needs Megan's Adobe sign-in, then retarget to the Rocketbox skeleton), a realistic pistol, gun parts as loot items with the bench saved per rifle, a splat-map terrain shader, a scanned tent, and recorded sounds.
4. Per-limb health, bleeding and painkillers, and magazines as items: the Tarkov depth.
5. Hunger and thirst are there; add cooking at the campfire and water purification.
6. Multiplayer later: keep simulation and presentation split, move `Inventory` from a resource to a per-player component, and replicate with `bevy_replicon` or `lightyear`.
