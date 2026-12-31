//! What you wear: the chest rigs, armour, packs, hats, headsets, masks and glasses, what each is worth
//! and what it does for you.
//!
//! One line each, in `WEAR`. `items.rs` looks here for anything it doesn't know itself. The models are
//! made by `tools/make_gear.py`, one mesh each, under the same name in lower case.

use crate::items::{Category, Inventory, ItemDef, ItemId, LootTable, Rarity, Slot};
use ItemId::*;

/// What something you wear is good for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Good {
    Nothing,
    /// Carries: how much weight it takes off you, and its pouches, row by row, a letter for each.
    Carry(f32, &'static [&'static str]),
    /// Stops this much penetration, over the chest, and over the stomach too or not.
    Plates(f32, bool),
    /// Stops this much, over the head.
    Shell(f32),
    /// Makes quiet sounds this much louder, and keeps some of the loud ones out.
    Hears(f32),
    /// What's left of a near miss.
    Shields(f32),
    /// How much longer it takes people to notice you.
    Hides(f32),
}

pub struct Wear {
    pub id: ItemId,
    name: &'static str,
    short: &'static str,
    size: (u8, u8),
    cat: Category,
    rarity: Rarity,
    value: u32,
    kg: f32,
    desc: &'static str,
    lore: &'static str,
    pub good: Good,
}

#[allow(clippy::too_many_arguments)]
const fn w(id: ItemId, name: &'static str, short: &'static str, size: (u8, u8), cat: Category, rarity: Rarity, value: u32, kg: f32, desc: &'static str, lore: &'static str, good: Good) -> Wear {
    Wear { id, name, short, size, cat, rarity, value, kg, desc, lore, good }
}

const RIG: Category = Category::Rig;
const PACK: Category = Category::Backpack;
const HAT: Category = Category::Helmet;
const BODY: Category = Category::Armour;
const EARS: Category = Category::Headset;
const FACE: Category = Category::Mask;
const EYES: Category = Category::Glasses;
const C: Rarity = Rarity::Common;
const U: Rarity = Rarity::Uncommon;
const R: Rarity = Rarity::Rare;
use Good::{Carry, Hears, Hides, Nothing as N, Plates, Shell, Shields};

