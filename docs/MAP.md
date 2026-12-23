# The big map

Written 23 December 2026, for demo build 28. `HANDOFF.md` covers the rest of the game.

## Where it stands

Hollow Pines is four kilometres across: the city of Pinewick, five towns (Kestrel Cross, Harrow End, Coldwater, Stagmere, Dunmoor), sixteen villages, twelve farms, four filling stations, three sawmills, four Garrison depots, three churches and sixteen scav camps. That's 1,061 buildings, all open to search. The machinery is finished, and new places are a line in a file.

The aim is a map you can travel through for a long time: hundreds of towns and eight big cities over eight territories, one finished before the next starts. No film grain, noise, dithering or speckled textures, ever.

## Adding or moving a place

Everything outside the middle 400 metres is one data file, `assets/map/hollow_pines.ron`. Metres: +x is east, +z is south, (0, 0) is the clearing by the shelter. Change a line and it's done: `src/region.rs` works out the streets, plots, tracks and fields from it, always the same way for the same `seed`.

```ron
towns:    [ (name: "Dunmoor", at: (-790, 1200), heading: -0.25, streets: 3, blocks: 3, floors: 3, seed: 16) ],
villages: [ (name: "Oxlade", at: (-1060, 700), heading: 1.0, length: 72, seed: 25) ],
roads:    [ (name: "Moor Road", points: [Gate("Kestrel Cross", South), At(-560, 470), At(-740, 980), Gate("Dunmoor", North)]) ],
spots:    [ (kind: Farm, name: "Low Farm", at: (-1120, 1560), seed: 50) ],   // or Station, Sawmill, Depot, Church, Camp
lakes:    [ (name: "Reed Mere", at: (1720, 560), r: 80) ],
```

- Every `seed` must be different: it's also how saves remember what was emptied, and how a town gets its own look.
- A new **town** needs a line in `ways()` in `src/town.rs` saying which bricks, renders and roofs it's built from. Villages pick one of four sets by their seed.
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

## Next

1. The second territory, Cinderbrook, as its own `.ron` file. `REGION` in `region.rs` is one fixed plan today: it needs to become whichever territory you're in, with a loading screen between them.
2. New kinds of building: a school, a police station, a hospital, a railway halt, a warehouse you can get lost in. Each is a `Build` in `region.rs` and a function in `town.rs`.
3. Something to drive. Four kilometres is a long walk.
4. About 480 more tasks across the eight territories.

## Rules that save time

- Every random number has a seed, or things move when the player comes back.
- Reuse materials. A 4K set is about 64 MB on the card. Sets that nothing names in `surface.rs` aren't shipped.
- Real people, brands and existing games' places, names and art stay out.
