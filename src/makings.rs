//! What a hideout's built and mended with that nothing before it needed, and more cases to keep it
//! all in. Same rules as goods.rs and finds.rs, one line each.

use crate::{
    goods::{Good, g},
    items::{Category, Item, ItemId, LootTable, Rarity},
};
use ItemId::*;

const MED: Category = Category::Medical;
const TOOL: Category = Category::Tool;
const VAL: Category = Category::Valuable;
const ELE: Category = Category::Electronics;
const RES: Category = Category::Resource;
const CASE: Category = Category::Case;
const C: Rarity = Rarity::Common;
const U: Rarity = Rarity::Uncommon;
const R: Rarity = Rarity::Rare;

pub const MAKINGS: &[Good] = &[
    // --- for the electrics
    g(EcoLamp, "Energy-saving lamp", "LAMP", (1, 1), 4, ELE, C, 48, 0.08, "Takes a minute to wake up, then lasts for years.", "The council gave these out the winter the price of coal went up. Every flat in Varnholt had a drawer of them."),
    g(PowerFilter, "Power filter", "FILTER", (2, 1), 1, ELE, R, 1150, 1.9, "Takes the lumps out of a generator. Army issue.", "Off a command truck. Without one, anything delicate you plug in lasts until the first time the engine coughs."),
    g(ArmouredCable, "Armoured cable", "A CABLE", (2, 1), 1, ELE, R, 980, 2.2, "Steel braid outside, more copper than you've ever had inside.", "It was made to be driven over by tanks, and somebody checked. The plugs lock with half a turn."),
    g(WorkingScreen, "Flat screen", "SCREEN", (2, 1), 1, ELE, U, 460, 2.4, "It works. That's the whole of it: it works.", "Somebody's graph is still on it, going up. They must have been so pleased."),
    g(DoorCamera, "Door camera", "CAMERA", (1, 1), 1, ELE, U, 390, 0.7, "It sees in the dark, and doesn't blink.", "Off the front of a pawnbroker's. There's a scratch on the lid where somebody threw a brick at it, and it has the brick on film."),
    g(PictureSender, "Radio transmitter", "SENDER", (1, 1), 1, ELE, R, 1350, 0.9, "Sends a picture four kilometres, and nobody listening can tell.", "The Garrison put these on their little aeroplanes. This one was still sending when it was found, mostly grass."),
    g(DiscDrive, "Disc drive", "DISC", (1, 1), 1, ELE, C, 90, 0.7, "There's still a disc in it.", "The motor's good and so's the laser. The disc has HOLIDAY 3 on it in felt pen."),
    g(SignalAmp, "Signal amplifier", "AMP", (1, 1), 1, ELE, R, 890, 0.3, "Makes a whisper into a shout.", "Milled out of one piece, with gold on every plug. It came off a dish that listened to the other side of the sea."),
    g(LogicChip, "Hardened processor", "CHIP", (1, 1), 1, ELE, R, 1600, 0.05, "Made to go up in a rocket. Works just as well in a cellar.", "It won't mind heat, frost or a bomb going off. They made four hundred, and wrote down where each of them went."),
    g(PhaseConverter, "Current converter", "CONV.", (1, 2), 1, ELE, U, 420, 3.6, "Twelve volts in, two hundred and thirty out. It hums.", "Out of an ambulance. It'll run a kettle off a car battery, once."),
    g(DataCassette, "Data cassette", "TAPE", (1, 1), 1, ELE, R, 1250, 0.12, "Off a machine that only exists in one building.", "The label says to keep it. Under the label there's another label, and that one says to burn it."),
    // --- pipes, cloth and what holds it together
    g(RubberTube, "Rubber tubing", "TUBING", (1, 1), 1, RES, C, 64, 0.3, "Bends anywhere. Doesn't mind what goes through it.", "Every still in the Weald has two yards of this in it. So does every ward."),
    g(ArmouredHose, "Armoured hose", "A HOSE", (2, 1), 1, RES, U, 380, 1.4, "Steel all the way round. You can't kink it, and mice can't eat it.", "The fat end goes on a diesel. The Marches ran a whole barracks' heating off six of these."),
    g(HexNuts, "Jar of nuts", "NUTS", (1, 1), 5, RES, C, 20, 0.4, "All sizes. You need the one that isn't here.", "Every shed has a jar like this. It gets handed on from father to son, and nobody's ever got to the bottom of it."),
    g(Fleece, "Fleece", "FLEECE", (2, 1), 1, RES, C, 110, 0.6, "Four metres of it. Warm when it's wet.", "Meant for hats. The mill at Grindle was turning it out right up to the last day, and nobody's worked out who for."),
    g(NylonCloth, "Nylon cloth", "NYLON", (2, 1), 1, RES, U, 290, 1.1, "It doesn't tear. It doesn't really wear out either.", "The green sort, for rucksacks. You need a palm to sew it, a proper needle, and somebody else to be cross with."),
    g(ColdWeld, "Cold weld", "WELD", (1, 1), 2, RES, C, 85, 0.1, "Two tubes. Mix them and don't touch anything.", "Sets like iron in an hour. There's a tractor in Greyfield that's mostly this."),
    g(BakingSoda, "Baking soda", "SODA", (1, 1), 2, RES, C, 34, 0.5, "Cakes, teeth, drains and acid burns.", "It's in every kitchen, at the back, and it's always the same box."),
    g(QuarryCharge, "Quarry charge", "CHARGE", (1, 1), 1, RES, R, 760, 0.4, "Four hundred grams. Don't drop it. Don't do anything with it.", "Pit stores, sealed in wax. It won't go off for a flame or a hammer, they say. They don't say it from very near."),
    // --- out of the cupboard under the sink
    g(DrainCleaner, "Drain cleaner", "DRAINS", (1, 1), 1, RES, C, 70, 1.1, "It'll go through anything that's in the pipe, and then the pipe.", "Nine parts acid. Reed & Moss stopped selling it to people who only wanted the one bottle."),
    g(Descaler, "Descaler", "DESCALE", (1, 1), 1, RES, C, 42, 0.8, "For kettles, and for whatever you do to water.", "The water in Varnholt left a crust on everything, so there's more of this there than there is water."),
    g(WindowCleaner, "Window cleaner", "GLASS", (1, 1), 1, RES, C, 30, 0.7, "Blue. It smells of somebody expecting visitors.", "Mostly spirit, if you know how to get the rest out of it."),
    g(LooseOil, "Penetrating oil", "OIL", (1, 1), 1, RES, C, 88, 0.4, "Gets into whatever's rusted shut.", "Spray it on, go and have your tea, come back. Works on hinges, bolts and nearly everything but people."),
    // --- tools
    g(ToolRoll, "Tool roll", "TOOLS", (2, 1), 1, TOOL, U, 420, 2.1, "Eight tools, and a loop for each. None of them's missing.", "Somebody oiled every one before they rolled it up. They were coming back for it."),
    g(Multitool, "Pocket tool", "P.TOOL", (1, 1), 1, TOOL, U, 180, 0.24, "Pliers, a blade, a file and a thing nobody can name.", "Off a lineman's belt. The thing nobody can name is for telephones."),
    g(Awl, "Awl", "AWL", (1, 1), 1, TOOL, C, 40, 0.1, "Makes holes in leather, canvas and careless people.", "The handle's worn to the shape of somebody's palm, and it isn't yours, but it's close."),
    g(WireCutters, "Wire cutters", "CUTTERS", (1, 1), 1, TOOL, C, 60, 0.3, "One bite each.", "They've been through a fence or two: there's a nick where one of them was live."),
    g(Sledgehammer, "Sledgehammer", "SLEDGE", (1, 3), 1, TOOL, U, 210, 5.4, "Four kilos on the end of a stick. No instructions.", "From the quarry at Cinderbrook. On the shaft somebody's burned the word PLEASE."),
    g(GunBits, "Box of gun parts", "BITS", (2, 1), 1, TOOL, U, 260, 0.9, "Springs, pins, a bolt, half a trigger. Enough to mend something.", "Out of everything that came in too broken to sell. Corwin says there are three good rifles in any box like this, but never in the same order."),
    g(PlateKit, "Armour repair kit", "PLATES", (2, 2), 1, TOOL, R, 940, 3.1, "Plates, cloth, glue and a roller. It takes an evening.", "Garrison stores. The instructions have been crossed out and done again in pencil by somebody who'd clearly had to."),
    g(Scalpels, "Surgeon's tools", "SURGEON", (2, 1), 1, MED, U, 380, 0.7, "All there, all clean, all in order.", "From the ward at Saint Orrin. Whoever laid them out for the morning wasn't there in the morning."),
    // --- to read, and to look through
    g(WorkshopManual, "Workshop manual", "MANUAL", (1, 1), 1, VAL, U, 230, 0.8, "How to take it apart. The other half's missing.", "Every page has a thumb on it in oil. There's a note at the front: Not the way they say. Ask me. R."),
    g(CookeryBook, "Household cookery", "COOKERY", (1, 1), 1, VAL, U, 260, 1.1, "Six hundred pages, and one of them's stuck to another with jam.", "Printed the year of the old Governor's wedding. It tells you how to roast a swan, and what to do about the smell."),
    g(CameraLens, "Camera lens", "LENS", (1, 1), 1, VAL, U, 340, 0.4, "Fifty millimetres, wide open, not a mark on it.", "It fits nothing you've got. It'd make a very good sight for somebody who knew how."),
    g(GiltCockerel, "Gilt cockerel", "COCK", (1, 1), 1, VAL, R, 720, 0.8, "Real gold leaf. It has never crowed, and it looks as if it might.", "The mill at Grindle gave one to anybody who'd been there forty years. There are nine. Ivor has two of them, and won't be asked about it."),
    g(Baubles, "Box of baubles", "BAUBLES", (1, 1), 1, VAL, C, 95, 0.3, "Six of them, and none of them cracked.", "Wrapped one at a time in pages from the last newspaper. Somebody thought there'd be another midwinter to unwrap them for."),
    // --- to keep things in
    g(JunkBox, "Junk box", "JUNK", (2, 2), 1, CASE, R, 3600, 4.2, "10x10. Tools, electronics and whatever you build with.", "A chest off a railway platform, with the lid chained on. Everything anybody ever said would come in useful is in here somewhere."),
    g(CoolBox, "Cool box", "COLD", (2, 2), 1, CASE, U, 2400, 3.4, "8x8. Food and drink.", "Made for fish. It's been washed since, more than once, and you'd still know."),
    g(MagCase, "Magazine case", "MAGS", (2, 1), 1, CASE, U, 1900, 2.0, "7x7. Magazines, loaded or not.", "There's foam in it cut to fit thirty of something nobody makes now. Everything else fits well enough."),
    g(GrenadeCase, "Grenade case", "BOMBS", (2, 1), 1, CASE, U, 1700, 2.4, "7x7. Anything you throw.", "Every one sits in its own hole, upright, with its ring to the left. Whoever carried it was a careful person."),
    g(MoneyTin, "Money tin", "MONEY", (1, 1), 1, CASE, U, 1500, 0.9, "5x5. Cash, coins, notes and bonds.", "The key's still in it. That tells you how much was in it."),
    g(DocCase, "Document case", "PAPERS", (1, 1), 1, CASE, R, 2700, 0.6, "4x4. Keys, papers, orders, tapes and cash.", "Calf, with brass at the corners. It was chained to somebody once: there's a groove where it rubbed."),
    g(TagCase, "Tag case", "TAGS", (1, 1), 1, CASE, U, 1200, 0.5, "10x10. Tags, off whoever had them.", "The Garrison's own, for sending them home in. There was a time when they did."),
];

