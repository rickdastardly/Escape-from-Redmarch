# Texture credits

All textures are from [Poly Haven](https://polyhaven.com) and are CC0 (public domain): free for any use, no attribution required. 1k JPEG colour (`diff`), OpenGL normal (`nor`) and AO/roughness/metal (`arm`) maps.

| Folder | Poly Haven asset | Used for |
|---|---|---|
| `forest_ground_04` | https://polyhaven.com/a/forest_ground_04 | Terrain, under the vertex colours |
| `rock_boulder_dry` | https://polyhaven.com/a/rock_boulder_dry | Boulders, ore, campfire stones |
| `weathered_planks` | https://polyhaven.com/a/weathered_planks | Walls, floors, doors, storage boxes |
| `rustic_stone_wall_02` | https://polyhaven.com/a/rustic_stone_wall_02 | Foundations |

To swap or add a set: drop the three files in `assets/textures/<asset>/` as `diff.jpg`, `nor.jpg`, `arm.jpg` (Poly Haven's "1k JPG" downloads, normal map in GL format), then add a `tex_set!("<asset>")` constant in `src/textures.rs`.

## Tree textures (session 3)

| Folder | Source | Used for |
|---|---|---|
| `fir_twig` | twig atlas from https://polyhaven.com/a/fir_tree_01 (2k, with alpha mask) | Needle cards on the procedural firs (`src/trees.rs`) |
| `fir_bark` | bark from https://polyhaven.com/a/fir_tree_01 (1k) | Tree trunks, campfire logs |

# 3D model credits

All models in `assets/models/` are from [Poly Haven](https://polyhaven.com/models), CC0. Each folder holds the glTF (`model.gltf` + `model.bin`) and its textures renamed to `diff/nor/arm[/alpha].jpg`. Loaded by `src/models.rs`.

| Folder | Poly Haven asset | Used for |
|---|---|---|
| `rock_moss_set_01`, `rock_moss_set_02` | https://polyhaven.com/a/rock_moss_set_01, /rock_moss_set_02 (2k) | Boulders and ore (13 rock shapes) |
| `fern_02` | https://polyhaven.com/a/fern_02 | Forest undergrowth |
| `grass_medium_01` | https://polyhaven.com/a/grass_medium_01 | Streamed grass (`src/grass.rs`), fibre plants |
| `tree_stump_01` | https://polyhaven.com/a/tree_stump_01 | Old stumps, stumps of felled trees |
| `dead_tree_trunk` | https://polyhaven.com/a/dead_tree_trunk | Fallen logs |
| `dry_branches_medium_01` | https://polyhaven.com/a/dry_branches_medium_01 | Branches on the forest floor |
| `stone_fire_pit` | https://polyhaven.com/a/stone_fire_pit | Campfires |
| `wooden_crate_01` | https://polyhaven.com/a/wooden_crate_01 | Civilian supply crates |
| `old_military_crate` | https://polyhaven.com/a/old_military_crate | Military weapon crates |

To add a model: download the glTF 1k (or 2k) from Poly Haven, put it in `assets/models/<id>/` with the names above (Poly Haven ships the alpha mask separately for plants: use its "Alpha" map), add a `model!("<id>")` constant in `src/models.rs`, then use `models::parts` (one mesh per node) or `models::whole` (all nodes merged).

# Characters and guns (session 3)

| Path | Source | Licence | Used for |
|---|---|---|---|
| `assets/characters/soldier_01.glb`, `_03`, `_05` | [Microsoft Rocketbox](https://github.com/microsoft/Microsoft-Rocketbox) `Military_Male_01/03/05`, with its `m_idle_neutral_01`, `m_walk_neutral_01`, `m_run_fast_01` and `m_crouch_idle` motion capture | MIT (keep the copyright notice: "Copyright (c) 2020 Microsoft") | Scavs |
| `assets/models/guns/pistol.glb` | Quaternius "Ultimate Gun Pack" (`pistol-1`), via the [Shooter Asset Library](https://github.com/Touhid-HZ/shooter-asset-library) | CC0 | Pistol (placeholder until a realistic one is in) |
| `assets/textures/gun_wood` | https://polyhaven.com/a/wood_table_worn | CC0 | Pistol grip |
| `assets/guns/ak_kit.glb` | "AKMN" (https://sketchfab.com/3d-models/akmn-8a32337fe2eb4d528f82021d44e13bc8) and "AKMN ZENITCO" (https://sketchfab.com/3d-models/akmn-zenitco-da587952abc9430fb2a2ae731c28daac) by suspensy (https://sketchfab.com/suspensy) | CC-BY-4.0: **credit required** in the game's credits | Modular AKM (player and scavs) |
| `assets/characters/arms_rifle.glb`, `arms_pistol.glb`, `arms_tool.glb` | Microsoft Rocketbox `Military_Male_01` (2k body textures), posed by `tools/pose_arms.py` | MIT | First-person arms |

In-game credit line (CC-BY-4.0): This work is based on "AKMN" and "AKMN ZENITCO" by suspensy (https://sketchfab.com/suspensy), licensed under CC-BY-4.0 (http://creativecommons.org/licenses/by/4.0/). Parts were combined into one kit and re-oriented.

The soldiers were converted from FBX in Blender 4.0 with a script (textures resized to 1k, animations added as named clips). Clips are in alphabetical order in the file: crouch, idle, run, walk.

# Session 4 additions

## Terrain layers (`assets/textures/terrain/`, 2k, from [ambientCG](https://ambientcg.com), CC0)

| Layer | ambientCG asset | Notes |
|---|---|---|
| `grass_*` | Ground037 | Meadow grass |
| `needles_*` | Ground078 | Forest floor (desaturated 25%, tiled to square) |
| `rock_*` | Rock036 | Mossy rock on steep slopes |
| `mud_*` | Ground023 | Gravel dirt: lake shore, the street, the dirt track |

ARM maps are packed from ambientCG's AmbientOcclusion (red) and Roughness (green) maps.

## High street (`src/street.rs`), Poly Haven, CC0

Textures (1k): `clean_asphalt` (road; matte, no normal map, so it never reads as grain), `brushed_concrete_2` (pavements, slabs), `brick_wall_02` and `beige_wall_001` (walls), `bitumen` (roofs), `box_profile_metal_sheet` (garage canopies).

Models (1k glTF in `assets/models/`): `covered_car`, `concrete_road_barrier`, `metal_trash_can` (rusted), `utility_box_01`, `fire_hydrant` (aged), `old_tyre`, `steel_frame_shelves_01`, `drawer_cabinet`, `cardboard_box_01`, `barrel_03`, `rollershutter_door`.

## Sounds (`assets/sounds/`)

Footsteps (grass, snow used as leaf litter, concrete, wood) and body hits (impactPunch): Kenney "Impact Sounds" (https://kenney.nl/assets/impact-sounds), CC0. Converted from OGG to 16-bit mono WAV.

## Characters (session 4)

Scavs now use eight Microsoft Rocketbox characters (MIT): `Military_Male_01/03/05` (soldier_01/03/05.glb), `Male_Adult_17` (scav_tracksuit.glb), `Male_Adult_18` (scav_hoodie.glb), `Gardener_Male_01` (scav_worker.glb), `Delivery_Male_01` (scav_flannel.glb) and `Wood_Male_01` (scav_woodsman.glb). Body and head textures are kept at 2k. Each file also has two aim clips (`aim`, `aim_crouch`) posed by `tools/scav_aim_pose.py`; clip order is aim, aim_crouch, crouch, idle, run, walk.

## Shop interiors (overnight run, 20 Dec), Poly Haven, CC0

Textures (1k): `painted_plaster_wall` (interior walls, tinted per shop), `ceiling_interior` (ceilings), `floor_tiles_06` (shops), `interior_tiles` (pharmacies), `checkered_pavement_tiles` (cafés), `laminate_floor_02` (flats), `garage_floor` (garages). Interior walls and ceilings use no normal maps, so they stay smooth.

Models (1k glTF in `assets/models/`): `CashRegister_01` (tills; its glass part is left out), `long_life_food` (tinned food and cartons on shelves), `medical_box`, `mounted_fluorescent_lights` (strip lights), `WoodenTable_01`, `plastic_crate_01`, `metal_toolbox`, `metal_jerrycan`, `metal_office_desk` (counters and desks), `Sofa_01`.

## Item pictures (`assets/icons/`, overnight run 2)

Rendered with `tools/render_icons.py` (Blender 4.0, Eevee) from Poly Haven models (CC0): `stone_01`, `rock_09` (iron ore, recoloured), `hatchet`, `picke_dirty_01`, `medical_tape` (bandage), `medical_box`, `long_life_food` (stew), `plastic_bottle_gallon` (water), `life_jacket` (chest rig, recoloured), `digital_wrist_watch`, `circuit_board`, `binder_notebook` (intel folder). The rifle and pistol use the game's own gun models. Logs, fibre, cloth, metal parts, ammunition, crackers, packs, banknotes, gold chain and batteries are modelled in the script.

## Street dressing (overnight run 4)

Poly Haven models (CC0): `trashbag` (Trashbag, by Benny Weimer) and `can_rusted` (Can Rusted, by Rahul Chaudhary). Weeds reuse `grass_medium_01`. The shop sign boards in `assets/signs/` are drawn by `tools/make_signs.py` in the DejaVu Sans font (free licence).

## Building fronts (overnight run 5)

Poly Haven models (CC0): `exterior_aircon_unit` (Exterior Aircon Unit, by Monsta3D), `industrial_wall_lamp` (Industrial Wall Lamp, by Kuutti Siitonen) and `outdoor_table_chair_set_01` (Outdoor Table Chair Set 01, by James Ray Cock; its table is kept as `assets/models/outdoor_table` with its own textures). The awning stripes are generated in code.

## Containers (overnight run 8)

Poly Haven models (CC0): `metal_tool_chest` (Metal Tool Chest, by Yann Kervran and John Hutcheson), `painted_wooden_cabinet` (Painted Wooden Cabinet, by Kirill Sannikov), `modern_wooden_cabinet` (Modern Wooden Cabinet, by Patrik Pangerl), `wooden_military_crate` (Wooden Military Crate, by Prabhjinder Singh) and `vintage_suitcase` (Vintage Suitcase, by Maximilian Schuster).

## Building backs (overnight run 9)

Poly Haven models (CC0): `security_light` (Security Light, by Maximilian Schuster), `small_lpg_tank` (Small LPG Tank, by Ulan Cabanilla) and `wooden_ladder_02` (Wooden Ladder 02, by JN_3DPRINTINGNERD).

## Weathering (overnight run 11)

The rain-streak and ground-dirt stains in `assets/textures/weather/` are generated by `tools/make_weather.py` (no outside assets).

## Character picture

`assets/icons/character.png` (no longer shown) is the Microsoft Rocketbox soldier used for `assets/characters/soldier_01.glb` (MIT) rendered by `tools/render_portrait.py`. Since 20 Dec, 3 PM the character view uses `assets/icons/loadout/`: the Rocketbox `soldier_05` (MIT) with one layer per piece of worn gear, rendered by `tools/render_loadout.py`.

## Tools, pistol, packs and rigs (20 Dec, afternoon)

Poly Haven models (CC0): `hatchet` (Hatchet, by James Ray Cock and Ulan Cabanilla), `picke_dirty_01` (Picke Dirty 01, by Dennis Halbeck) and `service_pistol` (Service Pistol, by Mateusz Sadek). These are the hatchet, pickaxe and pistol you hold.

Sketchfab models, licensed [CC Attribution 4.0](https://creativecommons.org/licenses/by/4.0/) unless marked. They are used for the item pictures and the gear on the character; the files are kept in `Game Project/incoming/sketchfab/`.

- Canvas rucksack: "Old Soviet Backpack" by TwilightFox, https://sketchfab.com/3d-models/old-soviet-backpack-bb89dfa7ec13478e85645497dfeafdcd
- Field rucksack: "military_backpack - italian army - free" by InReality Solutions, https://sketchfab.com/3d-models/military-backpack---italian-army----free-2b4e4303a4ec42f69c3c91c16ea72828
- Assault pack: "Military Backpack" by Neslihan Çakmak, https://sketchfab.com/3d-models/military-backpack-06be5c0f15aa4aa3af8ebcc4c83d02a3
- Duffel bag: "Military Duffel bag" by Sousinho, https://sketchfab.com/3d-models/military-duffel-bag-d69478f0c5334e189e98f99e84bbe3e6
- Raid pack: "Tactical Explorer Backpack" by yronthal, https://sketchfab.com/3d-models/tactical-explorer-backpack-adc0e037e7ce458ebd5418ba8f30d22b
- Plate carrier: the plate carrier from "Vest Armor Holster LowPoly GameReady Pack" by 00amza, https://sketchfab.com/3d-models/vest-armor-holster-lowpoly-gameready-pack-7c41d35e505c4057abe60f89537408bd (it replaced "Tactical Plate Carrier Vest - Game Ready" by Exactly, whose tall collar looked wrong when worn)
- Tactical vest: "Modern Tactical Vest / Plate Carrier" by Exactly, https://sketchfab.com/3d-models/modern-tactical-vest-plate-carrier-abe8e567ae72431384ee7535845b6f45
- Armour carrier: "Free - Armor Plate Carrier - Gameready Metahuman" by Karnaval (Sketchfab Free Standard licence), https://sketchfab.com/3d-models/free-armor-plate-carrier-gameready-metahuman-39d3b162b14444d487eb39186268e7a7
- Chest rig: "Military chest rig" by Pieter Ferreira, https://sketchfab.com/3d-models/military-chest-rig-31e7a2e8130d4f41a1c97e2e8327f815

Guns (`assets/guns/`, normalised by `tools/build_gun.py`; item pictures rendered from them):

- AK-74M: "AK-74M Assault Rifle" by FJH, https://sketchfab.com/3d-models/ak-74m-assault-rifle-9084c3bae8224d338103997bc3101480
- AKS-74U: "AKS-74U" by SpatialNeglect, https://sketchfab.com/3d-models/aks-74u-14648d9cf9804cb387f4f88e13850056
- MR-133: "Shotgun MR-133 (animated)" by VITALIY MARUSEV, https://sketchfab.com/3d-models/shotgun-mr-133-animated-567b79c2367e4b0d8090a1bafd7cafcc
- VSS: "VSS Vintorez" by Artem Goyko, https://sketchfab.com/3d-models/vss-vintorez-18e1f60286d346728f650984f4ae70aa
- PM pistol: "Makarov pistol" by FractalStructure, https://sketchfab.com/3d-models/makarov-pistol-706d9e315ed44f8ab140beb9c8325b4b

The other downloads (more guns, pistols, tools) are listed with their licences in `docs/MODEL_SHORTLIST.md` and get credited here as each one goes into the game.

# Escape from Redmarch (demo build 13, 20 Dec, evening)

## Voices (`assets/voices/`)

All spoken lines (intro narration, Mara, Corwin, Kestrel on the radio, scav callouts) are synthesised offline with [Kokoro-82M](https://huggingface.co/hexgrad/Kokoro-82M) (Apache 2.0) through `kokoro-onnx` (MIT), by `tools/make_voices.py`. Voice presets: bm_george (narrator), bf_emma (Mara), am_michael (Corwin), af_heart (Kestrel), am_fenrir, am_onyx and bm_daniel (scavs). No noise or crackle is added; the radio voice is only band-limited.

## Type (`assets/fonts/`)

Barlow and Barlow Condensed by Jeremy Tribby, [SIL Open Font Licence 1.1](https://openfontlicense.org) (licence text in `assets/fonts/OFL.txt`).

## Survivors (`assets/characters/`)

Microsoft Rocketbox (MIT, "Copyright (c) 2020 Microsoft"): `Female_Adult_08` (mara.glb) and `Male_Adult_05` (corwin.glb), each with the `idle_neutral_01` motion capture, converted by `tools/rocketbox_to_glb.py`.

## Building kit: Market Row facades and roofs (20 Dec, night), Poly Haven, CC0

Bricks: `large_red_bricks`, `red_brick_03`, `brick_4` and `brown_brick_02` (Rob Tuytel), `dark_brick_wall` (Dario Barresi, Dimitrios Savva), `painted_brick` (Amal Kumar). Render: `white_stucco` (Amal Kumar), tinted per building. Roofs: `roof_slates_03` and `grey_roof_tiles` (Rob Tuytel), `clay_roof_tiles_02` (Amal Kumar). Roller shutters: `rusty_metal_shutter` (Charlotte Baglioni) and `painted_metal_shutter` (Charlotte Baglioni, Dario Barresi, Rico Cilliers). Fetched with `tools/ph_tex.sh`.
