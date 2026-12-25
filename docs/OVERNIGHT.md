# Hand-off: build 28.3 and the big map

Written 24 December 2026, 01:35 (UK time). `HANDOFF.md` says how the game works and `docs/MAP.md` how the map does. This says what has changed since 28.2, what hasn't been checked, and what comes next.

## Where it stands

- `main` is 28.2, which is released. This branch, `overnight-handoff`, is 28.2 plus the unfinished 28.3.
- It compiles with Rust 1.97.1 (1.97.0 is too old) with no warnings, as a development build without `rtx`.
- **`cargo test` has not been run on this branch.** Run it first. 28.2 had 190 tests passing.
- A release build with `--features rtx` was made from 28.3 before the last edits listed below. It hasn't been made again since.
- `BUILD` in `src/menu.rs` and the README still say 28.2.

## Done in 28.3

- **Your own body** (`src/own_body.rs`, `src/limbs.rs`, `assets/characters/own_body.glb`, made by `tools/build_own_body.py`). The body sits further back and lower, so a vest no longer fills the view.
- **In the pickup** your knees reach the front of the bench and your boots are by the pedals (`Skeleton::sit`). Seen in the game and right.
- **Tail and brake lamps** (`lamps()` in `src/drive.rs`). They sit on the model's own lamps, but burnt out to white. They're now a fixed dim red, because the deferred path draws a glow as it is, whatever the exposure.
- **A driver for outside shots** (`AtTheWheel` in `src/limbs.rs`).
- **Clean-up:** 33 warnings gone, all of them code or fields nothing used. `assets/models/guns/pistol.glb` and `assets/textures/gun_wood` are no longer used by anything, and are still there.
- **For testing:** `HOLDOUT_FPS=1` logs the frame rate every two seconds (turn vertical sync off first). `do=` in a `HOLDOUT_LOOK` file also walks you about on foot. The `rtx` build no longer panics when the automatic players run it without a screen (`monkey::blind`).

## Not checked yet

- The red of the tail lamps, by night, by day and braking. The last pictures were taken with the lights off: they need `truck=0 do=light` on a line of its own before the first `bytruck=0`.
- Your boots when you stand and look down (`TALL` in `own_body.rs` went from 0.80 to 0.765), walking, sprinting, jumping, climbing, and your shadow in open sun. In a `HOLDOUT_LOOK` run, going from `truck=0` to a view on foot left you in the seat, so do those in a run of their own.
- The driver seen from outside.
- Whether footsteps and the camera's bob still feel right with the longer strides (`p.bob` in `player.rs`).
- Frame rate, on any card. It ran on an RTX 3070 Laptop with 8 GB at 1920x1080 with ray tracing off, using at most 3.7 GB of graphics memory, and never crashed. That's four short runs, not a long one.

## Known bugs

- `HOLDOUT_MONKEY=drive,40`: pickups 2 and 8, by (-1000, 338) and (260, 1530), went less than 60 m. The blind driver steers straight for the next one, so it has probably hit something. Not looked into.
- The inside of the upper sleeves is jagged where the arms' mesh folds, looking down from the driver's seat. It was there before 28.3.
- At 18.6 h it's nearly black, while 22 h is moonlit. Dusk may want more light.

## What to build next, in order

Fix any crash before starting the next thing. Keep a build that runs at every step, and add to `PATCH_NOTES.md` as each thing is checked.