/// What else is in a container of each sort, on top of goods.rs and finds.rs: how many goes at it,
/// how likely each is to turn something up, and what, with how often against the rest.
#[rustfmt::skip]
fn also(kind: LootTable) -> (u8, f32, &'static [(ItemId, u16)]) {
    use LootTable as L;
    match kind {
        L::Civilian => (1, 0.4, &[(EcoLamp, 6), (BakingSoda, 6), (Descaler, 4), (WindowCleaner, 5), (DrainCleaner, 4), (Fleece, 2), (Baubles, 2), (CookeryBook, 2), (Awl, 2), (HexNuts, 4)]),
        L::Groceries => (1, 0.4, &[(BakingSoda, 9), (Descaler, 5), (WindowCleaner, 6), (DrainCleaner, 5), (EcoLamp, 4), (CoolBox, 1)]),
        L::Till => (1, 0.05, &[(MoneyTin, 1)]),
        L::Desk => (1, 0.26, &[(WorkshopManual, 4), (CameraLens, 2), (DiscDrive, 4), (EcoLamp, 5), (DataCassette, 1), (DocCase, 1)]),
        L::Wardrobe => (1, 0.24, &[(Fleece, 7), (Baubles, 5), (NylonCloth, 2), (CameraLens, 2), (Awl, 3), (GiltCockerel, 1)]),
        L::Suitcase => (1, 0.18, &[(CameraLens, 4), (Multitool, 4), (Fleece, 4), (DocCase, 1), (GiltCockerel, 1)]),
        L::Tools => (2, 0.5, &[(HexNuts, 12), (LooseOil, 9), (ColdWeld, 8), (WireCutters, 8), (Awl, 7), (Multitool, 4), (ToolRoll, 3), (WorkshopManual, 4), (RubberTube, 5), (Sledgehammer, 2), (JunkBox, 1)]),
        L::Industrial => (2, 0.44, &[(HexNuts, 9), (LooseOil, 7), (ColdWeld, 7), (RubberTube, 8), (ArmouredHose, 3), (PhaseConverter, 3), (EcoLamp, 5), (Sledgehammer, 3), (ToolRoll, 2), (WorkshopManual, 3), (QuarryCharge, 1), (WireCutters, 5)]),
        L::Medical => (1, 0.16, &[(Scalpels, 4), (RubberTube, 6)]),
        L::MedCabinet => (1, 0.24, &[(Scalpels, 6), (RubberTube, 7)]),
        L::Scav => (1, 0.2, &[(Multitool, 3), (WireCutters, 3), (HexNuts, 5), (EcoLamp, 3), (Awl, 3), (Fleece, 2)]),
        L::Stash => (1, 0.42, &[(GunBits, 7), (Multitool, 5), (QuarryCharge, 3), (NylonCloth, 5), (PlateKit, 2), (ArmouredCable, 2), (PowerFilter, 1), (GiltCockerel, 2), (MagCase, 1), (GrenadeCase, 1), (TagCase, 1), (Sledgehammer, 2)]),
        L::Military => (1, 0.46, &[(GunBits, 8), (NylonCloth, 7), (ArmouredCable, 4), (PowerFilter, 3), (ArmouredHose, 5), (PlateKit, 4), (SignalAmp, 2), (LogicChip, 1), (PictureSender, 2), (QuarryCharge, 3), (MagCase, 2), (GrenadeCase, 2), (TagCase, 2), (Fleece, 3)]),
        L::Safe => (1, 0.3, &[(DataCassette, 5), (GiltCockerel, 6), (MoneyTin, 3), (DocCase, 3)]),
        L::Marked => (2, 0.66, &[(LogicChip, 6), (PictureSender, 6), (SignalAmp, 6), (DataCassette, 6), (PowerFilter, 6), (ArmouredCable, 6), (GiltCockerel, 5), (JunkBox, 3), (DocCase, 3), (MagCase, 3), (GrenadeCase, 3), (PlateKit, 4)]),
        L::Locked => (1, 0.5, &[(WorkingScreen, 6), (DoorCamera, 5), (CameraLens, 5), (ToolRoll, 4), (GiltCockerel, 3), (PhaseConverter, 4), (DataCassette, 2), (CoolBox, 2), (JunkBox, 1), (MoneyTin, 2)]),
        L::Kitchen => (2, 0.4, &[(BakingSoda, 9), (Descaler, 8), (DrainCleaner, 8), (WindowCleaner, 8), (EcoLamp, 5), (CookeryBook, 3), (CoolBox, 1)]),
        L::Bedroom => (1, 0.18, &[(Fleece, 6), (EcoLamp, 6), (Baubles, 4), (CameraLens, 2), (Awl, 2)]),
        L::Bookcase => (1, 0.3, &[(WorkshopManual, 7), (CookeryBook, 7), (GiltCockerel, 1), (DataCassette, 1), (Baubles, 2)]),
        L::Office => (1, 0.44, &[(WorkingScreen, 5), (DiscDrive, 7), (EcoLamp, 7), (DoorCamera, 3), (WindowCleaner, 4), (WorkshopManual, 3), (DataCassette, 1), (DocCase, 1)]),
        L::Computer => (1, 0.44, &[(DiscDrive, 10), (WorkingScreen, 6), (LogicChip, 1), (SignalAmp, 1)]),
        L::Gaming => (1, 0.4, &[(WorkingScreen, 8), (DiscDrive, 8)]),
        L::Servers => (2, 0.42, &[(DiscDrive, 6), (DataCassette, 4), (DoorCamera, 5), (SignalAmp, 3), (PowerFilter, 2), (WorkingScreen, 5), (LogicChip, 1), (ArmouredCable, 2), (PhaseConverter, 3)]),
        L::Classroom => (1, 0.2, &[(EcoLamp, 6), (WorkingScreen, 1), (Baubles, 3), (DiscDrive, 3), (WindowCleaner, 4)]),
        L::Laboratory => (2, 0.36, &[(RubberTube, 9), (Scalpels, 6), (BakingSoda, 3), (LogicChip, 1), (WorkingScreen, 3), (Descaler, 3)]),
        L::Locker => (1, 0.4, &[(GunBits, 6), (Fleece, 5), (NylonCloth, 5), (Multitool, 5), (MagCase, 1), (TagCase, 1), (WireCutters, 4)]),
        L::Evidence => (1, 0.4, &[(DoorCamera, 5), (GunBits, 6), (WireCutters, 6), (DataCassette, 2), (CameraLens, 4), (Sledgehammer, 4), (TagCase, 1)]),
        L::Church => (1, 0.12, &[(Baubles, 6), (GiltCockerel, 1), (CookeryBook, 2)]),
        L::Bin => (1, 0.22, &[(EcoLamp, 5), (DiscDrive, 3), (HexNuts, 4), (RubberTube, 3)]),
        L::Boot => (1, 0.44, &[(LooseOil, 8), (HexNuts, 6), (ToolRoll, 3), (WorkshopManual, 4), (RubberTube, 4), (CoolBox, 1), (PhaseConverter, 2), (Sledgehammer, 2), (WireCutters, 3)]),
        L::Cargo => (2, 0.44, &[(Fleece, 5), (NylonCloth, 4), (ArmouredHose, 3), (ArmouredCable, 2), (WorkingScreen, 4), (PhaseConverter, 3), (EcoLamp, 6), (HexNuts, 5), (DrainCleaner, 4), (Descaler, 4), (DoorCamera, 2), (ColdWeld, 4), (JunkBox, 1), (CoolBox, 1)]),
        _ => (0, 0.0, &[]),
    }
}

