//! More of what people left behind: the rarer things that are worth carrying out past everything
//! else, and the ordinary ones that fill a drawer. Same rules as goods.rs, one line each.

use crate::{
    goods::{Good, g},
    items::{Category, Item, ItemId, LootTable, Rarity},
};
use ItemId::*;

const VAL: Category = Category::Valuable;
const ELE: Category = Category::Electronics;
const RES: Category = Category::Resource;
const FOOD: Category = Category::Food;
const C: Rarity = Rarity::Common;
const U: Rarity = Rarity::Uncommon;
const R: Rarity = Rarity::Rare;

pub const FINDS: &[Good] = &[
    // --- worth something to somebody
    g(GoldWatch, "Gold wristwatch", "WATCH", (1, 1), 1, VAL, R, 1300, 0.14, "It still sweeps, not ticks.", "For thirty years at the bank, it says on the back, and then a name. The bank isn't there. The watch is right to the second."),
    g(SignetRing, "Signet ring", "SIGNET", (1, 1), 1, VAL, U, 380, 0.02, "A stag's head, cut backwards.", "For pressing into wax. There were families here whose word was good if it had this on it."),
    g(CarriageClock, "Carriage clock", "CLOCK", (2, 2), 1, VAL, R, 880, 1.9, "Brass and glass. You can watch it think.", "It strikes the hours very quietly, as if it knew what you were doing in the house."),
    g(BronzeLion, "Bronze lion", "LION", (2, 3), 1, VAL, R, 1800, 11.5, "One of a pair. Somebody has the other.", "From the steps of the Exchange, or a copy of it. Eleven kilos, and every one of them worth it."),
    g(ChinaVase, "China vase", "VASE", (1, 2), 1, VAL, R, 1150, 1.0, "Blue and white, and older than the street it was in.", "It stood in a hall window for a hundred and forty years, through two wars and four dogs. Don't be the one who drops it."),
    g(CigaretteCase, "Silver cigarette case", "CASE", (1, 1), 1, VAL, U, 330, 0.16, "Holds ten. There's a dent the size of a bullet.", "The dent's on the inside as well. There's a date scratched beside it and, under that, the word LUCKY."),
    g(Decanter, "Crystal decanter", "DECANTER", (1, 2), 1, VAL, U, 360, 1.4, "Cut glass. There's a finger of port left in it.", "It rings if you flick it, on and on. In the big houses they flicked it to call the maid."),
    g(FirstEdition, "First edition", "1ST ED.", (1, 1), 1, VAL, R, 760, 0.6, "Signed. The ink's gone brown.", "The Stag at Evening, printed in Varnholt, two hundred copies. The author asked for them all back, afterwards."),
    g(CarvedOwl, "Carved owl", "OWL", (1, 1), 1, VAL, R, 690, 0.35, "Black wood, amber eyes. It follows you round the room.", "Weald work. They put one over a door to watch for whoever was coming, and now there's nobody coming."),
    g(SilverTeapot, "Silver teapot", "TEAPOT", (2, 1), 1, VAL, R, 820, 0.9, "Hallmarked, and hidden in a chimney.", "The soot's in every groove of it. Somebody meant to come back for this."),
    g(Banknotes, "Old banknotes", "NOTES", (1, 1), 3, VAL, U, 240, 0.1, "A thick bundle from before. Traders take them by weight.", "The old Governor's on the front looking pleased. A dealer in Queenswell sells them to people who miss him."),
    g(BearerBonds, "Bearer bonds", "BONDS", (1, 1), 1, VAL, R, 1400, 0.05, "Whoever's holding them owns the money. That's you.", "Six sheets with a green border. There's still a bank, over the sea, that has to pay up. That's what the Lines say."),
    g(WoodenHorse, "Painted horse", "HORSE", (1, 1), 1, VAL, U, 210, 0.3, "A toy, or a charm. One ear's been chewed.", "Greyfield children get one at their first harvest. It's got a name on its belly in pencil: Biscuit."),
    g(OperaGlasses, "Opera glasses", "OPERA", (1, 1), 1, VAL, U, 270, 0.2, "Mother of pearl. Twice as near, if you hold still.", "There's a ticket folded in the case, row F. The second half never happened."),
    g(Violin, "Violin", "VIOLIN", (4, 2), 1, VAL, R, 980, 0.5, "Three strings. It only wants one more.", "There's a label inside, if you hold it to the light: made in Orrin, for my daughter, who will not practise."),
    g(BottledShip, "Ship in a bottle", "SHIP", (2, 1), 1, VAL, U, 290, 0.6, "Full sail, going nowhere.", "The Merrow Lass, with every rope on it. An old man in Port Merrow made one for each boat that didn't come back."),
    g(FountainPen, "Fountain pen", "PEN", (1, 1), 1, VAL, C, 95, 0.03, "Gold nib. It writes if you're patient.", "Leaks a little, on the left. You could pick out whoever owned it by the finger."),
    // --- pulled out of things
    g(FlightRecorder, "Flight recorder", "RECORDER", (2, 2), 1, ELE, R, 1700, 4.8, "Bright orange. It heard everything.", "Off the transport that came down on the fen. The last two minutes are why everybody wants it, and why nobody will play it to you."),
    g(RadarTile, "Radar tile", "RADAR", (1, 1), 1, ELE, R, 1250, 0.35, "One of nine hundred. One's enough.", "Gold on white ceramic, warm to the touch. It came off the array at Aldous, which came down faster than it went up."),
    g(ImageTube, "Image tube", "TUBE", (1, 1), 1, ELE, R, 980, 0.12, "Starlight goes in one end. Green comes out of the other.", "The heart of a night sight. Don't look at a lamp with it: it remembers."),
    g(GasAnalyser, "Gas analyser", "GAS", (1, 2), 1, ELE, U, 430, 0.7, "It goes red before you go blue.", "Pit issue. The Cinderlands lost a whole shift the week these were being mended."),
    g(BrokenScreen, "Broken screen", "SCREEN", (1, 1), 1, ELE, C, 55, 0.25, "Cracked across, but the panel lights.", "There's half a face frozen in the corner, waiting for you to say something."),
    g(PlugAdaptor, "Plug adaptor", "ADAPTOR", (1, 1), 2, ELE, C, 30, 0.1, "Three into one. Nobody's ever had enough.", "It's been hot at some time. The brown patch is the shape of a thumb."),
    g(StrongMagnet, "Magnet", "MAGNET", (1, 1), 1, ELE, U, 160, 0.6, "Out of a loudspeaker. Keep it away from your compass.", "It took two people to get it off the filing cabinet."),
    g(UvLamp, "Ultraviolet lamp", "UV LAMP", (1, 1), 1, ELE, U, 240, 0.3, "Kills germs, and shows what's been wiped away.", "The Wells used them on their water. The police used them on your hands."),
    g(LithiumCell, "Lithium cell", "LITHIUM", (1, 1), 2, ELE, U, 310, 0.35, "Small, heavy, and not to be dropped.", "It'll run a radio for a month or burn through a table. Which one is up to you."),
    g(HeatingElement, "Heating element", "ELEMENT", (1, 1), 1, ELE, C, 62, 0.3, "Out of a kettle the size of a bath.", "Furred up white. The water in Varnholt was always hard, and so was everything else there."),
    g(TabletComputer, "Tablet computer", "TABLET", (1, 1), 1, ELE, R, 790, 0.6, "Locked. It asks for a thumb you haven't got.", "In a rubber case, with a child's stickers on the back. Whatever's on it, the Lines will pay to be asked for the thumb."),
    g(BodyCamera, "Body camera", "BODYCAM", (1, 1), 1, ELE, U, 350, 0.15, "The light's still on.", "Unclipped from somebody's chest. The Garrison want all of these back, and won't say what's on them."),
    g(NetworkSwitch, "Network switch", "SWITCH", (2, 1), 1, ELE, U, 260, 1.7, "Twenty-four little doors, and nobody knocking.", "Pulled out of a wall in a hurry: half the plugs are still in it."),
    g(LockedDrive, "Encrypted drive", "ENCRYPTED", (1, 1), 1, ELE, R, 1600, 0.08, "Ten tries and it wipes itself. It's had nine.", "Steel, sealed, with a keypad no bigger than a stamp. Somebody was killed for the number, which didn't help anyone."),
    g(VeinFinder, "Vein finder", "VEINS", (1, 1), 1, ELE, R, 2600, 0.3, "It shows a nurse where to put the needle. Worth more than the hospital.", "Shine it on your arm and there you are, all of you, in red. There are perhaps five that work. Everybody who wants one wants it now."),
    g(TapeRecorder, "Tape recorder", "RECORDER", (1, 1), 1, ELE, U, 170, 0.4, "There's a cassette in it. Side two.", "A man's voice, reading out numbers. He stops once to cough, and says sorry."),
    // --- for making and mending
    g(InsulatingTape, "Insulating tape", "INS TAPE", (1, 1), 3, RES, C, 24, 0.05, "Blue. It keeps the electricity in.", "For wires. People use it for windows, boots and, once, a dog's ear."),
    g(Sealant, "Tube of sealant", "SEALANT", (1, 2), 1, RES, C, 48, 0.4, "Keeps the weather on the other side.", "It wants a gun to push it, but a hammer handle and some temper will do."),
    g(Chain, "Length of chain", "CHAIN", (1, 1), 1, RES, C, 58, 2.2, "Two metres. It says what it is.", "Off a gate. The gate's no use without it, but then nor's the field."),
    g(Padlock, "Padlock", "PADLOCK", (1, 1), 1, RES, C, 44, 0.35, "Locked. No key.", "Good brass, sprung steel. The best locks in Redmarch are all keeping nothing in."),
    g(BallBearings, "Ball bearings", "BEARINGS", (1, 1), 4, RES, C, 40, 0.3, "Oiled, and in a hurry to be elsewhere.", "Open the bag over a bowl. Everyone learns that once."),
    g(AngleGrinder, "Angle grinder", "GRINDER", (2, 1), 1, RES, U, 270, 2.3, "Cuts anything. Tells everyone.", "The guard's off, as it always is, and it's from a workshop where a man had nine fingers."),
    g(SpiritLevel, "Spirit level", "LEVEL", (2, 1), 1, RES, C, 54, 0.5, "The bubble's honest. It may be the last thing that is.", "Yellow, with a builder's name burnt into the end. He built the wall you found it behind."),
    g(FireExtinguisher, "Fire extinguisher", "EXTING", (1, 2), 1, RES, C, 110, 4.5, "The needle's in the green, just.", "Checked every March by somebody called P.H., for eleven years, and then not."),
    g(PressureGauge, "Pressure gauge", "GAUGE", (1, 1), 1, RES, U, 135, 0.35, "Brass and glass. It rests a little above nothing.", "There's a red line on it, and a scratch well past the red line."),
    g(Crowbar, "Crowbar", "CROWBAR", (2, 1), 1, RES, U, 125, 2.4, "The answer to a surprising number of questions.", "Red paint, worn off where the hands go. It has opened more of this country than any key."),
    g(TinSnips, "Tin snips", "SNIPS", (1, 1), 1, RES, C, 60, 0.4, "They go through a roof like paper.", "Made for left-handers. That's why it was still there."),
    g(Sandpaper, "Sandpaper", "SANDPAPER", (1, 1), 3, RES, C, 22, 0.1, "Rough, medium, and rubbed out.", "Smooths wood, rust, and the numbers off things."),
    g(WoolBlanket, "Wool blanket", "BLANKET", (2, 2), 1, RES, U, 110, 1.8, "Grey, itchy, and the best thing you'll find all winter.", "PROPERTY OF THE COUNTY, along one edge. The county hasn't asked."),
    g(SewingKit, "Sewing tin", "SEWING", (1, 1), 1, RES, C, 72, 0.25, "Needles, thread and forty odd buttons.", "It says shortbread on the lid. It's said that for sixty years, and it's disappointed everyone."),
    g(Kettle, "Enamel kettle", "KETTLE", (1, 1), 1, RES, C, 56, 0.9, "It whistles when it's ready, and so do the neighbours.", "Chipped blue. There's a ring on every hob in the country the size of this."),
    g(FryingPan, "Frying pan", "PAN", (2, 1), 1, RES, C, 48, 1.7, "Cast iron. Black, and it should be.", "Never been washed, only wiped: that's how it's done. It has also stopped a burglar."),
    g(InsectSpray, "Insect spray", "SPRAY", (1, 1), 1, RES, C, 34, 0.3, "For the fen. The midges have read the label too.", "There's a picture of a mosquito on its back with its legs in the air. That's the hope, anyway."),
    g(VacuumFlask, "Vacuum flask", "FLASK", (1, 2), 1, RES, U, 130, 0.8, "Still warm. No, it can't be.", "Tartan, with a cup for a lid. It went to work with somebody every day until there wasn't any."),
    // --- things that burn
    g(Firelighters, "Firelighters", "LIGHTERS", (1, 1), 2, RES, C, 36, 0.2, "White, and they stink. One's plenty.", "There's a whole box because nobody could stand to keep it in the kitchen."),
    g(Thermite, "Thermite charge", "THERMITE", (1, 1), 1, RES, R, 620, 0.9, "Goes through an engine block. Look away.", "For spoiling guns you can't carry. The sergeants at Aldous had one for every gun, and used three."),
    g(CoalSack, "Sack of coal", "COAL", (2, 2), 1, RES, C, 70, 9.0, "Out of the ground at Cinderbrook, and it wants to go back.", "Shiny black, best house. A sack of it by the door was how you knew a family was all right."),
    g(FuelAdditive, "Fuel additive", "ADDITIVE", (1, 1), 2, RES, U, 175, 0.4, "Makes old petrol think it's young.", "Everything in a tank has been there for years. A capful of this and it forgives you."),
    g(Candles, "Box of candles", "CANDLES", (1, 1), 3, RES, C, 30, 0.3, "Six. One's been started.", "Half of Redmarch goes to bed by these. The other half goes to bed when it's dark."),
    // --- from hospitals
    g(WaterTablets, "Water tablets", "WATER TAB", (1, 1), 2, RES, C, 64, 0.03, "One to a litre. Wait half an hour. Really wait.", "Fifty in the tube. It'll taste of swimming, and you'll live."),
    g(BloodPlasma, "Blood plasma", "PLASMA", (1, 1), 1, RES, U, 290, 0.4, "Straw-coloured, and somebody's.", "There's a donor's number on it, and a cartoon drop of blood with a smile. They gave you a biscuit, afterwards."),
    g(Vitamins, "Vitamins", "VITAMINS", (1, 1), 2, RES, C, 58, 0.1, "Orange ones. They're sweets, really.", "For the teeth, the bones and the blood. Down in the shelters they gave them out like a sacrament."),
    g(Ophthalmoscope, "Eye scope", "EYE SCOPE", (1, 1), 1, ELE, U, 310, 0.25, "Look up. Look left. Look at my ear.", "In a case lined in blue plush. A doctor can see more of you with this than you'd like."),
    g(Ventilator, "Portable ventilator", "VENTILATOR", (2, 2), 1, ELE, R, 900, 5.2, "It breathes for you, if you ask it to.", "Twelve times a minute, with a click. Queenswell had forty of them, and at the end they had a list."),
    // --- for people who sit in offices with the blinds down
    g(GreyFolder, "Grey folder", "FOLDER", (2, 1), 1, VAL, R, 1350, 0.4, "Names, dates and photographs. Some of them you know.", "Tied with pink tape. There's a circulation list on the front with six initials, and five have been crossed out."),
    g(Blueprints, "Blueprints", "PLANS", (2, 1), 1, VAL, U, 390, 0.3, "Something with a lot of concrete in it.", "White lines on blue. It's drawn as three floors down, and there's a fourth pencilled in."),
    g(IdPass, "Identity pass", "PASS", (1, 1), 1, VAL, U, 230, 0.02, "It isn't you, but it's not a good photograph.", "Laminated, on a chain. LEVEL 3, ESCORT NOT REQUIRED. It would have opened doors once, and some of them don't know it's over."),
    // --- the army's
    g(SpringSet, "Gun springs", "SPRINGS", (1, 1), 2, RES, U, 150, 0.1, "Mainsprings, ejectors, and one that's just gone.", "An armourer keeps them in a tin and counts them. He'll tell you how many there were."),
    g(AramidCloth, "Aramid cloth", "ARAMID", (2, 1), 1, RES, U, 340, 1.1, "Yellow, slippery, and it won't be cut.", "It's what's inside the vests. Twenty layers of it will stop a pistol; one will ruin your scissors."),
    g(ParachuteSilk, "Parachute silk", "SILK", (2, 1), 1, RES, U, 280, 0.9, "Miles of it, and all of it green.", "Half the wedding dresses since the war have been this. Nobody minds the colour."),
    // --- to eat and drink
    g(Noodles, "Instant noodles", "NOODLES", (1, 1), 3, FOOD, C, 26, 0.1, "+24 energy, -4 hydration.", "Chicken, it says. Eat it dry, out of the bag, standing up. Everyone does."),
    g(RyeLoaf, "Rye loaf", "RYE", (1, 1), 1, FOOD, C, 28, 0.8, "+34 energy, -5 hydration.", "Black, sour, and it'll keep for a month. It would also stop a door."),
    g(FarmCheese, "Farm cheese", "CHEESE", (1, 1), 1, FOOD, U, 60, 0.7, "+45 energy, -6 hydration.", "A wheel, less a wedge. Greyfield's, in a cloth, and it's been in somebody's cellar getting opinions."),
    g(SausageRing, "Smoked sausage", "SAUSAGE", (1, 1), 2, FOOD, U, 66, 0.45, "+42 energy, -8 hydration.", "Garlic, pepper, and a horse, or so they say about everyone else's."),
    g(PeaTin, "Tinned peas", "PEAS", (1, 1), 2, FOOD, C, 24, 0.4, "+18 energy, +12 hydration.", "Greener than anything outdoors. Good with stew, and good at being thrown."),
    g(JamJar, "Jar of jam", "JAM", (1, 1), 1, FOOD, C, 36, 0.45, "+38 energy.", "Damson, with a gingham lid and a date in blue ink. The last good summer."),
    g(Moonshine, "Moonshine", "SHINE", (1, 2), 1, FOOD, U, 140, 0.9, "+20 energy, -14 hydration.", "In an old pop bottle, with a rag for a cork. It'll clean a carburettor, and it'll clean you."),
    g(Cordial, "Elderflower cordial", "CORDIAL", (1, 2), 1, FOOD, C, 40, 0.8, "+14 energy, +40 hydration.", "A thumb of it in a glass of water. The Wells sold it as a cure, and it did cure the water."),
];

