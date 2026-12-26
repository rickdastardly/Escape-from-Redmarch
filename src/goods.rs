//! Everything there is to find that isn't a gun, a dressing or a meal: what people left behind
//! and what it's worth, the keys to rooms somebody locked, and the cases to keep it all in.
//!
//! One line each, in `GOODS`. `items.rs` looks here for anything it doesn't know itself.

use crate::items::{Category, Grid, Item, ItemDef, ItemId, LootTable, Rarity};
use ItemId::*;

pub struct Good {
    pub id: ItemId,
    name: &'static str,
    short: &'static str,
    size: (u8, u8),
    stack: u16,
    cat: Category,
    rarity: Rarity,
    value: u32,
    kg: f32,
    desc: &'static str,
    lore: &'static str,
}

#[allow(clippy::too_many_arguments)]
const fn g(id: ItemId, name: &'static str, short: &'static str, size: (u8, u8), stack: u16, cat: Category, rarity: Rarity, value: u32, kg: f32, desc: &'static str, lore: &'static str) -> Good {
    Good { id, name, short, size, stack, cat, rarity, value, kg, desc, lore }
}

const MED: Category = Category::Medical;
const TOOL: Category = Category::Tool;
const VAL: Category = Category::Valuable;
const ELE: Category = Category::Electronics;
const RES: Category = Category::Resource;
const FOOD: Category = Category::Food;
const KEY: Category = Category::Key;
const CASE: Category = Category::Case;
const C: Rarity = Rarity::Common;
const U: Rarity = Rarity::Uncommon;
const R: Rarity = Rarity::Rare;