fn a_few(id: ItemId, rng: &mut impl rand::Rng) -> u16 {
    match id {
        HexNuts => rng.random_range(1..4),
        EcoLamp | ColdWeld => rng.random_range(1..3),
        _ => 1,
    }
}

pub fn more(kind: LootTable, rng: &mut impl rand::Rng) -> Vec<Item> {
    let (goes, chance, from) = also(kind);
    let all = from.iter().map(|f| f.1 as u32).sum::<u32>().max(1);
    let mut out = Vec::new();
    for _ in 0..goes {
        if rng.random::<f32>() >= chance {
            continue;
        }
        let mut at = rng.random_range(0..all);
        for (id, often) in from {
            if at < *often as u32 {
                out.push(Item::new(*id, a_few(*id, rng)));
                break;
            }
            at -= *often as u32;
        }
    }
    out
}

/// How much one of the cases holds.
pub fn holds(case: ItemId) -> Option<(u8, u8)> {
    Some(match case {
        JunkBox => (10, 10),
        CoolBox => (8, 8),
        MagCase | GrenadeCase => (7, 7),
        MoneyTin => (5, 5),
        DocCase => (4, 4),
        TagCase => (10, 10),
        _ => return None,
    })
}

/// And what goes in it.
pub fn takes(case: ItemId, it: ItemId) -> bool {
    let cat = it.def().cat;
    match case {
        JunkBox => matches!(cat, TOOL | ELE | RES),
        CoolBox => cat == Category::Food,
        MagCase => cat == Category::Magazine,
        GrenadeCase => matches!(it, FragGrenade | SmokeGrenade | TripMine | QuarryCharge | Thermite),
        MoneyTin => matches!(it, Cash | OldCoins | Banknotes | BearerBonds | GoldBar),
        DocCase => cat == Category::Key || matches!(it, Cash | IntelFolder | GreyFolder | Blueprints | IdPass | SealedOrders | Microfilm | CodeBook | FieldDiary | SurveyMap | FlashDrive | LockedDrive | DataCassette | BearerBonds | Banknotes | DogTag),
        TagCase => it == DogTag,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn there_is_somewhere_to_find_every_one() {
        let all: Vec<ItemId> = LootTable::ALL.iter().flat_map(|k| also(*k).2).map(|f| f.0).collect();
        for f in MAKINGS {
            let places = all.iter().filter(|i| **i == f.id).count();
            assert!(places >= if f.cat == CASE { 1 } else { 2 }, "{:?} turns up in {places} places", f.id);
            assert_eq!(f.cat == CASE, holds(f.id).is_some(), "{:?}", f.id);
            assert!(f.def().desc.len() > 10 && f.lore().len() > 20 && f.value() > 0 && f.weight() > 0.0, "{:?}", f.id);
        }
    }

    #[test]
    fn a_case_says_what_it_holds() {
        for f in MAKINGS.iter().filter(|f| f.cat == CASE) {
            let (w, h) = holds(f.id).unwrap();
            assert!(f.def().desc.starts_with(&format!("{w}x{h}.")), "{:?}", f.id);
            assert!(crate::icons::every_item().iter().any(|i| takes(f.id, *i)), "nothing goes in {:?}", f.id);
            assert!(!takes(f.id, f.id));
        }
    }
}
