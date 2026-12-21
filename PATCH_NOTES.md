# Escape from Redmarch patch notes

The game was called Holdout until build 13. Newest first. From build 13 the Windows build is `builds/EscapeFromRedmarch-demo-windows.zip` (earlier builds were `builds/Holdout-demo-windows.zip`).

---

## Demo build 2 (20 Dec, 2:16 AM)

### New
- **Front end.** An intro card, a main menu over the live world (Continue / New game / Settings / Quit), a loading screen with tips, and a pause menu on Esc (Resume / Save / Settings / Quit). The world pauses while a menu is open.
- **Settings window.**
  - Graphics: display mode (windowed, borderless, fullscreen), resolution, VSync, shadow quality, ambient occlusion + TAA, ray tracing, field of view and brightness.
  - Controls: mouse sensitivity, master volume, Left Ctrl also crouches, and every key can be rebound (click it, press the new key).
  - Settings are saved to `saves/settings.ron`.
- **The high street.** The first lootable area, about 90 m from the spawn clearing at the end of a dirt track (south, down on the mini map). Scavs hold it.
  - 13 buildings (shops, pharmacies, flats, garages, cafés) with searchable shelves, cabinets and boxes.
  - Pharmacies have medical loot and garages have parts and tools.
  - Covered cars, bins, hydrants, utility boxes and street lights.
  - A scav checkpoint with weapon crates at the east end.
- **Mini map** (top right). Terrain relief, the street, the track, hostiles within 110 m (red), your base once you build one (blue), and your heading.
- **Getting shot.** A heavier recorded body-hit thud, red markers round the crosshair pointing to the shooter, and a bullet crack when rounds fly past.
- **Scav tactics.** Scavs pick cover (trees, rocks, walls) relative to you, run to it, crouch, and aim down their sights before firing. They push forward if they lose sight of you.
- **Safe spawn.** No scavs within 45 m of the spawn for the first 2 minutes, and wanderers spawn well away from it.
- **Starting kit.** Hatchet, pickaxe and pistol.

### Improved
- **Scav models.** Eight Microsoft Rocketbox characters with 2k body and head textures: three soldiers and five scav outfits (tracksuit, hoodie, work jacket and wellies, flannel shirt, cap and jeans).
- **Ground textures.**
  - Four 2k ambientCG layers blended in a custom shader: grass, forest floor, mossy rock and gravel dirt.
  - Anti-tiling is applied, and steep slopes get triplanar rock.
  - The old rock layer looked like a brick wall, so it was replaced.
- **Footsteps.** Recorded steps for grass, leaf litter, stone/concrete and wood, picked by what's underfoot. Scavs make footsteps too.
- **Gunshots.** A heavier blast, mechanical clicks and a forest echo with reflections.
- **Clear image.** Ray tracing (which caused the grain) is now off by default and can be turned on in Settings.

### Fixed
- Aiming down the rifle sights put your eye inside the receiver. It is now set for a proper cheek weld.

### Known issues
- The menu screens haven't been checked in a render yet.

---

## Overnight runs

(Entries are added below as each hourly run finishes.)

### 21 Dec, 7:45 PM: demo build 16, no console window, a cleaner picture and faster RTX

Demo build 16 replaces build 15 in `builds/EscapeFromRedmarch-demo-windows.zip`.

**Fixed**
- **No more black console window.** The game opens as a game window only. Its log goes to `logs/redmarch.log` next to the exe, and if the game ever crashes the details go to `logs/crash.txt`.
- **Grainy picture with RTX off.** On a graphics card that can ray trace, the game used to keep the ray tracer's deferred renderer running even with RTX off. Now it uses the plain renderer whenever RTX is off, the same picture every other card gets, and swaps over only while F8 ray tracing is on.
- **Speckled ground.** The bright pebbles and twigs in the forest-floor and mud textures read as grain at a distance and in motion. Their fine detail is softened and the ground bumps are gentler.
- **RTX lag.** Ray tracing now casts about a quarter of the rays it did. It uses ReSTIR, which shares light samples between neighbouring pixels and frames, so it stays cleaner on fewer rays. Your own gun and arms are no longer in the ray traced scene. Switching RTX off with F8 now clears the ray traced scene fully, so it stops costing anything.
- Ray tracing no longer quits on graphics drivers that limit buffer sizes to 128 MB.

### 21 Dec, 2:30 AM: Thornby, the first generated village, demo build 15