/// What else is in a container of each sort, on top of what goods.rs puts there: how many goes at
/// it, how likely each is to turn something up, and what, with how often against the rest.
#[rustfmt::skip]
fn also(kind: LootTable) -> (u8, f32, &'static [(ItemId, u16)]) {
    use LootTable as L;
    match kind {
        L::Civilian => (2, 0.4, &[(Candles, 7), (InsectSpray, 5), (Noodles, 7), (RyeLoaf, 5), (PeaTin, 6), (JamJar, 4), (InsulatingTape, 4), (Padlock, 3), (SewingKit, 3), (VacuumFlask, 2), (PlugAdaptor, 4), (Kettle, 2), (WoolBlanket, 1), (Vitamins, 3), (FountainPen, 1), (Firelighters, 3)]),
        L::Groceries => (3, 0.5, &[(Noodles, 10), (RyeLoaf, 8), (PeaTin, 10), (JamJar, 7), (Cordial, 6), (FarmCheese, 3), (SausageRing, 4), (Candles, 5), (Firelighters, 5), (InsectSpray, 4), (Vitamins, 4), (WaterTablets, 2), (Moonshine, 1)]),
        L::Till => (1, 0.35, &[(Banknotes, 10), (FountainPen, 4), (Padlock, 3), (SignetRing, 1), (GoldChain, 1)]),
        L::Desk => (2, 0.36, &[(FountainPen, 9), (IdPass, 5), (Banknotes, 5), (PlugAdaptor, 6), (TapeRecorder, 4), (Blueprints, 2), (CigaretteCase, 2), (SignetRing, 1), (TabletComputer, 1), (OperaGlasses, 1), (LockedDrive, 1)]),
        L::Wardrobe => (2, 0.32, &[(WoolBlanket, 6), (SewingKit, 7), (GoldChain, 2), (OperaGlasses, 3), (WoodenHorse, 4), (CigaretteCase, 3), (Banknotes, 4), (ParachuteSilk, 1), (Violin, 1), (GoldWatch, 1), (BottledShip, 1)]),
        L::Suitcase => (2, 0.38, &[(Banknotes, 7), (WoodenHorse, 5), (Vitamins, 5), (IdPass, 5), (GoldChain, 2), (CigaretteCase, 3), (TabletComputer, 2), (OperaGlasses, 2), (FountainPen, 5), (VacuumFlask, 4), (SewingKit, 4), (GoldWatch, 1), (BearerBonds, 1), (FirstEdition, 1)]),
        L::Tools => (3, 0.5, &[(InsulatingTape, 10), (Padlock, 6), (Chain, 6), (BallBearings, 7), (SpiritLevel, 6), (TinSnips, 7), (Sandpaper, 9), (Sealant, 6), (Crowbar, 3), (AngleGrinder, 2), (PressureGauge, 3), (StrongMagnet, 2), (FuelAdditive, 3)]),
        L::Industrial => (3, 0.44, &[(Chain, 8), (BallBearings, 8), (PressureGauge, 5), (Sealant, 6), (InsulatingTape, 6), (HeatingElement, 5), (FireExtinguisher, 5), (CoalSack, 4), (StrongMagnet, 3), (GasAnalyser, 2), (AngleGrinder, 3), (Crowbar, 3), (FuelAdditive, 4), (CircuitBoard, 4), (LithiumCell, 1), (AramidCloth, 1)]),
        L::Medical => (2, 0.36, &[(WaterTablets, 9), (Vitamins, 9), (BloodPlasma, 4), (Ophthalmoscope, 2), (UvLamp, 2)]),
        L::MedCabinet => (2, 0.4, &[(Vitamins, 9), (WaterTablets, 7), (BloodPlasma, 6), (Ophthalmoscope, 4), (UvLamp, 3), (Ventilator, 1)]),
        L::Scav => (1, 0.38, &[(Moonshine, 5), (Banknotes, 4), (Noodles, 6), (RyeLoaf, 5), (SausageRing, 3), (WaterTablets, 3), (Padlock, 2), (InsulatingTape, 3), (CigaretteCase, 1), (GoldChain, 1), (IdPass, 1), (SpringSet, 1)]),
        L::Stash => (2, 0.44, &[(Moonshine, 7), (Banknotes, 7), (SpringSet, 6), (WaterTablets, 6), (Crowbar, 4), (AramidCloth, 3), (ParachuteSilk, 3), (Thermite, 1), (ImageTube, 1), (GoldChain, 3), (GoldWatch, 1), (LithiumCell, 3), (Blueprints, 2), (SilverTeapot, 1), (LockedDrive, 1)]),
        L::Military => (2, 0.36, &[(SpringSet, 9), (WaterTablets, 7), (AramidCloth, 6), (ParachuteSilk, 5), (WoolBlanket, 5), (LithiumCell, 4), (BodyCamera, 4), (IdPass, 4), (Thermite, 2), (ImageTube, 2), (RadarTile, 1), (GreyFolder, 1), (Blueprints, 2), (GasAnalyser, 2)]),
        L::Safe => (3, 0.6, &[(Banknotes, 10), (BearerBonds, 5), (GoldChain, 7), (GoldWatch, 5), (SignetRing, 7), (LockedDrive, 3), (GreyFolder, 3), (CigaretteCase, 4), (FirstEdition, 3), (IdPass, 4)]),
        L::Marked => (4, 0.8, &[(BearerBonds, 7), (GoldWatch, 7), (LockedDrive, 7), (GreyFolder, 7), (ImageTube, 7), (RadarTile, 6), (FlightRecorder, 4), (VeinFinder, 2), (BronzeLion, 5), (ChinaVase, 5), (CarvedOwl, 6), (CarriageClock, 5), (Thermite, 5), (TabletComputer, 6), (Ventilator, 2), (SilverTeapot, 5), (FirstEdition, 5), (Violin, 4)]),
        L::Locked => (3, 0.6, &[(CarriageClock, 4), (Decanter, 7), (SilverTeapot, 4), (ChinaVase, 3), (CarvedOwl, 3), (BronzeLion, 1), (GoldWatch, 3), (GoldChain, 6), (SignetRing, 6), (Violin, 3), (BottledShip, 6), (FirstEdition, 3), (TabletComputer, 4), (OperaGlasses, 5), (Banknotes, 6), (VeinFinder, 1), (BodyCamera, 3), (Blueprints, 4), (AngleGrinder, 3), (LithiumCell, 3)]),
        L::Kitchen => (2, 0.5, &[(Kettle, 7), (FryingPan, 7), (PeaTin, 8), (JamJar, 7), (RyeLoaf, 6), (Noodles, 7), (Cordial, 4), (Candles, 5), (HeatingElement, 3), (VacuumFlask, 4), (Decanter, 1), (Firelighters, 4), (SilverTeapot, 1), (FireExtinguisher, 2)]),
        L::Fridge => (2, 0.5, &[(FarmCheese, 8), (SausageRing, 8), (JamJar, 7), (Cordial, 8), (BloodPlasma, 1)]),
        L::Bedroom => (2, 0.36, &[(WoolBlanket, 5), (SewingKit, 6), (WoodenHorse, 5), (GoldChain, 3), (SignetRing, 2), (Vitamins, 5), (Candles, 5), (OperaGlasses, 2), (Banknotes, 4), (FountainPen, 4), (CigaretteCase, 2), (GoldWatch, 1), (Violin, 1), (TabletComputer, 1)]),
        L::Bookcase => (2, 0.3, &[(FirstEdition, 2), (BottledShip, 4), (WoodenHorse, 5), (CarriageClock, 1), (CarvedOwl, 1), (FountainPen, 6), (Blueprints, 2), (Banknotes, 3), (OperaGlasses, 3), (ChinaVase, 1)]),
        L::Office => (2, 0.44, &[(FountainPen, 9), (IdPass, 7), (PlugAdaptor, 8), (NetworkSwitch, 4), (Blueprints, 4), (TapeRecorder, 5), (BrokenScreen, 5), (TabletComputer, 2), (FireExtinguisher, 3), (GreyFolder, 1), (LockedDrive, 1), (Banknotes, 3), (Kettle, 3)]),
        L::Computer => (2, 0.44, &[(CircuitBoard, 10), (BrokenScreen, 6), (StrongMagnet, 4), (PlugAdaptor, 6), (NetworkSwitch, 3), (LithiumCell, 2)]),
        L::Gaming => (2, 0.5, &[(CircuitBoard, 8), (BrokenScreen, 7), (PlugAdaptor, 7), (Noodles, 7), (TabletComputer, 2), (StrongMagnet, 3)]),
        L::Servers => (3, 0.5, &[(NetworkSwitch, 9), (CircuitBoard, 9), (LithiumCell, 5), (FireExtinguisher, 3), (StrongMagnet, 3), (LockedDrive, 2), (InsulatingTape, 4)]),
        L::Classroom => (1, 0.4, &[(FountainPen, 6), (WoodenHorse, 4), (PlugAdaptor, 4), (Vitamins, 3), (VacuumFlask, 4), (StrongMagnet, 3), (Noodles, 3), (Violin, 1), (TapeRecorder, 3)]),
        L::Laboratory => (3, 0.44, &[(UvLamp, 7), (BloodPlasma, 7), (GasAnalyser, 5), (Ophthalmoscope, 5), (PressureGauge, 5), (HeatingElement, 5), (StrongMagnet, 4), (Ventilator, 2), (VeinFinder, 1), (LithiumCell, 4), (WaterTablets, 6), (FireExtinguisher, 3)]),
        L::Locker => (2, 0.42, &[(WoolBlanket, 5), (Padlock, 6), (SpringSet, 4), (SewingKit, 5), (VacuumFlask, 6), (WaterTablets, 6), (IdPass, 5), (Moonshine, 3), (InsectSpray, 5), (AramidCloth, 2), (BodyCamera, 1), (SausageRing, 3), (CigaretteCase, 2)]),
        L::Evidence => (3, 0.46, &[(IdPass, 7), (BodyCamera, 6), (TapeRecorder, 6), (Banknotes, 8), (Crowbar, 6), (GoldChain, 5), (GoldWatch, 2), (SignetRing, 4), (Moonshine, 4), (Thermite, 1), (GreyFolder, 1), (UvLamp, 3), (LockedDrive, 2), (BearerBonds, 1)]),
        L::Church => (2, 0.4, &[(Candles, 12), (CarvedOwl, 1), (ChinaVase, 1), (SilverTeapot, 1), (WoolBlanket, 4), (FirstEdition, 1), (Banknotes, 2), (Violin, 1), (Cordial, 3)]),
        L::Bin => (1, 0.35, &[(BrokenScreen, 6), (PlugAdaptor, 4), (CircuitBoard, 4), (Sandpaper, 3), (InsulatingTape, 4), (PeaTin, 3), (Noodles, 2), (HeatingElement, 3)]),
        L::Boot => (2, 0.44, &[(FuelAdditive, 8), (Crowbar, 5), (Chain, 6), (WoolBlanket, 5), (FireExtinguisher, 5), (VacuumFlask, 5), (InsulatingTape, 5), (InsectSpray, 3), (Violin, 1), (AngleGrinder, 1), (CoalSack, 2)]),
        L::Cargo => (3, 0.48, &[(CoalSack, 4), (Chain, 5), (BallBearings, 5), (NetworkSwitch, 2), (AngleGrinder, 2), (WoolBlanket, 4), (Moonshine, 3), (PeaTin, 6), (Noodles, 6), (CircuitBoard, 4), (LithiumCell, 3), (AramidCloth, 2), (ChinaVase, 1), (RadarTile, 1), (FuelAdditive, 4), (GasAnalyser, 2), (Sealant, 4), (FryingPan, 3), (BronzeLion, 1)]),
        // (What's lying about in the open has a shape of its own, in goods.rs.)
        _ => (0, 0.0, &[]),
    }
}

