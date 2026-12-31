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
    pub cat: Category,
    rarity: Rarity,
    value: u32,
    kg: f32,
    desc: &'static str,
    lore: &'static str,
}

#[allow(clippy::too_many_arguments)]
pub const fn g(id: ItemId, name: &'static str, short: &'static str, size: (u8, u8), stack: u16, cat: Category, rarity: Rarity, value: u32, kg: f32, desc: &'static str, lore: &'static str) -> Good {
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
    // --- for making and mending
    g(Bolts, "Nuts and bolts", "BOLTS", (1, 1), 10, RES, C, 18, 0.3, "A handful, and most of the nuts fit.", "Out of a bridge, by the size of them. Whoever took them out must have had a boat."),
    g(SteelPipe, "Length of pipe", "PIPE", (3, 1), 1, RES, C, 70, 2.6, "Two metres short of a barricade.", "Threaded at one end. It carried gas once, and it still smells like somebody's kitchen."),
    g(Planks, "Bundle of planks", "PLANKS", (3, 1), 1, RES, C, 65, 4.5, "Sawn, dry and straight. You don't see that.", "Pine from the Weald, strapped up for a shed nobody built."),
    g(Glue, "Tube of glue", "GLUE", (1, 1), 3, RES, C, 30, 0.04, "Sticks anything to anything, fingers first.", "The nozzle's blocked. It's always blocked. There's a pin through it from the last person who minded."),
    g(Cement, "Bag of cement", "CEMENT", (2, 2), 1, RES, C, 120, 25.0, "Heavy. Keep it out of the rain.", "From the Cinderbrook works. A wall that has some of this in it is a different conversation."),
    g(Hose, "Coil of hose", "HOSE", (2, 1), 1, RES, C, 75, 0.9, "Ribbed rubber. Water, fuel, air: it's not fussy.", "Off a washing machine or a tank. The people who'd know the difference have all gone west."),
    g(WeldingRods, "Welding rods", "RODS", (2, 1), 3, RES, U, 90, 0.8, "A packet, dry enough to strike.", "They used to throw the damp ones away. Now they're dried in the oven, next to the bread."),
    g(TapeMeasure, "Tape measure", "TAPE 5M", (1, 1), 1, RES, C, 36, 0.3, "Five metres. It snaps back hard.", "There are pencil marks on it at two odd lengths. Somewhere there's a shelf that doesn't fit."),
    g(RatchetSet, "Socket set", "SOCKETS", (2, 1), 1, RES, U, 210, 2.4, "Carry it, and mending at a workbench takes half the metal.", "A red steel case with a shape cut for each. The ten millimetre's gone, as it always has."),
    g(Hacksaw, "Hacksaw", "HACKSAW", (2, 1), 1, RES, C, 55, 0.6, "Slow, loud, and it gets there.", "The blade's new. The handle's got three sets of initials in it."),
    g(PipeWrench, "Pipe wrench", "WRENCH", (3, 1), 1, RES, U, 95, 2.2, "For pipes. And for anyone who comes up behind you.", "Eighteen inches of red iron from a plumber's van. He'd filed the teeth sharp again."),
    g(BoltCutters, "Bolt cutters", "CUTTERS", (3, 1), 1, RES, U, 180, 3.4, "Take the padlock off a gun crate without a sound, till they go blunt.", "Port Merrow dockers called them the skeleton key. There's a nick in the jaw for every ship."),
    g(SolderingIron, "Soldering iron", "SOLDER", (1, 1), 1, RES, U, 110, 0.3, "With enough solder left for a few joints.", "The bench it came from had a photograph taped over it, and a cup of tea with a skin on it."),
    g(Whetstone, "Whetstone", "STONE", (1, 1), 1, RES, C, 42, 0.7, "Coarse on one side, fine on the other.", "It's worn into a dip, the way a step is."),
    g(FileSet, "Roll of files", "FILES", (1, 2), 1, RES, C, 68, 0.8, "Carry it, and mending at a workbench takes half the metal.", "Kept oiled, in canvas, by somebody who lent them to no one."),
    g(Twine, "Ball of twine", "TWINE", (1, 1), 3, RES, C, 20, 0.2, "Garden string. It holds up half the country's beans.", "Greyfield mills made this by the mile. It smells of hay."),
    g(GunOil, "Gun oil", "GUN OIL", (1, 1), 2, RES, C, 58, 0.15, "Right-click to oil the gun in your hands: 8% better, wherever you are.", "Aldous pattern, for issue. Every soldier's pockets smelt of it, and every kitchen drawer in the Marches."),
    g(CleaningKit, "Gun cleaning kit", "CLEANING", (1, 1), 1, RES, U, 140, 0.35, "Right-click to clean the gun in your hands: 30% better, wherever you are.", "There's a card in it with the order to do things in. The last line says: check it isn't loaded. Now check again."),
    // --- things that filter, and things that burn
    g(AirFilter, "Air filter", "AIR FILT", (2, 2), 1, RES, U, 160, 1.1, "Off a lorry. A house could breathe through it.", "Pleated paper in orange rubber. Before the war you changed them every spring."),
    g(FilterCartridge, "Gas mask filter", "CARTRIDGE", (1, 1), 2, RES, U, 190, 0.25, "Sealed. The date's not worth reading.", "Forty hours, it says. The people who wrote that hadn't been asked to test it."),
    g(MotorOil, "Motor oil", "OIL", (1, 2), 1, RES, C, 85, 1.8, "Engines like it. Generators like it more.", "Two litres, mostly. There's a thumbprint on the label as clear as the day it was made."),
    g(LampOil, "Lamp oil", "PARAFFIN", (1, 2), 1, RES, C, 60, 1.6, "Paraffin, for lamps and for slow fires.", "Fen people light their boats with it. They say it keeps off the damp, and other things."),
    g(Gunpowder, "Tub of powder", "POWDER", (1, 1), 2, RES, U, 170, 0.5, "Keep it dry. Keep it away from the lamp.", "Reloader's powder, from under somebody's bench. The scales were there as well, and the ashtray."),
    // --- wires, and what's on the ends of them
    g(PowerCord, "Power lead", "LEAD", (1, 1), 2, ELE, C, 32, 0.3, "Two metres, with a plug on the end.", "Every house has a drawer of these, and nobody's ever known what they go to."),
    g(Relay, "Relay", "RELAY", (1, 1), 3, ELE, C, 48, 0.08, "Clicks when it's happy.", "Out of a lift, or a set of traffic lights. You can hold it to your ear and shake it and hear that it's sound."),
    g(Capacitors, "Capacitors", "CAPS", (1, 1), 5, ELE, C, 40, 0.05, "Three, and they may still be holding a grudge.", "Hold them by the sides. There's a man in Varnholt with one eyebrow who'll tell you why."),
    g(Fuses, "Box of fuses", "FUSES", (1, 1), 5, ELE, C, 26, 0.03, "Glass, and none of them blown.", "There's always one missing from the box, and it's always the one you want."),
    g(SolarPanel, "Solar panel", "SOLAR", (2, 2), 1, ELE, R, 620, 3.6, "Quiet power. Worth more than a noisy engine.", "Unscrewed from a roof by somebody who took the time to label the wires."),
    g(ElectricMotor, "Electric motor", "MOTOR", (2, 1), 1, ELE, U, 290, 5.5, "It turns freely. It could turn something else.", "Cinderbrook built, for a conveyor. A plate on the side gives the horsepower and the name of a foreman."),
    g(PowerSupply, "Power supply", "PSU", (2, 2), 1, ELE, U, 210, 1.6, "Full of good parts, and heavy, which is a good sign.", "The Lines strip these for the copper alone. The rest they won't talk about."),
    g(Processor, "Processor", "CPU", (1, 1), 1, ELE, R, 540, 0.03, "Small, square and worth a week's food.", "Varnholt made. They stopped making them the day the sirens went, half way along a tray."),
    g(MemorySticks, "Memory sticks", "MEMORY", (1, 1), 2, ELE, U, 150, 0.04, "A matched pair.", "They forgot everything the moment they lost power. Lucky things."),
    g(CoolingFan, "Cooling fan", "FAN", (1, 1), 2, ELE, C, 52, 0.15, "Spin it with a finger and it keeps going.", "One's a fan. Six of them on a car battery is a whole flat you can sleep in, in August."),
    g(FlashDrive, "USB stick", "USB", (1, 1), 1, ELE, U, 260, 0.02, "The label says not to open it.", "Whoever wrote DO NOT OPEN on it knew a lot about people, or nothing at all."),
    g(OldCamera, "Film camera", "CAMERA", (1, 1), 1, ELE, U, 240, 0.6, "There's still a film in it.", "Eleven shots taken. The counter's stuck there, and nobody you've met can develop it."),
    g(HandheldGame, "Pocket game", "GAME", (1, 1), 1, ELE, U, 180, 0.25, "It beeps. The batteries know no shame.", "The high score's somebody called BEA. You could beat it. You don't."),
    g(RadioValves, "Radio valves", "VALVES", (1, 1), 2, ELE, U, 130, 0.08, "Two, unbroken. They glow like embers.", "Old sets run on them, and old sets are what's still talking."),
    g(SignalCable, "Signal cable", "SIGNAL", (2, 1), 1, ELE, U, 320, 2.0, "Garrison issue. Doesn't mind being driven over.", "Laid by hand, at night, from a hole to another hole. Somebody then wound it all back up again."),
    g(SatPhone, "Satellite phone", "SATPHONE", (1, 2), 1, ELE, R, 880, 0.5, "SEARCHING, it says. It's been saying it for years.", "One of the satellites must still be up there, because sometimes it stops searching, for about a second."),
    g(ThermalCore, "Thermal sight core", "THERMAL", (1, 1), 1, ELE, R, 1350, 0.4, "It sees who's warm. It needs the rest of the sight.", "Grown in a clean room by people in paper suits. There were nine left in the country, and here's one."),
    // --- from hospitals and laboratories
    g(Syringes, "Syringes", "SYRINGES", (1, 1), 5, RES, C, 36, 0.03, "Sterile, if you believe the wrapper.", "Queenswell sharpen theirs and use them again. They boil them first. They're nearly sure they do."),
    g(SurgicalSpirit, "Surgical spirit", "SPIRIT", (1, 1), 1, RES, C, 55, 0.4, "Cleans wounds, and says so to the whole street.", "There's a skull on the label, for those who'd been thinking of the other use."),
    g(Peroxide, "Peroxide", "PEROXIDE", (1, 1), 1, RES, C, 48, 0.4, "It fizzes. That means it's working.", "A brown bottle, because the light spoils it. A good many people went through this war with yellow hair."),
    g(TestTubes, "Rack of test tubes", "TUBES", (1, 1), 1, RES, U, 140, 0.3, "Five, corked, and all different colours.", "Somebody labelled them in a code of their own, and then went somewhere with the code."),
    g(Antibiotics, "Antibiotics", "PILLS", (1, 1), 1, VAL, R, 430, 0.05, "A full course. People have been shot for half.", "Finish them, it says, underlined. There are three gone from the top."),
    g(SalineBottle, "Bottle of saline", "SALINE", (1, 1), 2, RES, C, 52, 0.55, "Salt and water, in the right amounts.", "It looks like nothing at all, and there's a queue for it."),
    g(Reagent, "Reagent bottle", "REAGENT", (1, 1), 1, RES, U, 230, 0.5, "Brown glass, glass stopper, orange diamond.", "Number seven. There were twelve on the shelf, and the shelf had started to go through."),
    g(Microscope, "Microscope", "MICRO", (2, 2), 1, VAL, R, 690, 3.2, "Brass, and older than whoever last used it.", "There's a slide still under it. If you look, something in there is still looking back."),
    g(Stethoscope, "Stethoscope", "STETH", (1, 1), 1, VAL, U, 150, 0.2, "For hearts. Good for safes too, they say.", "A name's scratched on the disc, with DR in front of it, and MUM after it in a child's hand."),
    g(Thermometer, "Thermometer", "THERMO", (1, 1), 1, RES, C, 38, 0.03, "It still goes up. Mind that it comes down.", "In a green case with a clip. Shake it hard, the way nurses do."),
    g(RubberGloves, "Box of gloves", "GLOVES", (1, 1), 1, RES, C, 44, 0.3, "A hundred, less however many it was.", "Blue ones. You'll find single ones all over Queenswell, inside out, as if the hands had just gone."),
    g(Defibrillator, "Defibrillator", "DEFIB", (2, 2), 1, ELE, R, 760, 3.1, "It talks you through it, very calmly.", "It hung on the wall of a railway station with a sign saying anybody could. Somebody had."),
    g(XrayPlates, "X-ray plates", "X-RAYS", (2, 1), 1, VAL, C, 75, 0.3, "Somebody's ribs. All of them, you're glad to see.", "People keep them. Held up against a window, they're the only photographs some families have."),
    // --- out of people's houses
    g(Towel, "Towels", "TOWELS", (1, 1), 2, RES, C, 24, 0.5, "Clean, folded, and somebody meant to come back.", "Red with a cream stripe. HOTEL is stitched in one corner, so they'd already been stolen once."),
    g(Bleach, "Bleach", "BLEACH", (1, 2), 1, RES, C, 46, 1.6, "A drop in the barrel, not a drop more.", "Clean floors, clean water, clean hands. It isn't often you get all three out of one bottle."),
    g(WashingPowder, "Washing powder", "POWDER", (1, 2), 1, RES, C, 50, 1.2, "Whiter than it was, it says. It doesn't say than what.", "It's the smell. You open the box and it's a Sunday evening, before school."),
    g(Toothpaste, "Toothpaste", "PASTE", (1, 1), 2, RES, C, 28, 0.1, "Mint. You'd forgotten mint.", "Squeezed from the middle. That'll have been an argument."),
    g(Razor, "Safety razor", "RAZOR", (1, 1), 1, RES, C, 40, 0.1, "And a packet of blades.", "Kept dry, kept sharp. There are men who'll walk into a gunfight, but not unshaven."),
    g(Scissors, "Scissors", "SCISSORS", (1, 1), 1, RES, C, 34, 0.15, "Kitchen ones. Good steel.", "DRESSMAKING ONLY, says a bit of tape on the handle. You can feel her watching."),
    g(AlarmClock, "Alarm clock", "ALARM", (1, 1), 1, ELE, C, 58, 0.3, "Two bells, and it means it.", "Set for ten to six. It must have rung, that first morning, in an empty room, until it ran down."),
    g(Teapot, "Teapot", "TEAPOT", (1, 1), 1, VAL, C, 60, 0.8, "Brown, and not one chip.", "There's no making tea in anything else. People have tried."),
    g(WritingPaper, "Writing paper", "PAPER", (1, 1), 2, RES, C, 22, 0.9, "Clean on both sides.", "The post hasn't gone for years. It hasn't stopped anybody writing."),
    g(Paperback, "Paperback", "BOOK", (1, 1), 2, VAL, C, 30, 0.2, "A thriller. The last page is there, you checked.", "A Long Way Off. Everybody in Redmarch has read it, because there were ten thousand of them in one warehouse."),
    g(Sugar, "Bag of sugar", "SUGAR", (1, 1), 2, RES, C, 45, 1.0, "White gold. The ants haven't found it.", "A kilo, in blue paper. There've been weddings put off for the want of one of these."),
    g(TeaTin, "Tin of tea", "TEA", (1, 1), 1, VAL, U, 160, 0.35, "Black leaf. Good for forty pots, or eighty.", "It came by sea, once, and by rail, and by a boy on a bicycle. Now it comes by you."),
    g(Salt, "Drum of salt", "SALT", (1, 1), 2, RES, C, 38, 0.75, "What meat's made of, by the winter.", "Boiled out of the sea at Port Merrow. They've gone back to doing it by hand."),
    // --- things worth having
    g(ChinaCat, "China cat", "CAT", (1, 1), 1, VAL, U, 320, 0.3, "It's seen everything, and it isn't saying.", "There was one on every mantelpiece, from a fair, for luck. It's hard to say how it's done."),
    g(PlayingCards, "Playing cards", "CARDS", (1, 1), 1, VAL, C, 46, 0.1, "Fifty-two, if nobody's cheated.", "The queen of hearts has a corner bent. Everybody who played with this pack knew that but one."),
    g(ChessSet, "Chess set", "CHESS", (2, 2), 1, VAL, U, 270, 1.6, "A bishop's been replaced by a cork.", "It folded up with a game still going. Black's in trouble. There's a note of whose move it was."),
    g(VinylRecord, "Record", "RECORD", (2, 2), 1, VAL, U, 130, 0.2, "Slow Dances. Scratched, but only on side two.", "The Redmarch Radio Band, live from the Queenswell pump rooms. You can hear people laughing between the songs."),
    g(SilverSpoons, "Silver spoons", "SPOONS", (1, 1), 1, VAL, U, 340, 0.4, "A set, less one.", "Christening spoons, in a box lined with red. The one that's missing will have been buried with somebody."),
    g(PearlNecklace, "Pearls", "PEARLS", (1, 1), 1, VAL, R, 640, 0.06, "Real. They're cold, and then they're warm.", "Rub one on your teeth: if it's gritty it's a pearl. That's a thing somebody's grandmother taught you."),
    g(Brooch, "Ruby brooch", "BROOCH", (1, 1), 1, VAL, R, 580, 0.03, "The pin's bent, as though it had been snatched.", "Red glass, most people think, until they hold it to the light."),
    g(Scent, "Bottle of scent", "SCENT", (1, 1), 1, VAL, U, 190, 0.15, "Roses. One press, on the wrist.", "Half full. You can tell a lot about a person by whether they saved it or used it."),
    g(EnamelEgg, "Enamelled egg", "EGG", (1, 1), 1, VAL, R, 1650, 0.4, "Blue enamel, gold wire. It opens, and it's empty.", "One of a set made for the old palace. Whatever was in it was the size of a thumbnail, and somebody has it."),
    g(OilPainting, "Oil painting", "PAINTING", (3, 2), 1, VAL, R, 1200, 3.8, "A stag, a river, some weather.", "It hung in the council chamber over the man who lost the war. He'd have been looking the other way."),
    g(PhotoAlbum, "Photograph album", "ALBUM", (1, 1), 1, VAL, C, 65, 0.6, "Nobody you know. You look anyway.", "It stops half way through a holiday. There are the little corners stuck in, all ready, for the rest."),
    g(BrassCompass, "Brass compass", "COMPASS", (1, 1), 1, VAL, U, 220, 0.15, "It points north, and a bit towards Cinderbrook.", "Engraved inside the lid: SO YOU CAN COME BACK."),
    g(TinGlobe, "Tin globe", "GLOBE", (1, 1), 1, VAL, C, 70, 0.5, "All the countries, as they were.", "Give it a spin and put your finger down. Everybody in the class did, and said they'd go there."),
    g(PrayerBook, "Prayer book", "PRAYERS", (1, 1), 1, VAL, U, 145, 0.35, "Black leather, gold edges, brass clasps.", "The ribbon's at the page for travellers. It's been at that page so long that it's left its mark."),
    g(Censer, "Brass censer", "CENSER", (1, 1), 1, VAL, U, 280, 0.9, "Swing it and it still smells of Sunday.", "From one of the Vale churches. The Chapter burn pine in theirs now, and say it's the same."),
    // --- for people who sit in offices with the blinds down
    g(SurveyMap, "Survey map", "MAP", (1, 1), 1, VAL, U, 210, 0.1, "Somebody put a red cross on it. Follow it, and see what they buried.", "Two and a half inches to the mile. Whoever marked it pressed so hard that the pencil went through."),
    g(SealedOrders, "Sealed orders", "ORDERS", (1, 1), 1, VAL, R, 620, 0.05, "MOST SECRET. The wax hasn't been broken.", "It's addressed to an officer, by name, and to be opened on a day that came and went. You're the first to touch it since."),
    g(Microfilm, "Roll of microfilm", "FILM", (1, 1), 1, VAL, R, 840, 0.05, "Four hundred pages, on something you could swallow.", "People did swallow them. This one's clean, so far as you can tell."),
    g(RubberStamp, "Rubber stamp", "STAMP", (1, 1), 1, VAL, C, 52, 0.15, "APPROVED, backwards.", "With this, and a straight face, you could have gone anywhere in the country."),
    // --- to eat and drink
    g(Sardines, "Tin of sardines", "SARDINES", (1, 1), 3, FOOD, C, 26, 0.15, "+22 energy, -4 hydration.", "From Port Merrow, in oil. The key's still on the bottom, which is luckier than you know."),
    g(TomatoSoup, "Tomato soup", "SOUP", (1, 1), 2, FOOD, C, 30, 0.4, "+24 energy, +18 hydration.", "Better hot. Better with bread, and somebody to say so to."),
    g(OatBar, "Oat bar", "OATS", (1, 1), 4, FOOD, C, 20, 0.06, "+18 energy, -3 hydration.", "Greyfield oats and honey. It'll have your fillings out."),
    g(AppleJuice, "Apple juice", "JUICE", (1, 1), 2, FOOD, C, 24, 0.3, "+10 energy, +30 hydration.", "With the straw. You're not too old for the straw."),
    g(BrownAle, "Brown ale", "ALE", (1, 2), 1, FOOD, C, 36, 0.7, "+15 energy, +20 hydration.", "Brewed at the sign of the Stag. It's not what it was, and it never was."),
    g(Gherkins, "Jar of gherkins", "GHERKINS", (1, 1), 1, FOOD, C, 32, 0.6, "+16 energy, +14 hydration.", "You drink the vinegar as well. Everybody says they don't."),
    g(RationPack, "Ration pack", "RATIONS", (2, 1), 1, FOOD, U, 95, 0.8, "+75 energy, -8 hydration.", "Stew, biscuits, jam, and a sweet that's been in there since the last war. One man, one day."),
    g(EnergyDrink, "Pick-me-up", "WAKE UP", (1, 1), 2, FOOD, U, 42, 0.35, "+26 energy, +20 hydration.", "Tastes of pear drops and copper. Night shifts at the Varnholt plant ran on nothing else."),
    // --- and the rest
    g(FishingReel, "Fishing reel", "REEL", (1, 1), 1, VAL, C, 85, 0.4, "It clicks like a cricket.", "There's line on it still, and a hook with a feather the colour of the river in June."),
    g(MessTin, "Mess tin", "MESS TIN", (1, 1), 1, RES, C, 34, 0.4, "Plate, pan, cup and pillow.", "A number's punched in the lid, and seven notches down the side. Seven of what, it doesn't say."),
    g(BootPolish, "Boot polish", "POLISH", (1, 1), 2, RES, C, 26, 0.1, "Black. For boots, belts and faces.", "You could tell which soldiers would come back, the sergeants said, by their toecaps. They were wrong."),
    g(RailwayLamp, "Railway lamp", "LAMP", (1, 2), 1, VAL, U, 195, 1.7, "Red glass. It means stop.", "A guard's lamp. The Lines hang them in windows now, and it means the opposite."),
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
    g(MedCase, "Doctor's bag", "MEDS", (2, 2), 1, CASE, U, 1000, 1.1, "6x6. Anything medical, and what doctors use.", "Black leather, brass clasp, initials. It's been to a lot of front doors at three in the morning."),
    g(WeaponCase, "Weapon case", "GUNS", (5, 2), 1, CASE, R, 2600, 3.8, "8x6. Guns, their parts and their magazines.", "Hard shell, foam lined, four catches. Made for flying with; it's come down in the world."),
    g(StrongBox, "Strongbox", "BOX", (2, 2), 1, CASE, R, 3200, 2.6, "6x6. Valuables, electronics, keys and money.", "A cash box from a bank's back room, thick as your thumb, with a felt lining and somebody's blood on the handle."),
];