pub const WEAR: &[Wear] = &[
    w(Bandolier, "Canvas bandolier", "BANDO", (3, 3), RIG, C, 55, 0.6, "Five little loops of storage. Weighs nothing.", "A strip of canvas for one shoulder, stitched for shotgun shells by somebody who was in no hurry.", Carry(1.0, &["ABCDE"])),
    w(FishingVest, "Fishing vest", "FISHING", (3, 3), RIG, C, 95, 0.8, "Ten small pockets.", "Every pocket a man could want beside a river. There's still a tin of hooks in the one that sticks.", Carry(2.0, &["ABCD", "EFGH", "IIJJ"])),
    w(MilitiaRig, "Militia chest rig", "MILITIA", (3, 2), RIG, C, 130, 1.0, "Three rifle magazine pouches and two small ones.", "Three long canvas pouches and a tie behind. The first thing every militia sews, because everybody's grandfather had one.", Carry(3.0, &["ABCD", "ABCE"])),
    w(BeltKit, "Belt kit", "BELT", (3, 3), RIG, U, 210, 1.9, "Four magazine pouches, a pack for the small of your back and small pouches between.", "Braces, a wide belt and everything you own hung off it. It rattles until you learn how to pack it.", Carry(5.0, &["ABCDEE", "ABCDEE", "FGHIJK"])),
    w(MicroRig, "Micro rig", "MICRO", (3, 2), RIG, U, 190, 0.7, "Three magazines and one flat pocket. Light, and fits under a coat.", "Three magazines wide and no more. People who move fast swear by them.", Carry(2.0, &["ABC", "ABC", "DDD"])),
    w(ScoutVest, "Scout vest", "SCOUT", (3, 3), RIG, U, 280, 1.4, "Four magazine pouches, four utility pouches and a pack on the back.", "Leaf-pattern pouches on a mesh waistcoat. Made for people who lie in hedges for a living.", Carry(4.0, &["ABCDEE", "ABCDEE", "FFGGHI"])),
    w(ReconRig, "Recon rig", "RECON", (3, 3), RIG, U, 340, 1.5, "Four magazine pouches, a radio pouch and two chest pockets.", "Splits down the front, so you can be out of it in a second. The radio's long dead and nobody's taken it out.", Carry(4.0, &["ABCDE", "ABCDE", "FFGGE"])),
    w(BreacherRig, "Breacher rig", "BREACH", (3, 3), RIG, U, 360, 1.8, "Three big square pouches and a row of six for shells.", "Built for drum magazines and shells across the chest. Whoever wore it went through doors first.", Carry(4.0, &["AABBCC", "AABBCC", "DEFGHI"])),
    w(MarksmanRig, "Marksman's rig", "MARKSMAN", (3, 3), RIG, U, 380, 1.4, "A map pocket, four magazine pouches and two long ones, all kept off your belly.", "Nothing on the front, so you can lie flat on it all day. The knees of the trousers that went with it wore out first.", Carry(4.0, &["AABCDE", "AABCDE", "AAFFGG"])),
    w(AssaultRig, "Assault rig", "ASSAULT", (4, 3), RIG, R, 780, 2.4, "Six magazine pouches and three big square ones: the most a vest will hold.", "Coyote webbing and more pouches than you've things to put in them. It takes a week to stop reaching for the wrong one.", Carry(6.0, &["ABCDEE", "ABCDEE", "FGHHII", "FGHHII"])),
    w(MilitiaCarrier, "Militia plate carrier", "HOMEMADE", (3, 3), RIG, U, 360, 7.8, "Three magazine pouches. Steel plates over the chest: stops pistol rounds and some rifles.", "Boiler plate in a canvas cover, held up with straps and tape. It's saved more lives than the factory ones, because there are more of them.", Carry(4.0, &["ABC", "ABC"])),
    w(RaiderCarrier, "Raider plate carrier", "RAIDER", (3, 3), RIG, R, 1050, 7.9, "Three magazine pouches, a radio pouch and two pockets. Plates front and back.", "Black on black, and cut close. You see these on people who come at night.", Carry(7.0, &["ABCDD", "ABCDD", "EEEFG"])),
    w(AssaultCarrier, "Assault plate carrier", "HEAVY", (3, 4), RIG, R, 1900, 11.5, "Eighteen spaces and a collar. Plates, chest and stomach: stops most rifle rounds.", "Plates, a collar, a flap for what matters, and pouches over all of it. Whoever it was made for expected to be shot at.", Carry(8.0, &["ABCDDE", "ABCDDE", "FFGGHI"])),
    w(SoftVest, "Soft armour vest", "SOFT", (3, 3), BODY, C, 190, 2.0, "Goes under a rig. Takes the edge off pistol rounds, chest and stomach.", "Navy blue, no labels, made to be worn under a suit by somebody who had reason to be nervous.", Plates(16.0, true)),
    w(PoliceVest, "Police vest", "POLICE", (3, 3), BODY, U, 360, 3.4, "Goes under a rig. Stops pistol rounds, chest and stomach.", "The town's name has been picked off it, stitch by stitch. The radio only ever hisses.", Plates(24.0, true)),
    w(FlakVest, "Flak vest", "FLAK", (3, 3), BODY, C, 250, 4.2, "Goes under a rig. Good against splinters and pistols, chest and stomach.", "Quilted nylon from two wars ago. It smells of every man who's worn it.", Plates(20.0, true)),
    w(SlickPlates, "Slick plate carrier", "SLICK", (3, 3), BODY, R, 980, 6.8, "Goes under a rig. Hard plates over the chest: stops most rifle rounds.", "Two plates, two straps and nothing else. All the pouches are somebody else's problem.", Plates(42.0, false)),
    w(SiegeArmour, "Siege armour", "SIEGE", (3, 4), BODY, R, 2600, 13.5, "Goes under a rig. The heaviest there is: chest, stomach, sides and neck.", "Made for walking up to a door that somebody's shooting through. You can't run in it. You weren't going to.", Plates(56.0, true)),
    w(Drawstring, "Drawstring sack", "SACK", (3, 3), PACK, C, 22, 0.2, "A sack with a string in it.", "Red nylon with a school's crest worn off it. Holds more than it should.", Carry(0.0, &["AAAA", "AAAA", "AAAA", "AAAA"])),
    w(DayPack, "Day pack", "DAY", (3, 4), PACK, C, 110, 0.7, "One main bag and a front pocket.", "A walker's bag with somebody's flask still in the side. The other pocket's for a map you won't need.", Carry(3.0, &["AAAAA", "AAAAA", "AAAAA", "AAAAA", "BBBBB"])),
    w(SchoolBag, "School bag", "SCHOOL", (3, 3), PACK, C, 75, 0.6, "One main bag and a front pocket.", "Red, with a yellow badge and a green one. There's a name in the lid, in a child's writing. You don't read it twice.", Carry(1.0, &["AAAA", "AAAA", "AAAA", "AAAA", "BBBB"])),
    w(TacSling, "Tactical sling", "TAC", (3, 3), PACK, U, 190, 0.8, "One strap, a main bag and two pockets.", "Swings round to your front without coming off. For people who don't mean to stay long.", Carry(3.0, &["AAAA", "AAAA", "AAAA", "BBCC"])),
    w(Satchel, "Canvas satchel", "SATCHEL", (4, 3), PACK, C, 60, 1.0, "Wide and shallow, on one strap.", "Waxed canvas and real leather buckles, older than you are. It'll outlast you too.", Carry(1.0, &["AAAAAA", "AAAAAA", "AAAAAA"])),
    w(PatrolPack, "Patrol pack", "PATROL", (3, 4), PACK, U, 420, 1.9, "A main bag and two front pockets.", "Woodland pattern, three days' worth, and stitched to be thrown out of things.", Carry(6.0, &["AAAAAA", "AAAAAA", "AAAAAA", "AAAAAA", "BBBCCC", "BBBCCC"])),
    w(MedicPack, "Medic's pack", "MEDIC", (3, 4), PACK, U, 400, 1.8, "A main bag and three pockets, for keeping things apart in the dark.", "A green square on the back, and a place for everything. Someone's written what goes where on tape inside the lid.", Carry(5.0, &["AAAAAA", "AAAAAA", "AAAAAA", "BBCCDD", "BBCCDD", "BBCCDD"])),
    w(MountainPack, "Mountain pack", "MOUNTAIN", (3, 5), PACK, R, 700, 2.2, "Tall, with a hip belt. Carries weight very well.", "Orange, for being found in the snow. Now it's for being seen from two miles, but nothing carries better.", Carry(11.0, &["AAAAAA", "AAAAAA", "AAAAAA", "AAAAAA", "AAAAAA", "AAAAAA", "BBBCCC", "BBBCCC"])),
    w(ScoutRaid, "Scout raid pack", "LEAF", (3, 4), PACK, R, 560, 2.1, "A main bag, two long side pockets and two square ones.", "Leaf pattern, quiet buckles and a bedroll under it. You could live out of this one, and somebody did.", Carry(7.0, &["BAAAAC", "BAAAAC", "BAAAAC", "BAAAAC", "BAAAAC", "DDDEEE", "DDDEEE"])),
    w(FramePack, "Framed rucksack", "FRAME", (4, 5), PACK, R, 1700, 4.6, "The biggest there is: a main bag and four pockets on a metal frame.", "An aluminium frame with everything lashed to it that you can stand up under. It creaks when you walk. You won't be walking quietly anyway.", Carry(13.0, &["AAAAAABB", "AAAAAABB", "AAAAAABB", "AAAAAACC", "AAAAAACC", "AAAAAACC", "DDDDEEEE", "DDDDEEEE"])),
    w(TrapperPack, "Trapper's rucksack", "TRAPPER", (3, 4), PACK, U, 290, 2.0, "A main bag and two buckled pockets.", "Canvas and leather, with a pan on the side and a red blanket over the top. It smells of woodsmoke and rabbit.", Carry(5.0, &["AAAAAA", "AAAAAA", "AAAAAA", "AAAAAA", "BBBCCC"])),
    w(RollTop, "Roll-top pack", "ROLL-TOP", (3, 4), PACK, U, 520, 1.6, "One big bag, one long pocket.", "A boatman's, sealed at the top so it floats. People have been pulled out of the Merrow holding on to these.", Carry(7.0, &["AAAAAB", "AAAAAB", "AAAAAB", "AAAAAB", "AAAAAB", "AAAAAB", "AAAAAB"])),
    w(TankerCap, "Tanker's cap", "TANKER", (2, 2), HAT, C, 70, 0.8, "Padded. Takes the edge off a knock and not much else.", "Black leather and horsehair, for banging your head on the inside of a tank. There's a tank to go with it somewhere.", Shell(8.0)),
    w(RiotHelmet, "Riot helmet", "RIOT", (2, 2), HAT, C, 130, 1.5, "Stops splinters and slows a pistol round.", "The visor's scratched almost white. It was thrown at more than it was ever shot at.", Shell(13.0)),
    w(AirborneHelmet, "Airborne helmet", "AIRBORNE", (2, 2), HAT, U, 330, 1.4, "Stops pistol rounds.", "A woodland cover, a band round it and somebody's cards tucked in the band. He was two short of a flush.", Shell(23.0)),
    w(HighCutHelmet, "High-cut helmet", "HIGH-CUT", (2, 2), HAT, R, 880, 1.2, "Light, cut up over the ears, and stops more than it looks.", "Rails, a mount and room for a headset. It weighs less than the steel one and cost about as much as a car.", Shell(35.0)),
    w(BunkerHelmet, "Bunker helmet", "BUNKER", (2, 2), HAT, R, 2100, 3.9, "Titanium with a face plate. Stops most rifle rounds, and covers your face as well.", "You look out of a slot, and what you see is mostly people changing their minds.", Shell(54.0)),
    w(FurHat, "Fur hat", "FUR", (2, 2), HAT, C, 60, 0.4, "Warm. Stops nothing.", "Rabbit, probably, with a brass badge that's been bitten by somebody to see if it was gold.", N),
    w(Beanie, "Wool hat", "WOOL", (2, 2), HAT, C, 18, 0.1, "Warm. Stops nothing.", "Knitted by somebody who measured your head by guessing.", N),
    w(Boonie, "Bush hat", "BUSH", (2, 2), HAT, U, 80, 0.15, "Breaks up the shape of your head: people take a little longer to notice you.", "The brim's been bent down so often that it's forgotten how to be flat.", Hides(0.1)),
    w(BallCap, "Cap", "CAP", (2, 2), HAT, C, 22, 0.1, "Keeps the sun out of your eyes.", "Faded, sweated through, and somebody's favourite.", N),
    w(PatrolHeadset, "Patrol headset", "PATROL", (2, 2), EARS, U, 420, 0.35, "Makes quiet sounds louder and takes the edge off gunfire.", "It hears a twig at forty paces, and it knows a gunshot from a voice. The battery says it's flat. It isn't.", Hears(0.35)),
    w(CrewHeadset, "Tank crew headset", "CREW", (2, 2), EARS, C, 170, 0.6, "Makes quiet sounds a little louder and takes the edge off gunfire.", "Off a tank. Heavy, leaky, and you still hear the engine when there isn't one.", Hears(0.18)),
    w(RaidHeadset, "Raid headset", "RAID", (2, 2), EARS, R, 950, 0.32, "Makes quiet sounds a lot louder and takes the edge off gunfire.", "Two aerials and somebody's initials burnt into the band. With these on you can hear a man make up his mind.", Hears(0.55)),
    w(Balaclava, "Balaclava", "BALA", (1, 1), FACE, C, 20, 0.05, "People take a little longer to notice you.", "Everybody in Redmarch has one. It's why nobody ever knows who did it.", Hides(0.06)),
    w(Shemagh, "Desert scarf", "SCARF", (2, 1), FACE, C, 35, 0.2, "Breaks up your outline: people take a little longer to notice you.", "Checked cotton, wound twice and tucked in. It's been a sling, a bag, a pillow and a white flag.", Hides(0.1)),
    w(Bandana, "Bandana", "BANDANA", (1, 1), FACE, C, 12, 0.03, "For dust, and for not being remembered.", "A square of red cotton. It smells of petrol.", N),
    w(Respirator, "Dust mask", "DUST", (1, 1), FACE, C, 45, 0.2, "Two filters, for dust and worse.", "A builder's. The pink filters are for something nobody makes any more.", N),
    w(GasMask, "Gas mask", "GAS", (2, 2), FACE, U, 230, 0.9, "Rubber, glass and a filter: near misses rattle you a little less.", "Civil defence, one per household. There were never enough, and everybody remembers who didn't get one.", Shields(0.8)),
    w(FaceGuard, "Steel face guard", "GUARD", (1, 1), FACE, U, 260, 0.7, "Stops splinters and slows pistol rounds, if your helmet doesn't.", "Somebody's drawn teeth on it. From across a street it works.", Shell(14.0)),
    w(Sunglasses, "Sunglasses", "SHADES", (1, 1), EYES, C, 30, 0.03, "For the sun, and for how you look.", "One arm's been mended with fuse wire. You look like you own the place.", N),
    w(ShootingGlasses, "Shooting glasses", "AMBER", (1, 1), EYES, U, 160, 0.04, "Keeps grit out: near misses rattle you less.", "Amber, so the grey mornings look like evening. They wrap right round.", Shields(0.7)),
    w(BallisticGoggles, "Ballistic goggles", "GOGGLES", (2, 1), EYES, R, 340, 0.15, "Sealed all round: near misses rattle you much less.", "Made to stop a pellet at five paces. There's a mark on the left side where they did.", Shields(0.45)),
    w(WeldGoggles, "Welding goggles", "WELD", (1, 1), EYES, C, 40, 0.12, "Brass and black glass: near misses rattle you a little less.", "Two round windows onto a much darker world.", Shields(0.85)),
    w(NightGoggles, "Night goggles", "NODS", (2, 1), EYES, R, 900, 0.62, "Two image tubes on a head strap. Press O to look through them in the dark; they go soft and washed out in daylight.", "The whole night turns green, and you can see who is in it.", Shields(0.95)),
];