/// What each territory has that the others mostly don't, in the order of `region::LANDS`.
#[rustfmt::skip]
const LOCAL: [&[(ItemId, u16)]; 12] = [
    &[(WoodenHorse, 3), (JamJar, 5), (Candles, 5), (SewingKit, 4), (Moonshine, 3)],
    &[(CoalSack, 6), (GasAnalyser, 3), (PressureGauge, 4), (Chain, 5), (AngleGrinder, 2), (Thermite, 1)],
    &[(Candles, 8), (Violin, 1), (Cordial, 4), (FarmCheese, 3), (CarvedOwl, 1)],
    &[(BottledShip, 4), (Chain, 4), (ParachuteSilk, 2), (BrokenScreen, 2), (Moonshine, 4), (ChinaVase, 1)],
    &[(CircuitBoard, 7), (NetworkSwitch, 4), (LithiumCell, 3), (UvLamp, 3), (LockedDrive, 1), (TabletComputer, 1), (Noodles, 5)],
    &[(SpringSet, 6), (AramidCloth, 4), (ParachuteSilk, 4), (ImageTube, 1), (RadarTile, 1), (BodyCamera, 3), (GreyFolder, 1), (Thermite, 1)],
    &[(InsectSpray, 7), (WaterTablets, 6), (Candles, 4), (FlightRecorder, 1), (Moonshine, 3)],
    &[(BloodPlasma, 5), (Vitamins, 6), (Ophthalmoscope, 3), (Cordial, 5), (OperaGlasses, 3), (GoldWatch, 1), (VeinFinder, 1), (Ventilator, 1)],
    &[(SignetRing, 3), (CarvedOwl, 2), (Banknotes, 4), (SilverTeapot, 1), (FirstEdition, 1), (BronzeLion, 1)],
    &[(WoolBlanket, 6), (VacuumFlask, 5), (SausageRing, 5), (CoalSack, 4), (PressureGauge, 2)],
    &[(CarvedOwl, 2), (Sandpaper, 5), (SpiritLevel, 4), (JamJar, 4), (Violin, 1), (TinSnips, 3)],
    &[(RyeLoaf, 7), (FarmCheese, 6), (WoodenHorse, 3), (SausageRing, 4), (JamJar, 5), (Kettle, 3)],
];

