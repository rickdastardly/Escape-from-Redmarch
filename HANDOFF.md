# Holdout: handoff notes

Single-player, first-person survival base-builder in Rust on **Bevy 0.20.1**. The look is meant to be gritty and realistic, like Escape from Tarkov, and the code is laid out so multiplayer can be added later.

## Where things stand

| Area | Status |
|---|---|
| Compiles | **Yes**, with and without `--features rtx`. Only dead-code warnings. |
| Unit tests | **175 pass** (`cargo test`), over the rules of inventory, magazines, skills, ballistics, sound, saves, tasks and more. |
| Launched | **Yes**, in a software renderer (Mesa lavapipe under Xvfb): the screenshot tour runs to the end with no panics, in both raster and ray-traced mode. Not yet played on a real GPU. |
| Screenshots | `HOLDOUT_SHOWCASE=shots cargo run` produces the tour. Software rendering is slow and grainy, so judge final colour on real hardware. |

### Session 4 (20 Dec 2026): real guns and textured arms

* **Modular AKM** (`guns.rs`, `assets/guns/ak_kit.glb`). Built by `tools/build_ak_kit.py` from suspensy's AKMN and AKMN ZENITCO (Sketchfab, **CC-BY-4.0: the credit must stay in the game**, see the F1 help and `assets/textures/CREDITS.md`). Real scale, 2k PBR textures, 46k to 84k triangles depending on parts. Both source models share the receiver, so every part from either fits one base. Each glTF node is one part named `slot/option`. A `GunKit` component on the scene root picks an option per slot (`AK_SLOTS`), and `apply_kits` shows only those nodes. Slots: muzzle (slant brake or none), handguard (wood or LIDER with rails), foregrip (RK-1, LIDER only), top rail (B-13), sight (micro red dot, B-13 only), pistol grip (bakelite or RK-3), stock (wood, PT-1 or none), magazine (steel or US Palm).
* **Modding bench:** press M with the rifle out. The gun turns side-on, the arms hide, Up/Down picks a slot and Left/Right swaps the part. Not saved yet, and parts aren't inventory items yet.
* **Scavs** carry the same kit with a random build.
* **First-person arms** are scanned gloves and sleeves ("Gloves for fps game" by bobeer, CC-BY-4.0), one mesh per weapon in `assets/characters/arms/<weapon>.glb` in that weapon's view-model space, sharing one KTX2 material (`guns::ARMS`). `tools/dump_guns.py` writes each weapon's triangles to `.npz`, then `tools/pose_hands.py` places the right hand, then the left against gun and right hand, using a voxel distance field so nothing passes through anything (worst overlap about 1.5 mm). Add a gun by adding its pose to `POSES`. The AKM has three pairs (wood, rail, foregrip) that `guns::KitArms` picks between.
* The pistol is still the Quaternius low-poly model; it needs a realistic replacement. The `ak-47.zip` the owner supplied (ikagogava, CC-BY-4.0, 95k triangles, one texture set, no named parts) is unused for now.

### Session 3 (19 Dec 2026): realism pass

the owner's feedback was that it looked low-res and low-budget. The blocky procedural vegetation and props are gone:

* **Scanned 3D models (`models.rs`).** Poly Haven CC0 glTF models are embedded in the binary and parsed with the `gltf` crate at startup (no asset server, so the world is still populated synchronously). Mossy rocks (13 shapes, 2k textures) for boulders and ore (ore is the same rock, rust-tinted), ferns, grass, stumps, fallen logs, dead branches, a stone fire pit for campfires, a wooden supply crate (replaces the duffle bag) and an old military crate. Credits in `assets/textures/CREDITS.md`.
* **New trees (`trees.rs`).** Procedural firs built like game trees: a tapered trunk with Poly Haven fir bark, and whorls of drooping branches covered in alpha-tested cards that show photographed fir twigs from Poly Haven's `fir_tree_01` atlas. About 3,000 triangles per tree, 10 variants. The scanned trees themselves are 8 to 17 million triangles each, far too heavy to scatter. Felled trees fall with their needles and leave a scanned stump.
* **Streamed grass (`grass.rs`).** Grass clumps are merged into one mesh per 16 m chunk and only chunks within 60 m of the camera exist (a whole map of grass ran out of memory). Chunks are seeded by position, so grass is the same when you come back.
* **Draw distance.** Small clutter uses `VisibilityRange` (branches 45 m, ferns 70 m, stumps 120 m, logs 160 m).
* **Exposure.** Daytime exposure is EV 13.8 (was 13, which overexposed anything with a real-world albedo) and the sky light is 1.8×. The terrain colour was raised to match (`detail_material(..., 1.7)` in `terrain.rs`).
* **RTX:** alpha-tested materials (needles, grass, ferns) are now left out of the ray-traced scene, because Solari doesn't read alpha masks and would treat every card as a solid square. They still render; they just don't cast ray-traced shadows.
* **Clear image.** the owner disliked the film grain: the grain overlay (`hud.rs`) and chromatic aberration are gone, and the vignette is much lighter (`sky.rs`). RTX mode can still look speckled because Solari has no denoiser yet.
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

### RTX mode (`--features rtx`, F8)

Hardware ray-traced lighting through **Bevy Solari**: direct light, soft shadows and multi-bounce global illumination, replacing shadow maps, SSAO and the environment map. It needs a GPU with hardware ray queries (NVIDIA RTX, AMD RX 6000+, Intel Arc).