pub fn find(id: ItemId) -> &'static Good {
    GOODS.iter().chain(crate::kit::all()).chain(crate::finds::FINDS).chain(crate::makings::MAKINGS).find(|g| g.id == id).unwrap_or(&GOODS[0])
}

/// Whether it's one of these at all, or something `items.rs` knows by itself.
pub fn knows(id: ItemId) -> bool {
    GOODS.iter().chain(crate::kit::all()).chain(crate::finds::FINDS).chain(crate::makings::MAKINGS).any(|g| g.id == id)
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
        _ => return crate::makings::holds(case),
    })
}

/// Whether `it` belongs in a `case`. The small ones go in a strongbox; no other case goes in another.
pub fn takes(case: ItemId, it: ItemId) -> bool {
    let cat = it.def().cat;
    match case {
        KeyCase => cat == Category::Key,
        AmmoCase => matches!(cat, Category::Ammo | Category::Magazine),
        MedCase => cat == Category::Medical || clinical(it),
        WeaponCase => matches!(cat, Category::Weapon | Category::Part | Category::Magazine),
        StrongBox => matches!(cat, Category::Valuable | Category::Electronics | Category::Key) || matches!(it, KeyCase | MoneyTin | DocCase | TagCase),
        // Off your back they still hold things, but no pack goes in a pack, nor anything worn in a vest.
        _ if crate::makings::holds(case).is_some() => crate::makings::takes(case, it),
        _ if case.grid().is_some() => cat != Category::Backpack && (!matches!(cat, Category::Rig | Category::Armour) || case.def().cat == Category::Backpack),
        _ => false,
    }
}

