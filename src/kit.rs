//! What there is to find for the guns in armoury.rs: the guns themselves, their magazines and
//! rounds, and the parts that go on more than one of them. One line each, like goods.rs.

use crate::{
    armoury,
    goods::{Good, g},
    guns::Fit,
    items::{Category, Item, ItemId::{self, *}, LootTable, Rarity},
};

const GUN: Category = Category::Weapon;
const MAG: Category = Category::Magazine;
const AMMO: Category = Category::Ammo;
const PART: Category = Category::Part;
const C: Rarity = Rarity::Common;
const U: Rarity = Rarity::Uncommon;
const R: Rarity = Rarity::Rare;

#[rustfmt::skip]
pub const KIT: &[Good] = &[
    // --- guns
    g(Tt33, "TT-33 pistol", "TT-33", (2, 1), 1, GUN, C, 210, 0.85, "7.62x25, 8-round magazine. Small, fast bullets that go through more than you'd think.", "Flat, plain and older than anybody carrying one. There's no safety to speak of, so mind where it's pointing."),
    g(M9, "M9A1 pistol", "M9A1", (2, 1), 1, GUN, U, 340, 0.95, "9x19, 15-round magazine.", "An army pistol with a rail under the barrel. The slide's cut away on top, so the empties have nowhere to stick."),
    g(Deagle, "Mark 19 pistol", "MK 19", (2, 1), 1, GUN, R, 780, 2.0, ".44 Magnum, 8-round magazine. Two hands.", "Two kilos of steel and a bore you could lose a finger in. Whoever bought it wanted people to see it."),
    g(Skorpion, "vz. 61 machine pistol", "VZ. 61", (3, 2), 1, GUN, U, 430, 1.3, "9x18, 20-round magazine, auto and semi. A handful, and that's all it takes.", "Tank crews had these, because it's hard to get out of a tank with anything bigger. Rechambered by somebody with patience."),
    g(Mp40, "MP 40 submachine gun", "MP 40", (4, 2), 1, GUN, U, 640, 4.0, "9x19, 32-round magazine, auto. Slow and steady.", "Dug out of a loft, still in its grease. It ticks over like a sewing machine, and it's older than your grandmother."),
    g(Ppsh, "PPSh-41 submachine gun", "PPSH-41", (5, 2), 1, GUN, U, 720, 3.6, "7.62x25, 71-round drum, 900 rounds a minute.", "A stamped jacket, a wooden stock and a drum like a biscuit tin. It empties itself in five seconds if you let it."),
    g(Ump, "UMP45 submachine gun", "UMP45", (4, 2), 1, GUN, R, 940, 2.3, ".45, 25-round magazine, auto and semi. A push, not a snap.", "Mostly plastic and hard to break. The big slow rounds make it easy to hold on somebody."),
    g(Mp7, "MP7A1 submachine gun", "MP7A1", (4, 2), 1, GUN, R, 1650, 1.9, "4.6x30, 40-round magazine, auto and semi. Small bullets made for armour.", "The size of a big pistol and the reach of a small rifle. Finding rounds for it is your problem."),
    g(Thompson, "M1928A1 submachine gun", "M1928A1", (5, 2), 1, GUN, U, 760, 4.9, ".45, 50-round drum, auto and semi. Heavy enough to hold itself still.", "Walnut, blued steel and a finned barrel, made when guns were made like clocks. You'll know you're carrying it."),
    g(Uzi, "Uzi submachine gun", "UZI", (3, 2), 1, GUN, U, 580, 3.5, "9x19, 32-round magazine, auto and semi. The magazine goes up the grip.", "A steel box with a hole at one end. Hand finds hand in the dark, so you can load it without looking."),
    g(Mac10, "M10 machine pistol", "M10", (3, 2), 1, GUN, C, 420, 2.7, "9x19, 32-round magazine, over 1,100 rounds a minute. Hold on.", "Welded out of bent sheet, and it empties faster than you can say so. Good across a room, and nowhere else."),
    g(M870, "M870 pump shotgun", "M870", (5, 2), 1, GUN, U, 520, 3.5, "12 gauge pump, 7 in the tube, with spares on the receiver.", "Six shells in a saddle on its side and a rail along the top. The police had racks full of them."),
    g(M1014, "M1014 shotgun", "M1014", (5, 2), 1, GUN, R, 1250, 3.8, "12 gauge, 7 in the tube, loads itself.", "It takes gas off the shell to work the action, so it kicks less than it should and never needs racking."),
    g(Coach, "Coach gun", "COACH", (5, 1), 1, GUN, C, 260, 3.1, "12 gauge, two barrels, side by side. Two shots, and then you're busy.", "Somebody's grandfather kept it behind a door. Both barrels, two triggers' worth of trouble and nothing to go wrong."),
    g(Mosin, "Mosin M38 carbine", "M38", (6, 1), 1, GUN, C, 480, 3.5, "7.62x54R bolt action, 5 rounds off a clip.", "There were millions made and it feels as if half of them are here. Stiff, loud, and it'll put you on your back foot."),
    g(Kar98, "98k rifle", "98K", (6, 1), 1, GUN, U, 820, 3.9, "7.92x57 bolt action, 5 rounds off a clip.", "The bolt everyone else copied. The numbers on it all match, which somebody would have paid a lot for once."),
    g(Sv98, "SV-98 sniper rifle", "SV-98", (6, 2), 1, GUN, R, 1950, 5.8, "7.62x54R bolt action, 10-round magazine. Made for one thing.", "A match rifle that joined the army. The stock's adjustable in every direction, and it'll outshoot you."),
    g(Sks, "SKS carbine", "SKS", (6, 1), 1, GUN, C, 540, 3.8, "7.62x39, 10 rounds off a clip, one for each pull.", "It lost to the rifle that came after it, so everybody's shed has one. Honest, light on the shoulder and hard to kill."),
    g(Garand, "M1 rifle", "M1", (6, 2), 1, GUN, U, 960, 4.3, ".30-06, 8 rounds in a clip, one for each pull.", "Eight rounds go in at once and the clip comes out with a ping when it's empty. Everyone who hears it knows what it means."),
    g(M14, "M14 rifle", "M14", (6, 2), 1, GUN, R, 1480, 4.1, "7.62x51, 20-round magazine, auto and semi. The auto's for show.", "Wood, steel and a cartridge that carries for ever. On auto it points itself at the sky."),
    g(Svd, "SVD sniper rifle", "SVD", (6, 2), 1, GUN, R, 1900, 4.3, "7.62x54R, 10-round magazine, one for each pull.", "Long, thin and light for what it does. Every squad had one man with one of these, and he was always at the back."),
    g(Aug, "AUG A1 rifle", "AUG", (4, 2), 1, GUN, R, 1420, 3.6, "5.56x45, 30-round magazine, auto and semi. A full barrel in a short gun.", "All the works are in the butt, behind your hand. The magazine's clear, so you can see how much trouble you're in."),
    g(Famas, "FAMAS F1 rifle", "FAMAS", (4, 2), 1, GUN, R, 1280, 3.6, "5.56x45, 25-round magazine, close to 950 rounds a minute.", "They called it the bugle, for the handle on top. It's quick, and it throws brass at whoever's beside you."),
    g(Hk416, "416 A5 carbine", "416 A5", (5, 2), 1, GUN, R, 1750, 3.5, "5.56x45, 30-round magazine, auto and semi. Runs clean when others clog.", "An M4 with the one thing everybody complained about put right. The Garrison's best have them, and don't leave them lying about."),
    g(M16, "M16A4 rifle", "M16A4", (6, 2), 1, GUN, R, 1380, 3.6, "5.56x45, 30-round magazine, auto and semi. Long barrel, small groups.", "The long one. Fixed stock, carrying handle and rails all round the front that somebody's cut their knuckles on."),
    g(Ak15, "AK-15 rifle", "AK-15", (5, 2), 1, GUN, R, 1320, 3.5, "7.62x39, takes AKM magazines, auto and semi.", "The same old rifle with everything people used to bolt on already built in. It still doesn't care about mud."),
    g(Ak104, "AK-104 carbine", "AK-104", (5, 2), 1, GUN, U, 1040, 3.2, "7.62x39, takes AKM magazines. Short, with the heavy round.", "Somebody's sprayed it sand and put good parts on it, then got through most of the paint again."),
    g(M249, "M249 machine gun", "M249", (6, 3), 1, GUN, R, 2900, 7.5, "5.56x45, belt out of a 100-round box. Get down behind it.", "It'll keep a whole street's heads down for as long as there's belt. After that you're holding seven kilos of hot metal."),
    g(Mg3, "MG3 machine gun", "MG3", (6, 3), 1, GUN, R, 3100, 10.5, "7.62x51, 50-round belt drum, 1,200 rounds a minute.", "It doesn't sound like shots, it sounds like cloth tearing. Nobody runs with one of these. They put it down somewhere and stay there."),
    // --- more of them
    g(Ak74, "AK-74 rifle", "AK-74", (5, 2), 1, GUN, C, 590, 3.4, "5.45x39, 30-round magazine, auto and semi.", "Birch and bakelite, and somebody's initials cut in the stock. The one everybody's uncle carried."),
    g(Ak101, "AK-101 rifle", "AK-101", (5, 2), 1, GUN, U, 860, 3.4, "5.56x45, its own 30-round magazine, auto and semi. The old rifle in the other side's cartridge.", "Made to be sold abroad. It came back."),
    g(Ak103, "AK-103 rifle", "AK-103", (5, 2), 1, GUN, U, 900, 3.4, "7.62x39, takes AKM magazines, auto and semi.", "Black plastic where the wood was, and everything else as it always has been."),
    g(Ak105, "AK-105 carbine", "AK-105", (4, 2), 1, GUN, U, 840, 3.2, "5.45x39, takes AK-74 magazines. Short enough for a doorway.", "Half way between the long one and the stubby one, and better than either in a stairwell."),
    g(Ak12, "AK-12 rifle", "AK-12", (5, 2), 1, GUN, R, 1360, 3.5, "5.45x39, takes AK-74 magazines. A little quicker, and a rail end to end.", "The new pattern. The sights moved, the grip's comfortable, and old hands complain about all of it."),
    g(Rpk, "RPK machine gun", "RPK", (6, 2), 1, GUN, U, 980, 4.8, "7.62x39, 45-round magazine, takes AKM magazines. A long heavy barrel on a bipod.", "An AKM that's been stretched. Walnut, worn smooth where a cheek goes."),
    g(Saiga12k, "Saiga-12K shotgun", "SAIGA-12K", (4, 2), 1, GUN, R, 1080, 3.5, "12 gauge, 8-round magazine, one for each pull. Short, wide and very loud.", "The barrel's been cut back, the butt folds, and there's a crown on the end for leaning on locks."),
    g(M4Cqb, "Mk 18 carbine", "MK 18", (4, 2), 1, GUN, R, 1390, 2.9, "5.56x45, 30-round magazine, auto and semi. Ten inches of barrel.", "Made for ships and corridors. It lights up the room and everybody in it knows where you are."),
    g(M16A2, "M16A2 rifle", "M16A2", (6, 2), 1, GUN, U, 1010, 3.6, "5.56x45, 30-round magazine, auto and semi. Twenty inches of barrel.", "Ribbed handguards and a carrying handle nobody was allowed to carry it by."),
    g(Hk417, "417 A2 rifle", "417 A2", (6, 2), 1, GUN, R, 2350, 4.6, "7.62x51, 20-round magazine, auto and semi. Reaches as far as you can see.", "The 416's big brother. Rare, heavy and worth crossing a city for."),
    g(ThompsonM1, "M1A1 submachine gun", "M1A1", (5, 2), 1, GUN, U, 610, 4.6, ".45, 30-round magazine, auto and semi.", "The cheap one, with the fins, the drum and the front grip left off. It lost nothing that mattered."),
    g(M21, "M21 marksman rifle", "M21", (6, 2), 1, GUN, R, 2050, 4.9, "7.62x51, 20-round magazine, one for each pull. A rail over the top for a scope.", "An M14 somebody took a great deal of trouble over, bedded into a fibreglass stock."),
    g(M45, "M45A1 pistol", "M45A1", (2, 1), 1, GUN, R, 560, 1.1, ".45, 7-round magazine. A rail under the barrel for a light.", "A hundred years after the first one, and all they did was paint it and give it somewhere to hang a torch."),
    g(Mp5Sd, "MP5SD submachine gun", "MP5SD", (5, 2), 1, GUN, R, 1580, 3.4, "9x19, 30-round magazine, auto and semi. Silenced as built.", "You hear the bolt and the brass, and that's all. Somebody signed for this one."),
    g(Mp5k, "MP5K submachine gun", "MP5K", (3, 2), 1, GUN, U, 760, 2.1, "9x19, 30-round magazine, 900 rounds a minute. No stock.", "Made to go under a coat. Both hands, or it goes where it likes."),
    g(AsVal, "AS VAL rifle", "AS VAL", (5, 2), 1, GUN, R, 1820, 2.6, "9x39, 20-round magazine, auto and semi. Silenced as built.", "The VSS's brother, with a stock that folds. It makes a noise like somebody clapping in gloves."),
    g(Svds, "SVDS sniper rifle", "SVDS", (6, 2), 1, GUN, R, 2080, 4.5, "7.62x54R, 10-round magazine, one for each pull. Shorter, with a folding stock.", "For people who had to jump out of an aeroplane with one."),
    g(SawnOff, "Sawn-off shotgun", "SAWN-OFF", (3, 1), 1, GUN, C, 190, 2.2, "12 gauge, two barrels, cut short at both ends.", "Somebody did this in a shed with a hacksaw. Past the end of the room, don't bother."),
    g(Obrez, "Obrez", "OBREZ", (3, 1), 1, GUN, C, 330, 2.4, "7.62x54R bolt action, 5 rounds. A rifle cut down to go in a coat.", "All of the bang and none of the barrel. You get a fireball and a sore wrist, and whoever's in front gets worse."),
    g(M9130, "Mosin M91/30 rifle", "M91/30", (6, 1), 1, GUN, U, 560, 4.0, "7.62x54R bolt action, 5 rounds off a clip. The long one.", "As tall as some of the lads they gave it to. It still shoots where it's looking."),
    g(M590, "M590A1 pump shotgun", "M590A1", (5, 2), 1, GUN, U, 640, 3.6, "12 gauge pump, 8 in the tube, with a ring to look through.", "There's a slotted cover over the barrel, because after the fifth shell you'll want to hold it there."),
    g(M870Short, "M870 breacher", "BREACHER", (4, 1), 1, GUN, U, 430, 2.6, "12 gauge pump, 4 in the tube. No stock, and hardly any barrel.", "For doors. It'll do for whoever's behind one too."),
    g(Pb, "PB silent pistol", "PB", (3, 1), 1, GUN, R, 620, 1.0, "9x18, 8-round Makarov magazine. Silenced as built.", "A Makarov that joined the wrong department. The front half unscrews, and nobody admits to owning it."),
    g(Ak101Mag, "AK-101 magazine", "30 RD", (1, 2), 1, MAG, U, 44, 0.2, "5.56x45. Thirty rounds, for the AK-101.", "Straighter than the others. It'll go in half way on the wrong rifle, and then you're in trouble."),
    g(Hk417Mag, "417 magazine", "20 RD", (1, 2), 1, MAG, R, 74, 0.24, "7.62x51. Twenty rounds.", "Smoky plastic you can count the rounds through."),
    g(ThompsonMag, "M1A1 magazine", "30 RD", (1, 2), 1, MAG, U, 40, 0.34, ".45. Thirty rounds.", "A straight steel box. It doesn't rattle, which is half of why they gave up on the drum."),
    g(P17, "P17 pistol", "P17", (2, 1), 1, GUN, U, 380, 0.9, "9x19, 17-round magazine. A rail under the barrel for a light.", "Mostly plastic, no safety to forget and nothing to polish. It goes off every time, which is all anybody asks."),
    g(Scar, "Mk 17 battle rifle", "MK 17", (6, 2), 1, GUN, R, 2480, 4.0, "7.62x51, 20-round magazine, auto and semi. Light for what it throws.", "Sand coloured from end to end, with a butt like a winter boot. Somebody walked a long way with this."),
    g(Vector, "V45 submachine gun", "V45", (4, 2), 1, GUN, R, 1720, 2.7, ".45, 25-round magazine, 1,100 rounds a minute, and it hardly climbs.", "There's a weight inside that drops as it fires and drags the barrel back down. It looks like a staple gun and works like a hose."),
    g(G36, "G36 rifle", "G36", (5, 2), 1, GUN, U, 1240, 3.6, "5.56x45, 30-round magazine you can see into, auto and semi.", "Plastic where you'd expect steel. Leave it in the sun and it shoots round corners, or that's what they said."),
    g(Ax, "AX sniper rifle", "AX", (6, 2), 1, GUN, R, 2900, 6.1, "7.62x51 bolt action, 10-round magazine. Made for one careful shot.", "An alloy backbone with a barrel hung on the front. Everything on it moves until it fits you, and then it doesn't."),
    g(P17Mag, "P17 magazine", "17 RD", (1, 1), 1, MAG, U, 30, 0.1, "9x19. Seventeen rounds.", "Steel inside, plastic outside. Drop it as often as you like."),
    g(ScarMag, "Mk 17 magazine", "20 RD", (1, 2), 1, MAG, R, 76, 0.26, "7.62x51. Twenty rounds.", "Heavy enough to throw at somebody once it's empty."),
    g(VectorMag, "V45 magazine", "25 RD", (1, 2), 1, MAG, R, 58, 0.18, ".45. Twenty-five rounds.", "Long, straight, and empty before you've noticed."),
    g(G36Mag, "G36 magazine", "30 RD", (1, 2), 1, MAG, U, 46, 0.13, "5.56x45. Thirty rounds.", "See-through, with lugs down the side to clip it to another."),
    g(AxMag, "AX magazine", "10 RD", (1, 1), 1, MAG, R, 82, 0.22, "7.62x51. Ten rounds, for the AX.", "Folded steel with a lip so sharp you'll find it in the dark."),
    // --- magazines
    g(TtMag, "TT-33 magazine", "8 RD", (1, 1), 1, MAG, C, 16, 0.08, "7.62x25. Eight rounds.", "Thin steel with a number stamped on the floor plate that doesn't match anything you own."),
    g(M9Mag, "M9 magazine", "15 RD", (1, 1), 1, MAG, U, 28, 0.1, "9x19. Fifteen rounds.", "Two rows side by side, coming to one at the top. Your thumb will hate the last three."),
    g(DeagleMag, "Mark 19 magazine", "8 RD", (1, 1), 1, MAG, R, 60, 0.18, ".44 Magnum. Eight rounds.", "As wide as some people's grips."),
    g(SkorpionMag, "vz. 61 magazine", "20 RD", (1, 1), 1, MAG, U, 26, 0.1, "9x18. Twenty rounds.", "Short, curved and light enough to forget about in a shirt pocket."),
    g(Mp40Mag, "MP 40 magazine", "32 RD", (1, 2), 1, MAG, U, 34, 0.3, "9x19. Thirty-two rounds.", "Long and straight. Don't hold the gun by it, whatever you've seen in films."),
    g(PpshDrum, "PPSh drum", "71 RD", (2, 2), 1, MAG, U, 95, 1.15, "7.62x25. Seventy-one rounds, wound round a spring.", "You wind it, stand the rounds up in it one by one, and put the lid on. Best done sitting down."),
    g(UmpMag, "UMP45 magazine", "25 RD", (1, 2), 1, MAG, R, 52, 0.21, ".45. Twenty-five rounds.", "Clear strips up the sides, so you can count what's left without taking it out."),
    g(Mp7Mag, "MP7 magazine", "40 RD", (1, 2), 1, MAG, R, 78, 0.15, "4.6x30. Forty rounds.", "Longer than the grip it goes up, and full of bullets no bigger than a matchstick."),
    g(ThompsonDrum, "M1928 drum", "50 RD", (2, 2), 1, MAG, U, 110, 1.1, ".45. Fifty rounds, and a key to wind it.", "Full, it weighs as much as a small gun. It rattles when you walk, so everyone knows you've got it."),
    g(UziMag, "Uzi magazine", "32 RD", (1, 2), 1, MAG, U, 34, 0.22, "9x19. Thirty-two rounds.", "Straight, steel and as good as new once the rust's rubbed off."),
    g(MacMag, "M10 magazine", "32 RD", (1, 2), 1, MAG, C, 26, 0.2, "9x19. Thirty-two rounds, gone in a second and a half.", "Get several."),
    g(Sv98Mag, "SV-98 magazine", "10 RD", (1, 1), 1, MAG, R, 95, 0.23, "7.62x54R. Ten rounds.", "The rims have to go in the right way round, each in front of the last."),
    g(M14Mag, "M14 magazine", "20 RD", (1, 2), 1, MAG, R, 72, 0.24, "7.62x51. Twenty rounds.", "It rocks in front first, and there's a proper clunk when it's home."),
    g(SvdMag, "SVD magazine", "10 RD", (1, 1), 1, MAG, R, 88, 0.21, "7.62x54R. Ten rounds.", "Waffled steel, slightly curved. They were numbered to the rifle, and people cared."),
    g(AugMag, "AUG magazine", "30 RD", (1, 2), 1, MAG, R, 60, 0.13, "5.56x45. Thirty rounds, and you can see every one.", "See-through plastic gone the colour of weak tea."),
    g(FamasMag, "FAMAS magazine", "25 RD", (1, 2), 1, MAG, R, 54, 0.15, "5.56x45. Twenty-five rounds.", "Meant to be thrown away after one go. Nobody has."),
    g(M249Box, "M249 belt box", "100 RD", (2, 2), 1, MAG, R, 190, 0.35, "5.56x45. A hundred rounds on a belt.", "A green box with a flap. The belt comes out of the top like a tongue."),
    g(Mg3Drum, "MG3 belt drum", "50 RD", (2, 2), 1, MAG, R, 170, 0.45, "7.62x51. Fifty rounds on a belt, rolled up.", "Clips on the left side and saves you dragging the belt through the dirt."),
    // --- rounds
    g(Ammo44, ".44 Magnum rounds", ".44 MAG", (1, 1), 40, AMMO, R, 7, 0.024, "For the Mark 19. Big, fast and hard on the wrists.", "Fat brass and a flat soft nose. Six in your hand feels like a lot."),
    g(Ammo46, "4.6x30 rounds", "4.6", (1, 1), 60, AMMO, R, 9, 0.0065, "For the MP7. Tiny, quick and pointed at armour.", "They look like toys. They're steel all the way through."),
    g(Ammo762x25, "7.62x25 rounds", "7.62x25", (1, 1), 50, AMMO, C, 3, 0.011, "For the TT-33 and the PPSh. Fast for a pistol round.", "Copper-washed and loose in a paper wrap, seventy to a packet, for whoever was filling a drum."),
    g(Ammo3006, ".30-06 rounds", ".30-06", (1, 1), 40, AMMO, U, 9, 0.027, "For the M1. A full-size cartridge from when that's all there was.", "Long as your finger, in black clips of eight."),
    g(Ammo792, "7.92x57 rounds", "7.92", (1, 1), 40, AMMO, U, 9, 0.026, "For the 98k. Heavy, flat and older than most countries.", "Headstamped with a year that makes you stop and count."),
    g(Ammo54R, "7.62x54R rounds", "7.62x54R", (1, 1), 40, AMMO, C, 7, 0.024, "For the Mosin, the SVD and the SV-98.", "Rimmed, tapered and still being made a hundred and thirty years on, or it was."),
    g(Ammo54RAp, "7.62x54R steel core", "54R AP", (1, 1), 40, AMMO, R, 15, 0.025, "Goes through plates. Less of it left when it's out the other side.", "A black tip with a red ring. There's a reason they counted these back in."),
    g(Ammo9Ap, "9x19 steel core", "9x19 AP", (1, 1), 50, AMMO, R, 7, 0.011, "Gets a pistol through soft armour.", "Light, hot and hard. The tin says not for old pistols."),
    g(Ammo9Hp, "9x19 hollow point", "9x19 HP", (1, 1), 50, AMMO, U, 4, 0.012, "Opens up inside. Stopped dead by anything stiff.", "Police issue. A little cup in the nose of each one."),
    g(Ammo556Ap, "5.56 steel core", "5.56 AP", (1, 1), 60, AMMO, R, 12, 0.013, "Hard to stop. Does a bit less when it isn't.", "Black tips in a grey box with the label cut off."),
    g(Ammo556Hp, "5.56 soft point", "5.56 SP", (1, 1), 60, AMMO, U, 6, 0.012, "A hunting round. Fine on deer, and on people without plates.", "Lead showing at the tip. The box has a fox on it."),
    g(Ammo762x51Ap, "7.62x51 steel core", "7.62x51 AP", (1, 1), 40, AMMO, R, 18, 0.025, "There isn't much it won't go through.", "Belted once: you can see the marks of the links on the cases."),
    g(Ammo45Ap, ".45 steel core", ".45 AP", (1, 1), 50, AMMO, R, 8, 0.02, "What you load when they've started wearing vests.", "Somebody turned these on a lathe, one at a time, and scratched a cross on each."),
    g(Ammo12gFlechette, "12 gauge flechette", "FLECH", (1, 1), 20, AMMO, R, 11, 0.044, "Twenty little steel darts instead of eight round balls.", "They were going to win a war with these. Mostly they stick in doors."),
    // --- parts: the front end
    g(BirdcageHider, "Four-prong flash hider", "HIDER", (1, 1), 1, PART, U, 95, 0.09, "5.56. Hides the flash and takes a little off the climb.", "Slotted steel that rings like a tuning fork if you flick it."),
    g(ProngHider, "Vented flash hider", "HIDER V", (1, 1), 1, PART, U, 85, 0.08, "5.56. Next to no flash, and a tidier group.", "Long slots down a thin tube. In the dark it's the difference between a spark and a bonfire."),
    g(TankBrake, "Two-port brake", "BRAKE 2", (1, 1), 1, PART, U, 150, 0.16, "AK pattern. Takes a lot of the kick, and gives it to everybody else.", "Two great slots cut in a steel drum. Somebody saw one on a tank and thought, why not."),
    g(VentedBrake, "Birdhouse brake", "BRAKE V", (1, 1), 1, PART, R, 170, 0.14, "For full-size rifles. Flat shooting, and no friends.", "Open windows and a toothed end, for pushing against things you'd rather break than climb."),
    g(LongSuppressor, "Long suppressor", "SILENCER L", (3, 1), 1, PART, R, 560, 0.62, "For full-size rifles. They'll hear something, and not know where.", "A sleeved can as long as your forearm with nothing written on it."),
    g(WideSuppressor, "Heavy suppressor", "SILENCER H", (3, 1), 1, PART, R, 610, 0.74, "For full-size rifles. The quietest there is, and the heaviest.", "Scuffed paint over welded baffles. It weighs on the end of the barrel like a hand pushing down."),
    g(QuadHandguard, "Quad-rail handguard", "QUAD", (3, 1), 1, PART, U, 230, 0.42, "AR pattern. Rails on all four sides.", "Like holding a cheese grater. Glove makers must have loved it."),
    g(SlimHandguard, "Free-float handguard", "FREE FLOAT", (3, 1), 1, PART, R, 340, 0.34, "AR pattern. Doesn't touch the barrel, so nothing you do to it does either.", "One long piece of alloy, drilled out until there's more hole than metal."),
    g(HeavyBarrel, "Heavy barrel", "BARREL H", (4, 1), 1, PART, R, 380, 0.55, "Thicker steel: small groups and less kick, but slower to swing.", "It fills the handguard with nothing to spare. Still in its oiled paper."),
    g(LightBarrel, "Fluted barrel", "BARREL F", (4, 1), 1, PART, R, 300, 0.2, "Cut away where it can be: quick to bring round, livelier in the hand.", "Six long grooves down it. Lighter than it has any right to be."),
    g(GasRegulator, "Gas regulator", "GAS REG", (1, 1), 1, PART, U, 120, 0.05, "Turns the gas down to what's needed, and the kick with it.", "Four notches and a coin slot. Somebody's marked the good one with a file."),
    // --- under it
    g(StubbyGrip, "Stubby foregrip", "STUBBY", (1, 1), 1, PART, U, 85, 0.09, "Short and quick. Good in doorways.", "Just enough of it for three fingers."),
    g(TallGrip, "Long foregrip", "LONG GRIP", (1, 1), 1, PART, U, 110, 0.12, "The most hold you can get on a rifle that's trying to climb.", "A broom handle, more or less. There's a place inside for a cleaning rod and somebody's cigarettes."),
    g(FoldingGrip, "Folding foregrip", "FOLD GRIP", (1, 1), 1, PART, U, 130, 0.1, "Down when you want it, flat when you don't.", "A catch, a pin and a slab of ribbed plastic."),
    // --- what you look through
    g(MicroDot, "Tube red dot", "TUBE DOT", (1, 1), 1, PART, R, 380, 0.17, "A closed dot sight on a tall mount. Rain doesn't trouble it.", "Sealed both ends, so there's nothing to wipe but the outside. The battery will see you out."),
    g(CompactScope, "3.4x combat scope", "SCOPE 3.4", (2, 1), 1, PART, R, 520, 0.7, "Tough, clear, and steady enough for the long end of a street.", "Off a machine gun, by the rubber on it. Dropped, stood on and rained on, and it hasn't moved."),
    g(HuntingScope, "8x marksman scope", "SCOPE 8", (3, 1), 1, PART, R, 860, 0.68, "As far as you can see, you can hit. Hopeless up close.", "The paint's worn through to silver on every edge. Somebody's lived behind this."),
    g(ScopeRail, "Scope rail", "RAIL", (2, 1), 1, PART, C, 70, 0.09, "Screws to the top of a gun that hasn't got one, so sights have something to stand on.", "A strip of slotted alloy, and four screws somebody's taped to the back of it."),
    // --- the back end
    g(CarbineStock, "Carbine stock", "STOCK C", (2, 1), 1, PART, U, 130, 0.27, "AR pattern. Slides in and out, and weighs nothing.", "Six clicks and a rattle. Every armoury in the west was full of them."),
    g(HeavyStock, "Marksman stock", "STOCK M", (2, 1), 1, PART, R, 240, 0.41, "AR pattern. A wide cheek and a deep rubber butt.", "Slab sides to put your face against, and a compartment with a dead battery in it."),
    g(CollapsingStock, "Skeleton stock", "STOCK S", (2, 1), 1, PART, U, 170, 0.29, "AK pattern. Light, folding and quick to the shoulder.", "Not much of it, and all of that in the right place."),
    g(RailStock, "Adjustable stock", "STOCK A", (2, 1), 1, PART, R, 260, 0.48, "AK pattern. A cheek piece and a butt pad you can set to fit you.", "Sand paint over alloy. The lever's got a good firm click to it."),
    g(RubberisedGrip, "Swept grip", "GRIP S", (1, 1), 1, PART, U, 75, 0.07, "AR pattern. Fills the hand.", "Smooth, slightly soft, and it doesn't get cold."),
    g(StippledGrip, "Standard A2 grip", "GRIP A2", (1, 1), 1, PART, C, 35, 0.06, "AR pattern. The ordinary one, with a bump for your finger.", "The bump's in the wrong place for everybody."),
    g(MouldedGrip, "Machine gunner's grip", "GRIP M", (1, 1), 1, PART, U, 90, 0.1, "AR pattern. Fat and steep, for holding on through long bursts.", "Hard black plastic with a trapdoor in the bottom."),
    g(ErgoGrip, "Finger-groove grip", "GRIP E", (1, 1), 1, PART, U, 80, 0.08, "AK pattern. Shaped like a hand, for once.", "Whoever drew it had actually held one of these rifles."),
    g(ScaledGrip, "Honeycomb grip", "GRIP H", (1, 1), 1, PART, R, 120, 0.08, "AK pattern. Won't move in a wet glove.", "Little rings cut all down the sides, half full of sand paint."),
    g(RecoilPad, "Recoil pad", "PAD", (1, 1), 1, PART, C, 55, 0.12, "Thick rubber over the butt. Your shoulder will notice.", "Smells of tyres. Slips on over whatever's there."),
    g(CheekRest, "Cheek rest", "CHEEK", (2, 1), 1, PART, C, 60, 0.14, "Puts your eye where the glass is, the same every time.", "Canvas, foam and two straps, with loops for five rounds that you'll never remember are there."),
    g(QuickSling, "Two-point sling", "SLING", (2, 1), 1, PART, C, 65, 0.15, "Wrap your arm in it and the gun sits still.", "Pull the tab and it goes tight. Pull the other and it doesn't."),
    // --- inside it
    g(MatchTrigger, "Match trigger", "TRIGGER", (1, 1), 1, PART, R, 220, 0.06, "Lighter and cleaner. The shot goes when you meant it to.", "Polished until it squeaks. There's no creep in it at all."),
    g(StiffSpring, "Heavy recoil spring", "SPRING", (1, 1), 1, PART, U, 70, 0.05, "Slows the bolt down before it hits the end.", "Fresh wire, two coils longer than the old one."),
    g(PolishedBolt, "Polished bolt", "BOLT", (1, 1), 1, PART, R, 260, 0.3, "Runs smoother, so everything you do with it is quicker.", "Somebody spent a winter on this with a rag and jeweller's paste."),
    g(BigHandle, "Extended charging handle", "HANDLE", (1, 1), 1, PART, U, 80, 0.05, "Easier to find, easier to pull.", "A bigger lump of metal where you want a bigger lump of metal."),
    g(Magwell, "Flared magazine well", "MAGWELL", (1, 1), 1, PART, U, 95, 0.07, "A funnel. The magazine finds its own way in.", "Clamps on with two screws. You'll wonder how you managed."),
    g(GripTape, "Grip tape", "GRIP TAPE", (1, 1), 1, PART, C, 25, 0.02, "Sandpaper for your pistol.", "Off a skateboard, cut to shape with a razor."),
    g(NightSights, "Night sights", "TRITIUM", (1, 1), 1, PART, U, 140, 0.03, "Three little green lamps on the sights that never go out.", "They've been glowing since before the war, and they'll be glowing after you."),
    g(LightHammer, "Skeleton hammer", "HAMMER", (1, 1), 1, PART, U, 75, 0.02, "Falls faster because there's less of it.", "Drilled through the middle, like a doughnut."),
    g(PistolLight, "Pistol light", "P. LIGHT", (1, 1), 1, PART, U, 190, 0.08, "Clips under a pistol's barrel.", "Two switches, one for each side, and a cap on a bit of wire so you can't lose it."),
];