Screenshots: `screenshots/38_thornby_hamlet.png`, `39_map_thornby.png`. Demo build 15 has this and everything in the 11:10 PM entry below; it replaces build 14 in `builds/EscapeFromRedmarch-demo-windows.zip`.

**New**
- **Thornby**, a hamlet east of the shelter on the rise towards the eastern hills, with a track back to the clearing. Ten buildings line a lane with a bend in it: cottages, the village shop, and an auto repair garage at the west end. Every building can be searched. Scavs camp in the lane, and it is marked on the M map.
- **A village generator.** Thornby wasn't laid out by hand. The game builds it from a seed: the lane, which buildings go where, their sizes, walls, roofs and uses. The same seed always makes the same village, and a new seed makes a different one, which is how the hundreds of towns and villages in the story plan can be added without drawing each one.

### 20 Dec, 11:10 PM: the first village, Ashcombe

Screenshots: `screenshots/36_ashcombe_village.png`, `37_map_ashcombe.png`. In demo build 15.

**New**
- **Ashcombe**, the first village in Hollow Pines, west of the shelter along a new dirt track. Six cottages line a muddy lane, one of them the village shop. Every cottage can be entered and looted.
- Cottages are built with the same kit as Market Row, so no two match: brick or render walls, slate or tile pitched roofs with chimneys, painted front doors, and low garden walls with a gate.
- Scavs camp in the lane. Ashcombe is marked on the M map.

**Improved**
- **Muzzle flashes** are now bright star-shaped bursts with side flames, for your guns and for scavs. Before, scav guns had no flash and yours could be missed between frames.
- **Campfires** have real-looking flames instead of a pale cone.

### 20 Dec, 8:57 PM: Market Row rebuilt with the building kit, demo build 14

Market Row no longer looks like one building copied down the street. Screenshots: `screenshots/33_market_row_street.png`, `34_market_row_roofs.png`, `35_market_row_aerial.png`. Demo build 14 has this; it replaces build 13 in `builds/EscapeFromRedmarch-demo-windows.zip`.

**New**
- **Building kit, first pass.** Each building on Market Row now gets its own look:
  - Walls are one of seven bricks (red, large red, red with pale mortar, dark brown, yellow stock, blue-painted, and the old brick), or plaster or smooth stucco in ten colours. The kit hands them out in turn, so next-door buildings never match.
  - Three in five buildings have a pitched roof of grey slate, clay tiles or mossy tiles, with gable ends, ridge tiles and a chimney stack with pots. The rest keep flat roofs behind a parapet.
  - Each shop has its own fascia paint (black, bottle green, oxblood, navy, cream or teal), and each building its own window frames (white, cream, black, brown or green).
  - Some shops have roller shutters over their windows, some pulled all the way down and some stuck half way.
- All the new textures are free Poly Haven scans (CC0), credited in CREDITS.md.
- The story plan now lists the eight cities and about 240 towns, and how each territory will look different.

**Changed**
- Roofs are matte, like the road, so they don't sparkle in the sun. Two textures that looked speckled from the air were left out.

**Known issues**
- Only Market Row uses the kit so far. The shelter, the cabin and the scav camps are unchanged.

### 20 Dec, 8:18 PM: Escape from Redmarch, story, tasks, map, cinematic intro, demo build 13

The game is now called **Escape from Redmarch**. Screenshots: `screenshots/27_intro_shots.png`, `28_main_menu.png`, `29_loading.png`, `30_mara_task_offer.png`, `31_task_log.png`, `32_map.png`. Story plan: the story design document "Escape from Redmarch: story, map and tasks". Demo build 13 has all of this. The zip and exe have new names: `builds/EscapeFromRedmarch-demo-windows.zip`, `EscapeFromRedmarch.exe`.

**New**
- **Cinematic intro.** A narrated opening of about 80 seconds, with letterbox bars and subtitles:
  - It covers the war in 2031, Redmarch, 2063, the shelter you wake in, a scav camp, and the road west to the Respite.
  - It ends on the ESCAPE FROM REDMARCH title card.
  - Eight camera shots move slowly through the real game world, with fades between them.
  - Any key skips it.
- **Cinematic main menu.** Slow camera shots loop behind the menu: the shelter, Market Row, the lake, the forest from above and a scav camp. The menu has the new title and the tagline "2063. Thirty years after the war."
- **Loading screen.** It drifts over Hollow Pines from the air. It shows the territory name ("Territory 1 of 8"), a one-line description, rotating tips (20 of them, each held long enough to read), and a thin progress bar.
- **Voices.** 172 spoken lines, made offline with Kokoro TTS (free, Apache 2.0). They cover:
  - the narrator
  - Mara
  - Corwin
  - Kestrel on the radio, with a radio filter
  - scav callouts
  
  Every line has a subtitle. No noise is added.