/// Out of a hospital, if not something you'd use on yourself.
fn clinical(id: ItemId) -> bool {
    matches!(id, BloodPlasma | WaterTablets | Vitamins | Ophthalmoscope | VeinFinder | Syringes | SurgicalSpirit | Peroxide | TestTubes | Antibiotics | SalineBottle | Reagent | Stethoscope | Thermometer | RubberGloves | SampleCase)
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
        LootTable::Civilian => (3, 0.6, &[(Matches, 8), (Soap, 6), (Peaches, 7), (Jerky, 5), (MilkTin, 5), (Lemonade, 7), (Potatoes, 6), (Cigarettes, 5), (DuctTape, 4), (Nails, 5), (LightBulbs, 4), (Rope, 3), (Canvas, 2), (SeedPacket, 5), (ToiletRoll, 2), (HandPhone, 2), (OldCoins, 2), (Screwdriver, 3), (Sardines, 4), (TomatoSoup, 4), (Twine, 4), (Towel, 3), (Paperback, 3), (PlayingCards, 2), (PowerCord, 3), (WashingPowder, 2), (Bleach, 2), (Glue, 2), (Scissors, 2), (AlarmClock, 2), (FishingReel, 1), (HandheldGame, 1), (PhotoAlbum, 1)]),
        LootTable::Groceries => (3, 0.68, &[(Peaches, 9), (Jerky, 7), (MilkTin, 8), (Lemonade, 10), (Chocolate, 5), (Honey, 3), (Potatoes, 8), (Cabbage, 5), (Beetroot, 5), (Matches, 6), (Soap, 5), (ToiletRoll, 3), (Cigarettes, 6), (CoffeeTin, 1), (OldWhisky, 1), (SeedPacket, 4), (Sardines, 9), (TomatoSoup, 9), (OatBar, 7), (AppleJuice, 7), (Gherkins, 6), (BrownAle, 5), (EnergyDrink, 2), (Sugar, 4), (Salt, 4), (TeaTin, 2), (WashingPowder, 3), (Bleach, 3), (Toothpaste, 4), (Twine, 2)]),
        LootTable::Till => (2, 0.4, &[(OldCoins, 10), (Cigarettes, 9), (Lighter, 6), (HandPhone, 4), (PocketWatch, 1), (Locket, 1), (OfficeKey, 1), (RubberStamp, 2), (FlashDrive, 1), (PlayingCards, 2)]),
        LootTable::Desk => (3, 0.58, &[(HandPhone, 8), (HardDrive, 4), (LaptopComputer, 3), (Lighter, 5), (Cigarettes, 6), (OldCoins, 5), (StampAlbum, 2), (Medal, 2), (PocketWatch, 2), (Locket, 3), (FieldDiary, 3), (Multimeter, 2), (OfficeKey, 2), (SchoolKey, 2), (CellKey, 1), (HotelKey, 1), (KeyCase, 1), (GraphicsCard, 1), (CodeBook, 1), (FlashDrive, 4), (WritingPaper, 5), (Scissors, 4), (Glue, 3), (OldCamera, 2), (HandheldGame, 2), (PhotoAlbum, 4), (PowerCord, 4), (MemorySticks, 1), (SurveyMap, 1), (BrassCompass, 1)]),
        LootTable::Wardrobe => (2, 0.55, &[(Soap, 5), (Locket, 3), (RingBox, 1), (Medal, 3), (SilverCup, 2), (Candlestick, 2), (MusicBox, 2), (StampAlbum, 2), (OldWhisky, 2), (Cigarettes, 4), (FieldDiary, 2), (PaintedSaint, 1), (KeyCase, 1), (Canvas, 2), (Towel, 6), (BootPolish, 4), (PhotoAlbum, 3), (Scent, 2), (SilverSpoons, 2), (PearlNecklace, 1), (Brooch, 1), (ChinaCat, 2), (ChessSet, 2), (VinylRecord, 3), (Teapot, 3), (OldCamera, 1)]),
        LootTable::Suitcase => (3, 0.58, &[(Soap, 6), (Locket, 3), (Chocolate, 5), (HandPhone, 5), (LaptopComputer, 2), (OldCoins, 4), (Lighter, 4), (FieldDiary, 3), (RingBox, 1), (PocketWatch, 2), (HotelKey, 2), (Cigarettes, 5), (Toothpaste, 5), (Razor, 4), (Towel, 4), (Paperback, 5), (PhotoAlbum, 4), (OldCamera, 2), (Scent, 2), (OatBar, 4), (Antibiotics, 1), (PearlNecklace, 1), (SurveyMap, 1), (HandheldGame, 2)]),
        LootTable::Tools => (4, 0.68, &[(Nails, 10), (Screws, 10), (Hammer, 5), (Screwdriver, 7), (Spanner, 6), (Pliers, 6), (DuctTape, 7), (HandDrill, 2), (CopperWire, 6), (SparkPlugs, 6), (Multimeter, 4), (PaintTin, 4), (Rope, 4), (CarBattery, 1), (AmmoCase, 1), (Bolts, 10), (TapeMeasure, 6), (RatchetSet, 3), (Hacksaw, 5), (PipeWrench, 2), (SolderingIron, 3), (FileSet, 4), (Whetstone, 3), (WeldingRods, 3), (Glue, 4), (Fuses, 5), (Twine, 3), (BoltCutters, 1)]),
        LootTable::Industrial => (4, 0.6, &[(CopperWire, 9), (SparkPlugs, 6), (CarBattery, 3), (GasCylinder, 4), (PaintTin, 5), (Rope, 5), (Canvas, 4), (Nails, 7), (Screws, 7), (HandDrill, 2), (Spanner, 4), (Fertiliser, 3), (LightBulbs, 4), (WaterFilter, 2), (GeigerCounter, 1), (Bolts, 9), (SteelPipe, 5), (Planks, 5), (Cement, 3), (Hose, 5), (WeldingRods, 5), (MotorOil, 7), (LampOil, 3), (AirFilter, 3), (ElectricMotor, 2), (Relay, 4), (Capacitors, 3), (Fuses, 4), (PipeWrench, 2), (FilterCartridge, 1), (SolarPanel, 1)]),
        LootTable::Medical => (2, 0.45, &[(CourserPen, 1), (OxPen, 1), (ClotPen, 2), (MendPen, 1), (Soap, 6), (WaterFilter, 2), (WardKey, 1), (SampleCase, 1), (Syringes, 9), (SurgicalSpirit, 8), (Peroxide, 8), (RubberGloves, 8), (Thermometer, 6), (SalineBottle, 7), (Antibiotics, 2), (Toothpaste, 4)]),
        LootTable::MedCabinet => (3, 0.52, &[(CourserPen, 1), (OxPen, 1), (ClotPen, 2), (HawkPen, 1), (MendPen, 1), (Soap, 4), (WaterFilter, 2), (WardKey, 2), (SampleCase, 1), (MedCase, 1), (Syringes, 9), (SurgicalSpirit, 7), (Peroxide, 6), (SalineBottle, 9), (Antibiotics, 4), (RubberGloves, 6), (Thermometer, 4), (Stethoscope, 3), (XrayPlates, 2), (Reagent, 1)]),
        LootTable::Scav => (2, 0.42, &[(Cigarettes, 10), (Lighter, 5), (Matches, 6), (Jerky, 6), (DuctTape, 3), (OldCoins, 4), (HandRadio, 2), (Chocolate, 2), (FieldDiary, 1), (Potatoes, 4), (Sardines, 4), (BrownAle, 2), (PlayingCards, 3), (Whetstone, 1), (Gunpowder, 1), (OatBar, 2)]),
        LootTable::Stash => (3, 0.62, &[(CourserPen, 2), (HawkPen, 1), (FieldGlasses, 2), (TripMine, 3), (Cigarettes, 8), (OldWhisky, 4), (HandRadio, 5), (RadioValves, 2), (Rope, 3), (DuctTape, 4), (OldCoins, 5), (CodeBook, 2), (GeigerCounter, 2), (PowerCell, 1), (BarracksKey, 1), (CellKey, 1), (AmmoCase, 1), (KeyCase, 1), (Medal, 2), (Gunpowder, 5), (GunOil, 4), (CleaningKit, 3), (SurveyMap, 3), (BoltCutters, 2), (BrassCompass, 2), (Antibiotics, 2), (SilverSpoons, 1), (Microfilm, 1), (RationPack, 3), (FlashDrive, 2)]),
        LootTable::Military => (3, 0.45, &[(ClotPen, 3), (HawkPen, 1), (FieldGlasses, 3), (TripMine, 3), (HandRadio, 7), (Jerky, 3), (Chocolate, 3), (CodeBook, 2), (FieldDiary, 3), (PowerCell, 2), (GeigerCounter, 2), (GuidanceUnit, 1), (BarracksKey, 2), (AmmoCase, 2), (WeaponCase, 1), (RationPack, 9), (GunOil, 7), (CleaningKit, 6), (Gunpowder, 5), (FilterCartridge, 5), (SignalCable, 3), (SealedOrders, 2), (SatPhone, 1), (ThermalCore, 1), (SurveyMap, 3), (BrassCompass, 2), (MessTin, 4)]),
        LootTable::Safe => (3, 0.75, &[(GoldBar, 2), (RingBox, 5), (PocketWatch, 5), (Locket, 5), (OldCoins, 6), (HardDrive, 4), (CodeBook, 3), (BrassStag, 2), (StampAlbum, 3), (StrongBox, 1), (KeyCase, 2), (PearlNecklace, 4), (Brooch, 4), (EnamelEgg, 1), (FlashDrive, 4), (SealedOrders, 3), (Microfilm, 2), (SilverSpoons, 3), (Antibiotics, 2)]),
        LootTable::Marked => (5, 0.92, &[(MendPen, 5), (HawkPen, 5), (GoldBar, 5), (GraphicsCard, 7), (GuidanceUnit, 5), (SampleCase, 5), (PaintedSaint, 5), (BrassStag, 6), (CodeBook, 7), (PowerCell, 7), (RingBox, 5), (WeaponCase, 3), (StrongBox, 3), (AmmoCase, 4), (MedCase, 4), (KeyCase, 4), (CoffeeTin, 4), (LaptopComputer, 4), (ThermalCore, 6), (EnamelEgg, 5), (SatPhone, 6), (OilPainting, 4), (Microfilm, 6), (SealedOrders, 6), (Processor, 5), (Defibrillator, 3)]),
        LootTable::Locked => (4, 0.82, &[(LaptopComputer, 6), (HardDrive, 7), (SilverCup, 5), (Candlestick, 4), (PocketWatch, 5), (MusicBox, 4), (OldWhisky, 5), (CoffeeTin, 4), (HandDrill, 4), (HandRadio, 5), (GraphicsCard, 2), (BrassStag, 1), (PaintedSaint, 1), (KeyCase, 2), (MedCase, 1), (AmmoCase, 1), (GoldBar, 1), (RingBox, 3), (SolarPanel, 2), (OilPainting, 2), (Processor, 2), (Microscope, 1), (PearlNecklace, 2), (SilverSpoons, 3), (ChinaCat, 3), (ChessSet, 3), (Antibiotics, 2), (OldCamera, 3), (Scent, 2), (TeaTin, 3), (RationPack, 3)]),
        LootTable::Fuel => (0, 0.0, &[]),
        LootTable::Kitchen => (4, 0.62, &[(Sardines, 9), (TomatoSoup, 9), (Peaches, 6), (MilkTin, 6), (Sugar, 6), (Salt, 7), (TeaTin, 3), (CoffeeTin, 1), (Honey, 3), (Gherkins, 5), (OatBar, 4), (Potatoes, 5), (Matches, 7), (Soap, 5), (Bleach, 6), (WashingPowder, 6), (Scissors, 4), (Teapot, 4), (SilverSpoons, 1), (Towel, 4), (LightBulbs, 3), (Twine, 3), (Glue, 2), (DuctTape, 2), (WaterFilter, 1)]),
        LootTable::Fridge => (3, 0.55, &[(Lemonade, 9), (AppleJuice, 9), (BrownAle, 8), (Gherkins, 7), (EnergyDrink, 5), (Chocolate, 5), (MilkTin, 5), (Cabbage, 5), (Beetroot, 4), (Honey, 1), (Peaches, 3), (Antibiotics, 1)]),
        LootTable::Bedroom => (3, 0.55, &[(Locket, 4), (Scent, 5), (Brooch, 1), (PearlNecklace, 1), (RingBox, 1), (PhotoAlbum, 6), (Paperback, 6), (AlarmClock, 5), (Soap, 3), (Towel, 5), (Medal, 3), (OldCoins, 4), (HandPhone, 4), (Razor, 4), (Toothpaste, 3), (FieldDiary, 2), (OldCamera, 2), (HandheldGame, 3), (Cigarettes, 4), (MusicBox, 1), (PrayerBook, 2), (Antibiotics, 1), (PlayingCards, 3), (PocketWatch, 2)]),
        LootTable::Bookcase => (3, 0.55, &[(Paperback, 14), (WritingPaper, 6), (PhotoAlbum, 5), (StampAlbum, 3), (PrayerBook, 3), (SurveyMap, 3), (FieldDiary, 3), (ChessSet, 2), (TinGlobe, 2), (PlayingCards, 4), (ChinaCat, 2), (VinylRecord, 4), (CodeBook, 1), (OldCoins, 2), (BrassCompass, 1), (FlashDrive, 1)]),
        LootTable::Office => (3, 0.6, &[(WritingPaper, 9), (RubberStamp, 7), (FlashDrive, 5), (HardDrive, 5), (HandPhone, 5), (LaptopComputer, 2), (PowerCord, 6), (Scissors, 4), (Glue, 4), (OfficeKey, 3), (CellKey, 1), (SurveyMap, 3), (SealedOrders, 1), (Microfilm, 1), (CodeBook, 1), (Cigarettes, 5), (Lighter, 3), (MemorySticks, 2), (CoolingFan, 2), (PowerSupply, 1), (Processor, 1), (KeyCase, 1), (OldWhisky, 1), (OatBar, 3)]),
        LootTable::Computer => (2, 0.62, &[(MemorySticks, 9), (HardDrive, 9), (CoolingFan, 9), (PowerSupply, 6), (PowerCord, 7), (Capacitors, 6), (Processor, 3), (GraphicsCard, 1), (FlashDrive, 4), (SignalCable, 3)]),
        LootTable::Gaming => (3, 0.72, &[(GraphicsCard, 5), (Processor, 5), (MemorySticks, 8), (CoolingFan, 9), (PowerSupply, 7), (HardDrive, 6), (PowerCord, 4), (EnergyDrink, 5), (HandheldGame, 3), (FlashDrive, 2)]),
        LootTable::Servers => (5, 0.72, &[(HardDrive, 10), (MemorySticks, 9), (PowerSupply, 7), (CoolingFan, 7), (Processor, 4), (SignalCable, 7), (Fuses, 5), (FlashDrive, 4), (PowerCell, 1), (CodeBook, 1), (GraphicsCard, 1)]),
        LootTable::Classroom => (3, 0.55, &[(WritingPaper, 10), (Glue, 7), (Scissors, 7), (Paperback, 6), (TinGlobe, 3), (SchoolKey, 4), (OatBar, 5), (AppleJuice, 5), (HandheldGame, 4), (PlayingCards, 3), (Chocolate, 3), (HandPhone, 4), (Thermometer, 2), (TestTubes, 2), (Cigarettes, 3), (Whetstone, 1), (BrassCompass, 1)]),
        LootTable::Laboratory => (4, 0.68, &[(TestTubes, 9), (Reagent, 8), (Syringes, 7), (SurgicalSpirit, 6), (Peroxide, 6), (RubberGloves, 6), (Microscope, 2), (SampleCase, 2), (Thermometer, 5), (Antibiotics, 5), (SalineBottle, 6), (XrayPlates, 3), (FilterCartridge, 3), (WardKey, 2), (Defibrillator, 1), (MendPen, 1), (ClotPen, 2), (MemorySticks, 1), (FlashDrive, 2), (Stethoscope, 2)]),
        LootTable::Locker => (3, 0.6, &[(BootPolish, 8), (MessTin, 7), (RationPack, 5), (GunOil, 6), (CleaningKit, 5), (PlayingCards, 6), (Razor, 5), (Towel, 5), (Soap, 4), (Cigarettes, 6), (PhotoAlbum, 3), (Medal, 2), (FieldDiary, 3), (BarracksKey, 2), (Paperback, 3), (SurveyMap, 1), (BrassCompass, 1), (FilterCartridge, 3), (FieldGlasses, 1), (OldWhisky, 1)]),
        LootTable::Evidence => (4, 0.62, &[(FlashDrive, 5), (HandPhone, 6), (HardDrive, 3), (BoltCutters, 4), (OldCoins, 5), (Cigarettes, 5), (PocketWatch, 3), (Locket, 3), (RingBox, 1), (PearlNecklace, 1), (SilverSpoons, 3), (GoldBar, 1), (SealedOrders, 1), (Microfilm, 1), (CellKey, 4), (HandRadio, 4), (OldWhisky, 2), (OldCamera, 3), (CourserPen, 2), (OxPen, 2), (Gunpowder, 2), (PlayingCards, 3), (ChinaCat, 1), (CodeBook, 1)]),
        LootTable::Church => (3, 0.6, &[(PrayerBook, 9), (Censer, 5), (Candlestick, 6), (SilverCup, 4), (PaintedSaint, 1), (OldCoins, 6), (Matches, 6), (Canvas, 2), (BrownAle, 3), (LampOil, 4), (Towel, 2), (MusicBox, 1), (OldWhisky, 1), (PhotoAlbum, 2)]),
        LootTable::Bin => (2, 0.4, &[(OldCoins, 4), (Twine, 4), (Glue, 2), (Paperback, 3), (PowerCord, 3), (LightBulbs, 1), (OatBar, 3), (AlarmClock, 2), (Capacitors, 2), (CoolingFan, 1), (HandPhone, 1), (FlashDrive, 1), (PhotoAlbum, 1), (Potatoes, 2), (Cigarettes, 3), (Hose, 1), (XrayPlates, 1)]),
        LootTable::Boot => (3, 0.58, &[(MotorOil, 9), (SparkPlugs, 5), (Fuses, 5), (Rope, 6), (Hose, 4), (DuctTape, 4), (Spanner, 4), (RatchetSet, 2), (AirFilter, 3), (SurveyMap, 2), (Towel, 3), (FishingReel, 3), (Lemonade, 3), (OatBar, 3), (HandPhone, 3), (Cigarettes, 4), (Canvas, 2), (CarBattery, 1), (PlayingCards, 1), (BoltCutters, 1), (HandheldGame, 1), (Paperback, 2), (LampOil, 2)]),
        LootTable::Cargo => (4, 0.66, &[(TeaTin, 4), (CoffeeTin, 2), (Sugar, 5), (Salt, 5), (Cement, 3), (Planks, 4), (SteelPipe, 4), (Bolts, 5), (Rope, 5), (Canvas, 5), (Hose, 3), (MotorOil, 4), (ElectricMotor, 2), (SolarPanel, 1), (PowerSupply, 2), (CoolingFan, 2), (Sardines, 6), (BrownAle, 3), (OldWhisky, 1), (AirFilter, 2), (SignalCable, 1), (WashingPowder, 3), (Cigarettes, 4), (BoltCutters, 1), (Antibiotics, 1), (GraphicsCard, 1), (RailwayLamp, 1), (RadioValves, 1)]),
        // Out on its own, for anyone to see. (Only things `drops::small` has a shape for.)
        LootTable::OnDesk => (1, 0.42, &[(WritingPaper, 10), (RubberStamp, 6), (FlashDrive, 4), (Scissors, 6), (Glue, 4), (PowerCord, 3), (Paperback, 5), (AlarmClock, 3), (OldCamera, 1), (SurveyMap, 2), (SealedOrders, 1), (PhotoAlbum, 3), (OatBar, 2), (HandheldGame, 1), (Painkillers, 2)]),
        LootTable::OnTable => (1, 0.45, &[(Teapot, 6), (Salt, 6), (Sugar, 4), (Sardines, 5), (TomatoSoup, 4), (Gherkins, 3), (BrownAle, 5), (PlayingCards, 6), (Paperback, 4), (Scissors, 3), (TeaTin, 2), (CannedStew, 3), (Crackers, 3), (Twine, 3), (AppleJuice, 2), (LampOil, 1)]),
        LootTable::OnBench => (1, 0.55, &[(Bolts, 9), (TapeMeasure, 7), (Hacksaw, 5), (SolderingIron, 3), (FileSet, 4), (Whetstone, 4), (GunOil, 3), (Glue, 5), (Fuses, 4), (Relay, 3), (Capacitors, 3), (WeldingRods, 3), (RatchetSet, 1), (PipeWrench, 2), (MotorOil, 3), (CleaningKit, 1), (Twine, 3), (ElectricMotor, 1), (Hammer, 4), (Spanner, 4)]),
        LootTable::OnMantel => (1, 0.4, &[(ChinaCat, 6), (PhotoAlbum, 5), (AlarmClock, 6), (BrassCompass, 1), (TeaTin, 3), (Paperback, 4), (PlayingCards, 4), (Scent, 2), (OldCamera, 1), (SilverSpoons, 1), (PrayerBook, 2), (TinGlobe, 1), (EnamelEgg, 1)]),
        LootTable::OnBedside => (1, 0.45, &[(SalineBottle, 6), (Thermometer, 7), (Syringes, 5), (Antibiotics, 1), (Stethoscope, 2), (RubberGloves, 4), (Bandage, 8), (Painkillers, 4), (Paperback, 5), (XrayPlates, 2), (PrayerBook, 2), (Peroxide, 3), (AppleJuice, 3), (SurgicalSpirit, 3)]),
        LootTable::OnAltar => (1, 0.5, &[(PrayerBook, 10), (Censer, 5), (LampOil, 3), (SilverSpoons, 1), (EnamelEgg, 1), (PhotoAlbum, 3), (Scent, 1)]),
        LootTable::OnBunk => (1, 0.45, &[(PlayingCards, 8), (BootPolish, 7), (MessTin, 6), (RationPack, 3), (GunOil, 4), (PhotoAlbum, 4), (Razor, 4), (Paperback, 5), (BrassCompass, 1), (SurveyMap, 2), (SealedOrders, 1), (OatBar, 4), (Bandage, 3)]),
        LootTable::OnCounter => (1, 0.45, &[(OatBar, 7), (Chocolate, 4), (PlayingCards, 4), (RubberStamp, 3), (Twine, 4), (Salt, 3), (EnergyDrink, 2), (AppleJuice, 4), (Razor, 3), (Toothpaste, 3), (Scissors, 3), (Lemonade, 4), (Gherkins, 2), (WritingPaper, 3)]),
    }
}