* It is on by default when the GPU supports it; F8 toggles it; `HOLDOUT_RTX=0` starts with it off. Without the feature, or on an unsupported GPU, F8 just says so.
* Every opaque shadow-casting mesh gets a `RaytracingMesh3d` that points at a stripped copy (Solari needs exactly position, normal, UV and tangent with u32 indices). The visible mesh keeps its vertex colours. Grass, view models and ghosts are left out.
* Solari ignores point lights, so each campfire gets an invisible emissive sphere only the ray tracer sees.
* Every opaque material renders **deferred**, with or without RTX, so the camera always has the deferred prepass (a missing prepass panicked in `bevy_pbr::prepass`).
* Known limits: no denoiser yet, so it's grainy; distance fog isn't applied in RT mode (the atmosphere's aerial perspective still is); bounce light off vertex-coloured meshes is untinted.
* **Next:** DLSS Ray Reconstruction (Bevy's `dlss` feature). It needs NVIDIA's DLSS SDK, and in this environment its `bindgen` dependency didn't compile, so it was left out rather than shipped untested.

### Sound (`audio.rs`, `clips.rs`, `hearing.rs`)

The sounds are recordings in `assets/audio/`, one folder per kind (`footsteps/concrete`, `weapons/shots/ak545`, `weapons/foley/rifle`, `ambience`...). `clips::Bank` reads whatever is there when the game starts and plays a folder's files at random, never the same one twice running. **To add or replace a sound, drop a .wav in its folder** and run `python3 tools/audio_normalize.py`, which trims it, sets its loudness and makes the .ogg (`--watch` keeps doing it as files arrive). Where a folder holds several kinds of sound, the start of the name says which (`mag_in.ogg`, `mag_out.ogg`; `near_`, `far_` and `own_` for shots).

* It's Bevy's own `AudioPlayer` with a source of our own (`clips::Voice`), not kira: each voice has live `Knobs` for loudness and a low-pass cutoff, plus pitch, delay and a room tail.
* `hearing::between` counts what's in the way in brick walls, trying round the sides and over the top as well as straight through. `hearing::Path` turns that and the distance into loudness and cutoff. Gunfire arrives late, at the speed of sound.
* Footsteps: `ground::under` casts a ray down and names the surface. Pitch and loudness vary by 6%, load makes a step lower and louder, and cloth and buckles shift with it.
* Gameplay code asks for sounds with the `Sfx` message; reload sounds are timed by `audio::cues` to the hand animation.
* `Settings::mix` holds a slider each for guns, hands and feet, the world and voices; `audio::sort_of` says which one a folder answers to.
* Untested by ear: the build machine has no audio device. Levels will need tuning by someone who can hear it.
* Every recording's source and licence is in `assets/textures/CREDITS.md`.

### The map (`carto.rs`, `minimap.rs`, demo build 27)

* **The sheet** (`carto.rs`): drawn once, on a background thread, on the first frame, from the terrain and everything in `Colliders`: 2048 px for 400 m, with mips. Walls are drawn where a solid box reaches from the floor past head height, so doorways come out as gaps by themselves. New buildings need nothing but a footprint in `street::footprints` or `village::footprints` for their floor colour. `HOLDOUT_MAP=/tmp/m.raw cargo test it_draws` writes the sheet (raw RGBA) without starting the game.
* **What you build** is on a second, small sheet (`carto::plan`), redrawn when `BaseInfo` changes.
* **Panes** (`minimap::Pane`): a piece of the sheet on screen, turned and zoomed by `shaders/map.wesl`, which also draws the rim, your view and task areas. The mini map and the M screen (`journal.rs::explore`) are each one pane, and `pins` puts the same `Marks` on both. To mark something new, push a `Mark` in `gather`; pictures are in `assets/icons/map.png` (`tools/map_icons.py`).
* **Who you know about** is `Contacts`: seen in front of you with nothing in the way, or heard. `Settings::map_scavs` 2 marks everyone near.

### How scavs fight (`ai.rs`, demo build 27)

* `find_cover` returns a `Cover`: a spot out of sight (`at`), a spot a step away with a clear shot (`peek`), and whether it's `low` (stand up to shoot instead of stepping out). It works out candidates behind trees, rocks, long boxes (walls and cars, near either end) and small ones, then checks the likeliest with rays. There's no path finding: they run straight there, so it skips anything with a wall or a car in the way, or that would take them right past you.
* `Scav::peek` is the in and out. They stay in while suppressed, reloading or dressing a wound.
* `think` spreads the word when one of them sees you, and sets `rush` when your gun's out of action. `act` does the pinning fire, flanking, healing and looking round. `shout` is what they want to call out; `voice.rs` says it if nobody else is talking.
* `Skill::at` is the difficulty setting.
* **Finding the way** (`nav.rs`): squares of 0.4 m, each looked at once (is there floor, is there room for a body) and kept until something solid near it comes, goes, opens or shuts (`Colliders::changes`). `Route::steer` gives the direction to walk now; at most one new route is worked out per frame. Straight lines are tried first, so in open country it costs next to nothing. Raiders only follow a route that gets all the way there: if your base is shut, they come through the wall.
* **Trying it without the game**: the tests run whole fights in a second. `HOLDOUT_FIGHT=/tmp/f cargo test a_fight` also writes where everyone went, and `tests/market_row.txt` is the real street's walls (`HOLDOUT_WALLS=<file>` with `HOLDOUT_LOOK` writes such a file for wherever the view is).

### Save and load (`save.rs`)

**Everything is kept on the server and nothing on the player's PC** (the owner's decision, 29 Dec). Your own game (`src/save/solo.rs`) uses a world like the shared ones, named "Single player" with only you in it: the launcher makes it (`Pass::alone` in `launcher/src/net.rs`), leaves it off the Co-op page, and hands it to the game in `REDMARCH_SOLO`. Without a login or a connection the menu says so and there's nothing to play. If the line drops in play, the last save goes up when it's back, and quitting waits for it. An old `saves/holdout.ron` goes up once and is then deleted; if the server already has a game, the further one is played and the other goes in `saves/older`. The server turns down a save less than four seconds after the last on the same line, so the newest waits its turn (`APART`), and it hangs up on anything over 2 MB. The tests run against a stand-in that does the same; `the_real_server` in `launcher/src/net.rs` and in `solo.rs` (both ignored) run against the real one, on this machine. With `HOLDOUT_SKIP_MENU` and no server, saves are only kept in memory. What's below about the file is from before.

F5 saves, F9 loads, autosave every 3 minutes while playing. The last save loads automatically on start (`HOLDOUT_NEW=1` for a fresh world; never during the showcase). The file is RON at `saves/holdout.ron`, written to a temp file then renamed.

Kept: day and time, player position and look, health, energy and hydration, the whole inventory (with loaded rounds), respawn point, and every player-built piece with its damage and storage contents. `Structure` now carries its `Plan` so pieces can be rebuilt exactly. Not kept: trees, rocks, loot crates and scavs, which start fresh.

## Controls

All keyboard keys can be rebound in Settings (Esc > Settings > Controls); they're saved in `saves/settings.ron`. Defaults:

| Key | Action |
|---|---|
| Esc | Pause menu (resume, save, settings, quit); closes the inventory or the modding bench |
| WASD | Move |
| Shift | Sprint |
| C (and Left Ctrl, optional) | Crouch. Hold it and turn the mouse wheel for how low |
| Space | Jump |
| Mouse / RMB | Look / aim down sights |
| LMB | Fire or swing |
| R | Change magazine, or press loose rounds in by hand if none is loaded (rotates the held item in the inventory; rotates the piece in build mode) |
| B | Rifle fire mode |
| 1 / 2 / 3 / 4 | Rifle / pistol / hatchet / pickaxe |
| H | Holster |
| M | Modding bench for the rifle (Up/Down slot, Left/Right part) |
| E | Interact / search |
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
| `sky.rs` | Overcast HDRI sky or Bevy's procedural `Atmosphere`, one directional light that is the sun by day and the moon by night, cascaded shadows, exposure that follows the time of day, distance and volumetric fog. Camera: HDR, AgX, SSAO, SSR, TAA, subtle bloom, colour grading, light vignette. The day is 32 minutes and nights run at 2× speed. |
| `surface.rs` | 4K scanned materials with relief parallax, and the `Grunge` material extension (`shaders/surface.wesl`): world-space wear, puddles, texture-size setting. |
| `calm_shaders.rs` | Patches Bevy's SSAO, SSR, volumetric fog and parallax shaders so none of them use per-frame noise. |
| `devview.rs` | `HOLDOUT_LOOK=<file>`: a script can move the live camera and switch effects. |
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
| `street.rs` | The high street, about 90 m south of spawn (+Z, down on the mini map) along a dirt track: 13 buildings (shops, pharmacies, flats, garages, cafes) with searchable shelves, cabinets and boxes, wrecked vehicles, bins, a scav checkpoint with weapon crates, power poles. Road markings, repairs and gutter dirt are drawn by `surface.wesl` (`SurfaceKit::mark_road`); kerb stones are `kerb_mesh`. Flattened into the terrain; two scav camp points. |
| `minimap.rs` | Mini map (relief, street, hostiles within 110 m, your base) and the red hit-direction markers round the crosshair. |
| `terrain_mat.rs` + `shaders/terrain.wesl` | The ground: eight Poly Haven layers in three KTX2 texture arrays (`assets/textures/ground`, built and colour-matched by `tex_pipeline ground`), blended by vertex weights and each layer's height. Tracks and lanes are drawn per pixel from `path_map` (distance across, along, direction, stoniness): ruts, puddles, weeds, verges. |
| `scans.rs` + `shaders/wire.wesl` | Scanned vehicles, power poles and skips (`assets/vehicles`, from `tools/build_vehicles.py`; `tools/number_plate.py` repaints the BMW's plate before its textures are packed), their colliders and loot, and the overhead cables, which are never drawn thinner than a pixel. |
| `showcase.rs` | F12 screenshots, plus the `HOLDOUT_SHOWCASE` scripted tour. It stages a base, gives you gear, keeps the player invulnerable, and shoots forest, scav camp with ADS, base at evening, lake, camp at night, inventory and build mode. |

## Session 4b (20 Dec): street, menus, settings, NPCs

* **High street** (`street.rs`): the first lootable point of interest, a short walk south of spawn (down on the mini map) along a worn track. New loot tables `Medical` (pharmacies) and `Industrial` (garages).
* **Front end** (`menu.rs`, `settings.rs`): intro, main menu, loading screen, pause, settings with graphics options and key rebinding. `UiMode::Menu` pauses virtual time.
* **Scavs** now draw from eight Rocketbox characters with 2k body and head textures: three soldiers and five civilians in tracksuits, work gear and a woodsman's outfit.
* **Terrain**: rock layer is now ambientCG Rock036 (the old one looked like a brick wall), forest floor Ground078, mud is gravel dirt.

## Overnight runs (20 Dec)

Hourly improvement runs while the owner sleeps; player-facing notes are in `PATCH_NOTES.md`.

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
* **Character view (20 Dec, the owner's ask at 1:25 PM)** (`items.rs`, `inventory_ui.rs`, `weapons.rs`, `settings.rs`, `icons.rs`): `Inventory.slots: [Option<Item>; 5]` indexed by `Slot` (Primary, Secondary, Sidearm, Axe, Pick; `Slot::accepts`: rifles in primary/secondary, pistol, hatchet, pickaxe), `#[serde(default)]` so old saves load. `Inventory::add` fills an empty slot that takes the item first, `stow` is grids only; `find`/`find_mut`/`first_of`/`weight`/`drain_all` include slots; `equip`/`unequip`/`equip_from_grids`. Number keys draw a slot (Action::Rifle = primary on 1, Pistol = sidearm on 2, Hatchet 3, Pickaxe 4, new Action::Secondary on 5); an empty slot first takes a matching item from the grids. The inventory's left column is now CHARACTER (470 px): a portrait (`assets/icons/character.png`, `tools/render_portrait.py`, Rocketbox soldier in its idle pose, `icons::portrait()`) beside `gear_slot`s for the five slots plus rig and backpack (`GearSlot`). Click/drag onto a slot (`drop_on_gear`), click/drag off (`pick_from_slot`, `held_slot` returns a fumbled drag), right-click an equipped item for `slot_actions` (examine, hold/put away, unload, unequip, discard); grid weapons and tools get Equip (`equip_from`). Tooltips cover slots (`hover_gear`). Both rifles share the one `GunKit` on the view model for now. Test `weapons_and_tools_go_to_their_slots`. Showcase shot 21 = character view. The mini map (`minimap.rs`, `MapRoot`, `show_in_play`) hides outside Play/Dead so the wider inventory never sits under it. Shipped in demo build 9 (1:50 PM) with run 11.

* **the owner's 2 PM asks (20 Dec), demo build 10 at 2:50 PM** (`building.rs`, `hud.rs`, `items.rs`, `player.rs`, `weapons.rs`, `world.rs`, `inventory_ui.rs`, `icons.rs`, `models.rs`):
  * **Building**: it "didn't work" because the cost notice went to the notification feed under the mini map, the player starts with no materials, LMB also fired and R also reloaded. `BuildState.fail` holds the last failure for `hud::build_panel` (bottom centre: title, keys from `settings::key_name`, 10 `BuildCard`s, `BuildCost`, `BuildStatus`); `BuildAssets.ghost_short` (amber) when unaffordable. Cheaper pieces, harvests 5..9. `weapons::not_building` gates melee; `aim_and_fire` returns early in build mode; `animate_view_model` lowers the weapon. `HOLDOUT_DEV_KIT=1` gives a raid pack and 200 wood/100 stone etc. (`items::starter_for_run`).
  * **Survival panel** (`hud.rs`): `Bar(i)` rows with icons from `assets/icons/hud/` (`tools/make_hud_icons.py`), gradient fill, `BarTrail` damage trail, state words, pulse when low, `LoadText`. Notifications moved to top 246 (under the mini map).
  * **Weight** (`items::Load`, `LoadTier`): comfy = 35 kg + pack/rig `load_bearing()`, heavy = comfy+20, max = comfy+40; `speed()`, `stamina_drain()`, `can_sprint()` used in `player::movement`. `inventory_ui::load_label`/`load_meter`. Test `load_is_forgiving_and_packs_help`.
  * **Packs and rigs**: new `ItemId`s AssaultPack, FieldRucksack, DuffelBag, TacticalVest, PlateCarrier, ArmorCarrier (appended, so saves still load); `ItemId::armour()` scales damage in `player.rs`. Loot in Military, Civilian (duffel) and Scav tables. Icons rendered by `tools/render_icons.py` from Sketchfab models (`sketchfab:<name>` sources, `SKETCHFAB_DIR`).
  * **Sketchfab downloads**: 31 models the owner approved, in `Game Project/incoming/sketchfab/<name>/` (model.glb + info.json with author and licence), listed in `docs/MODEL_SHORTLIST.md`. Downloading needs her API token (not stored anywhere persistent) and `api.sketchfab.com` in the environment allowlist. Credit each one in CREDITS.md and the F1 help when it goes in.
  * **Gear on the character**: `tools/render_loadout.py` renders `assets/icons/loadout/base.png` (Rocketbox soldier_05, plain ACU) and one 320x680 layer per gear piece with the body as a holdout (`primary`, `secondary`, `sidearm`, `hatchet`, `pickaxe`, each pack and rig). `icons::loadout_layer`/`worn_layer`; the CHARACTER portrait (160x340) stacks base, secondary, primary, backpack, pickaxe, rig, sidearm, hatchet. Test `character_layers_line_up`. The sling bag has no layer.
  * **Tools and pistol**: Poly Haven `hatchet`, `picke_dirty_01` and `service_pistol` (`models::parts_placed`, `service_pistol_place/_muzzle`, `PistolSlide`); the pickaxe has its own hip pose leaning forward. Scavs still use the old Quaternius pistol.
  * Scheduled improvement task turned off at the owner's request (14:47); they'll set a new one up later.
  * **Next**: bring in the downloaded guns (start with AK-74M, AKS-74U, MR-133, VSS, and the Makarov as the PM pistol): normalise each in Blender to the AK kit frame (rear sight at origin, -Z forward) so `ARMS_RIFLE` fits, per-gun stats/ammo/loot/icons.

* **New guns and vest refit (20 Dec), demo build 11 at 3:40 PM** (`arsenal.rs`, `weapons.rs`, `items.rs`, `audio.rs`, `hud.rs`, `inventory_ui.rs`, `icons.rs`, `tools/build_gun.py`, `tools/render_loadout.py`, `tools/render_icons.py`):
  * **Gun pipeline**: `tools/build_gun.py preview|export` (Blender) takes a Sketchfab glb from `Game Project/incoming/sketchfab/` and writes `assets/guns/<name>.glb` in grip space: metres, +Y up, muzzle -Z, origin at the top-centre of the pistol grip, bore centred on x = 0. Each `GUNS` spec gives grip and sight points read off the `preview` side view (cm grid), bore height, parts to drop and `flip` for guns modelled backwards. Then add a `GunModel` to `arsenal::MODELS` (sight height, muzzle point); `grip()` and `ads_pose()` place it so `ARMS_RIFLE`/`ARMS_PISTOL` hold the grip and aiming puts the sight line on the eye. Test `aiming_puts_the_sight_line_on_the_eye`.
  * **New guns**: `HandKind` Ak74m, Aks74u, Mr133, Vss, Makarov; `GunStats` gained `auto`, `pellets`, `pellet_spread`, `per_shell` (the MR-133 fires 8 pellets with falloff and reloads shell by shell). Items appended: Ammo545, Ammo12g, Ammo9x39, Ammo9x18 and the five guns; `items::GUNS`, `is_long_gun`/`is_handgun` for slots, loot and recipes. `audio` adds `shotgun` and `suppressed` shots. The gun glbs load at runtime, so the demo zip needs `assets/guns/*.glb`. `HOLDOUT_DEV_KIT=1` carries the AK-74M and VSS; `=2` puts the AKS-74U, MR-133 and PM (in hand) in the slots.
  * **Vests** (`render_loadout.py`): arms posed 11 degrees out (`ARMS_OUT`), straps laid over the shoulders by raycasting onto the body (`strap_onto_shoulders`), anything inside the body pushed out (`push_out_of_body`). The plate carrier is now 00amza's vest pack (`keep="Vest_Vest_0"`); the owner rejected the old one's hoop round the neck and wants straps clearly over the shoulders.
  * **Next**: per-gun arm poses (left hand on the MR-133 pump), per-gun slung layers in the character view, modding for the new guns, more guns (the Saiga-9 needs a ~5 degree tilt fix; the M1911 download is field-stripped).

* **Film grain removed (20 Dec), demo build 12 at 4 PM** (`sky.rs`, `settings.rs`, `menu.rs`, `rtx.rs`, `world.rs`, `terrain_mat.rs`, `shaders/terrain.wesl`, `procgen.rs`): no `ScreenSpaceAmbientOcclusion` anywhere (it re-noises every frame and leans on TAA; it crawled like grain in motion), `DebandDither::Disabled` on the camera, `vis_range` margins are zero-width (Bevy's crossfade is a 4x4 ordered dither), `Settings.rtx` is never loaded as on (Solari has no denoiser), terrain normal strength 0.6 and roughness >= 0.85, and the dead `grain_texture` is deleted. The settings row is now "Anti-aliasing" (TAA/FXAA); F7 toggles it. Don't add any of these back (SSAO came back on 21 Dec in a noise-free form, see below).

* **Photoreal materials, lighting and camera (21 Dec evening)** (`surface.rs`, `shaders/surface.wesl`, `calm_shaders.rs`, `sky.rs`, `street.rs`, `settings.rs`, `menu.rs`, `rtx.rs`, `devview.rs`, `tools/tex_pipeline`):
  * **Loader**: `surface::pbr_material(&assets, &Set4k)` turns a set from `assets/textures/pbr` into a `StandardMaterial` with colour, normal, packed ORM (roughness, metal and occlusion), `depth_map` and `ParallaxMappingMethod::Relief { max_steps: 4 }`. Each `Set4k` const says how many metres a repeat covers and how deep the relief is. If the files are missing, `SurfaceKit::set` falls back to the old JPEG materials.
  * **Wear**: `SurfaceMaterial = ExtendedMaterial<StandardMaterial, Grunge>`. World-building code keeps using `Handle<StandardMaterial>` and registers the worn ones through `SurfaceKit`; `wear_in` swaps them on spawn. `surface.wesl` lays UVs out in world space (so courses join across wall pieces), then adds soft grunge at two sizes, fading, rain streaks, a turned second copy of ground textures, and puddles. Brick can't be turned, so patches of wall slide the texture by whole courses instead (`Set4k::shifts`, found by autocorrelating the depth map). `Finish` consts (`Wear::WALL`, `RENDER`, `PAVING`, `ROAD`...) set the strengths and how much fine contrast to calm away.
  * **Camera** (`sky::camera_components`, `dress_camera`): HDR, AgX, depth, normal and deferred prepasses, SSAO, SSR, volumetric fog, and the overcast HDRI as `Skybox` + `EnvironmentMapLight` (or the procedural atmosphere). Settings add and remove each part live. `OVERCAST_NITS` and `OVERCAST_SUN` set the cloudy light; `ExposureState.daylight` feeds indoor probes.
  * **No noise** (`calm_shaders.rs`): SSAO, SSR, volumetric fog and parallax in Bevy 0.20.1 are patched by exact text replacement when their shaders load (fixed sample patterns, mirror ray plus a fixed blur disc for reflections, no temporal jitter). The SSR patch also fixes a Bevy bug: surfaces too rough for reflections got the environment map's highlights twice, which washed everything out. It also swaps Bevy's ray march for one that only accepts surfaces the ray really crosses, so reflections don't have frayed edges. The march ignores the reflecting surface itself (far puddles are seen edge-on and used to hit themselves), treats distant things as thicker, spends up to 192 steps on the first `SSR_REACH` (40 m) of the ray (64 coarse steps drew stripes under eaves), and stops there, because distant firs glittered in small puddles. `sky::grading` keeps shadows, midtones and highlights identical because Bevy 0.20 mixes the wrong pair at the shadow cutoff and draws hard contours. It gets its contrast from `gamma` and `gain`, not `contrast`: Bevy's `contrast` subtracts a flat amount, which made everything under 4% grey pure black. White balance is `temperature` plus `tint`; temperature alone turns nights teal. If a Bevy update changes the text, `CalmShaders::ok` keeps that effect off and `patches_fit_this_bevy` fails. **the owner hates film grain: check two still frames ~30 s apart before changing any of this.**
  * Opaque materials are now always deferred (SSR needs it, and Solari does too), so F8 no longer swaps renderers. Solari only reads `StandardMaterial`, so worn surfaces get a `SurfaceProxy` child with the plain material.
  * `HOLDOUT_TEXTURES=0/1/2` = 1K/2K/4K. `HOLDOUT_LOOK=<file>` lets a script move the live camera, set the hour and switch effects (see `devview.rs`). In the software renderer the first two minutes show flat haze while pipelines compile.
* **Vehicles, ground, roads, walls and hands (22 Dec)**: see the rows for `terrain_mat.rs`, `scans.rs` and `street.rs` above. The `plaster` and `paving` themes in `tools/tex_pipeline/themes.json` are shipped at 2K (`size`). `HOLDOUT_LOOK` also takes `ads` and `hold=<weapon>`. **Shipping:** `assets/textures/ground`, `assets/textures/street`, `assets/vehicles` and `assets/characters/arms` are loaded from disk, so a build needs them next to the exe (without `ground` the terrain isn't drawn). The demo is three zips that merge: `demo-windows` (exe, characters, guns, voices, sky, grunge, `ground`, `street`), `4K-textures` (unchanged since build 17: the 8 older sets, one of them, `cracked_concrete`, no longer used) and `vehicles-and-walls` (vehicles, `Road015C`, `Bricks097`, `brick_wall_001`, the 5 plasters and `concrete_tiles_02`). The project folder refuses files near 1 GB, hence the split.

## Overnight 22 Dec (the owner's list, 2:32 AM)

She asked for improvements all night, "MORE like Tarkov without being an exact copy", with screenshots, in this order. The hourly task works down this list. **No sound work**: that's for daytime, with her. Never add grain, noise or dithering.

- [x] Meds: `health.rs`, `body_hud.rs`. Check the treatment bar in play.
- [x] Gun physics: `ballistics.rs`, jams in `weapons.rs`. Check in play.
- [x] Movement and aiming: lean, prone, vault, pace, arm stamina in `player.rs`. Check prone and vault in play.
- [x] Modular guns: `guns.rs`, `bench.rs`, `optics.rs`, `tools/build_attachments.py`. Check every gun with its parts on.
- [x] Inventory: `inventory_ui.rs`.
- [x] Main menu, pause, settings: `menu.rs`.
- [x] Intro: `cinema.rs`, and the furnished shelter in `shelter.rs`.
- [x] Textures and graphics pass (villages, forest, shop interiors, night light), then a grain check.
- [x] Demo build 19 (add `assets/guns/attachments.glb` to the demo zip), patch notes, screenshots from 48 on.
- [x] Base building (demo build 20): `building.rs`, shapes in `carpentry.rs`.
- [ ] Trailer and website: on hold. the owner is making the trailer elsewhere from `trailer/`.

### Notes on tonight's systems

- **Fire** (`fire.rs`, `shaders/fire.wesl`): one card mesh, four materials (flames, sparks, ember bed, smoke). `fire::burn(commands, parts, root, at, size)` sets any entity alight; campfires use size 1, the oil drums on Market Row 0.6. A fire's light is scaled with the camera's exposure so it shows at dusk and doesn't blow out at night.
- **Camp tents** (`camp.rs`): built from code, follow the ground under them; the door is on the local -Z side.
- **Scav moves**: `tools/scav_clips.py` makes `assets/characters/scav_clips.glb` (three rifle-carrying clips, three falls) from Rocketbox's own idle, walk and run. If a carry offset changes there, change `carry()` in `ai.rs` to match. The demo zip needs the file.
- **Scav fighting** (`ai.rs`): `flinch`, `mag`/`reload_t`, `flank`, and `hear_shots` now brings friends to a fight. A lit torch at night is seen from 75 m instead of 30.
- **Trading** (`trade.rs`): prices from `ItemId::value()`, stock seeded by day and trader, 2.5% off per finished task (25% at most). A test checks you can't buy something and sell it back at a profit.
- **Dusk**: `update_lighting` in `sky.rs` sets the exposure from how bright the picture should be next to midday (`bright`), so evenings really get dark.
- **Edge of the map**: `world.rs` plants coarser firs (`trees::far_fir`) on the steep rim, with their own random seed so nothing else moves.
- **Grenades** (`grenade.rs`; fireball, dust, smoke and scorch are kinds 4 to 6 in `fire.wesl`): send a `Throw` message and it flies. `blast()` works out who the fragments reach. Scavs' sight checks `smoked()`. The two models are in `attachments.glb`. The blast sound is a slowed-down shotgun until the sound session.
- **Skills** (`skills.rs`): `learn` watches what the player does, `apply` sets `Player::knack` and `Inventory::back`. To add a skill: a `Skill` variant, its text, a line in `learn` and a field in `Knack`. Saved as eight numbers.
- **Cooking**: `Station::Fire` recipes work near any `Flame` (`Stations` in `inventory_ui.rs`). Water, tea and lake water leave an `EmptyBottle`, which E fills at the lake.
- **Free look**: `Player::glance` turns the camera only; `gun_turn` is where bullets go, `gun_view()` where the gun is drawn.
- **Death**: `Outing` in `player.rs` keeps the cause, time and count; `collapse` drops the camera; the screen is `death_screen` in `hud.rs`.
- **Controls screen**: `controls()` in `hud.rs` groups the key bindings for F1.
- **Modding screen**: the gun, backdrop and lamps are drawn at a fifth of their size, right in front of the eye (`SMALL` in `bench.rs`), so walls and ground can't cut into them.
- **Inventory pictures**: after `tools/render_icons.py`, run `tools/lift_icons.py`: it brightens black guns and optics so they show on the dark tiles.
- **Bodies**: `director` in `ai.rs` keeps six (`MAX_BODIES`) and clears the furthest beyond 45 m.
- **Building** (`building.rs` for rules, `carpentry.rs` for shapes): every piece is made board by board into one mesh per material (`Stuff`), with its collision boxes in `carpentry::boxes`. Walls come in three makes (`Make`); stone, steel and sandbags use `ColKind::Rampart`, which stops bullets and can still be broken. Corner posts are kept by `corners`, and `hold_up` drops whatever has lost its foundation or frame. To add a piece: a `Piece` variant, its text and cost, a `shape` and `boxes`. `HOLDOUT_YARD=x,z` puts one of everything there.
- **Gun feel** (`gunfeel.rs`): `Struck` (from `ballistics.rs`) makes a hole and dust, `Ejected` (from `weapons.rs`) throws out a case. Holes are placed with a ray against the visible meshes, then parented to what they hit. Ports and throws per gun are in `port`. See it with `HOLDOUT_LOOK` words `burst=0.6 freeze=1.5`.
- **Hands and moving parts** (`gun_anim.rs`): each `assets/characters/arms/<weapon>.glb` is split into a right arm (with the gun) and a left arm that moves. Magazines, bolts, slides and the pump are found by node name (`NAMED`) or, where a gun is one lump, by the box of a loose piece (`CUT`). `swap`, `feed`, `look`, `rack` and `pumped` give a `Pose` for a moment from 0 to 1; where the hand goes on each gun is in `works`. Look at any moment with the `HOLDOUT_LOOK` words `reload=0.65`, `check=0.5`, `clearjam=0.5` and `dry`. Point the view at the sky (pitch 1.25) for a quick clear picture.
- **Hands for treating, eating and drinking** (`aid.rs`): `act(item, u)` gives where both hands, the item and the dressing are at a moment from 0 to 1. Items and dressings come from `tools/build_aid.py` (`assets/items/aid.glb`, `wraps.glb`), the four hands from `tools/pose_hands.py` (`aid_thin`, `aid_mid`, `aid_wide`, `aid_arm`; the arms source is bobeer's "Gloves for fps game"). Order: build_aid, pose_hands, then build_aid's `wraps` form, which fits the bandage to the sleeve. See any moment with the `HOLDOUT_LOOK` word `aid=bandage@0.5`.
- **Helmets and worn gear** (`ai.rs::dress`): `Slot::Head` holds a helmet; `ItemId::helmet()` is its rating and `ballistics::through_armour` / `ai::hit_scav` use it for head hits. `assets/characters/worn.glb` has the three helmets, three vests and two packs, each in the space of the bone it rides on (`WORN=... tools/render_loadout.py` writes it along with the character layers; `basebare` is the figure without his cap). `HOLDOUT_GEARED=1` dresses every scav; `HOLDOUT_LOOK` takes `wear=steelhelmet`. Saves with five slots still load (`some_slots`). `tools/fit_packs.py` moves the two packs against a scav's back and lays their straps over his shoulders (`--look x.png` draws the result); run it on a fresh `worn.glb`, once.
- **Clothes** (`tools/dress_soldiers.py`): run it on the original glbs only (from `tools/rocketbox_to_glb.py`, or a build 21 zip); twice over is too dark.
- **The Sexton** (`ai.rs`): `Role::{Scav, Sexton, Guard(leader)}` on each `Scav`; `spawn_gang` puts the three on Market Row and `director` brings them back two days after the Sexton dies. `HOLDOUT_GANG=1` has them there at once. The task is `hp_s41` (`Kill(sexton: true)`), the voice lines are `sexton_*`.
- **The L1A1** (`Slr`): `tools/build_slr.py` makes `assets/guns/slr.glb` from a file with two rifles in it; both patterns of furniture and both magazines are nodes in that one file, shown or hidden in `guns.rs::dress_guns`. Its cocking handle is `Role::Handle` in `gun_anim.rs`: it moves in reloads but not when firing. The railed cover is `rail_cover` in `tools/build_attachments.py`.
- **Locks** (`locks.rs`): a `Locked` on a container keeps `player.rs::interact` out until `Lock::key` is in your bags, or `strike` (called from `weapons.rs::melee`) has broken it. `work_locks` writes the prompts and opens what gave way. Breaking in sets `Player::clatter`, a noise that fades within a second, which `ai.rs` hears like footsteps. Locked so far: medicine cabinets (`Lock::Cabinet`), garage gun crates (`Crate`) and the grocers' safes (`Safe`), all placed in `street.rs::furnish`. The safe comes from `tools/build_safe.py`.
- **Power** (`power.rs`): generators burn `Structure::fill` seconds of fuel while `on`; `Power` lists the running ones, and `Power::live(at)` says if a spot has current. Floodlights are a `SpotLight` (`Beam`) that follows its post, with shadows for the nearest two. The radio only matters to `ai.rs::director`, which settles each raid at 20:00 (`Director::omen`) and tells you if one is listening, and to `minimap.rs`. The scanned machines are added to a piece's mesh list in `building.rs::scanned`. `HOLDOUT_YARD=x,z` has all four, running.
- **Sleep** (`rest.rs`): `UiMode::Asleep` with `DayClock::speed` turned up to about an hour a second once the screen is dark. Anything that fills, burns or grows with time should multiply by `clock.speed.max(1.0)`, as the rain barrel and generator do. `hours_from` decides how long, `restless` what stops you.
- **Quick slots** (`quick.rs`): `Quick` holds four item kinds, keys are `Action::Quick1` to `Quick4`. In the inventory the key binds what the mouse is over (`InvUi::hover`); in play it sets `Medic::request`, the same way as clicking a body part does. Saved as `SaveFile::quick`.
- **Supply drops** (`airdrop.rs`): `hour(day)` says when one comes (odd days, 9:30 to 16:00). `fall` brings the crate down, then makes it a `LootBox` called `NAME`, starts the smoke (`FireMaterial::column`) and sends two to four scavs in. The parachute's lines are a set of meshes, thicker with distance, so they never break into dots. A `Search` objective with `drop: true` counts only these. `HOLDOUT_DROP=x,z` brings one down at once; the trailer asks through `ASK`.
- **Food you eat in your hands** (`aid.rs` `SNACKS`): `tools/build_snacks.py` bakes the goods models down to `assets/items/snacks.glb`. Run `tools/mend_tangents.py` on it afterwards. The hammer that's in your hand while building is `aid::hammer`.
- **Things to find, and where** (`goods.rs`): `also` says what each sort of container has in it, `LOCAL` what a territory has more of. To add an item: an `ItemId` at the very end (co-op sends them by number), a line in `GOODS`, a drawing in `tools/goods_icons.py`, a line in `icons.rs`, a place in `also`, and a model in `tools/build_snacks.py`'s `FINDS` if it's to lie about (`-- finds OUT.glb`, then `mend_tangents.py`, to `assets/items/finds.glb`). Computers are in `computers.rs`: `Joiner::rig` says where one goes (`Rig::Office`, `Counter`, `Gaming` or `Rack`), and `household::deliver` draws it from its own sheet (`tools/make_computers.py`, part of it lit) and calls `Builder::computer` for what's in it (`LootTable::Computer`, `Gaming`, `Servers`; numbered from 9,000 so older containers keep theirs). `Builder::loose` leaves one thing out on a desk, a bench or a mantelpiece; the `On...` tables may only name things `drops::small` has a shape for, which a test checks. Loose things are `Stocked` from `mason::LOOSE` up, so containers keep their numbers in old saves. `Ledger::luck` makes each new game's loot its own (`HOLDOUT_LUCK=<n>` picks one; in co-op it comes from the world's name).
- **What finds are for**: `trade::collects` says what each trader is after (it sets most of their swaps and pays more); `uses.rs` has the right-click uses (cleaning a gun, following a survey map to a buried bag); `locks::opener` lets bolt cutters stand in for the crate key; `Inventory::repairs` halves the metal if you carry a socket set or files; `jobs.rs` has the lists the radio asks for. `Builder::on_top` leaves something on a prop.
- **Doors, gates and lids** (`building.rs` `DoorHinge`, `lids`): all swing on `spring.rs`'s `Spring::swing`, which has weight, knocks against the frame and says when it has shut, so the sound falls on that moment. A storage box is three meshes: box, `Lid` and `Full` (what's in it, hidden while it's empty).
- **Jobs on something other than yourself** (`health.rs`): set `Medic::work` to what with, the item it uses up and the thing it's done to. It runs like a bandage (hands from `aid::act`, noises from `aid::sounds`, given up if you walk off), and `Finished` says when it's done. A jerrycan into a truck or a generator and a spanner on an engine work this way.
- **Nothing happens all at once**: `building::JustPut` drops a new piece into its place, `drops::Falling` is what you've let go of, `gym::step_up` and `Player::climb_out` carry your view on to a thing and out of a truck, and `rest::recline` lies you down. Each has a test that it never jumps.
- **Gun rack** (`rack.rs`): a storage piece whose first four long guns are spawned on its hooks (`carpentry::RACK_ROWS`) with their parts, whenever its `LootBox` changes.
- **Trees** (`trees.rs`): `Geo::trunk` makes the trunk with roots and an uneven girth; its luck comes from rolls already made, so changing it doesn't move the forest. Bark is `tools/bark_make.py` on Poly Haven's `bark_brown_02`.
- **Look over your gun**: `Hands::inspect` counts up, `hands_over` in `weapons.rs` eases the pose; `inspect=<s>` shows it.
- **Pinned down**: `under_fire` in `player.rs` turns near misses into `Player::pinned`, which adds sway and darkens the edges of the picture.
- **Resting the gun**: `gun_rest` in `weapons.rs` looks for something just under or beside the barrel while you aim and stand still. `Player::rest` (0 to 1) then cuts sway, recoil and arm strain.
- **Filming** (`trailer.rs`): shaders are compiled on the spot while filming, each shot holds still until its scenery is in, and `name:69` in `HOLDOUT_TRAILER` stops a shot early. On a slow computer `HOLDOUT_SHADOW_MAP=2048` and `HOLDOUT_FOG_STEPS=40` nearly halve the time a frame takes, and `HOLDOUT_TIMES=1` logs how long each render pass took.
- **Test display**: under Xvfb the window sometimes stays black after start. It isn't still loading: change the window's size with `xdotool windowsize` and it draws.
- `HOLDOUT_LOOK` has new words: `parade` (scavs in front of you), `fell` (shoots them), `trade=mara|corwin`, `skills`, `glance=1.1`, `dead`, `boom`, `fog`, `pin` with `freeze=<s>` to stop time for the picture, and the log says `settled` once a view has had time to draw.

### Demo build 26 (22 Dec, evening): movement, guns, sound, skills

- **Springs** (`spring.rs`): one exact damped spring, the same at any frame rate. The gun, the lean, the crouch and the landing all hang on these.
- **The rig** (`rig.rs`): the gun as a weight on springs (`swing`, `sway`, `climb`, `push`, `roll`, `carry`, `wall`, `aim`). Where the springs are is where the gun is, for the picture and for the bullets.
- **Ergonomics** (`guns.rs`): a number per gun and part. It sets `aim` time, sway and how fast arms tire.
- **Muzzle** (`weapons.rs`, `ballistics.rs`): rounds start at the muzzle and converge on what the sights are on. If something is in front of the muzzle they hit that.
- **Movement** (`player.rs`): speed eases in and out by weight carried and by what's underfoot. `ground.rs` has grip and going for each surface.
- **Magazines** (`mags.rs`): items with `loaded` rounds. `spare` finds the best one to put in, `change` swaps it and hands back the old one, `one_round` presses a round in or out. `Hands::thumb` is pressing rounds into the gun's own magazine. `HOLDOUT_LOOK` word `thumb` shows it.
- **Deeds** (`deeds.rs`): systems write a `Deed` for anything worth something. `skills.rs` turns them into practice, `level.rs` into experience. To make something count, write a `Deed`.
- **Skills** (`skills.rs`): 28 of them, ten ranks each. `Player::knack` holds what they come to; the rest of the game reads only that. Pictures come from `tools/skill_icons.py`.
- **Levels** (`level.rs`): `needs(n)` is the curve, `OPENS` what each opens, `trusted_with(item)` the level a trader wants, `kit(level)` what you get up with. `HOLDOUT_LOOK` words: `level=N`, `learned`, `risen`, `skills`.
- **Trailer tools** (`trailer/`): shots and edit are data now. See `trailer/README.md`.

### Demo build 28 (23 Dec): the big map, fights, hands, keys, speed

- **The map** has its own note, `docs/MAP.md`: read that first.
- **Scavs' bodies** (`limbs.rs`, `ai.rs`): legs, hips, spine, arms and head are posed each frame on top of the clips: stepping the way they're actually going, leaning into turns, flinching, kneeling, reloading.
- **Your hands** (`reach.rs`, `gun_anim.rs`): `Reach` puts the left hand on what you use. Magazines are taken out, looked at, filled and put back by the hands for every gun.
- **The gun display** (`gun_hud.rs`) says only what you'd know: a rough amount until you check with T.
- **Keys** (`settings.rs`, `quick.rs`): settings files carry `keys`, and `moved` gives anyone still on an old default the new one. Nothing is ever put on 4 to 8 for the player.
- **Stance** (`player.rs`): crouch depth and quietness are both 0 to 1, set with the wheel while the key is held.
- **Task goals that are done, not fetched** (`errands.rs`): work, hold, leave, find, and kills with conditions.
- **Staying up** (`safety.rs`): a crash is written to `logs/` and said in a message box; running out of graphics memory restarts the game on lower settings.
- **Staying fast** (`smooth.rs`): watches the frame time and steps through `rungs` of quality, cheapest to lose first. `HOLDOUT_RUNG=0..5` holds one still.
- **Sound through walls** (`hearing.rs`, `Colliders::crossings`): the line walks the grid cell by cell and stops once the answer can't change. Two sounds are measured again each frame.
- **Looks** (`surface.rs`, `town.rs::ways`): each town has its own walls and roofs. A `Set4k` with no relief is shipped at 2K. `tools/pack_tree.sh` decides what ships.
- **Installer** (`installer/`): a small program of its own that fetches the newest release's zip, picks up where it left off, checks every file, keeps saves, and can remove the game again.
- **Automatic players** (`monkey.rs`, `dry_run.rs`): see "Checking it" in the map note.

## Known issues and things to tune

1. **Lighting on real hardware.** The fog fix was tuned in a software renderer. If fog is too strong or too faint, change the `0.03` factor and clamp in `sky::update_lighting`, or the density in `camera_components`.
2. **View-model clipping.** The view models are children of the single world camera (near plane 0.03). If they clip into walls, use the two-camera `RenderLayers` approach from Bevy's `examples/camera/first_person_view_model.rs`.
3. **Performance.** About 2,600 trees at roughly 3,000 triangles each, plus ferns, branches and streamed grass. If it's slow, lower the tree count or card count in `trees.rs`, the grass `RADIUS` or `CLUMPS_PER_CHUNK` in `grass.rs`, or the shadow cascade distance (150 m). The game uses about 5.5 GB of RAM in the software renderer; on a real GPU most of that is in video memory.
4. **Mouse lock.** It is applied when `UiMode` changes (`player::cursor_lock`). Locking from the first frame may need a click on some platforms.
5. **Small known gaps:** the raid check is `hour == 23` (it could be skipped at very high time speeds); door open/closed state isn't saved; in the showcase, scavs can still shoot the "invulnerable" player, which tints night shots red.

## Suggested next steps

1. Play it on the real machine (`cargo run --release --features rtx`), tune fog, exposure and sound levels.
2. DLSS Ray Reconstruction for the RTX mode (denoising and upscaling).
3. Weather, more building types to search, and the next territory.
4. Go through the sounds by ear with the owner and set their levels.
5. Multiplayer later: keep simulation and presentation split, move `Inventory` from a resource to a per-player component, and replicate with `bevy_replicon` or `lightyear`.