- **Tasks.** 70 tasks in Hollow Pines: 30 main and 40 side. This is the first of the eight territories, out of about 600 tasks planned.
  - The narrator's and Kestrel's tasks start by themselves.
  - Mara and Corwin offer theirs when you talk to them (E). An offer shows a window with the briefing (spoken), the objectives and the reward, with Accept (E) or Not now (Esc).
  - Objectives include:
    - going somewhere
    - carrying or bringing items
    - killing scavs (anywhere, or at a place)
    - searching containers
    - building
    - crafting
    - gathering
    - surviving nights
    - talking to someone
  - You hand tasks in by talking to the person. Rewards go into your inventory; anything that doesn't fit is left at your feet.
  - **"!"** floats over someone with a task for you, and **"?"** over someone waiting for a hand-in.
  - The task you're following shows under the mini map with live progress.
  - Task progress is saved. Older saves load fine and start from the first task.
- **People.** Two survivors have camps, each with a fire, a tent and a log seat:
  - **Mara Voss**, north-east of the shelter, towards the lake.
  - **Corwin**, the trader, south-east of the shelter.
- **The shelter.** You now wake at a concrete bunker entrance in the clearing. Its steel door stands open and a dead generator sits beside it. You start facing the dirt track.
- **Task log (J).** It lists main, side, offered and finished tasks. Click one to read it, and use "Follow on HUD" to track it. It also counts main and side tasks done.
- **Map of Redmarch (M).**
  - Hollow Pines in detail: relief, the shelter, Market Row, the lake, the scav camps, Mara's and Corwin's camps, where your followed task wants you, and you.
  - Beside it, the eight territories, from Hollow Pines out to Westgate and the Respite beyond.
- **Scav callouts.** Scavs shout when they spot you, when they lose you, when they're hit, and when one of their own goes down nearby. Each callout comes from where that scav is, so you can hear which way the shout came from. Only one plays at a time.
- **New typeface.** Menus, HUD and titles use Barlow and Barlow Condensed (free, SIL Open Font Licence) instead of the old code-style font.

**Changed**
- The rifle modding bench moved from M to **K**. If an old settings file had the bench on M, it moves to K.
- The F1 help lists J (task log), M (map) and "E interact / talk".

**Fixed**
- A stray patch of lake water could show on low ground east of the shelter. The lake surface was a big square whose corner reached that ground; it's now a disc that stops at the shore.

**Known issues**
- Only Hollow Pines is playable. The other seven territories are on the map but can't be reached yet.
- Mara and Corwin stand at their fires and loop an idle; they don't walk around yet.


### 20 Dec, 4:00 PM: film grain removed, demo build 12

Screenshot: `screenshots/26_grain_removed_before_after.png` (the same patch of ground, before on top and after below). Demo build 12 has this.

**Fixed**
- **Film grain.** Everything in the renderer that could put noise on the screen is gone:
  - **Ambient occlusion is off.** It's the soft shading in corners and under grass. It drew a new noise pattern every frame and relied on anti-aliasing to smooth it out, so when you moved it crawled over the ground like grain.
  - **No more stipple fade.** Ferns, branches, stumps and plants used to fade out at the edge of their view distance with a stipple pattern. Now they simply stop at a set distance, and that distance is a little further away than before.
  - **No colour dither.** The tonemapper's dither, meant to hide colour banding, is switched off.
  - **Ray tracing (RTX) always starts off.** It's grainy until it gets a denoiser. If you had turned it on in Settings, it stayed on in every later build. In Settings it now reads "RTX preview, grainy".
  - **Matte ground.** The ground is more matte, with softer bumps, so gravel and pine needles no longer glint in the sun.
- **Settings.** "Ambient occlusion + TAA" is now just **Anti-aliasing**: TAA (smooth) or FXAA (sharper). F7 switches between them.

**Known issues**
- Without ambient occlusion, corners and the ground under props are a little lighter.

### 20 Dec, 3:40 PM: five new guns, refitted vests, demo build 11