/// What each territory has more of than anywhere else, in the order of `region::LANDS`: it turns
/// up in the cupboards there whatever else is in them.
#[rustfmt::skip]
const LOCAL: [&[(ItemId, u16)]; 12] = [
    // Hollow Pines: forest villages.
    &[(Planks, 4), (Twine, 5), (Whetstone, 3), (FishingReel, 3), (Jerky, 5), (Honey, 3), (Matches, 4), (LampOil, 3)],
    // The Cinderlands: pits, kilns and yards.
    &[(Cement, 4), (Bolts, 5), (SteelPipe, 4), (WeldingRods, 5), (ElectricMotor, 3), (AirFilter, 3), (FilterCartridge, 3), (Gunpowder, 2), (PipeWrench, 2)],
    // Orrin Vale: the Chapter's.
    &[(PrayerBook, 6), (Censer, 4), (Candlestick, 4), (LampOil, 4), (Honey, 3), (PaintedSaint, 1), (SilverCup, 2)],
    // The Merrow Coast: boats.
    &[(Rope, 5), (Sardines, 7), (Salt, 6), (FishingReel, 5), (Canvas, 4), (BrassCompass, 3), (BoltCutters, 2), (OldWhisky, 2), (CoffeeTin, 1), (TeaTin, 3)],
    // The Varn Flats: electronics.
    &[(Capacitors, 6), (Relay, 5), (Processor, 2), (MemorySticks, 4), (CoolingFan, 5), (PowerSupply, 3), (SolderingIron, 3), (PowerCord, 5), (GraphicsCard, 1), (EnergyDrink, 4), (FlashDrive, 3)],
    // The Marches: the army's.
    &[(RationPack, 6), (GunOil, 5), (CleaningKit, 4), (BootPolish, 5), (MessTin, 5), (Gunpowder, 3), (SignalCable, 3), (SurveyMap, 3), (SealedOrders, 1), (ThermalCore, 1)],
    // The Sallow Fen: under water.
    &[(LampOil, 6), (FishingReel, 5), (WaterFilter, 3), (Twine, 4), (Rope, 4), (Antibiotics, 1), (Hose, 3), (Matches, 4)],
    // The Wells: hospitals, spas, money.
    &[(Syringes, 5), (SalineBottle, 5), (Antibiotics, 3), (Towel, 5), (Scent, 4), (SurgicalSpirit, 5), (Stethoscope, 2), (PearlNecklace, 1), (Reagent, 2), (Defibrillator, 1)],
    // The Barrows: old things.
    &[(OldCoins, 6), (BrassCompass, 3), (Whetstone, 4), (Teapot, 3), (LampOil, 4), (SilverSpoons, 2), (EnamelEgg, 1), (BrassStag, 1)],
    // High Harrock: cold.
    &[(RailwayLamp, 3), (OldWhisky, 3), (Jerky, 5), (Whetstone, 4), (Rope, 4), (LampOil, 5), (Towel, 3), (RadioValves, 3)],
    // The Weald: timber.
    &[(Planks, 6), (Hacksaw, 4), (FileSet, 4), (Twine, 5), (Glue, 3), (Honey, 4), (ChessSet, 2), (Whetstone, 4)],
    // Greyfield: farms and mills.
    &[(Sugar, 4), (OatBar, 6), (BrownAle, 5), (SeedPacket, 6), (Fertiliser, 3), (Twine, 6), (Gherkins, 4), (Potatoes, 5), (Salt, 4)],
];