pub fn find(id: ItemId) -> Option<&'static Wear> {
    WEAR.iter().find(|w| w.id == id)
}

impl Wear {
    pub fn def(&self) -> ItemDef {
        ItemDef { name: self.name, short: self.short, w: self.size.0, h: self.size.1, stack: 1, cat: self.cat, desc: self.desc }
    }
    pub fn lore(&self) -> &'static str {
        self.lore
    }
    pub fn value(&self) -> u32 {
        self.value
    }
    pub fn weight(&self) -> f32 {
        self.kg
    }
    pub fn rarity(&self) -> Rarity {
        self.rarity
    }
}

/// The pouches of a rig or a pack: a row at a time, a letter for each. None is one big space.
pub fn pouches(id: ItemId) -> Option<&'static [&'static str]> {
    Some(match id {
        ChestRig => &["ABCD", "ABCD"],
        TacticalVest => &["ABCDE", "ABCDE"],
        PlateCarrier => &["ABCDD", "ABCDD", "EEFFG"],
        ArmorCarrier => &["ABCD", "ABCD"],
        _ => match find(id)?.good {
            Carry(_, rows) => rows,
            _ => return None,
        },
    })
}

/// Its pouches as boxes: across, down, wide and high.
pub fn boxes(id: ItemId) -> Vec<(u8, u8, u8, u8)> {
    let Some(rows) = pouches(id) else { return Vec::new() };
    let mut out: Vec<(u8, (u8, u8, u8, u8))> = Vec::new();
    for (y, row) in rows.iter().enumerate() {
        for (x, c) in row.bytes().enumerate() {
            let (x, y) = (x as u8, y as u8);
            match out.iter_mut().find(|b| b.0 == c) {
                Some((_, b)) => (b.2, b.3) = (b.2.max(x + 1 - b.0), b.3.max(y + 1 - b.1)),
                None => out.push((c, (x, y, 1, 1))),
            }
        }
    }
    out.into_iter().map(|b| b.1).collect()
}