/// Everything here, and what's in mods.rs.
pub fn all() -> impl Iterator<Item = &'static Good> {
    KIT.iter().chain(crate::mods::goods())
}

/// How much a player has to have done before a trader will sell one.
pub fn trusted(id: ItemId) -> Option<u32> {
    let k = all().find(|k| k.id == id)?;
    Some(match (k.cat, k.rarity()) {
        (Category::Weapon, R) if k.value() > 1600 => 20,
        (_, R) => 13,
        (Category::Weapon, U) => 8,
        (_, U) => 4,
        _ => 1,
    })
}

/// What one of these parts does.
pub fn effect(part: ItemId) -> Fit {
    let f = Fit::default();
    match part {
        BirdcageHider => Fit { rise: 0.94, side: 0.92, loud: 0.96, length: 0.01, ..f },
        ProngHider => Fit { rise: 0.97, spread: 0.97, loud: 0.94, length: 0.01, ..f },
        TankBrake => Fit { rise: 0.77, side: 0.84, handling: 0.95, loud: 1.18, length: 0.02, ..f },
        VentedBrake => Fit { rise: 0.80, side: 0.88, handling: 0.95, loud: 1.16, length: 0.03, ..f },
        LongSuppressor => Fit { rise: 0.90, side: 0.94, spread: 0.95, speed: 1.01, handling: 0.85, loud: 0.33, length: 0.17, ..f },
        WideSuppressor => Fit { rise: 0.86, side: 0.92, spread: 0.96, speed: 1.01, handling: 0.81, loud: 0.29, length: 0.18, ..f },
        QuadHandguard => Fit { rise: 0.96, hip: 0.96, handling: 0.98, ..f },
        SlimHandguard => Fit { spread: 0.92, handling: 1.05, ..f },
        HeavyBarrel => Fit { rise: 0.92, side: 0.95, spread: 0.82, handling: 0.90, ..f },
        LightBarrel => Fit { rise: 1.04, spread: 0.96, hip: 0.95, handling: 1.09, ..f },
        GasRegulator => Fit { rise: 0.92, side: 0.95, ..f },
        StubbyGrip => Fit { rise: 0.94, side: 0.92, hip: 0.90, handling: 1.06, ..f },
        TallGrip => Fit { rise: 0.86, side: 0.88, hip: 0.90, ..f },
        FoldingGrip => Fit { rise: 0.91, side: 0.87, hip: 0.92, handling: 1.03, ..f },
        MicroDot => Fit { rise: 0.98, handling: 1.10, ..f },
        CompactScope => Fit { spread: 0.92, handling: 0.88, zoom: 3.4, ..f },
        HuntingScope => Fit { spread: 0.80, handling: 0.70, zoom: 8.0, ..f },
        ScopeRail => Fit { handling: 0.995, ..f },
        CarbineStock => Fit { hip: 0.95, handling: 1.08, ..f },
        HeavyStock => Fit { rise: 0.90, side: 0.92, spread: 0.97, handling: 1.01, ..f },
        CollapsingStock => Fit { hip: 0.95, handling: 1.09, ..f },
        RailStock => Fit { rise: 0.89, side: 0.91, handling: 1.02, ..f },
        RubberisedGrip => Fit { side: 0.96, handling: 1.06, ..f },
        StippledGrip => Fit { side: 0.97, handling: 1.02, ..f },
        MouldedGrip => Fit { rise: 0.97, side: 0.92, handling: 1.02, ..f },
        ErgoGrip => Fit { side: 0.95, handling: 1.07, ..f },
        ScaledGrip => Fit { side: 0.91, handling: 1.05, ..f },
        RecoilPad => Fit { rise: 0.94, side: 0.96, ..f },
        CheekRest => Fit { spread: 0.95, handling: 1.02, ..f },
        QuickSling => Fit { side: 0.95, hip: 0.94, handling: 0.99, rested: 0.92, ..f },
        MatchTrigger => Fit { spread: 0.93, handling: 1.03, ..f },
        StiffSpring => Fit { rise: 0.95, side: 0.97, ..f },
        PolishedBolt => Fit { reload: 0.95, handling: 1.03, ..f },
        BigHandle => Fit { reload: 0.95, ..f },
        Magwell => Fit { reload: 0.90, ..f },
        GripTape => Fit { side: 0.93, handling: 1.03, ..f },
        NightSights => Fit { handling: 1.05, ..f },
        LightHammer => Fit { spread: 0.95, handling: 1.01, ..f },
        PistolLight => Fit { handling: 0.98, ..f },
        _ => crate::mods::find(part).map_or(f, |m| m.fit),
    }
}