1. Finish the checks above. Then the automatic players: `drops`, `tasks`, `drive,40`, and several `<seed>,<minutes>`.
2. A much larger map, big enough to need a vehicle, with cities that each look and feel different and a wide choice of places for a base. The plan is below.
3. Vehicles: far better looking interiors, and storage in every one (the pickup's bed already has it).
4. Hostile factions, winning people over, and a faction and territory of your own.
5. Hundreds of tasks spread over every place on the map. There are 126 now. `HOLDOUT_MONKEY=tasks` plays them all.
6. Skills with a detailed picture, and words that say how each upgrade works and what it gives. Then the inventory, animations, building and textures.
7. Speed: the aim is 200 frames a second on an RTX 3080 without plainer textures.
8. A better installer, a new trailer, and screenshots of what's new.
9. Long play sessions on the finished build, looking for crashes.

## The plan for the map

None of this is written yet.

**Size.** `HALF` in `src/terrain.rs` from 2048 to 4096 makes it 8 km across, four times the land. What has to follow it:

- `terrain.rs`: the mountains start at 1560, 1620 and 2010 m, and the passes at 1500 m. Make those distances in from `HALF`. The height grid goes from 17 to 67 MB.
- `shaders/map.wesl`: `LAND` is 4096 and has to be `HALF * 2`.
- `terrain_mat.rs`: the road map covers all the land in 2048 pixels. At 8 km that's 4 m a pixel, too coarse for the shader to find a road's middle, and 4096 pixels of `Rgba32Float` is 256 MB. Store only the 64 m tiles with a road in them (34 x 34 pixels each, one spare along the edges), with an index in the first rows of the same picture. Change `path_in` in `terrain.wesl` and its twin in the tests to match.
- `carto.rs`: the whole map is one picture of 2048 pixels, so it loses half its detail.
- Sites, roads and the points along a road are `u16`, which is enough.

**One file for each territory.** Keep `hollow_pines.ron` as it is, and lay it first: saves and early tasks know places by their position in its lists. Add a file for each new territory after it, with its own lakes, towns, villages, roads and spots. `Region::lay` then takes a list of files. The roads that leave Hollow Pines at 2036 m carry on into the new land.

**Seven new cities**, which with Pinewick makes eight:

| City | About | What it is |
|---|---|---|
| Cinderbrook | (-2900, 420) | Foundries, chimneys and long brick terraces |
| Saint Orrin | (-500, -2900) | A cathedral on a mound, ring lanes and old stone |
| Port Merrow | (2900, 900) | Docks, cranes and painted fronts round a big lake |
| Varnholt | (200, 2950) | Concrete towers and wide boulevards |
| Fort Aldous | (2750, -2700) | A garrison: walls, barracks and checkpoints |
| Sallowmere | (-2800, 2700) | Shelled and half flooded |
| Queenswell | (-2800, -2500) | A spa town of white crescents and a grand hotel |

Between them about 10 towns, 24 villages and 60 smaller places, with new kinds: quarry, radio mast, scrapyard, bunker, boathouse, windmill, castle ruin, airfield. About 24 are homesteads: marked places that suit a base, each with something of its own.

**Streets that aren't a grid.** Towns today are all one grid of straight streets, and that's what makes them alike. Let a city be a list of lines, straight or curved, and make the pavements from the distance to the nearest line: road out to 4 m, pavement out to 6.5 m, cut into 32 m tiles with marching squares. Junctions at any angle, rings and squares then come out right without a piece for each. Houses go along both sides of a line, turned to face it, wherever they fit (`Site::corners` and an overlap check, as `region_nothing_stands_on_anything_else` does). What asks for `Build::Street` and `Build::Junction` has to learn about the lines too: `carto.rs`, `ground.rs`, `terrain_mat.rs`.

**Landmarks.** One new file with one builder for big buildings: a corridor, rooms on both sides, real stairs (`floor_under` already steps up 0.5 m) and every floor open. From it a hospital, school, police station, town hall, offices, tower block, hotel, railway station and barracks, by size, windows, finish and furniture. Then the odd ones: cathedral, factory with chimneys, dock crane, gas holder, water tower.

**Finishes.** `ways()` in `town.rs` picks the bricks, renders and roofs by the place's seed (11 to 16 are the towns). Give each city its own.

`cargo test region` checks the plan, and `cargo test region_picture -- --ignored` draws it (to `/tmp/region.ppm`).

## What isn't in the repository

- The packed 4K textures (`.ktx2`) under `assets/`. They're in `EscapeFromRedmarch-Windows.zip` on the 28.2 release: copy its `assets` in without replacing any file that's already there.
- `own_body.glb` is here, but hasn't been through `tools/pack_tree.sh` for a release.
- The filmed trailer shots (`trailer/takes28`) and the website aren't here.
- Voices for new tasks need Python, ffmpeg and the Kokoro model (`tools/make_voices.py`), and cutting the trailer needs Python with numpy and Pillow, and ffmpeg.