fn a_few(id: ItemId, rng: &mut impl rand::Rng) -> u16 {
    match id {
        BallBearings => rng.random_range(1..4),
        Banknotes | InsulatingTape | Sandpaper | Candles | Noodles | PeaTin | CircuitBoard | SpringSet => rng.random_range(1..3),
        _ => 1,
    }
}

fn one_of(from: &[(ItemId, u16)], rng: &mut impl rand::Rng) -> Option<Item> {
    let mut at = rng.random_range(0..from.iter().map(|f| f.1 as u32).sum::<u32>().max(1));
    for (id, often) in from {
        if at < *often as u32 {
            return Some(Item::new(*id, a_few(*id, rng)));
        }
        at -= *often as u32;
    }
    None
}

pub fn more(kind: LootTable, land: Option<usize>, rng: &mut impl rand::Rng) -> Vec<Item> {
    let (goes, chance, from) = also(kind);
    let mut out = Vec::new();
    for _ in 0..goes {
        if rng.random::<f32>() < chance {
            out.extend(one_of(from, rng));
        }
    }
    if let Some(l) = land.filter(|_| goes > 0 && rng.random::<f32>() < 0.12) {
        out.extend(one_of(LOCAL[l % LOCAL.len()], rng));
    }
    out
}

/// What eating or drinking one does: energy and hydration.
pub fn feeds(id: ItemId) -> Option<(f32, f32)> {
    Some(match id {
        Noodles => (24.0, -4.0),
        RyeLoaf => (34.0, -5.0),
        FarmCheese => (45.0, -6.0),
        SausageRing => (42.0, -8.0),
        PeaTin => (18.0, 12.0),
        JamJar => (38.0, 0.0),
        Moonshine => (20.0, -14.0),
        Cordial => (14.0, 40.0),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn there_is_somewhere_to_find_every_one() {
        let all: Vec<ItemId> = LootTable::ALL.iter().flat_map(|k| also(*k).2).map(|f| f.0).collect();
        for f in FINDS {
            let places = all.iter().filter(|i| **i == f.id).count() + LOCAL.iter().filter(|l| l.iter().any(|i| i.0 == f.id)).count();
            assert!(places >= 2, "{:?} turns up in {places} places", f.id);
        }
    }

    #[test]
    fn what_it_says_on_the_tin_is_what_you_get() {
        for f in FINDS.iter().filter(|f| f.cat == FOOD) {
            let (e, h) = feeds(f.id).unwrap_or_else(|| panic!("{:?} does nothing", f.id));
            let says = f.def().desc;
            assert!(says.contains(&format!("{e:+} energy")), "{:?}: {says}", f.id);
            assert!(h == 0.0 || says.contains(&format!("{h:+} hydration")), "{:?}: {says}", f.id);
        }
    }
}