pub const GOODS: &[Good] = &[
    // --- worth something to somebody
    g(OldCoins, "Old coins", "COINS", (1, 1), 20, VAL, C, 12, 0.01, "Out of use for sixty years. Collectors never stopped.", "A handful of worn silver from before the money changed. Every trader has a drawer for them."),
    g(Locket, "Silver locket", "LOCKET", (1, 1), 1, VAL, U, 190, 0.03, "Two faces inside. Nobody you know.", "Opens with a thumbnail. A man on one side and a child on the other, both looking at whoever held the camera."),
    g(RingBox, "Ring in a box", "RING", (1, 1), 1, VAL, R, 420, 0.05, "A diamond, small and real.", "Blue velvet, a brass hinge, and a ring that was never collected."),
    g(PocketWatch, "Pocket watch", "WATCH", (1, 1), 1, VAL, U, 260, 0.12, "Stopped at ten to four. It winds.", "A railwayman's watch with a number engraved in the lid. Wind it and it goes, as if nothing had happened."),
    g(Medal, "Service medal", "MEDAL", (1, 1), 1, VAL, U, 170, 0.04, "For something brave, a long time ago.", "A bronze star on a faded ribbon, in a box with a letter folded up small underneath it."),
    g(SilverCup, "Silver cup", "CUP", (1, 2), 1, VAL, U, 300, 0.45, "Second prize, 1961. Still silver.", "Won for marrows, by the look of the engraving. Heavier than it looks."),
    g(Candlestick, "Church candlestick", "STICK", (1, 2), 1, VAL, U, 240, 0.8, "Brass, and from an altar.", "The Chapter will pay to have it back. Others will pay to melt it."),
    g(BrassStag, "Brass stag", "STAG", (1, 2), 1, VAL, R, 520, 0.9, "Redmarch's own beast, cast by hand.", "There were twelve, one for each of the old council's chairs. People who know what they are want all twelve."),
    g(PaintedSaint, "Painted saint", "SAINT", (2, 2), 1, VAL, R, 780, 1.1, "Egg paint and gold leaf on a board.", "Older than the country it was painted in. The gold's been touched by so many hands that it's worn to red."),
    g(StampAlbum, "Stamp album", "STAMPS", (2, 1), 1, VAL, U, 280, 0.5, "Page after page of somewhere else.", "Somebody's whole childhood, in order. There's one on page nine that a dealer once offered a car for."),
    g(MusicBox, "Music box", "MUSIC", (2, 1), 1, VAL, U, 310, 0.6, "It plays half a waltz.", "Walnut, with a brass comb. Two of the teeth are gone, so the tune limps."),
    g(GoldBar, "Gold bar", "GOLD BAR", (1, 1), 1, VAL, R, 1900, 1.0, "Stamped by a bank that isn't there.", "One kilo, four nines, with a serial number filed off by somebody in a hurry."),
    g(OldWhisky, "Old whisky", "WHISKY", (1, 2), 1, VAL, U, 230, 1.2, "Eighteen years old when it was bottled.", "The seal's good. There's a man in every town who'd give you a rifle for it, and be crying by the end of the evening."),
    g(Cigarettes, "Cigarettes", "SMOKES", (1, 1), 10, VAL, C, 24, 0.02, "As good as money, and it never goes off.", "Twenty to a packet, dry as bark. Nobody asks who they belonged to."),
    g(Lighter, "Petrol lighter", "LIGHTER", (1, 1), 1, VAL, C, 55, 0.05, "Steel case. Lights first time.", "There's a ship's name scratched on it. The Port Merrow boats all had them."),
    // --- pulled out of things
    g(HandPhone, "Mobile phone", "PHONE", (1, 1), 1, ELE, C, 85, 0.18, "No signal for years. Good for parts.", "The screen lights for a second when you hold the button, just long enough to see how many calls were missed."),
    g(LaptopComputer, "Laptop", "LAPTOP", (2, 2), 1, ELE, U, 340, 2.1, "The Lines buy these, working or not.", "Somebody's whole job, folded in half. The battery's swollen but the rest is sound."),
    g(HardDrive, "Hard drive", "DRIVE", (1, 1), 1, ELE, U, 220, 0.4, "Whatever's on it, somebody wants it.", "A label in felt pen says BACKUP, underlined twice."),
    g(GraphicsCard, "Graphics card", "GPU", (2, 1), 1, ELE, R, 950, 1.1, "Worth more now than it was new.", "Three fans and a lot of copper. The Varnholt workshops run their looms off these and won't say how."),
    g(HandRadio, "Hand radio", "RADIO", (1, 2), 1, ELE, U, 210, 0.5, "Short range. The knobs are sticky.", "Tuned to a channel that's nearly always quiet. Nearly."),
    g(CopperWire, "Copper wire", "WIRE", (1, 1), 5, ELE, C, 45, 0.3, "Stripped out of somebody's walls.", "A coil as thick as your wrist, still bright under the insulation."),
    g(LightBulbs, "Light bulbs", "BULBS", (1, 1), 4, ELE, C, 28, 0.05, "Four, in a carton. None of them rattle.", "Nobody makes them any more, so the ones there are get handed down."),
    g(SparkPlugs, "Spark plugs", "PLUGS", (1, 1), 4, ELE, C, 38, 0.06, "Old stock, never fitted.", "In waxed paper, with the price on in a currency that's gone."),
    g(CarBattery, "Car battery", "CAR BATT", (2, 2), 1, ELE, U, 260, 11.0, "Heavy, and it holds a charge.", "The terminals have been greased by someone who meant to come back for it."),
    g(PowerCell, "Military battery", "MIL CELL", (1, 2), 1, ELE, R, 680, 1.8, "Out of a tracked vehicle. Holds for years.", "Olive, sealed, and marked with a warning in three languages that all say the same thing: don't."),
    g(Multimeter, "Multimeter", "METER", (1, 1), 1, ELE, C, 90, 0.35, "Tells you what's live before you find out.", "The leads are mended with tape. The needle still swings."),
    g(GeigerCounter, "Geiger counter", "GEIGER", (1, 2), 1, ELE, U, 380, 0.9, "It ticks. Slowly, thank God.", "Civil defence issue. The strap says it belongs to a school."),
    g(GuidanceUnit, "Guidance unit", "GUIDANCE", (2, 1), 1, ELE, R, 1500, 1.6, "Off something that never took off.", "A sealed box with a gyroscope in it that's still turning. The Garrison have orders to shoot whoever's carrying one."),
    g(CodeBook, "Code book", "CODES", (1, 1), 1, VAL, R, 720, 0.15, "This month's, if this month was in the war.", "Pages of five-letter groups, and in the margins, in pencil, somebody working out how it's done."),
    g(FieldDiary, "Field diary", "DIARY", (1, 1), 1, VAL, U, 160, 0.2, "A soldier's. The last page is short.", "It starts neat and gets smaller and faster. Whoever kept it never says what they'd seen, only that they'd stopped sleeping."),
    g(SampleCase, "Sample case", "SAMPLES", (2, 1), 1, VAL, R, 1100, 1.4, "Sealed glass, on ice that never melts.", "From the hospital's top floor. The Wells ask after these quietly, and only when you're alone."),
    // --- for making and mending
    g(DuctTape, "Duct tape", "TAPE", (1, 1), 3, RES, C, 35, 0.2, "Holds everything together, so far.", "Silver, a hand wide, and the reason half of Redmarch is still standing."),
    g(Nails, "Box of nails", "NAILS", (1, 1), 10, RES, C, 14, 0.25, "For walls that have to stay up.", "Three-inch, a bit rusty. They hold better rusty."),
    g(Screws, "Tin of screws", "SCREWS", (1, 1), 10, RES, C, 16, 0.2, "No two alike.", "A tobacco tin that somebody's father kept, with every screw he ever took out of anything."),
    g(Hammer, "Claw hammer", "HAMMER", (1, 2), 1, RES, C, 48, 0.7, "The handle's worn to somebody's hand.", "It fits yours well enough."),
    g(Screwdriver, "Screwdriver", "DRIVER", (1, 1), 1, RES, C, 26, 0.12, "Flat head, chipped.", "Opened a lot of paint tins in its time, and at least one door."),
    g(Spanner, "Adjustable spanner", "SPANNER", (1, 2), 1, RES, C, 44, 0.6, "One tool for every nut, badly.", "Swedish steel, with the jaw a little loose."),
    g(Pliers, "Pliers", "PLIERS", (1, 1), 1, RES, C, 32, 0.25, "Red handles. Good bite.", "They cut wire too, if you lean on them."),
    g(HandDrill, "Cordless drill", "DRILL", (2, 2), 1, RES, U, 230, 1.6, "Two batteries, and one of them works.", "The people you'd want beside you when a wall needs putting up all ask for one of these."),
    g(Rope, "Coil of rope", "ROPE", (2, 1), 1, RES, C, 60, 1.3, "Twenty metres, and only one knot.", "Blue polypropylene off the docks. It smells of diesel and fish."),
    g(PaintTin, "Tin of paint", "PAINT", (1, 1), 1, RES, C, 40, 1.2, "Council green. There's always more of it.", "Half the doors in the country are this colour, because this is the colour there was."),
    g(Canvas, "Roll of canvas", "CANVAS", (2, 1), 1, RES, U, 95, 1.8, "Waxed. Keeps the rain out.", "Cut from a lorry's cover. There's most of a number stencilled on it."),
    g(GasCylinder, "Gas cylinder", "GAS", (2, 2), 1, RES, U, 180, 6.0, "Half full. It hisses if you ask it to.", "Camping gas, blue paint, a valve that sticks. Keep it out of the sun."),
    g(WaterFilter, "Water filter", "FILTER", (1, 2), 1, RES, U, 240, 0.4, "Turns a ditch into a drink.", "Ceramic, in a plastic sleeve. Wash it and it'll outlast you."),
    // --- injectors (pens.rs)
    g(CourserPen, "Courser injector", "COURSER", (1, 1), 1, MED, U, 150, 0.04, "A minute and a half of running like you're nineteen. Then thirst. 1.5 s.", "Made for horses, the label says, and then somebody's crossed that out."),
    g(OxPen, "Ox injector", "OX", (1, 1), 1, MED, U, 170, 0.04, "Five minutes of carrying 25 kg more than you should. Then your hands shake. 1.5 s.", "Dockers at Port Merrow bought these by the box. You can tell which ones by their backs."),
    g(ClotPen, "Clot injector", "CLOT", (1, 1), 1, MED, U, 220, 0.04, "Every wound stops bleeding, and none will start for a minute. Then you're short of breath. 1.5 s.", "Garrison issue, one to a man. The orders say to use it on yourself first."),
    g(HawkPen, "Hawk injector", "HAWK", (1, 1), 1, MED, R, 260, 0.04, "Steady hands and sharp ears for a minute and a quarter. Then neither. 1.5 s.", "No markings at all, which is the marking."),
    g(MendPen, "Mend injector", "MEND", (1, 1), 1, MED, R, 340, 0.04, "Forty seconds of everything healing at once. Then you're starving. 1.5 s.", "From the top floor at Queenswell. The Wells say they never made it. They ask how you're feeling, though."),
    // --- seeing further (night.rs), and seeing to it that nobody gets near (trips.rs)
    g(FieldGlasses, "Field glasses", "GLASSES", (2, 1), 1, TOOL, U, 280, 0.9, "Eight times nearer, and tells you how far it is. Hold P to look.", "Rubber-coated, with a scale etched in the left eye. Somebody's scratched a row of small crosses on the case."),
    g(TripMine, "Tripwire mine", "TRIPWIRE", (1, 1), 3, TOOL, U, 130, 0.5, "A frag on a stake and a wire across the way. Not fussy about who. Use it from your bags, or from a number key.", "A grenade, a tent peg and three metres of fishing line. The hard part is remembering where."),
    g(SeedPacket, "Packets of seed", "SEEDS", (1, 1), 10, RES, U, 42, 0.02, "Beans, beet and barley. Put them in the ground.", "Dated, long past their date, and they come up anyway. Whoever has seed has next year."),
    g(Fertiliser, "Bag of fertiliser", "FERT", (2, 2), 1, RES, C, 85, 5.0, "Your beans will thank you.", "Keep it dry, and keep it away from anyone who's asking how much you've got."),
    g(Soap, "Bar of soap", "SOAP", (1, 1), 4, RES, C, 22, 0.1, "Lavender, under the dust.", "It's surprising what people will swap for this."),
    g(Matches, "Box of matches", "MATCHES", (1, 1), 5, RES, C, 12, 0.02, "Forty, less a few.", "Dry. That's the thing about matches."),
    g(ToiletRoll, "Toilet rolls", "ROLLS", (2, 2), 1, RES, C, 75, 0.4, "Four. Don't tell anyone.", "The first thing to go, and the last thing anyone will admit to having."),
    // --- to eat and drink
    g(Chocolate, "Chocolate", "CHOC", (1, 1), 3, FOOD, U, 48, 0.1, "+30 energy, -3 hydration.", "Gone white at the corners. It's still the best thing that's going to happen today."),
    g(Peaches, "Tinned peaches", "PEACHES", (1, 1), 1, FOOD, C, 34, 0.45, "+30 energy, +20 hydration.", "In syrup. Drink that too."),
    g(Jerky, "Dried meat", "JERKY", (1, 1), 3, FOOD, C, 30, 0.1, "+30 energy, -6 hydration.", "Venison, probably. Smoked over somebody's pine fire until it gave up."),
    g(Honey, "Jar of honey", "HONEY", (1, 1), 1, FOOD, U, 70, 0.5, "+55 energy.", "It never goes off. They've found it in tombs."),
    g(Lemonade, "Fizzy lemonade", "FIZZ", (1, 1), 1, FOOD, C, 28, 0.35, "+12 energy, +35 hydration.", "A green can with a stag on it. Flat, sweet and warm, and you'd fight for it."),
    g(CoffeeTin, "Tin of coffee", "COFFEE", (1, 1), 1, VAL, U, 210, 0.5, "Real. Traders open the lid just to smell it.", "Ground, sealed, foreign. There hasn't been a ship with any aboard for years."),
    g(MilkTin, "Condensed milk", "MILK", (1, 1), 1, FOOD, C, 32, 0.4, "+40 energy, +8 hydration.", "Two holes in the lid and drink it. Everybody's grandmother did."),
    g(Potatoes, "Potatoes", "SPUDS", (1, 1), 10, FOOD, C, 8, 0.15, "+12 energy each. Better out of your own ground.", "Knobbly, muddy and honest. Put half of them back in the ground and you'll have more."),
    g(Cabbage, "Cabbage", "CABBAGE", (1, 1), 4, FOOD, C, 14, 0.6, "+16 energy, +12 hydration.", "Tight as a fist and squeaky when you squeeze it. Grown, not found, and you can taste the difference."),
    g(Beetroot, "Beetroot", "BEET", (1, 1), 6, FOOD, C, 11, 0.2, "+14 energy, +5 hydration.", "Sweet as anything, and it'll turn your hands red for a week."),
    // --- keys: ordinary rooms
    g(OfficeKey, "Office key", "OFFICE", (1, 1), 1, KEY, U, 210, 0.03, "Opens locked offices in council buildings and stations.", "On a loop of string with a paper tag: DO NOT COPY. It's a copy."),
    g(WardKey, "Hospital key", "WARD", (1, 1), 1, KEY, U, 320, 0.03, "Opens locked wards in any hospital.", "A matron's key. The nurses had to ask for it, and sign."),
    g(SchoolKey, "Caretaker's key", "SCHOOL", (1, 1), 1, KEY, U, 170, 0.03, "Opens locked classrooms.", "It hung on a hook in the boiler room of a school that had a hundred and forty children."),
    g(CellKey, "Police key", "CELLS", (1, 1), 1, KEY, U, 340, 0.05, "Opens locked cells and stores in police stations.", "Big, flat and made to be heard coming."),
    g(BarracksKey, "Barracks key", "BARRACKS", (1, 1), 1, KEY, U, 390, 0.04, "Opens locked bunk rooms and stores in barracks.", "Stamped with a number and a broad arrow. Losing it was a charge."),
    g(HotelKey, "Hotel key", "HOTEL", (1, 1), 1, KEY, U, 310, 0.09, "Opens locked suites in the grand hotels.", "On a brass fob the size of a plum, so that guests wouldn't walk off with it."),
    // --- keys: flats, a territory at a time
    g(FlatPines, "Pinewick flat key", "PINEWICK", (1, 1), 1, KEY, U, 120, 0.02, "Opens locked flats in Hollow Pines.", "There's a bus ticket folded round it, Pinewick to Kestrel Cross, one way."),
    g(FlatCinder, "Cinderbrook flat key", "CINDER", (1, 1), 1, KEY, U, 150, 0.02, "Opens locked flats in the Cinderlands.", "Black with soot in the grooves, like everything from there."),
    g(FlatOrrin, "Saint Orrin flat key", "ORRIN", (1, 1), 1, KEY, U, 150, 0.02, "Opens locked flats in Orrin Vale.", "There's a tin saint on the ring with it. He's supposed to look after travellers."),
    g(FlatMerrow, "Port Merrow flat key", "MERROW", (1, 1), 1, KEY, U, 150, 0.02, "Opens locked flats on the Merrow Coast.", "A cork float on the ring, in case it went over the side."),
    g(FlatVarn, "Varnholt flat key", "VARNHOLT", (1, 1), 1, KEY, U, 150, 0.02, "Opens locked flats on the Varn Flats.", "Tenement, stair four. The tag has the floor too, but the rain's had that."),
    g(FlatMarches, "Fort Aldous flat key", "ALDOUS", (1, 1), 1, KEY, U, 180, 0.02, "Opens locked flats in the Marches.", "Married quarters. It was handed back, signed for, and stolen."),
    g(FlatFen, "Sallowmere flat key", "SALLOW", (1, 1), 1, KEY, U, 160, 0.02, "Opens locked flats in the Sallow Fen.", "Green with damp. Most of the doors it knew are under water."),
    g(FlatWells, "Queenswell flat key", "QUEENS", (1, 1), 1, KEY, U, 190, 0.02, "Opens locked flats in the Wells.", "Polished, on a ribbon. People there had standards."),
    g(FlatBarrows, "Barrowgate flat key", "BARROW", (1, 1), 1, KEY, U, 160, 0.02, "Opens locked rooms in the Barrows.", "It was under the mat. It's always under the mat."),
    g(FlatHarrock, "Harrock flat key", "HARROCK", (1, 1), 1, KEY, U, 160, 0.02, "Opens locked rooms in High Harrock.", "Tied to a lump of horn so you'd find it in the snow."),
    g(FlatWeald, "Elderholt flat key", "ELDER", (1, 1), 1, KEY, U, 160, 0.02, "Opens locked rooms in the Weald.", "Somebody's carved a leaf in the wooden tag, and a name you can't read."),
    g(FlatGrey, "Grindle flat key", "GRINDLE", (1, 1), 1, KEY, U, 160, 0.02, "Opens locked rooms in Greyfield.", "White with flour. It kept a baker's front door."),
    // --- keys: marked rooms
    g(MarkedPines, "Marked key: Hollow Pines", "MARKED", (1, 1), 1, KEY, R, 1500, 0.04, "Opens the marked rooms of Hollow Pines.", "A red stag's head scratched into the bow. The same stag's painted on the door."),
    g(MarkedCinder, "Marked key: Cinderlands", "MARKED", (1, 1), 1, KEY, R, 1900, 0.04, "Opens the marked rooms of the Cinderlands.", "Warm, though it shouldn't be. A red stag, and under it, a flame."),
    g(MarkedOrrin, "Marked key: Orrin Vale", "MARKED", (1, 1), 1, KEY, R, 1900, 0.04, "Opens the marked rooms of Orrin Vale.", "The Chapter say there's no such key. They say it quickly."),
    g(MarkedMerrow, "Marked key: Merrow Coast", "MARKED", (1, 1), 1, KEY, R, 1900, 0.04, "Opens the marked rooms of the Merrow Coast.", "Salt's eaten the teeth thin. It'll turn a few dozen more times."),
    g(MarkedVarn, "Marked key: Varn Flats", "MARKED", (1, 1), 1, KEY, R, 1900, 0.04, "Opens the marked rooms of the Varn Flats.", "Cut by machine, and better than any locksmith could. The stag's been stamped."),
    g(MarkedMarches, "Marked key: the Marches", "MARKED", (1, 1), 1, KEY, R, 2400, 0.04, "Opens the marked rooms of the Marches.", "An officer had it sewn into his collar. That's how much he wanted you not to have it."),
    g(MarkedFen, "Marked key: Sallow Fen", "MARKED", (1, 1), 1, KEY, R, 1900, 0.04, "Opens the marked rooms of the Sallow Fen.", "Found in a pike. Or that's how it was sold."),
    g(MarkedWells, "Marked key: the Wells", "MARKED", (1, 1), 1, KEY, R, 2100, 0.04, "Opens the marked rooms of the Wells.", "It smells of roses and carbolic."),
    g(MarkedBarrows, "Marked key: the Barrows", "MARKED", (1, 1), 1, KEY, R, 1800, 0.04, "Opens the marked rooms of the Barrows.", "Bronze, and older than the lock it opens. Somebody made the lock to fit."),
    g(MarkedHarrock, "Marked key: High Harrock", "MARKED", (1, 1), 1, KEY, R, 1800, 0.04, "Opens the marked rooms of High Harrock.", "So cold that it sticks to your fingers."),
    g(MarkedWeald, "Marked key: the Weald", "MARKED", (1, 1), 1, KEY, R, 1800, 0.04, "Opens the marked rooms of the Weald.", "It was hung in a tree, high up, on red thread."),
    g(MarkedGrey, "Marked key: Greyfield", "MARKED", (1, 1), 1, KEY, R, 1800, 0.04, "Opens the marked rooms of Greyfield.", "Baked into a loaf. You can still smell it."),
    // --- to keep things in
    g(KeyCase, "Key case", "KEYS", (1, 1), 1, CASE, U, 900, 0.3, "Holds 16 keys in the space of one.", "A leather roll with a hook for every key. The hooks have numbers; the numbers don't mean anything any more."),
    g(AmmoCase, "Ammunition case", "AMMO", (2, 2), 1, CASE, U, 1100, 1.4, "7x7. Rounds, magazines and grenades.", "Steel, with a rubber seal and a handle that folds flat. Whatever goes in stays dry."),
    g(MedCase, "Doctor's bag", "MEDS", (2, 2), 1, CASE, U, 1000, 1.1, "6x6. Anything medical.", "Black leather, brass clasp, initials. It's been to a lot of front doors at three in the morning."),
    g(WeaponCase, "Weapon case", "GUNS", (5, 2), 1, CASE, R, 2600, 3.8, "8x6. Guns, their parts and their magazines.", "Hard shell, foam lined, four catches. Made for flying with; it's come down in the world."),
    g(StrongBox, "Strongbox", "BOX", (2, 2), 1, CASE, R, 3200, 2.6, "6x6. Valuables, electronics, keys and money.", "A cash box from a bank's back room, thick as your thumb, with a felt lining and somebody's blood on the handle."),
];