/// Whether something `w` by `h` at (x, y) is all in the one pouch.
pub fn in_one(id: ItemId, x: u8, y: u8, w: u8, h: u8) -> bool {
    let Some(rows) = pouches(id) else { return true };
    let of = |x: u8, y: u8| rows.get(y as usize).and_then(|r| r.as_bytes().get(x as usize));
    let Some(first) = of(x, y) else { return false };
    (y..y + h).all(|j| (x..x + w).all(|i| of(i, j) == Some(first)))
}

/// Everything you have on that shows: rig, pack, what's on your head, your body armour, and then
/// your ears, face and eyes.
pub type Outfit = [Option<ItemId>; 7];

pub fn outfit(inv: &Inventory) -> Outfit {
    let on = |s: Slot| inv.slot(s).map(|i| i.id);
    [inv.rig.as_ref().map(|r| r.0.id), inv.backpack.as_ref().map(|b| b.0.id), on(Slot::Head), on(Slot::Body), on(Slot::Ears), on(Slot::Face), on(Slot::Eyes)]
}

/// How far its middle is off the ground when it's lying there, and whether it's on its back rather than
/// standing up. (`cargo test` checks these against the models.)
pub fn lies(id: ItemId) -> Option<(f32, bool)> {
    let flat = matches!(id.def().cat, Category::Rig | Category::Armour);
    LIES.iter().find(|l| l.0 == id).map(|l| (l.1, flat))
}

