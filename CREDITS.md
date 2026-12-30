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
| `fir_bark` | https://polyhaven.com/a/bark_brown_02 (2k), evened out and greyed by `tools/bark_make.py` | Tree trunks, campfire logs |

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

In-game credit line (CC-BY-4.0): This work is based on "AKMN" and "AKMN ZENITCO" by suspensy (https://sketchfab.com/suspensy), licensed under CC-BY-4.0 (http://creativecommons.org/licenses/by/4.0/). Parts were combined into one kit and re-oriented.

The soldiers were converted from FBX in Blender 4.0 with a script (textures resized to 1k, animations added as named clips). Clips are in alphabetical order in the file: crouch, idle, run, walk.

# Session 4 additions

## Ground (`assets/textures/ground/`, 2K, from [Poly Haven](https://polyhaven.com), CC0)

`grass_ground`, `forest_leaves_03`, `rock_face_03`, `brown_mud_03`, `raked_dirt`, `muddy_tracks`, `brown_mud_leaves_01` and `rocky_trail`, colour-matched and packed into texture arrays by `tools/tex_pipeline ground`.

## High street (`src/street.rs`), Poly Haven, CC0

Textures (1k): `clean_asphalt` (road; matte, no normal map, so it never reads as grain), `brushed_concrete_2` (pavements, slabs), `brick_wall_02` and `beige_wall_001` (walls), `bitumen` (roofs), `box_profile_metal_sheet` (garage canopies).

Models (1k glTF in `assets/models/`): `concrete_road_barrier`, `metal_trash_can` (rusted), `utility_box_01`, `fire_hydrant` (aged), `old_tyre`, `steel_frame_shelves_01`, `drawer_cabinet`, `cardboard_box_01`, `barrel_03`, `rollershutter_door`.

## Sounds (`assets/sounds/`)

Footsteps (grass, snow used as leaf litter, concrete, wood) and body hits (impactPunch): Kenney "Impact Sounds" (https://kenney.nl/assets/impact-sounds), CC0. Converted from OGG to 16-bit mono WAV.

## Characters (session 4)

Scavs now use eight Microsoft Rocketbox characters (MIT): `Military_Male_01/03/05` (soldier_01/03/05.glb), `Male_Adult_17` (scav_tracksuit.glb), `Male_Adult_18` (scav_hoodie.glb), `Gardener_Male_01` (scav_worker.glb), `Delivery_Male_01` (scav_flannel.glb) and `Wood_Male_01` (scav_woodsman.glb). Body and head textures are kept at 2k. Each file also has two aim clips (`aim`, `aim_crouch`) posed by `tools/scav_aim_pose.py`; clip order is aim, aim_crouch, crouch, idle, run, walk.

## Shop interiors (overnight run, 20 Dec), Poly Haven, CC0

Textures (1k): `painted_plaster_wall` (interior walls, tinted per shop), `ceiling_interior` (ceilings), `floor_tiles_06` (shops), `interior_tiles` (pharmacies), `checkered_pavement_tiles` (cafés), `laminate_floor_02` (flats), `garage_floor` (garages). Interior walls and ceilings use no normal maps, so they stay smooth.

Models (1k glTF in `assets/models/`): `CashRegister_01` (tills; its glass part is left out), `long_life_food` (tinned food and cartons on shelves), `medical_box`, `mounted_fluorescent_lights` (strip lights), `WoodenTable_01`, `plastic_crate_01`, `metal_toolbox`, `metal_jerrycan`, `metal_office_desk` (counters and desks), `Sofa_01`.

## Item pictures (`assets/icons/`, overnight run 2)

Rendered with `tools/render_icons.py` (Blender 4.0, Eevee) from Poly Haven models (CC0): `stone_01`, `rock_09` (iron ore, recoloured), `hatchet`, `medical_tape` (bandage), `medical_box`, `long_life_food` (stew), `plastic_bottle_gallon` (water), `life_jacket` (chest rig, recoloured), `digital_wrist_watch`, `circuit_board`, `binder_notebook` (intel folder). The rifle and pistol use the game's own gun models. Logs, fibre, cloth, metal parts, ammunition, crackers, packs, banknotes, gold chain and batteries are modelled in the script.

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

Poly Haven models (CC0): `hatchet` (Hatchet, by James Ray Cock and Ulan Cabanilla) and `service_pistol` (Service Pistol, by Mateusz Sadek). These are the hatchet and pistol you hold. The pickaxe is ours, made by `tools/make_pickaxe.py`.

Sketchfab models, licensed [CC Attribution 4.0](https://creativecommons.org/licenses/by/4.0/) unless marked. They are used for the item pictures and the gear on the character; the files are kept in `Game Project/incoming/sketchfab/`.

- Canvas rucksack: "Old Soviet Backpack" by TwilightFox, https://sketchfab.com/3d-models/old-soviet-backpack-bb89dfa7ec13478e85645497dfeafdcd
- Field rucksack: "military_backpack - italian army - free" by InReality Solutions, https://sketchfab.com/3d-models/military-backpack---italian-army----free-2b4e4303a4ec42f69c3c91c16ea72828
- Assault pack: "Military Backpack" by Neslihan Çakmak, https://sketchfab.com/3d-models/military-backpack-06be5c0f15aa4aa3af8ebcc4c83d02a3
- Duffel bag: "Military Duffel bag" by Sousinho, https://sketchfab.com/3d-models/military-duffel-bag-d69478f0c5334e189e98f99e84bbe3e6
- Raid pack: "Tactical Explorer Backpack" by yronthal, https://sketchfab.com/3d-models/tactical-explorer-backpack-adc0e037e7ce458ebd5418ba8f30d22b
- Plate carrier: the plate carrier from "Vest Armor Holster LowPoly GameReady Pack" by 00amza, https://sketchfab.com/3d-models/vest-armor-holster-lowpoly-gameready-pack-7c41d35e505c4057abe60f89537408bd (it replaced "Tactical Plate Carrier Vest - Game Ready" by Exactly, whose tall collar looked wrong when worn)
- Tactical vest: "Modern Tactical Vest / Plate Carrier" by Exactly, https://sketchfab.com/3d-models/modern-tactical-vest-plate-carrier-abe8e567ae72431384ee7535845b6f45
- Armour carrier: the plate carrier from "Military Character Kit 1.1 (CC0)" by britdawgmasterfunk (listed as CC Attribution), https://sketchfab.com/3d-models/military-character-kit-11-cc0-bf37b98b99534ed2b5eb4507f0564e1d, recoloured and made lighter by `tools/make_carrier.py`
- Chest rig: "Military chest rig" by Pieter Ferreira, https://sketchfab.com/3d-models/military-chest-rig-31e7a2e8130d4f41a1c97e2e8327f815

Guns (`assets/guns/`, normalised by `tools/build_gun.py`; item pictures rendered from them):

- AK-74M: "AK-74M Assault Rifle" by FJH, https://sketchfab.com/3d-models/ak-74m-assault-rifle-9084c3bae8224d338103997bc3101480
- L1A1: "[FREE - Modular] L1A1 SLR" by Aperture Aerospace, https://sketchfab.com/3d-models/free-modular-l1a1-slr-d63c3e0d97464bc5b2a58cadf35e52f5 (its two rifles put together as one)
- AKS-74U: "AKS-74U" by SpatialNeglect, https://sketchfab.com/3d-models/aks-74u-14648d9cf9804cb387f4f88e13850056
- MR-133: "Shotgun MR-133 (animated)" by VITALIY MARUSEV, https://sketchfab.com/3d-models/shotgun-mr-133-animated-567b79c2367e4b0d8090a1bafd7cafcc
- VSS: "VSS Vintorez" by Artem Goyko, https://sketchfab.com/3d-models/vss-vintorez-18e1f60286d346728f650984f4ae70aa
- PM pistol: "Makarov pistol" by FractalStructure, https://sketchfab.com/3d-models/makarov-pistol-706d9e315ed44f8ab140beb9c8325b4b
- RPK-74, Saiga-12 and PP-19-01: made by us out of the pieces of the AK-74M above, reshaped, with new wood (`tools/build_family.py`). Stechkin APS: the same, from the PM pistol above.
- All of them, and the AKM kit, have been changed by us since: worn edges and dirt worked into their pictures (`tools/wear_guns.py`) and new wood on some (`tools/make_wood.py`).

The other downloads (more guns, pistols, tools) are listed with their licences in `docs/MODEL_SHORTLIST.md` and get credited here as each one goes into the game.

# Escape from Redmarch (demo build 13, 20 Dec, evening)

## Voices (`assets/voices/`)

All spoken lines (narration, everyone you meet, the radio, what fighters shout) are made offline by `tools/make_voices.py`. [Chatterbox](https://github.com/resemble-ai/chatterbox) by Resemble AI (MIT) says them, and everybody in the game takes after a different recording of a real person who gave it for speech work like this:

- [CSTR VCTK Corpus](https://datashare.ed.ac.uk/handle/10283/3443) by Junichi Yamagishi, Christophe Veaux and Kirsten MacDonald, University of Edinburgh, [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). Changed: used as the pattern for new speech; the recordings themselves aren't in the game.
- Voice donations gathered by Kyutai for [Unmute](https://unmute.sh), CC0.

Both come from Kyutai's [tts-voices](https://huggingface.co/kyutai/tts-voices), cleaned of noise there. None of the people recorded had any part in the game, or in what its characters say. Moonshine (MIT) through `sherpa-onnx` (Apache 2.0) checks every word is there, and UTMOS22 (SaruLab, MIT) how natural it sounds. No noise or crackle is added; the radio voice is only band-limited.

## Type (`assets/fonts/`)

Barlow and Barlow Condensed by Jeremy Tribby, [SIL Open Font Licence 1.1](https://openfontlicense.org) (licence text in `assets/fonts/OFL.txt`).

The launcher and the website use Sofia Sans and Sofia Sans Extra Condensed by Lettersoup, [SIL Open Font Licence 1.1](https://openfontlicense.org) (licence text in `licenses/SofiaSans-OFL.txt`). The launcher's pictures are all renders of the game itself.

## Survivors (`assets/characters/`)

Microsoft Rocketbox (MIT, "Copyright (c) 2020 Microsoft"): `Female_Adult_08` (mara.glb) and `Male_Adult_05` (corwin.glb), each with the `idle_neutral_01` motion capture, converted by `tools/rocketbox_to_glb.py`.

Also from Microsoft Rocketbox (MIT), added 24 Dec, converted the same way at 1K: `Female_Adult_04` (folk_drover.glb), `_07` (folk_townswoman.glb), `_09` (folk_matron.glb), `_12` (folk_runner.glb), `_13` (folk_skipper.glb), `_14` (folk_jacket.glb), `Construction_Female_01` (folk_fitter.glb), `Medical_Female_01` (folk_nurse.glb), `Male_Adult_03` (folk_elder.glb), `_12` (folk_denim.glb), `_13` (folk_porter.glb), `Wood_Male_01` (folk_wood.glb), `Construction_Male_01` (folk_rigger.glb) and `Medical_Male_01` (folk_doctor.glb).

## Building kit: Market Row facades and roofs (20 Dec, night), Poly Haven, CC0

Bricks: `large_red_bricks`, `red_brick_03`, `brick_4` and `brown_brick_02` (Rob Tuytel), `dark_brick_wall` (Dario Barresi, Dimitrios Savva), `painted_brick` (Amal Kumar). Render: `white_stucco` (Amal Kumar), tinted per building. Roofs: `roof_slates_03` and `grey_roof_tiles` (Rob Tuytel), `clay_roof_tiles_02` (Amal Kumar). Roller shutters: `rusty_metal_shutter` (Charlotte Baglioni) and `painted_metal_shutter` (Charlotte Baglioni, Dario Barresi, Rico Cilliers). Fetched with `tools/ph_tex.sh`.

## 4K texture sets and overcast sky

CC0, from Poly Haven and ambientCG: see `pbr/CREDITS.md`.

# Vehicles, power poles, ironwork and hands (22 Dec 2026)

All from Sketchfab under CC-BY-4.0 (http://creativecommons.org/licenses/by/4.0/), converted by `tools/build_vehicles.py` (scaled to real size, parts merged, textures packed to KTX2; the BMW's number plate was repainted by `tools/number_plate.py`):

| Path in `assets/vehicles/` | This work is based on | Author |
|---|---|---|
| `sedan_a` | "Abandoned Generic Sedan 1 - Game Ready" (https://sketchfab.com/3d-models/abandoned-generic-sedan-1-game-ready-6a2169dafc254f399387a679305bb1bf) | Rashad Ibrahimli (https://sketchfab.com/rashad-ibrahimli) |
| `sedan_b` | "Abandoned Generic Sedan 2 - Game Ready" (https://sketchfab.com/3d-models/abandoned-generic-sedan-2-game-ready-db2df46c49f9441286c84c66208ef7ac) | Rashad Ibrahimli |
| `crashed` | "Crashed Abandoned Car - Game Ready" (https://sketchfab.com/3d-models/crashed-abandoned-car-game-ready-66ef51a84c9843dda53bf0b4b9020011) | Rashad Ibrahimli |
| `pickup`, `truck*` | "Rusty Abandoned Truck with Interior - Game Ready" (https://sketchfab.com/3d-models/rusty-abandoned-truck-with-interior-game-ready-68f715c39c07464db59e099bb8dc2d4e) | Rashad Ibrahimli |
| `van` | "Marmon Herrington Delivery Van" (https://sketchfab.com/3d-models/marmon-herrington-delivery-van-9afec7ad1f5c460a8828682cb1981e22) | Rashad Ibrahimli |
| `bmw` | "Abandoned Car - BMW E30 Sedan" (https://sketchfab.com/3d-models/abandoned-car-bmw-e30-sedan-32498418a32d43a78d0847ce4c55fcb0) | ROH3D (https://sketchfab.com/roh3d) |
| `fiat` | "Abandoned Car - Fiat 132" (https://sketchfab.com/3d-models/abandoned-car-fiat-132-40ecf745664846bba3f7331b11cd99f8) | ROH3D |
| `pirozhok` | "Pirozhok Scan Retopo (Free Scan)" (https://sketchfab.com/3d-models/pirozhok-scan-retopo-free-scan-07bc48134b364d4f8a43d288b3a0282d) | Renafox (https://sketchfab.com/kryik1023) |
| `burned_a`, `burned_b` | "Burned-out Cars" (https://sketchfab.com/3d-models/burned-out-cars-701066df6b914fd08318524c7ccd96a7) | Renafox |
| `pole*` | "Abandoned street lights pack" (https://sketchfab.com/3d-models/abandoned-street-lights-pack-c853eca300e8435d8fe9206bcb524eda) | sergeilihandristov (https://sketchfab.com/sergeilihandristov) |
| `dumpster` | "LOW POLY - DUMPSTER" (https://sketchfab.com/3d-models/low-poly-dumpster-093e5b05faa947729b1be24c013e563b) | Colin.Greenall (https://sketchfab.com/Colin.Greenall) |

Helmets, on you and on scavs (`assets/characters/worn.glb`, item pictures), all CC-BY-4.0 from Sketchfab, cut down and fitted by `tools/render_loadout.py`: "Russian Soviet Helmet" (https://sketchfab.com/3d-models/4033cea4197b45aa861103741096f2bf) by Connor S. Nielsen (https://sketchfab.com/ConnorNielsen), star painted out; "Team Wendy Exfil Helmet" (https://sketchfab.com/3d-models/96b075734fad4c33bd457aae54f89941) by zzzzzzetan (https://sketchfab.com/natesana); "Combat helmet K6-3" (https://sketchfab.com/3d-models/94701874d8b949718708b018c8d4f61d) by shamanoff (https://sketchfab.com/shamanoff). The same file has the three vests listed above.

Locks and keys, CC-BY-4.0 from Sketchfab: the iron safe (`assets/models/iron_safe/`, set up by `tools/build_safe.py`) is "Antique Iron Safe" (https://sketchfab.com/3d-models/antique-iron-safe-196cf0d3d5094b50874dbf51064a7d3e) by pixelgrapher; the key pictures are made from "Key & Keychain" (https://sketchfab.com/3d-models/key-keychain-a552734ef6834a74b3084a89c6dab17d) by tonken, its printed fob made plain, and "Old Key" (https://sketchfab.com/3d-models/old-key-dcf61f79745b47778ad10aa28199df50) by meerschaumdigital.

The first-person hands (`assets/characters/arms/`) are based on "Gloves for fps game" (https://sketchfab.com/3d-models/gloves-for-fps-game-3b321da343714e9597e3e86af8a0a7a6) by bobeer (https://sketchfab.com/bobeer), CC-BY-4.0, posed on each weapon by `tools/pose_hands.py`.

Manhole, inspection cover and drain (`assets/textures/street/`): ambientCG `ManholeCover005`, `ManholeCover011` and `Grate002`, CC0.

# Skill icons (22 Dec 2026)

The pictures for skills (`assets/icons/skills/`) are drawn by `tools/skill_icons.py` round glyphs by Lorc, Delapouite and other contributors from https://game-icons.net, [CC BY 3.0](https://creativecommons.org/licenses/by/3.0/), recoloured and put on plates: run, biceps, heart-beats, mailed-fist, stomach, human-ear, axe-in-log, on-target, gunshot, hand-grip, machine-gun-magazine, throwing-ball, crossed-axes, kevlar-vest, rally-the-troops, bandage-roll, footsteps, backpack, monkey-wrench, hammer-nails, anvil, shaking-hands and steering-wheel. The weapon masteries use this game's own gun pictures, and the level badges are drawn in the script.

# Sounds (`assets/audio/`, 22 Dec 2026)

All CC0, made level and trimmed by `tools/audio_normalize.py`:

- Gunshots, and the sounds of working a gun: "Free Firearm Sound Library" by Ben Jaszczak and contributors.
- Footsteps, impacts, cloth and items: Kenney "Impact Sounds" and "RPG Audio" (https://kenney.nl).
- Some foley and hits: Warfork's CC0 sounds, and "100 CC0 SFX #2" by rubberduck (https://opengameart.org/content/100-cc0-sfx-2).
- Fires: garsipal's ambience for Red Eclipse.
- The generator, the shot past your ear, and the tones for a new rank or level: made for this game in code.

# Build 28: the big map (23 Dec 2026)

- Trees far away (`assets/textures/far_firs/`): pictures of this game's own firs, whose twigs are from Poly Haven's `fir_tree_01` (https://polyhaven.com/a/fir_tree_01), CC0.
- Stone walls (`assets/textures/pbr/old_stone_wall`, `sandstone_blocks_05`, `rough_block_wall`): Poly Haven, CC0.
- The dog tag's picture is modelled and drawn by `tools/render_icons.py`.
- The voices for the new tasks are made the same way as the others, by `tools/make_voices.py`.

# After build 28.1 (23 Dec 2026)

- The pickup you can drive (`assets/vehicles/truck*.glb`) is the `pickup` above by Rashad Ibrahimli (CC-BY-4.0), split into parts and changed by `tools/build_truck.py`: doors, wheels and steering wheel of their own, new materials in the cab.
- The leather on its bench (`assets/vehicles/cab/`): "Fabric Leather 02" from Poly Haven (https://polyhaven.com/a/fabric_leather_02), CC0.
- Its engine, starter, doors and tyres (`assets/audio/vehicle/`, `assets/audio/world/truck/`): made for this game in code by `tools/make_truck_sounds.py`.
- The hands on its wheel are the hands above, posed by `tools/pose_hands.py`.
- The bags you put down (`assets/items/ground.glb`): the duffel bag, raid pack and field rucksack named above (Sousinho, yronthal, InReality Solutions, all CC-BY-4.0), made lighter and stood on the ground by `tools/build_dropped.py`.

# More guns, weather and loot (30 Dec 2026)

## Guns and gun parts (`assets/guns/`)

From Sketchfab under [CC Attribution 4.0](https://creativecommons.org/licenses/by/4.0/). `tools/found_guns.py` cut each one into its moving pieces, scaled it to its real size, lightened it, evened out its textures and painted out makers' names. The stocks, grips, scopes and rails on them are also used as parts for the other guns (`parts.glb`). The markings and serial numbers are ours (`src/marking.rs`, `tools/gun_letters.py`).

- M4A1: "M4A1 Carbine" by MrM0lten, https://sketchfab.com/3d-models/9bb8f18ad94d4b468e447a2d43bd08b9
- MP5: "MP5 submachinegun" by michaelkarel, https://sketchfab.com/3d-models/2a9ce66fe96643fc8f20927401e5054c
- Sterling: "Sterling" by 94Zazen, https://sketchfab.com/3d-models/b4e289c03d074fb3bcd774e4eaaf2d07
- No.4: "Lee Enfield SMLE MKIII" by skaveria, https://sketchfab.com/3d-models/7c35777ac96f4c6693b21a145a6dd7d5
- M1911: "M1911A1" by skaveria, https://sketchfab.com/3d-models/cf0a40150a584b1d8c40222ca0c78fac
- PPSh-41: "PPSh-41" by Artem.Goyko, https://sketchfab.com/3d-models/089bdfb09ada407da3e75cfcbe2180fe
- Skorpion: "Škorpion vz. 61" by kutejnikov, https://sketchfab.com/3d-models/07bc7764f1d2460586c2907ff7f32753
- Mosin: "Mosin`s carbine 1938" by egorbelous, https://sketchfab.com/3d-models/99cbe39fccfd45cab54675b2fdf157c3
- SKS: "SKS" by jeandiz, https://sketchfab.com/3d-models/ea48b79acd354e4d8aa5ac901218ae5e
- M870: "Remington 870 Tactical Shotgun" by johanpindeville, https://sketchfab.com/3d-models/7c8a8f89d3464573bea6bf06082677a1
- M9: "Beretta M9A1" by hungdo, https://sketchfab.com/3d-models/94b88255551048d7990252946b5195be
- MP40: "MP 40 (WW2 German Submachine Gun)" by warkarma, https://sketchfab.com/3d-models/da1d39301ce94391aef339cd27c26ff9
- SV-98: "SV-98 Sniper Rifle with PKS-07 Scope" by jeandiz, https://sketchfab.com/3d-models/13bd2168f86a45fa82ab769e57a08b94
- TT-33: "TT33 Tokarev Pistol" by white-horse, https://sketchfab.com/3d-models/e96197a0a9ed46b6aa74757b6ff4c2da
- UMP45: "HK UMP - Lowpoly" by ImaGeniusMan, https://sketchfab.com/3d-models/77edc85265d4486d928fcb21c5175b10
- MP7: "MP7" by Siedh, https://sketchfab.com/3d-models/d64bdb37ae224897917f6ad65a35a562
- M249: "M249 light machine gun" by skaf13, https://sketchfab.com/3d-models/75cacc16a52640c7adb100d7294da244
- AUG: "Aug A3 M1with Aimpoint micro T2" by lightningocelot, https://sketchfab.com/3d-models/73e9323ba9ed40bfb308babd29c68280
- AK-12 family: "AK-12" by rwroclav, https://sketchfab.com/3d-models/f78ad7ae10ad4335b3ad81be3ec15bb0
- M14: "M14 rifle" by dmovwge, https://sketchfab.com/3d-models/32b52a32190548e0a4a5dbbf4f903010
- L96: "L96A1/ Generic Sniper Rifle" by BryanSanchinolo, https://sketchfab.com/3d-models/cb615ed6758d434e8bd54255eb756a1b
- Garand: "M1 Garand ( US Rifle, Caliber .30, M1)" by Sky_Hunter, https://sketchfab.com/3d-models/1be4bb0f8c05423abdccb50b779de6e6
- Thompson: "Thompson submachine gun" by Artem.Goyko, https://sketchfab.com/3d-models/5fe11dfebf734b4aa49c43545397abd1
- Uzi: "Uzi" by frankestudios71, https://sketchfab.com/3d-models/a6bdc3eced8c4fb990545d5b9b53abab
- Kar98k: "Kar98k (Mauser Karabiner 98k) bolt action rifle" by rivetech, https://sketchfab.com/3d-models/d2e0c38707c742d88ed4bd85df4ec8bf
- MG3: "Rheinmetall MG3 Light Machine Gun" by vipinsanil4, https://sketchfab.com/3d-models/4a15e39a3cb34fcd9ca317177dbea800
- FAMAS: "FAMAS" by Frostoise, https://sketchfab.com/3d-models/7d35e14ad8874d148ce9cc46e5765a6b
- AK-105: "AK-105" by jeandiz, https://sketchfab.com/3d-models/1b0504501fed416fbecb84113e011e55
- HK416: "HK 416 A7 (free download)" by r4m, https://sketchfab.com/3d-models/a16768f0ffa24737a4fe324a411cfbd9
- M16: "M16 Assault Rifle" by jeandiz, https://sketchfab.com/3d-models/339d0f7b21024387853dd926a5d51b50
- Coach gun: "Double Barrel Shotgun" by Pepego, https://sketchfab.com/3d-models/04741a40f2224cffafc343b0236d5bbe
- M1014: "Shotgun- Benelli M90 (XM1014)" by NayoSkumfuk, https://sketchfab.com/3d-models/f4dcc609a4794a17bc1b53245e9a9744
- MAC: "Machine Pistol MAC-11" by kutejnikov, https://sketchfab.com/3d-models/59b6839f305f44c5a9bc5c2762e7be93
- Desert Eagle: "Desert Eagle" by ELIZION, https://sketchfab.com/3d-models/cabde59f5cf24effaf80536e35d04e95
- SVD: "SVD (Dragunov) *Updated*" by WillyG99, https://sketchfab.com/3d-models/d4a9412275aa4974b146ad8ce9dc5fc2

The pictures of them (`assets/icons/`) are rendered from the same models by `tools/gun_icons.py` and `tools/kit_icons.py`.

## Things to find

The 75 new things to loot and their pictures were made by us, in `tools/goods_more.py`.

## Rain and thunder (`assets/audio/ambience/`, `assets/audio/thunder/`)

From Freesound by way of the [FSD50K](https://zenodo.org/record/4060432) collection, all CC0, trimmed and made level by `tools/audio_normalize.py`:

- `rain`: "Rainy Woods Ambience.wav" by morganpurkis, https://freesound.org/s/387225/
- `drips`: "Rain Trickle.wav" by LanooskiProductions, https://freesound.org/s/394792/
- `near_1`: "lightning strike.wav" by parnellij, https://freesound.org/s/74892/
- `near_2`: "BIG THUNDER recorded in stereo with rain fall and lightning" by rcroller, https://freesound.org/s/424136/
- `near_3`: "06/10/2014 huge thunder from lightning strike" by supercell10, https://freesound.org/s/336314/
- `far_1`: "NM-Mejor-Lado-Thunder-01.wav" by aaronstar, https://freesound.org/s/194849/
- `far_2`: "thunder.flac" by Prankoys, https://freesound.org/s/198496/
- `far_3`: "2 distant thunder claps.wav" by mattoad, https://freesound.org/s/434352/
- `far_4`: "Thunder 02" by olliehahn12, https://freesound.org/s/346275/

## Wind and crows (`assets/audio/outdoors/`)

From Freesound by way of the [ESC-50](https://github.com/karolpiczak/ESC-50) collection, each CC0, filtered and cut:

- `gust`: "111224_04 wind.WAV" by toiletrolltube, https://freesound.org/s/179496/
- `crow_1`: "crow 1" by pepv, https://freesound.org/s/188287/
- `crow_2`: "crow.wav" by nigelcoop, https://freesound.org/s/75162/
- `crow_3`: "crow.wav" by UncleSigmund, https://freesound.org/s/138344/
- `crow_4`: "Crows_02.wav" by Q.K., https://freesound.org/s/56234/