pub fn find(id: ItemId) -> &'static Good {
    GOODS.iter().find(|g| g.id == id).unwrap_or(&GOODS[0])
}

impl Good {
    pub fn def(&self) -> ItemDef {
        ItemDef { name: self.name, short: self.short, w: self.size.0, h: self.size.1, stack: self.stack, cat: self.cat, desc: self.desc }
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

// --- keys ---------------------------------------------------------------------------------------

/// The keys to a territory's flats, and to its marked rooms, in the order of `region::LANDS`.
pub const FLATS: [ItemId; 12] = [FlatPines, FlatCinder, FlatOrrin, FlatMerrow, FlatVarn, FlatMarches, FlatFen, FlatWells, FlatBarrows, FlatHarrock, FlatWeald, FlatGrey];
pub const MARKED: [ItemId; 12] = [MarkedPines, MarkedCinder, MarkedOrrin, MarkedMerrow, MarkedVarn, MarkedMarches, MarkedFen, MarkedWells, MarkedBarrows, MarkedHarrock, MarkedWeald, MarkedGrey];

pub fn is_marked(key: ItemId) -> bool {
    MARKED.contains(&key)
}

// --- cases --------------------------------------------------------------------------------------

/// How much a case holds.
pub fn holds(case: ItemId) -> Option<(u8, u8)> {
    Some(match case {
        KeyCase => (4, 4),
        AmmoCase => (7, 7),
        MedCase => (6, 6),
        WeaponCase => (8, 6),
        StrongBox => (6, 6),
        _ => return None,
    })
}

/// Whether `it` belongs in a `case`. A key case goes in a strongbox; no other case goes in another.
pub fn takes(case: ItemId, it: ItemId) -> bool {
    let cat = it.def().cat;
    match case {
        KeyCase => cat == Category::Key,
        AmmoCase => matches!(cat, Category::Ammo | Category::Magazine),
        MedCase => cat == Category::Medical,
        WeaponCase => matches!(cat, Category::Weapon | Category::Part | Category::Magazine),
        StrongBox => matches!(cat, Category::Valuable | Category::Electronics | Category::Key) || it == KeyCase,
        // Off your back they still hold things, but no pack goes in a pack, nor anything worn in a vest.
        _ if case.grid().is_some() => cat != Category::Backpack && (!matches!(cat, Category::Rig | Category::Armour) || case.def().cat == Category::Backpack),
        _ => false,
    }
}

/// An empty case comes with room in it, and so does a vest or a pack that nobody's wearing.
pub fn inside(id: ItemId) -> Option<Box<Grid>> {
    holds(id).or(id.grid()).map(|(w, h)| Box::new(Grid { only: Some(id), ..Grid::new(w, h) }))
}

// --- where it all turns up ----------------------------------------------------------------------

/// What else is in a container of each sort: how many goes at it, how likely each go is to turn
/// something up, and what, with how often against the rest.
fn also(kind: LootTable) -> (u8, f32, &'static [(ItemId, u16)]) {
    match kind {
        LootTable::Civilian => (3, 0.6, &[(Matches, 8), (Soap, 6), (Peaches, 7), (Jerky, 5), (MilkTin, 5), (Lemonade, 7), (Potatoes, 6), (Cigarettes, 5), (DuctTape, 4), (Nails, 5), (LightBulbs, 4), (Rope, 3), (Canvas, 2), (SeedPacket, 5), (ToiletRoll, 2), (HandPhone, 2), (OldCoins, 2), (Screwdriver, 3)]),
        LootTable::Groceries => (3, 0.65, &[(Peaches, 9), (Jerky, 7), (MilkTin, 8), (Lemonade, 10), (Chocolate, 5), (Honey, 3), (Potatoes, 8), (Cabbage, 5), (Beetroot, 5), (Matches, 6), (Soap, 5), (ToiletRoll, 3), (Cigarettes, 6), (CoffeeTin, 1), (OldWhisky, 1), (SeedPacket, 4)]),
        LootTable::Till => (2, 0.4, &[(OldCoins, 10), (Cigarettes, 9), (Lighter, 6), (HandPhone, 4), (PocketWatch, 1), (Locket, 1), (OfficeKey, 1)]),
        LootTable::Desk => (3, 0.55, &[(HandPhone, 8), (HardDrive, 4), (LaptopComputer, 3), (Lighter, 5), (Cigarettes, 6), (OldCoins, 5), (StampAlbum, 2), (Medal, 2), (PocketWatch, 2), (Locket, 3), (FieldDiary, 3), (Multimeter, 2), (OfficeKey, 2), (SchoolKey, 2), (CellKey, 1), (HotelKey, 1), (KeyCase, 1), (GraphicsCard, 1), (CodeBook, 1)]),
        LootTable::Wardrobe => (2, 0.5, &[(Soap, 5), (Locket, 3), (RingBox, 1), (Medal, 3), (SilverCup, 2), (Candlestick, 2), (MusicBox, 2), (StampAlbum, 2), (OldWhisky, 2), (Cigarettes, 4), (FieldDiary, 2), (PaintedSaint, 1), (KeyCase, 1), (Canvas, 2)]),
        LootTable::Suitcase => (3, 0.55, &[(Soap, 6), (Locket, 3), (Chocolate, 5), (HandPhone, 5), (LaptopComputer, 2), (OldCoins, 4), (Lighter, 4), (FieldDiary, 3), (RingBox, 1), (PocketWatch, 2), (HotelKey, 2), (Cigarettes, 5)]),
        LootTable::Tools => (4, 0.65, &[(Nails, 10), (Screws, 10), (Hammer, 5), (Screwdriver, 7), (Spanner, 6), (Pliers, 6), (DuctTape, 7), (HandDrill, 2), (CopperWire, 6), (SparkPlugs, 6), (Multimeter, 4), (PaintTin, 4), (Rope, 4), (CarBattery, 1), (AmmoCase, 1)]),
        LootTable::Industrial => (3, 0.6, &[(CopperWire, 9), (SparkPlugs, 6), (CarBattery, 3), (GasCylinder, 4), (PaintTin, 5), (Rope, 5), (Canvas, 4), (Nails, 7), (Screws, 7), (HandDrill, 2), (Spanner, 4), (Fertiliser, 3), (LightBulbs, 4), (WaterFilter, 2), (GeigerCounter, 1)]),
        LootTable::Medical => (1, 0.35, &[(CourserPen, 1), (OxPen, 1), (ClotPen, 2), (MendPen, 1), (Soap, 6), (WaterFilter, 2), (WardKey, 1), (SampleCase, 1)]),
        LootTable::MedCabinet => (2, 0.45, &[(CourserPen, 1), (OxPen, 1), (ClotPen, 2), (HawkPen, 1), (MendPen, 1), (Soap, 5), (WaterFilter, 3), (WardKey, 2), (SampleCase, 1), (MedCase, 1)]),
        LootTable::Scav => (2, 0.4, &[(Cigarettes, 10), (Lighter, 5), (Matches, 6), (Jerky, 6), (DuctTape, 3), (OldCoins, 4), (HandRadio, 2), (Chocolate, 2), (FieldDiary, 1), (Potatoes, 4)]),
        LootTable::Stash => (3, 0.6, &[(CourserPen, 2), (HawkPen, 1), (FieldGlasses, 2), (TripMine, 3), (Cigarettes, 8), (OldWhisky, 4), (HandRadio, 5), (Rope, 3), (DuctTape, 4), (OldCoins, 5), (CodeBook, 2), (GeigerCounter, 2), (PowerCell, 1), (BarracksKey, 1), (CellKey, 1), (AmmoCase, 1), (KeyCase, 1), (Medal, 2)]),
        LootTable::Military => (2, 0.45, &[(ClotPen, 3), (HawkPen, 1), (FieldGlasses, 3), (TripMine, 3), (HandRadio, 7), (Jerky, 5), (Chocolate, 5), (CodeBook, 2), (FieldDiary, 4), (PowerCell, 2), (GeigerCounter, 2), (GuidanceUnit, 1), (BarracksKey, 2), (AmmoCase, 2), (WeaponCase, 1)]),
        LootTable::Safe => (3, 0.75, &[(GoldBar, 2), (RingBox, 5), (PocketWatch, 5), (Locket, 5), (OldCoins, 6), (HardDrive, 4), (CodeBook, 3), (BrassStag, 2), (StampAlbum, 3), (StrongBox, 1), (KeyCase, 2)]),
        LootTable::Marked => (5, 0.9, &[(MendPen, 5), (HawkPen, 5), (GoldBar, 5), (GraphicsCard, 7), (GuidanceUnit, 5), (SampleCase, 5), (PaintedSaint, 5), (BrassStag, 6), (CodeBook, 7), (PowerCell, 7), (RingBox, 5), (WeaponCase, 3), (StrongBox, 3), (AmmoCase, 4), (MedCase, 4), (KeyCase, 4), (CoffeeTin, 4), (LaptopComputer, 4)]),
        LootTable::Locked => (4, 0.8, &[(LaptopComputer, 6), (HardDrive, 7), (SilverCup, 5), (Candlestick, 4), (PocketWatch, 5), (MusicBox, 4), (OldWhisky, 5), (CoffeeTin, 4), (HandDrill, 4), (HandRadio, 5), (GraphicsCard, 2), (BrassStag, 1), (PaintedSaint, 1), (KeyCase, 2), (MedCase, 1), (AmmoCase, 1), (GoldBar, 1), (RingBox, 3)]),
        LootTable::Fuel => (0, 0.0, &[]),
    }
}

/// How many turn up together.
fn a_few(id: ItemId, rng: &mut impl rand::Rng) -> u16 {
    match id {
        OldCoins => rng.random_range(2..9),
        Cigarettes | Matches | CopperWire | SparkPlugs | LightBulbs | Soap => rng.random_range(1..3),
        Nails | Screws => rng.random_range(1..5),
        Potatoes => rng.random_range(2..6),
        SeedPacket => rng.random_range(1..4),
        _ => 1,
    }
}

/// Everything in a container beyond what `items::roll_loot` says is always in that sort.
/// `land` is which territory it's in, so that keys turn up near the doors they open.
pub fn more(kind: LootTable, land: Option<usize>, rng: &mut impl rand::Rng) -> Vec<Item> {
    let (goes, chance, from) = also(kind);
    let total: u32 = from.iter().map(|f| f.1 as u32).sum();
    let mut out = Vec::new();
    for _ in 0..goes {
        if total == 0 || rng.random::<f32>() >= chance {
            continue;
        }
        let mut at = rng.random_range(0..total);
        for (id, often) in from {
            if at < *often as u32 {
                out.push(Item::new(*id, a_few(*id, rng)));
                break;
            }
            at -= *often as u32;
        }
    }
    // Flat keys are in the things people carried and the drawers they emptied. Marked ones are in
    // the hands of whoever would kill for them.
    let (flat, marked) = match kind {
        LootTable::Desk | LootTable::Wardrobe | LootTable::Suitcase | LootTable::Till => (0.07, 0.0),
        LootTable::Scav | LootTable::Civilian => (0.05, 0.004),
        LootTable::Stash => (0.05, 0.025),
        LootTable::Military => (0.0, 0.02),
        LootTable::Safe => (0.0, 0.08),
        LootTable::Locked => (0.1, 0.1),
        LootTable::Marked => (0.0, 0.12),
        _ => (0.0, 0.0),
    };
    let land = land.unwrap_or_else(|| rng.random_range(0..FLATS.len()));
    // Mostly for next door; now and then for the other end of the map.
    let mut of = |keys: &[ItemId; 12], p: f32| {
        if rng.random::<f32>() < p {
            let l = if rng.random_bool(0.75) { land } else { rng.random_range(0..keys.len()) };
            out.push(Item::new(keys[l % keys.len()], 1));
        }
    };
    of(&FLATS, flat);
    of(&MARKED, marked);
    out
}

/// What eating or drinking one does: energy and hydration.
pub fn feeds(id: ItemId) -> Option<(f32, f32)> {
    Some(match id {
        Chocolate => (30.0, -3.0),
        Peaches => (30.0, 20.0),
        Jerky => (30.0, -6.0),
        Honey => (55.0, 0.0),
        Lemonade => (12.0, 35.0),
        MilkTin => (40.0, 8.0),
        Potatoes => (12.0, 0.0),
        Cabbage => (16.0, 12.0),
        Beetroot => (14.0, 5.0),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn every_good_is_listed_once_and_says_what_it_is() {
        let mut seen = HashSet::new();
        for g in GOODS {
            assert!(seen.insert(g.id), "{:?} is listed twice", g.id);
            assert!(!g.desc.is_empty() && g.lore.len() > 20 && g.value > 0 && g.kg > 0.0, "{:?}", g.id);
            assert_eq!(g.id.def().name, g.name);
            assert_eq!(g.cat == Category::Food, feeds(g.id).is_some(), "{:?}", g.id);
            assert_eq!(g.cat == Category::Case, holds(g.id).is_some(), "{:?}", g.id);
        }
    }

    #[test]
    fn a_case_takes_what_it_is_for_and_keeps_it() {
        let mut keys = Item::new(KeyCase, 1);
        assert!(takes(KeyCase, SafeKey) && takes(KeyCase, MarkedFen) && !takes(KeyCase, Rifle));
        assert!(takes(StrongBox, KeyCase) && !takes(StrongBox, StrongBox) && !takes(WeaponCase, AmmoCase));
        let empty = keys.weight();
        assert!(keys.inside.as_mut().unwrap().insert(Item::new(SafeKey, 1)).is_none());
        assert!(keys.weight() > empty);
        let said = ron::to_string(&keys).unwrap();
        let back: Item = ron::from_str(&said).unwrap();
        assert_eq!(back.inside.unwrap().count(SafeKey), 1);
    }

    #[test]
    fn everything_can_be_found_somewhere() {
        use rand::SeedableRng;
        let mut rng = rand::rngs::StdRng::seed_from_u64(7);
        let mut seen = HashSet::new();
        for t in LootTable::ALL {
            for i in 0..6000 {
                seen.extend(more(t, Some(i % 12), &mut rng).iter().map(|i| i.id));
            }
        }
        let never: Vec<_> = GOODS.iter().map(|g| g.id).filter(|id| !seen.contains(id)).collect();
        assert!(never.is_empty(), "{never:?} never turn up");
    }

    #[test]
    fn a_marked_room_is_worth_the_key() {
        let mut rng = rand::rng();
        let worth = |t, rng: &mut rand::rngs::ThreadRng| (0..400).map(|_| crate::items::roll_loot(t, rng).iter().map(|i| i.id.value() * i.count as u32).sum::<u32>()).sum::<u32>() / 400;
        let (marked, safe) = (worth(LootTable::Marked, &mut rng), worth(LootTable::Safe, &mut rng));
        assert!(marked > safe * 2, "a marked room's chest holds {marked}, a safe {safe}");
    }
}