/// Every part here.
#[cfg(test)]
pub fn parts() -> impl Iterator<Item = ItemId> {
    all().filter(|k| k.cat == Category::Part).map(|k| k.id)
}

fn pick(from: &[(ItemId, u32)], rng: &mut impl rand::Rng) -> Option<ItemId> {
    let mut at = rng.random_range(0..from.iter().map(|f| f.1).sum::<u32>().max(1));
    for (id, often) in from {
        if at < *often {
            return Some(*id);
        }
        at -= often;
    }
    None
}

fn often(r: Rarity) -> u32 {
    match r {
        Rarity::Common => 9,
        Rarity::Uncommon => 5,
        Rarity::Rare => 2,
    }
}

/// How many of a round come out of one box.
fn handful(id: ItemId, rng: &mut impl rand::Rng) -> u16 {
    let most = id.def().stack;
    rng.random_range(most / 6..=most / 2).max(2)
}

/// A gun as you'd find it: worn, some of its parts changed, and more or less empty.
pub fn found(id: ItemId, rng: &mut impl rand::Rng) -> Item {
    let holds = armoury::find(id).map_or(0, |g| g.holds);
    let rounds = if rng.random_bool(0.35) { rng.random_range(0..=holds) } else { 0 };
    let mut gun = Item { condition: rng.random_range(0.42..0.93), ..Item::loaded(id, rounds) };
    if rng.random_bool(0.3) {
        gun.mods = crate::guns::random_parts(id, 0.16, rng);
        gun.mods.retain(|m| crate::mags::holds(*m).is_none());
    }
    gun
}