const LIES: &[(ItemId, f32)] = &[
    (Bandolier, 0.143), (FishingVest, 0.177), (MilitiaRig, 0.153), (BeltKit, 0.221), (MicroRig, 0.150),
    (ScoutVest, 0.205), (ReconRig, 0.153), (BreacherRig, 0.153), (MarksmanRig, 0.150), (AssaultRig, 0.159),
    (MilitiaCarrier, 0.171), (RaiderCarrier, 0.174), (AssaultCarrier, 0.221), (SoftVest, 0.162), (PoliceVest, 0.167),
    (FlakVest, 0.170), (SlickPlates, 0.172), (SiegeArmour, 0.184), (Drawstring, 0.270), (DayPack, 0.300),
    (SchoolBag, 0.270), (TacSling, 0.220), (Satchel, 0.310), (PatrolPack, 0.330), (MedicPack, 0.320),
    (MountainPack, 0.393), (ScoutRaid, 0.422), (FramePack, 0.460), (TrapperPack, 0.330), (RollTop, 0.362),
    (TankerCap, 0.002), (RiotHelmet, 0.028), (AirborneHelmet, 0.028), (HighCutHelmet, 0.028), (BunkerHelmet, 0.066),
    (FurHat, -0.095), (Beanie, -0.068), (Boonie, -0.102), (BallCap, -0.107), (PatrolHeadset, 0.016),
    (CrewHeadset, 0.015), (RaidHeadset, 0.016), (Balaclava, 0.042), (Shemagh, 0.070), (Bandana, 0.046),
    (Respirator, 0.045), (GasMask, 0.075), (FaceGuard, 0.046), (Sunglasses, -0.078), (ShootingGlasses, -0.076),
    (BallisticGoggles, -0.058), (WeldGoggles, -0.079), (NightGoggles, -0.080),
];

