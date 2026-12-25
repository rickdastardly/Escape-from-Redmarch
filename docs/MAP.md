# The big map

Brought up to date 24 December 2026, for demo build 30. `HANDOFF.md` covers the rest of the game.

## Where it stands

The map is sixteen kilometres across, in twelve territories, one file each in `assets/map/`. Hollow Pines is in the middle. Four lie between it and the cities: the Barrows, High Harrock, the Weald and Greyfield. Round the outside are the Cinderlands, the Merrow coast, the Orrin vale, the Sallow fen, the Marches, the Wells and the Varn flats. It's all one place, with no loading between them.

Pinewick, the market city, is in Hollow Pines. The other seven are five to ten minutes' drive from it and from each other, with villages, farms and the rest all the way: Cinderbrook (foundries), Queenswell (pale terraces and a grand avenue), Saint Orrin (on a hill behind walls), Fort Aldous (round a star fort), Port Merrow (docks and cranes), Varnholt (under cooling towers) and Sallowmere (sinking into the marsh). Their `cities:` lines say exactly where.

Saves from before build 30 are for a map half as wide. `region::moved` and `save::widen` put what was in them where its ground went, so don't change either. Places that came with build 30 have seeds from 1000 up (`region::LATER`).

The ground's heights are kept in pages (`terrain::Heights`): every 2 m where something's built, every 4 m in open country. The roads the shader paints are in pages too (`terrain_mat::path_map`).

Each city has a plan of its own, and none is a copy of another. No film grain, noise, dithering or speckled textures, ever.

## Adding or moving a place

Everything outside the middle 400 metres is in those files. Metres: +x is east, +z is south, (0, 0) is the clearing by the shelter. Change a line and it's done: `src/region.rs` works out the streets, plots, tracks and fields from it, always the same way for the same `seed`.

```ron
towns:    [ (name: "Dunmoor", at: (-790, 1200), heading: -0.25, streets: 3, blocks: 3, floors: 3, seed: 16) ],
villages: [ (name: "Oxlade", at: (-1060, 700), heading: 1.0, length: 72, seed: 25) ],
roads:    [ (name: "Moor Road", points: [Gate("Kestrel Cross", South), At(-560, 470), At(-740, 980), Gate("Dunmoor", North)]) ],
spots:    [ (kind: Farm, name: "Low Farm", at: (-1120, 1560), seed: 50) ],   // or Station, Sawmill, Depot, Church, Camp
lakes:    [ (name: "Reed Mere", at: (1720, 560), r: 80) ],
```

- Every `seed` must be different: it's also how saves remember what was emptied, and how a town gets its own look.
- A new **town** needs a line in `ways()` in `src/town.rs` saying which bricks, renders and roofs it's built from. Villages pick one of four sets by their seed.
- `HOLDOUT_LANDS=<folder>` tries map files numbered `0.ron` to `11.ron` in the tests, without building again.
- `cargo test region` says in words what's wrong: a building on top of another, a road through a house or a lake, two places too close.
- `cargo test region_picture -- --ignored` draws the whole plan to `/tmp/region.ppm`.
- Then run the automatic players below, and look at it.

The middle 400 metres (shelter, Market Row, Ashcombe, Thornby, three camps) is still laid by hand in `street.rs`, `village.rs` and `world.rs`. Early tasks name exact spots there, so leave it be.

## How it works

| What | Where | How |
|---|---|---|
| The plan | `src/region.rs` | Reads the file into `sites` (one building, stretch of street, shed, wall…), `homes` (where people live), `places` (names) and roads |
| Buildings | `src/town.rs`, `src/mason.rs`, `src/street.rs` | `town::draw` writes a site down as a recipe on a worker thread; `mason.rs` puts it up as a few merged meshes. Far off it's a shell, nearer the outside, near you everything with its rooms and loot |
| Woods, rocks, plants | `src/land.rs`, `src/trees.rs` | In 64 m squares. Trees are solid to 260 m; far ones are baked pictures out to 820 m |
| Grass | `src/grass.rs`, `shaders/grass.wesl` | Blades in 8 m beds, out to 74 m, thinning with distance |
| Ground, roads, tracks | `src/terrain.rs`, `src/terrain_mat.rs`, `shaders/terrain.wesl` | Squares, finer near you. The shader paints roads and tracks from the plan |
| Water | `shaders/water.wesl` | Dark, with ripples that fade before they get smaller than a pixel |
| People | `src/homes.rs` | They turn up at 108 to 168 m and leave at 240 m, 13 at once, 18 where a task sends you |
| What you've emptied | `town::Looted`, `src/save.rs` | By building and box. Filled again after three days |
| The maps | `src/carto.rs`, `src/minimap.rs` | Drawn from the plan. New places turn up by themselves |

Near and far versions swap outright, never faded or dithered.

## Checking it

- **Random player:** `HOLDOUT_MONKEY=<seed>,<minutes>` presses keys at random all over the map without drawing anything. Look for `panicked` in the log.
- **Dry run:** `HOLDOUT_MONKEY=tasks` goes everywhere a task sends you and does what it asks. Lines start `DRY ok` or `DRY bad`. Run it after any change to tasks or the map.
- **Frame time:** `HOLDOUT_MONKEY=walk,<x>/<z>` walks about there and says how long the processor takes over a frame. The middle of Pinewick is 7 ms on the slow server we build on. Keep it there.
- **Graphics memory:** `HOLDOUT_MEMREPORT=1`. The middle of Pinewick with 4K textures is 3.6 GB. Keep it under 5 GB: the target card has 8.
- **A look:** `HOLDOUT_LOOK=<file>`, with `x,z,yaw,pitch,hour` in the file, puts the camera there. Change the line and it goes somewhere else.

- **Trucks:** `HOLDOUT_MONKEY=drive,40` drives every truck for 40 seconds. `drops` tries dropping things and dying. `beds` opens and shuts everything in the shelter and sleeps in four beds.
- All of these want `HOLDOUT_SKIP_MENU=1` too, or they sit on the title menu.

## Rules that save time

- Every random number has a seed, or things move when the player comes back.
- Reuse materials. A 4K set is about 64 MB on the card. Sets that nothing names in `surface.rs` aren't shipped.
- Real people, brands and existing games' places, names and art stay out.