Screenshots: `screenshots/24_new_guns.png` (the new guns' pictures), `screenshots/25_new_guns_in_hand.png` (holding and aiming them) and `screenshots/22f_vests_refitted.png` (every pack and rig on the character). Demo build 11 has all of this.

**New guns.** These are free, detailed models from Sketchfab, each lined up so your hands hold the grip and aiming puts the sights on your eye:

| Gun | Ammo | Magazine | Fire | Where you find it |
|---|---|---|---|---|
| AK-74M assault rifle | 5.45x39 | 30 | Auto and semi | Military weapon crates |
| AKS-74U carbine, with an OKP-7 sight | 5.45x39 | 30 | Auto and semi | Weapon crates |
| VSS Vintorez, built-in suppressor | 9x39 | 10 | Auto and semi | Weapon crates (rare) |
| MR-133 pump shotgun | 12 gauge | 6 in the tube | Pump | Scav stashes, garages |
| PM pistol (Makarov) | 9x18 | 8 | Semi | Scav stashes, wardrobes, scavs |

How they handle:
- **AK-74M:** less damage per round than the AKM, but much softer recoil.
- **AKS-74U:** shorter and jumpier.
- **VSS:** quiet, with a heavy thump instead of a crack, and it hits hard.
- **MR-133:** fires 8 pellets that lose their punch past about 8 m. It reloads shell by shell, so a reload takes longer the emptier it is.

Each gun has its own sound pitch and its own picture.

**Ammunition.**
- Four new kinds: 5.45x39, 12 gauge buckshot, 9x39 SP-5 and 9x18 PM.
- Scavs and crates carry them.
- You can make 5.45, 9x18 and 12 gauge at the workbench. 9x39 can only be found.

**Weapon slots.** Any rifle or shotgun goes in the primary or secondary slot, and either pistol goes in the sidearm slot.

**Improved**
- **Your starting pistol is now the P38 service pistol, the model you've been holding.** It has 8 rounds, like the real one. Examining ammunition lists every gun it fits.
- **Vests and rigs on your character.**
  - Shoulder straps now run over your shoulders on every vest and rig.
  - The black plate carrier is a new, better model, with padded shoulder straps and webbing all over. The old one had the hoop round the neck.
  - Your arms hang slightly out from your body, so vests and rigs sit under them instead of being covered.
  - The tan armour carrier sits flat on the chest.
- The help screen (F1) and CREDITS.md credit every model's author.

**Known issues**
- In the character view, any slung rifle shows as an AK for now.
- The new guns can't be modded on the bench yet; only the AKM can (M).
- The new guns use the arms posed for the AKM, so on the shotgun your left hand sits further back than the pump.
- The OKP-7 on the AKS-74U has no lit dot yet: aim through its ring.

### 20 Dec, 2:50 PM: building fixed, new survival bars, packs, rigs and armour, gear on your character, demo build 10

Screenshots: `screenshots/22_character_gear.png` (your gear on the character), `screenshots/22b_gear_combinations.png` (different packs and rigs worn) and `screenshots/23_build_mode.png` (the new build panel and survival bars). Demo build 10 has all of this.

**Fixed**
- **Building.** You couldn't build because:
  - The "not enough materials" message appeared under the mini map, where you couldn't see it.
  - You start with no wood or stone, and a foundation cost 30 wood and 20 stone.
  - Left click also fired your gun, and R both rotated the piece and reloaded.

  Now:
  - Press G for a **build panel** at the bottom of the screen. It shows every piece with its cost, your wood and stone against what the piece needs, and one clear line saying what's wrong: look at the ground within reach, already built here, or exactly how much more wood or stone you need.
  - The ghost turns amber when you can't afford the piece, red when it can't go there, and green when it can.
  - Parts are cheaper: a foundation is 20 wood and 10 stone, and walls and floors are 15 wood.
  - Chopping and mining give more: 5 to 9 wood a swing with the hatchet and 5 to 9 stone with the pickaxe.
  - Your weapon is lowered while you build, so clicks place pieces and R only rotates.
- Notifications now appear below the mini map.

**New**
- **Survival bars.** Health, energy, hydration and stamina are a proper panel at the bottom left:
  - Each bar has its own icon and colour, a number, and a warning word (CRITICAL, HUNGRY, STARVING, THIRSTY, DEHYDRATED, EXHAUSTED).
  - Damage leaves a pale trail that drains away, so you can see how much a hit took.
  - Low stats pulse.
  - Your weight is shown underneath.
- **Weight, more forgiving than Tarkov.**
  - You carry 35 kg with no penalty. Packs and rigs add to that, up to +9 kg for the field rucksack.
  - Past that you're HEAVY: a little slower, and stamina drains faster.
  - Further on you're OVERLOADED, slower again.
  - Only past the limit (comfortable + 40 kg) are you TOO HEAVY TO RUN; you can still walk.
  - The inventory shows a weight meter with the three marks.
- **Backpacks.** Three new ones, and the hiking pack is now the canvas rucksack:

  | Pack | Inside | Weight bonus |
  |---|---|---|
  | Canvas rucksack | 5x5 | +4 kg |
  | Assault pack | 5x6 | +5 kg |
  | Raid pack | 6x7 | +7 kg |
  | Field rucksack (biggest) | 7x8 | +9 kg |
  | Duffel bag (wide but awkward, no bonus) | 8x6 | none |

- **Rigs and armour.** Three armoured rigs join the chest rig. Armour cuts the damage you take:

  | Rig | Weight | Damage cut |
  |---|---|---|
  | Tactical vest | 4.2 kg | 25% |
  | Plate carrier | 6.5 kg | 30% |
  | Armour carrier | 7.8 kg | 40% |

  You find them in military weapon crates and on scavs.
- **Your gear shows on your character.** In the inventory, the character picture now wears what you have equipped: your backpack, rig or vest, the rifles slung on your back, the pistol in a thigh holster, the hatchet on your belt and the pickaxe across your back.
- **Better tools and pistol.** The hatchet, pickaxe and pistol you hold are now photo-scanned models, with a working slide on the pistol.

**Improved**
- The packs and rigs come from free Sketchfab models (credited in CREDITS.md and the F1 help), with new item pictures for each.
- The item in your hands now has a gold strip across its slot instead of an IN HANDS tag that overlapped the slot name.

**Coming next**
- The new guns. 13 rifles and shotguns and 4 pistols are downloaded (AK-74M, AKS-74U, VSS, MR-133, Saiga-9, M4 and MP5 kits, Makarov, M1911 and more); the next runs bring them into the game a few at a time.

### 20 Dec, 1:50 PM: character view (Megan's ask), weathered walls, demo build 9

Screenshots: `screenshots/21_character.png` (the new character view) and `screenshots/19_back_alley_weathered.png`. Demo build 9 has this and run 11.

**New**
- **Character view.** The left side of the inventory is now your character: a picture of you in your kit, with equipment slots beside it.
  - **Primary weapon** and **secondary weapon** (rifles), **sidearm** (pistol), **hatchet** and **pickaxe**, plus your **rig** and **backpack**.
  - Drag or click a weapon or tool onto its slot to equip it, and drag it off to take it back into your bags. Dropping something on a full slot swaps them.
  - Right-click an equipped item to examine it, hold it or put it away, unload its rounds, unequip it into your bags, or drop it. Right-click a weapon or tool in your bags and choose **Equip**.
  - The item in your hands has a gold edge and an IN HANDS tag. Each slot shows its key.
  - Weapons and tools you pick up go straight into an empty slot that takes them. Your starting pistol, hatchet and pickaxe start equipped.
  - Equipped items count towards your weight and are saved with your game. Older saves still load: your weapons start in your bags, and pressing their key equips them.
- **Number keys follow your slots:** 1 primary, 2 sidearm, 3 hatchet, 4 pickaxe, and the new **5 secondary**. All can be rebound in Settings.

**Improved**
- **Weathered walls (overnight run 11).** The painted and brick walls had no age on them. Now:
  - Soft rain stains run down from under every window sill and the bands under the roofs.
  - Dirt rises from the ground along the backs and sides of the buildings.
  - The shapes are broad and smooth, with nothing gritty, and they're drawn as separate stain layers, so the walls themselves stay clean.
- The plinth along the foot of the walls is now plain dark paint (the concrete looked speckled up close).
- The mini map hides while the inventory or a menu is open, so it no longer covers the panels.

**Known issues**
- The primary and secondary rifles share the same attachments from the modding bench for now.

### 20 Dec, 12:30 PM: overnight run 10, demo build 8 (searching feels like searching)

Screenshot: `screenshots/20_searching.png` (a medicine cabinet halfway through a search). Demo build 8 has runs 9 and 10.

**Improved**
- **Searching a container.** The item you're currently searching for shows a "?" inside a ring of twelve dots that light up one by one as you rummage, like a dial filling. Items not reached yet stay as dim "?" tiles. (Before, it was a thin bar along the bottom of the tile.)
- **Finds pop.** When an item turns up, its tile flashes with a bright border that fades out over a moment, so your eye goes straight to it. Rare finds flash gold, along with the "Rare find" call-out and sound.

**Fixed**
- The control help text in the top-left corner no longer shows through the inventory panels when you open the inventory early in a game. It only shows over the game itself.

### 20 Dec, 11:55 AM: overnight run 9 (the backs and sides of the street)

Screenshot: `screenshots/19_back_alley.png` (where the track comes in behind the shops). In demo build 8.

**Improved**
- **The backs of the buildings.** Coming in from the track, the first thing you see is the back of the street, and it was bare walls with a hole for a door. Now:
  - Upstairs windows on the back, like the front: stone sills and lintels, frames, glass, curtains or boards.
  - A painted steel back door (green, oxblood, grey-blue or black) left swung open, with a push bar and kick plate, a concrete step, a canopy over it and a security light.
  - Drainpipes down the corners, a soil pipe up the back of flats and cafés, and a kitchen extract duct up the back of cafés. Shops and pharmacies have an air-conditioning unit on brackets.
  - A plinth along the foot of the walls, and a low parapet with coping round the roof.
- **The sides.** Two-storey buildings have small windows in their side walls upstairs, and the band between the floors and the one under the roof now carry on round the sides and back, so the ends of the row don't look like blank boxes.
- **Back yards.** Every building has a rusty metal bin out the back that you can search, with bin bags piled round it. Shops and pharmacies have stacked crates and boxes, cafés keep gas bottles by the back door, flats have a gas bottle or a box, and garages have a heap of old tyres, an oil drum, a jerrycan and sometimes a stepladder.

All matte materials, nothing gritty. New models are from Poly Haven and credited in `CREDITS.md`.

### 20 Dec, 10:50 AM: overnight run 8, demo build 7 (loot that fits the container)

Screenshots: `screenshots/17_pharmacy.png` and `screenshots/18_med_cabinet.png`. Demo build 7 has runs 7 and 8.

**New**
- **Loot depends on what you search.** Each kind of container now has its own loot:
  - **Medicine cabinets** in pharmacies: bandages and medkits, sometimes two, and a little cash.
  - **Kitchen cupboards** in cafés, and the shelves in shops and cafés: tinned stew, crackers, water and batteries.
  - **Tool chests** in garages: metal parts, batteries, circuit boards, now and then a hatchet, a pickaxe or pistol rounds.
  - **Sideboards** in flats: cloth, bags and rigs, cash, and sometimes a watch or a gold chain.
  - **Suitcases** in flats: clothes, cash, snacks, water, bandages, and a small chance of valuables.
  - **Scav stashes** (wooden military crates) in some garages and at the scav checkpoint: rifle and pistol rounds, cash, intel, medkits, sometimes a pistol or a gold chain.
- **New containers in the buildings.** A medicine cabinet behind the pharmacy counter, a kitchen cupboard in cafés, a sideboard and a suitcase in flats, a tool chest in garages, and a stash in the garages that don't have a weapon crate. All are real scanned models (Poly Haven, credited in `CREDITS.md`).
- **Rare finds.** Items now have a rarity:
  - Rare: gold chain, intel folder, assault rifle, raid pack.
  - Uncommon: wristwatch, circuit board, pistol, medkit, packs and rigs, 7.62 rounds.
  - Rare items take longer to turn up when you search (about a second more), uncommon ones a little longer.
  - Rare items have a gold border in your inventory, and uncommon ones a lighter border.
  - Finding a rare item shows "Rare find" with a pickup sound.

### 20 Dec, 9:55 AM: overnight run 7 (examine items, item menu)

Screenshots: `screenshots/15_examine.png` and `screenshots/16_item_menu.png`. In demo build 7.

**New**
- **Right-click menu on items.** Right-click any item in your pockets, rig, backpack or an open container for a menu of what you can do with it:
  - Examine.
  - Eat, Drink or Use for food, water and meds.
  - Hold in hands for weapons and tools, and Equip for packs and rigs.
  - Unload rounds, which empties a gun's magazine into your inventory.
  - Take, for items in a container.
  - Discard, which drops the item on the ground (you can pick it back up).
  Click anywhere else or press Esc to close the menu.
- **Examine window.** A large window with:
  - A big picture of the item, its type and size, and a proper write-up for every one of the 27 items.
  - Stats for the item's type:
    - Guns: calibre, magazine, damage, rate of fire, spread when aimed and from the hip, reload time and spare rounds. For the rifle in your hands it also lists every part fitted on the modding bench and notes the red dot.
    - Ammo: what gun it fits and its damage.
    - Food, water and meds: how much health, energy and hydration they give.
    - Packs and rigs: storage size.
    - Tools: what they gather.
  - For crafting and building materials, what they're used in.
  - Stack size, and weight per item and in total.
  Esc, the CLOSE button or a click outside closes it.

**Changed**
- Right-click no longer uses an item straight away. It opens the menu, with the usual action second in the list.

### 20 Dec, 8:45 AM: overnight run 6, demo build 6 (red dot sight)

New Windows build in `builds/`, with runs 5 and 6 (the reworked building fronts and the red dot). Screenshots: `screenshots/11_red_dot_ads.png` and `screenshots/09_mod_bench_red_dot.png`.

**New**
- **Micro red dot sight for the AK.** The modding bench (M) has a new **Sight** slot: iron sights or a micro red dot. It needs the B-13 top rail fitted, and it sits on the rear of the rail.
  - It's modelled after the compact tube sights people put on AK side mounts. It has a matte black anodised body with lens hoods, elevation and windage turrets under caps, a brightness dial on the left, and a clamp mount with a cross-bolt.
  - Aiming down sights with it fitted lines your eye up behind the sight. You look through a clear, faintly tinted lens at a crisp red dot, with your iron sights co-witnessing low.
  - Scavs whose rifles have the rail can carry one too.

**Fixed**
- The B-13 rail used to cover the iron sights with nothing to aim through. Fit the red dot and it's useful.

### 20 Dec, 7:45 AM: overnight run 5 (building fronts)

Screenshots: `screenshots/12_high_street_run5.png` and `screenshots/14_cafe_front.png`. In demo build 6.

**Improved**
- **The buildings no longer look like plain boxes.** Every front on the high street has been reworked:
  - The rooflines step up and down. Each building has a parapet of its own height with a stone coping on top and a moulded cornice under it, and two-storey buildings have a stone band between the floors.
  - Pilasters frame each shop front, and a cornice caps every shop sign.
  - Rendered walls come in six soft colours (cream, pale sage, stone, pale blue-grey, off-white, buff pink) instead of one grey.
- **Upper-floor windows are real windows.** They used to be planks stuck on a flat wall. Now they're set into the wall with a stone sill and lintel, white or dark frames, and glass. Behind them are curtains drawn to different widths, or the dark of an empty room. Some are boarded up from outside, and a few have lost their glass.

**New**
- **Black cast-iron drainpipes** down the corner of each building, with brackets and a hopper head at the top.
- **Striped canvas awnings** over the cafés and some shops, in faded green, red or navy with cream.
- **Café tables and folding chairs** left out on the pavement under the awnings, some knocked askew. You can't walk through the tables.
- **Caged wall lamps** beside shop doors, and **air-conditioning units** on brackets between some upper windows.

Everything new is matte and smooth, with no grain.

### 20 Dec, 6:40 AM: overnight run 4, demo build 5 (the high street gets lived in)

New Windows build in `builds/`, with everything from runs 3 and 4 (take all, drag and drop, weight, and the street below). Screenshot: `screenshots/12_high_street_run4.png`.

**New**
- **Shop signs with names.** The blank boards over the shop fronts now read MINI MARKET, GROCERIES & NEWS, PHARMACY and CHEMIST (with a cross), CAFE - BAKERY, COFFEE HOUSE, AUTO REPAIR, TYRES & EXHAUSTS and GARAGE - MOT, painted on with a soft fade, so you can tell from the street which building has medical loot and which has tools.
- **Road markings.** A worn dashed centre line with gaps where paint has gone, broken edge lines along both kerbs, and a zebra crossing at the west end of the street. All matte, no shine or sparkle.
- **Rubbish.** Piles of black bin bags by the bins and against the shop fronts, and rusty tin cans on the pavements and in the gutters.
- **Weeds** growing at the foot of the walls and out of the kerb line.

**Fixed**
- **Floating scav pistols.** A dead scav's gun is no longer drawn hanging in the air by the body. It's in their loot when you search them, as before.
- **Dumped tyres lie flat** in stacks of one to three instead of standing upright on the road as if about to roll away.

No grain, noise or gritty textures were added: everything new is matte and smooth.

### 20 Dec, 5:40 AM: overnight run 3 (looting and inventory feel)

Screenshot: `screenshots/06_inventory_takeall.png`. Not in a Windows build yet (build 4 doesn't have it); it goes into the next one.

**New**
- **Take all.** Containers have a TAKE ALL button under their grid. It moves everything you've found into your pockets, rig and backpack, as far as it fits, and leaves anything still unsearched where it is.
- **Drag and drop.** Press on an item and drag it to move it; it drops where you let go. If it doesn't fit there, it goes back where it came from. Click to pick up and click to place still works too.
- **Weight.** Every item has a weight (an AK is 3.6 kg, a round of 7.62 is 16 g). Building resources like wood and stone are kept light so gathering for your base stays practical. The gear panel shows what you're carrying against a 40 kg limit. Over the limit it turns red and you move slower, up to a quarter slower at 60 kg.
- **Inventory sounds.** A soft rustle when you pick an item up or take all, and a light knock when you put it down.

**Improved**
- **Container prompts tell you what's left.** "Search shelves" until you've searched it, then "Loot shelves (3)" with the number of items still in it, or "Shelves: empty". You can see from the prompt which shelves, tills and bins you've already cleared.


### 20 Dec, 5:05 AM: overnight run 2, demo build 4 (item pictures)

New Windows build in `builds/`, with everything from runs 1 and 2. Screenshot: `screenshots/06_inventory_icons.png`.

**New**
- **Item pictures in the inventory.** Every item now shows a proper picture instead of a coloured box with a word on it, like Tarkov. The AK shows as an AK, the medkit as a green first-aid tin, ammo as rounds and cartons, backpacks as packs, and so on.
  - All 27 items have pictures, including the new barter goods (banknotes, watch, gold chain, batteries, circuit board, intel folder).
  - The pictures were rendered from 3D models with clean, smooth lighting. They turn with the item when you rotate it with R.
  - The short name sits small in the top corner and the stack count or magazine count in the bottom corner, with a shadow so they read over the picture.
  - The pictures are sharp up to twice the normal interface size.


### 20 Dec, 4:15 AM: overnight run 1 (shop interiors, new loot)

Screenshot: `screenshots/13_shop_interior.png`.

**New**
- **Shop interiors.** The buildings on the high street were bare brick boxes inside. Now every ground floor is fitted out:
  - Painted plaster walls (a different colour for each kind of business), proper ceilings with strip lights (dead: no power), and skirting boards.
  - Floors to suit: marble chequer tiles in shops, warm tiles in pharmacies, a black-and-white chequer in cafés, wood laminate in flats and stained concrete in garages.
  - **Shops:** aisles of shelving down the middle and a counter with a till by the door.
  - **Pharmacies and cafés:** a counter across the back with the stock behind it. Cafés also have sofas and low tables.
  - **Flats:** a front room with a sofa, a desk and a cabinet.
  - **Garages:** barrels, a toolbox and jerrycans.
  - Shelves are stocked with tinned food, cartons, crates, medical boxes, toolboxes and jerrycans, and look half-ransacked.
  - Shop windows have frames, and about half still have glass (glass stops you, broken ones don't). Doors have frames and an open glass door.
  - Rooms are lit by the daylight coming in, so they're dimmer and warmer than the street and go dark at night.
- **New loot: barter goods.** Banknotes, wristwatches, gold chains, batteries, circuit boards and intel folders. They're worth carrying out for when traders arrive.
  - **Tills** can be searched. They hold banknotes and sometimes a watch or a gold chain.
  - **Desks and cabinets** in flats hold small valuables and electronics.
  - Garages can turn up circuit boards and batteries, and weapon crates can hold intel folders.

**Fixed**
- Props made of several linked parts (like the toolbox lid and handle) are now put together correctly.

**Known issues**
- Inventory items are still plain coloured tiles. Item pictures come next.


### 20 Dec, 2:51 AM: demo build 3 (looting, tooltips, street grain)

New Windows build in `builds/`. Also confirmed in a render: aiming down the rifle sights now shows a proper rear notch and front post sight picture (screenshot `02_ads_fixed.png`).

**New**
- **Searching containers.** Shelves, cabinets, cars, bins, crates and scav bodies now have to be searched. Their items start as dark "?" tiles and turn up one at a time, top-left first, with a progress bar on the one you're searching for and rummaging sounds. Bigger items take a little longer to dig out. You can't take an item until you've found it. Your own storage boxes, dropped items and your body are never hidden.
- **Item tooltips.** Hover over any item in the inventory to see its name, type, size, stack count or magazine, and a description.

**Fixed**
- **Grain on the street.** The road's gritty asphalt texture and its bump map caught sky reflections, which sparkled like film grain at a distance. The road is now smooth, matte asphalt and the pavements are matte concrete with no bump maps. There is no grain effect anywhere in the game, and none will be added.