/// Whether something's worn on the head, rather than on the chest or the back.
pub fn on_head(id: ItemId) -> bool {
    matches!(id.def().cat, Category::Helmet | Category::Headset | Category::Mask | Category::Glasses)
}

/// What it all does for you, on top of what you're good at.
pub fn helps(inv: &Inventory, k: &mut crate::skills::Knack) {
    for it in inv.slots.iter().flatten() {
        match find(it.id).map(|w| w.good) {
            Some(Hears(by)) => (k.hear, k.muffs) = (k.hear * (1.0 + by), true),
            Some(Shields(left)) => k.shaken *= left,
            Some(Hides(by)) => k.seen *= 1.0 - by,
            _ => {}
        }
    }
}

/// How often each turns up, by how rare it is.
fn often(r: Rarity) -> f32 {
    match r {
        Rarity::Common => 6.0,
        Rarity::Uncommon => 2.4,
        Rarity::Rare => 0.6,
    }
}

/// One thing to wear, the rarer the less often, out of whatever `fits`.
pub fn any(rng: &mut impl rand::Rng, fits: impl Fn(&Wear) -> bool) -> Option<ItemId> {
    let all: Vec<&Wear> = WEAR.iter().filter(|w| fits(w)).collect();
    let total: f32 = all.iter().map(|w| often(w.rarity)).sum();
    let mut at = rng.random::<f32>() * total;
    for w in &all {
        at -= often(w.rarity);
        if at <= 0.0 {
            return Some(w.id);
        }
    }
    all.last().map(|w| w.id)
}