/// What of all this turns up in a container, besides what goods.rs and items.rs say is there: how
/// likely it is to hold a gun, a magazine, a box of rounds and a part, and how good.
pub fn more(kind: LootTable, rng: &mut impl rand::Rng) -> Vec<Item> {
    use LootTable::*;
    let (gun, mag, ammo, part, fine) = match kind {
        Military => (0.22, 0.45, 0.70, 0.35, 1.5),
        Stash => (0.20, 0.35, 0.45, 0.30, 1.0),
        Marked => (0.55, 0.60, 0.70, 0.75, 4.0),
        Locked => (0.16, 0.20, 0.25, 0.25, 1.5),
        Safe => (0.05, 0.0, 0.05, 0.10, 3.0),
        Locker => (0.05, 0.16, 0.25, 0.12, 1.0),
        Evidence => (0.24, 0.25, 0.35, 0.10, 0.7),
        Cargo => (0.04, 0.08, 0.14, 0.10, 1.0),
        Boot => (0.03, 0.05, 0.08, 0.04, 0.6),
        Tools | Industrial => (0.0, 0.0, 0.03, 0.07, 0.6),
        Wardrobe => (0.02, 0.02, 0.05, 0.0, 0.4),
        Scav => (0.0, 0.10, 0.22, 0.05, 0.7),
        _ => return Vec::new(),
    };
    // (`fine` is how much likelier the rare ones are than usual.)
    let weigh = |cat: Category| -> Vec<(ItemId, u32)> {
        all()
            .filter(|k| k.cat == cat)
            .map(|k| {
                let by = if cat == Category::Weapon { armoury::find(k.id).map_or(1, |g| g.common as u32) } else { often(k.rarity()) };
                (k.id, if k.rarity() == Rarity::Rare { (by as f32 * 10.0 * fine) as u32 } else { by * 10 })
            })
            .collect()
    };
    let mut out = Vec::new();
    if rng.random::<f32>() < gun
        && let Some(id) = pick(&weigh(Category::Weapon), rng)
    {
        out.push(found(id, rng));
        // It's kept with something to put in it, more often than not.
        if let Some(m) = crate::mags::factory(id).filter(|_| rng.random_bool(0.5)) {
            out.push(Item::loaded(m, 0));
        }
    }
    if rng.random::<f32>() < mag
        && let Some(id) = pick(&weigh(Category::Magazine), rng)
    {
        out.push(Item::loaded(id, 0));
    }
    if rng.random::<f32>() < ammo
        && let Some(id) = pick(&weigh(Category::Ammo), rng)
    {
        out.push(Item::new(id, handful(id, rng)));
    }
    if rng.random::<f32>() < part
        && let Some(id) = pick(&weigh(Category::Part), rng)
    {
        out.push(Item::new(id, 1));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn everything_is_listed_once_and_does_something() {
        let mut seen = HashSet::new();
        for k in all() {
            assert!(seen.insert(k.id), "{:?} is listed twice", k.id);
            assert!(k.id.def().desc.len() > 8 && k.id.lore().len() > 8 && k.id.value() > 0 && k.id.weight() > 0.0, "{:?}", k.id);
            assert_eq!(k.id.def().cat, k.cat);
            match k.cat {
                Category::Weapon => assert!(armoury::find(k.id).is_some(), "{:?}", k.id),
                Category::Magazine => assert!(armoury::magazine_of(crate::mods::usual(k.id)).or(armoury::find(M4)).is_some() && crate::mags::holds(k.id).is_some(), "{:?}", k.id),
                Category::Ammo => assert!(crate::items::GUNS.iter().any(|g| g.rounds().contains(&k.id)), "nothing fires {:?}", k.id),
                _ => {
                    assert!(effect(k.id) != Fit::default(), "{:?} does nothing", k.id);
                    assert!(crate::items::GUNS.iter().any(|g| crate::guns::takes(*g, k.id)), "{:?} fits nothing", k.id);
                }
            }
        }
    }

    #[test]
    fn all_of_it_can_be_found() {
        let mut rng = <rand::rngs::StdRng as rand::SeedableRng>::seed_from_u64(7);
        let mut seen = HashSet::new();
        for _ in 0..20_000 {
            seen.extend(more(LootTable::Marked, &mut rng).iter().map(|i| i.id));
        }
        for k in all() {
            assert!(seen.contains(&k.id), "{:?} never turns up", k.id);
        }
    }
}