/// How likely a container is to have one of those in it.
fn native(kind: LootTable) -> f32 {
    use LootTable::*;
    match kind {
        Civilian | Industrial | Stash | Cargo | Locked | Boot => 0.24,
        Groceries | Kitchen | Desk | Wardrobe | Suitcase | Tools | Bedroom | Office | Locker => 0.12,
        Scav | Bin => 0.06,
        _ => 0.0,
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
        Bolts => rng.random_range(1..5),
        Capacitors | Fuses | Syringes | Relay | Glue | Sardines | OatBar | Towel | BootPolish => rng.random_range(1..3),
        _ => 1,
    }
}

fn one_of(from: &[(ItemId, u16)], rng: &mut impl rand::Rng) -> Option<Item> {
    let total: u32 = from.iter().map(|f| f.1 as u32).sum();
    let mut at = rng.random_range(0..total.max(1));
    for (id, often) in from {
        if at < *often as u32 {
            return Some(Item::new(*id, a_few(*id, rng)));
        }
        at -= *often as u32;
    }
    None
}

/// Everything in a container beyond what `items::roll_loot` says is always in that sort.
/// `land` is which territory it's in, so that keys turn up near the doors they open.
pub fn more(kind: LootTable, land: Option<usize>, rng: &mut impl rand::Rng) -> Vec<Item> {
    let (goes, chance, from) = also(kind);
    let mut out = Vec::new();
    for _ in 0..goes {
        if rng.random::<f32>() < chance {
            out.extend(one_of(from, rng));
        }
    }
    if kind.lying() {
        return out;
    }
    out.extend(crate::finds::more(kind, land, rng));
    out.extend(crate::makings::more(kind, rng));
    if let Some(l) = land.filter(|_| rng.random::<f32>() < native(kind)) {
        out.extend(one_of(LOCAL[l % LOCAL.len()], rng));
    }
    // Flat keys are in the things people carried and the drawers they emptied. Marked ones are in
    // the hands of whoever would kill for them.
    let (flat, marked) = match kind {
        LootTable::Desk | LootTable::Wardrobe | LootTable::Suitcase | LootTable::Till | LootTable::Bedroom => (0.07, 0.0),
        LootTable::Evidence => (0.1, 0.02),
        LootTable::Kitchen | LootTable::Office | LootTable::Locker | LootTable::Boot => (0.04, 0.003),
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
        Sardines => (22.0, -4.0),
        TomatoSoup => (24.0, 18.0),
        OatBar => (18.0, -3.0),
        AppleJuice => (10.0, 30.0),
        BrownAle => (15.0, 20.0),
        Gherkins => (16.0, 14.0),
        RationPack => (75.0, -8.0),
        EnergyDrink => (26.0, 20.0),
        _ => return crate::finds::feeds(id),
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
        // Whatever a territory has more of can be had somewhere else too.
        for id in LOCAL.iter().flat_map(|l| l.iter()) {
            assert!(LootTable::ALL.iter().any(|t| also(*t).1 > 0.0 && also(*t).2.iter().any(|f| f.0 == id.0)), "{:?}", id.0);
        }
        let never: Vec<_> = GOODS.iter().map(|g| g.id).filter(|id| !seen.contains(id)).collect();
        assert!(never.is_empty(), "{never:?} never turn up");
    }

    /// One thing on a desk, or none; and always something that has a shape to lie there in.
    #[test]
    fn what_is_left_out_can_be_seen() {
        use rand::SeedableRng;
        let mut rng = rand::rngs::StdRng::seed_from_u64(3);
        for t in LootTable::ALL.into_iter().filter(|t| t.lying()) {
            assert!(also(t).2.iter().all(|f| crate::drops::has_shape(f.0)), "{t:?}");
            let n: Vec<usize> = (0..2000).map(|i| crate::items::roll_loot_in(t, Some(i % 12), &mut rng).len()).collect();
            let some = n.iter().sum::<usize>();
            assert!(n.iter().all(|n| *n <= 1) && (600..1400).contains(&some), "{t:?}: {some} of 2000");
        }
    }

    /// You find things where you'd go to look for them.
    #[test]
    fn a_place_has_its_own_things() {
        use rand::SeedableRng;
        let mut rng = rand::rngs::StdRng::seed_from_u64(11);
        let mut often = |t, land, id| (0..4000).filter(|_| more(t, Some(land), &mut rng).iter().any(|i| i.id == id)).count();
        for (id, here, there) in [
            (Lemonade, LootTable::Fridge, LootTable::Office),
            (RubberStamp, LootTable::Office, LootTable::Kitchen),
            (GraphicsCard, LootTable::Gaming, LootTable::Computer),
            (SignalCable, LootTable::Servers, LootTable::Computer),
            (MemorySticks, LootTable::Computer, LootTable::Classroom),
            (TestTubes, LootTable::Laboratory, LootTable::MedCabinet),
            (Bolts, LootTable::Tools, LootTable::Bedroom),
            (BootPolish, LootTable::Locker, LootTable::Classroom),
            (PrayerBook, LootTable::Church, LootTable::Boot),
            (MotorOil, LootTable::Boot, LootTable::Bookcase),
        ] {
            let (a, b) = (often(here, 0, id), often(there, 0, id));
            assert!(a > 150 && a > b * 4, "{id:?}: {a} in {here:?}, {b} in {there:?}");
        }
        // And more fish by the sea.
        let (sea, hills) = (often(LootTable::Civilian, 3, Sardines), often(LootTable::Civilian, 9, Sardines));
        assert!(sea > hills, "{sea} by the sea, {hills} in the hills");
    }

    #[test]
    fn a_marked_room_is_worth_the_key() {
        let mut rng = rand::rng();
        let worth = |t, rng: &mut rand::rngs::ThreadRng| (0..400).map(|_| crate::items::roll_loot(t, rng).iter().map(|i| i.id.value() * i.count as u32).sum::<u32>()).sum::<u32>() / 400;
        let (marked, safe) = (worth(LootTable::Marked, &mut rng), worth(LootTable::Safe, &mut rng));
        assert!(marked > safe * 2, "a marked room's chest holds {marked}, a safe {safe}");
    }
}