/// Something to wear out of a cupboard or a crate of this kind, if there's any in it.
pub fn found(kind: LootTable, rng: &mut impl rand::Rng) -> Option<ItemId> {
    use LootTable::*;
    let p = match kind {
        Military | Wardrobe | Marked | Locker => 0.55,
        Suitcase | Locked => 0.4,
        Stash | Bedroom => 0.35,
        Civilian | Boot | Evidence => 0.25,
        Scav | Tools | Industrial | Cargo => 0.14,
        MedCabinet => 0.1,
        _ => 0.0,
    };
    if rng.random::<f32>() >= p {
        return None;
    }
    any(rng, |w| match kind {
        Marked | Locked => w.rarity != C && issue(w.id),
        Military | Stash | Locker => issue(w.id),
        // (Vests and packs a scav had on are dropped by them: see ai.rs.)
        Scav => matches!(w.cat, FACE | EYES),
        Tools | Industrial | Cargo => matches!(w.id, Respirator | WeldGoggles | GasMask | FaceGuard | Beanie | BallCap | CrewHeadset),
        MedCabinet => w.id == MedicPack,
        _ => !issue(w.id),
    })
}

/// Made for soldiers, or made for anybody.
pub fn issue(id: ItemId) -> bool {
    !matches!(id, Bandolier | FishingVest | MilitiaRig | MilitiaCarrier | PoliceVest | Drawstring | DayPack | SchoolBag | Satchel | MountainPack | TrapperPack | RollTop | RiotHelmet | FurHat | Beanie | BallCap | Bandana | Respirator | Sunglasses | WeldGoggles)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::items::{Grid, Item};

    #[test]
    fn every_pouch_is_a_box_and_they_fill_the_rig() {
        for w in WEAR {
            let Some((gw, gh)) = w.id.grid() else { continue };
            let rows = pouches(w.id).unwrap();
            assert!(rows.len() == gh as usize && rows.iter().all(|r| r.len() == gw as usize), "{:?}", w.id);
            let area: u16 = boxes(w.id).iter().map(|b| b.2 as u16 * b.3 as u16).sum();
            assert_eq!(area, gw as u16 * gh as u16, "{:?}", w.id);
            for (x, y, pw, ph) in boxes(w.id) {
                assert!(in_one(w.id, x, y, pw, ph), "{:?} at {x}, {y}", w.id);
            }
        }
    }

    #[test]
    fn everything_has_a_model_that_sits_on_the_ground() {
        let d = std::fs::read(format!("{}/assets/characters/gear.glb", env!("CARGO_MANIFEST_DIR"))).unwrap();
        let n = u32::from_le_bytes(d[12..16].try_into().unwrap()) as usize;
        let j: serde_json::Value = serde_json::from_slice(&d[20..20 + n]).unwrap();
        for w in WEAR {
            let name = crate::icons::model(w.id).unwrap();
            let m = j["meshes"].as_array().unwrap().iter().find(|m| m["name"] == name).unwrap_or_else(|| panic!("no model of {name}"));
            let at = &j["accessors"][m["primitives"][0]["attributes"]["POSITION"].as_u64().unwrap() as usize];
            let (up, flat) = lies(w.id).unwrap();
            let low = at["min"][flat as usize].as_f64().unwrap() as f32 * -0.01;
            assert!((up - low).abs() < 0.004, "{name} should be at {low:.3}");
        }
    }

    #[test]
    fn everything_turns_up_somewhere() {
        use rand::SeedableRng;
        let mut rng = rand::rngs::StdRng::seed_from_u64(5);
        let seen: std::collections::HashSet<ItemId> = (0..30_000).filter_map(|i| found(LootTable::ALL[i % LootTable::ALL.len()], &mut rng)).collect();
        for w in WEAR {
            assert!(seen.contains(&w.id), "nobody ever finds a {:?}", w.id);
        }
    }

    #[test]
    fn a_thing_goes_in_one_pouch_and_not_across_two() {
        let mut g = Grid::worn(ItemId::ChestRig).unwrap();
        let mag = Item::new(ItemId::MagAkm, 1);
        assert_eq!(mag.size(), (1, 2));
        assert!(g.place(mag, 0, 0).is_ok());
        // A medkit lies across two of them: it only goes in standing up.
        let mut kit = Item::new(ItemId::Medkit, 1);
        kit.rot = true;
        assert!(g.place(kit.clone(), 1, 0).is_err());
        assert!(g.insert(kit).is_none());
        assert_eq!(g.items[1].item.size(), (1, 2));
        // Nothing as big as a rifle.
        assert!(g.insert(Item::new(ItemId::Rifle, 1)).is_some());
    }

    #[test]
    fn an_old_save_loses_nothing_to_pouches() {
        // What's across two pouches moves, and what won't go in any of them stays where it was.
        for odd in [ItemId::Medkit, ItemId::Rifle] {
            let (w, h) = ItemId::TacticalVest.grid().unwrap();
            let mut g = Grid::new(w, h);
            assert!(g.place(Item::new(odd, 1), 0, 1).is_ok() || g.insert(Item::new(odd, 1)).is_none());
            while g.insert(Item::new(ItemId::MagAkm, 1)).is_none() {}
            let had = g.items.len();
            let mut inv = Inventory::starter();
            inv.rig = Some((Item::new(ItemId::TacticalVest, 1), g));
            inv.settle();
            assert_eq!(inv.rig.unwrap().1.items.len(), had);
        }
    }

    #[test]
    fn body_armour_goes_under_a_rig_but_not_under_a_carrier() {
        let mut inv = Inventory::starter();
        assert!(inv.equip(Slot::Body, Item::new(ItemId::SoftVest, 1)).is_ok());
        assert!(inv.equip_container(Item::new(ItemId::AssaultRig, 1)).is_ok());
        assert!(inv.equip_container(Item::new(ItemId::PlateCarrier, 1)).is_err());
        inv.unequip(Slot::Body);
        assert!(inv.equip_container(Item::new(ItemId::PlateCarrier, 1)).is_ok());
        assert!(inv.equip(Slot::Body, Item::new(ItemId::SoftVest, 1)).is_err());
    }

    #[test]
    fn everything_goes_on_somewhere_and_does_what_it_says() {
        for w in WEAR {
            let mut inv = Inventory::starter();
            inv.backpack = None;
            let ok = if w.id.grid().is_some() { inv.equip_container(Item::new(w.id, 1)).is_ok() } else { inv.add(Item::new(w.id, 1)).is_none() && inv.slots.iter().flatten().any(|i| i.id == w.id) };
            assert!(ok && outfit(&inv).contains(&Some(w.id)), "{:?}", w.id);
        }
        let mut inv = Inventory::starter();
        let mut k = crate::skills::Skills::default().knack(crate::weapons::HandKind::Empty);
        for id in [RaidHeadset, Shemagh, BallisticGoggles] {
            assert!(inv.add(Item::new(id, 1)).is_none());
        }
        helps(&inv, &mut k);
        assert!(k.hear > 1.5 && k.shaken < 0.5 && k.seen < 0.95 && k.muffs);
    }
}
