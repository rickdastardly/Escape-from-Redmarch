//! The hideout: what you put up at home, between raids, with what you've carried out of them.
//!
//! There's no building in a raid. Wood, stone, ore and whatever you've found go into stations, each
//! better than the last at every level. They take time to put up, some need others first or somebody
//! who trusts you, and most of what's worth having needs the generator running. They make things and
//! do you good while you're away. As with the rest of the raids it's the server that keeps count
//! (what it takes, and the clock): this has what both of them go by. The page is hideout_page.rs.

#![allow(deprecated)]

use super::{Raids, decor::Got, market::Dealings};
use crate::items::{Grid, Inventory, ItemId, ItemId::*};
use serde::{Deserialize, Serialize};

pub const N: usize = 25;
pub const MIN: u32 = 60;
pub const HOUR: u32 = 60 * MIN;
/// How long a jerrycan keeps the generator going, hours.
pub const CAN: u32 = 12;
/// How many hours of petrol there's room for.
const TANK: [u32; 4] = [0, 24, 48, 72];
/// Petrol's counted in half seconds: with the sun helping it takes one for each, and without it two.
const PETROL: u32 = 2 * HOUR;
/// What it takes to fill a bottle (one a second at first, two when it's better), and how many there's room for.
const BOTTLE: u32 = 2 * HOUR;
const ROOM: [u32; 4] = [0, 3, 6, 12];
/// How long a filter lasts, in the collector and in the air.
const SIEVE: u32 = 24 * HOUR;
const AIR: u32 = 18 * HOUR;
/// Cards there's room for, what a bond takes, and how many of those will wait for you.
pub const CARDS: [u8; 4] = [0, 10, 25, 50];
const BOND: u32 = 145_000_000;
pub const BONDS: u32 = 3;
/// Tags there's room for on the wall.
pub const TAGS: [u8; 4] = [0, 10, 30, 60];
/// How many rows your stash has, and what the rack adds.
const ROWS: [u8; 5] = [20, 28, 38, 48, 68];
const RACK: [u8; 4] = [0, 4, 8, 12];
/// How long your arms want after the gym.
pub const REST: u32 = 8 * HOUR;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub enum Spot {
    Stash,
    Generator,
    Workbench,
    Laboratory,
    Intel,
    Water,
    Kitchen,
    Wash,
    Vents,
    Security,
    Lighting,
    Heating,
    Rest,
    Range,
    Rack,
    Wall,
    Gym,
    Library,
    Runner,
    Cards,
    Solar,
    Air,
    Still,
    Trophies,
    Circle,
}

pub type Needs = &'static [(ItemId, u16)];

/// What it takes to get a station up a level.
pub struct Step {
    pub needs: Needs,
    /// What has to be there first.
    pub after: &'static [(Spot, u8)],
    /// Who has to know you, and how well (their place in `PEOPLE`, as in market.rs).
    pub trust: &'static [(u8, u8)],
    pub secs: u32,
    pub gives: &'static str,
}

const fn step(secs: u32, needs: Needs, after: &'static [(Spot, u8)], trust: &'static [(u8, u8)], gives: &'static str) -> Step {
    Step { needs, after, trust, secs, gives }
}

const MARA: u8 = 0;
const CORWIN: u8 = 1;
const VARLEY: u8 = 2;
const MAGDA: u8 = 3;
const TALLOW: u8 = 4;
const VOLE: u8 = 10;
const STRAND: u8 = 11;

impl Spot {
    pub const ALL: [Spot; N] = [
        Spot::Stash, Spot::Generator, Spot::Vents, Spot::Security, Spot::Lighting, Spot::Heating, Spot::Water, Spot::Wash, Spot::Laboratory, Spot::Kitchen, Spot::Rest, Spot::Workbench, Spot::Intel,
        Spot::Range, Spot::Rack, Spot::Wall, Spot::Gym, Spot::Library, Spot::Runner, Spot::Cards, Spot::Solar, Spot::Air, Spot::Still, Spot::Trophies, Spot::Circle,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Spot::Stash => "Stash",
            Spot::Generator => "Generator",
            Spot::Workbench => "Workbench",
            Spot::Laboratory => "Laboratory",
            Spot::Intel => "Intel centre",
            Spot::Water => "Water collector",
            Spot::Kitchen => "Farm and kitchen",
            Spot::Wash => "Wash room",
            Spot::Vents => "Vents",
            Spot::Security => "Security",
            Spot::Lighting => "Lighting",
            Spot::Heating => "Heating",
            Spot::Rest => "Rest space",
            Spot::Range => "Shooting range",
            Spot::Rack => "Weapon rack",
            Spot::Wall => "Cracked wall",
            Spot::Gym => "Gym",
            Spot::Library => "Library",
            Spot::Runner => "Runner's box",
            Spot::Cards => "Counting room",
            Spot::Solar => "Solar panels",
            Spot::Air => "Air filter",
            Spot::Still => "Still",
            Spot::Trophies => "Trophy wall",
            Spot::Circle => "Stag circle",
        }
    }

    pub fn about(self) -> &'static str {
        match self {
            Spot::Stash => "Shelves and crates for everything you're not taking with you.",
            Spot::Generator => "Power, for as long as you keep bringing petrol out. It burns whether you're here or not, so turn it off if nothing needs it.",
            Spot::Workbench => "Ammunition, magazines, gun parts and armour.",
            Spot::Laboratory => "Medicine, from bandages to injectors, and somewhere clean to lie down while it works.",
            Spot::Intel => "Maps, a radio and somebody listening to it. You hear who's turned up before you go and look, and word of you gets about.",
            Spot::Water => "Rain off the roof, bottled. It fills while you're away.",
            Spot::Kitchen => "Something hot, and a few rows of vegetables. You eat better at home for it.",
            Spot::Wash => "Cloth, and what can be sewn from it.",
            Spot::Vents => "Air in and smoke out. Nothing that burns or fumes goes up without it.",
            Spot::Security => "A door that shuts, then one that locks, then one that tells you who's behind it.",
            Spot::Lighting => "Candles to start with. You can't mend what you can't see.",
            Spot::Heating => "A stove, a pipe, and a room you can take your coat off in. You mend quicker warm.",
            Spot::Rest => "A mattress, then a chair, then a corner that's nearly a home.",
            Spot::Range => "A long room with sand at the far end. Try a gun here before you trust it out there.",
            Spot::Rack => "Pegs for the long guns, so they aren't taking up the shelves.",
            Spot::Wall => "There's a draught through it, and something hollow behind.",
            Spot::Gym => "Whoever had the room behind the wall kept weights in it. You come out stronger, and sore.",
            Spot::Library => "Shelves of other people's books. You make more of what happens to you when you've read about it.",
            Spot::Runner => "Pay somebody to go and look for you. They won't say where they went, and you won't know what until it's in the box.",
            Spot::Cards => "Graphics cards in racks, doing sums for a bank over the sea. It pays in bearer bonds, and it doesn't ask.",
            Spot::Solar => "Panels on the roof. They won't run the place, but the petrol lasts twice as long.",
            Spot::Air => "Clean air, while the filters last. You get fitter faster breathing it.",
            Spot::Still => "Potatoes, sugar, and a length of copper pipe. Runners prefer it to money.",
            Spot::Trophies => "Tags, hung up where you'll see them. Each one's a little of what you learned getting it.",
            Spot::Circle => "Stones, antlers and tallow. Leave something in the middle overnight. Something's left in return, and you'd rather not know who by.",
        }
    }

    pub fn steps(self) -> &'static [Step] {
        use Spot::*;
        match self {
            Stash => const { &[
                step(0, &[(Wood, 40), (Nails, 2)], &[], &[], "28 rows"),
                step(4 * HOUR, &[(Cash, 1500), (Wood, 80), (Nails, 4), (Screws, 4)], &[], &[(MAGDA, 2)], "38 rows"),
                step(12 * HOUR, &[(Cash, 5000), (Planks, 4), (MetalParts, 20), (Screws, 6), (HandDrill, 1), (ToolRoll, 1)], &[(Heating, 2), (Vents, 2)], &[(MAGDA, 3)], "48 rows"),
                step(24 * HOUR, &[(Cash, 15000), (MetalParts, 60), (Bolts, 8), (HexNuts, 8), (StrongBox, 1)], &[(Workbench, 3), (Security, 3)], &[(MAGDA, 4), (VOLE, 3)], "68 rows"),
            ] },
            Generator => const { &[
                step(0, &[(MetalParts, 10), (SparkPlugs, 1), (CopperWire, 1)], &[], &[], "Room for 2 jerrycans"),
                step(4 * HOUR, &[(Cash, 1200), (MetalParts, 25), (SparkPlugs, 2), (MotorOil, 1), (HexNuts, 2), (CarBattery, 1)], &[(Vents, 2), (Security, 1)], &[(MAGDA, 2)], "Room for 4 jerrycans"),
                step(16 * HOUR, &[(Cash, 4000), (ElectricMotor, 1), (ArmouredCable, 2), (PowerFilter, 1), (PowerCell, 1)], &[(Vents, 3), (Security, 2)], &[(VOLE, 3)], "Room for 6 jerrycans"),
            ] },
            Vents => const { &[
                step(0, &[(Hose, 1), (DuctTape, 1)], &[], &[], "Air enough for a stove and a generator"),
                step(2 * HOUR, &[(CoolingFan, 1), (Hose, 1), (RubberTube, 1), (Screws, 3)], &[(Generator, 1)], &[], "A fan, so there can be fumes"),
                step(8 * HOUR, &[(Cash, 2000), (CoolingFan, 3), (ArmouredHose, 2), (ElectricMotor, 1), (Relay, 1)], &[(Generator, 2)], &[(VOLE, 2)], "Air for the whole place"),
            ] },
            Security => const { &[
                step(0, &[(Planks, 1), (Bolts, 1), (Padlock, 1)], &[], &[], "A door that shuts"),
                step(3 * HOUR, &[(Cash, 1200), (SteelPipe, 2), (Chain, 1), (WeldingRods, 1), (ColdWeld, 1)], &[(Lighting, 1)], &[(STRAND, 1)], "A steel one"),
                step(12 * HOUR, &[(Cash, 4000), (DoorCamera, 2), (ArmouredCable, 1), (WorkingScreen, 1), (Padlock, 3)], &[(Lighting, 2), (Generator, 2)], &[(STRAND, 3)], "Eyes on the outside of it"),
            ] },
            Lighting => const { &[
                step(0, &[(Candles, 2), (Matches, 1)], &[], &[], "Candles"),
                step(HOUR, &[(EcoLamp, 4), (CopperWire, 1), (InsulatingTape, 1)], &[(Generator, 1)], &[], "Bulbs"),
                step(6 * HOUR, &[(Cash, 1500), (EcoLamp, 8), (PhaseConverter, 1), (CopperWire, 2), (PlugAdaptor, 2)], &[(Generator, 2)], &[(VOLE, 2)], "Proper light, everywhere"),
            ] },
            Heating => const { &[
                step(0, &[(Stone, 30), (SteelPipe, 1), (Firelighters, 1)], &[(Vents, 1)], &[], "A stove. Your energy comes back at home"),
                step(3 * HOUR, &[(Cash, 1000), (HeatingElement, 1), (SteelPipe, 2), (Fleece, 1)], &[(Vents, 2), (Generator, 1)], &[(MAGDA, 2)], "Your energy comes back faster"),
                step(10 * HOUR, &[(Cash, 3000), (HeatingElement, 3), (PressureGauge, 1), (PipeWrench, 1), (ArmouredHose, 2), (SteelPipe, 4)], &[(Vents, 3), (Generator, 2)], &[(MAGDA, 3)], "Warm right through, and you heal faster too"),
            ] },
            Water => const { &[
                step(0, &[(Wood, 30), (Canvas, 1), (EmptyBottle, 2)], &[], &[], "A bottle every 2 hours, up to 3"),
                step(3 * HOUR, &[(Cash, 800), (MetalParts, 15), (Hose, 1), (RubberTube, 1), (DuctTape, 1)], &[(Heating, 1)], &[(MAGDA, 2)], "A bottle every hour, up to 6"),
                step(12 * HOUR, &[(Cash, 3000), (MetalParts, 30), (WaterFilter, 2), (ArmouredHose, 1), (PressureGauge, 1), (Descaler, 2)], &[(Heating, 2), (Generator, 2)], &[(MAGDA, 3)], "Two bottles an hour with a filter in, up to 12"),
            ] },
            Wash => const { &[
                step(0, &[(Wood, 30), (Rope, 1), (Soap, 1)], &[(Water, 1)], &[], "Cloth, slings and satchels"),
                step(3 * HOUR, &[(Cash, 800), (MetalParts, 10), (Awl, 1), (BakingSoda, 2), (Hose, 1), (Towel, 1)], &[(Water, 1), (Vents, 1)], &[], "Chest rigs and rucksacks"),
                step(10 * HOUR, &[(Cash, 2500), (ElectricMotor, 1), (WashingPowder, 2), (DrainCleaner, 1), (NylonCloth, 2)], &[(Water, 2), (Generator, 2)], &[(STRAND, 2)], "Armour and raid packs"),
            ] },
            Laboratory => const { &[
                step(0, &[(Wood, 30), (Cloth, 10), (Soap, 1), (Bandage, 2)], &[(Water, 1)], &[], "Bandages and painkillers. You heal at home"),
                step(4 * HOUR, &[(Cash, 1500), (SurgicalSpirit, 1), (Scalpels, 1), (EcoLamp, 2), (Syringes, 2)], &[(Generator, 1), (Lighting, 2), (Water, 2)], &[(MARA, 2)], "Medkits and surgical kits. You heal faster"),
                step(16 * HOUR, &[(Cash, 5000), (Microscope, 1), (Defibrillator, 1), (TestTubes, 2), (RubberTube, 2), (WaterFilter, 1)], &[(Generator, 2), (Vents, 3), (Water, 2)], &[(MARA, 3)], "Injectors. You heal much faster"),
            ] },
            Kitchen => const { &[
                step(0, &[(Stone, 30), (FryingPan, 1), (Matches, 1)], &[(Vents, 1)], &[], "Hot stew and pine tea. You're fed at home"),
                step(3 * HOUR, &[(Cash, 1000), (Kettle, 1), (HeatingElement, 1), (SeedPacket, 1), (Fertiliser, 1)], &[(Water, 1), (Generator, 1)], &[], "Vegetables, bread and tins. You're better fed"),
                step(12 * HOUR, &[(Cash, 3000), (GasCylinder, 1), (CoolingFan, 1), (CookeryBook, 1), (Descaler, 1), (Fertiliser, 2)], &[(Water, 2), (Generator, 2), (Heating, 2)], &[(MAGDA, 3)], "Jerky and ration packs. You're very well fed"),
            ] },
            Rest => const { &[
                step(0, &[(WoolBlanket, 1), (Wood, 20), (Paperback, 1)], &[], &[], "A mattress. What you've learned sticks a little better"),
                step(3 * HOUR, &[(Cash, 1000), (ChessSet, 1), (Fleece, 2), (CoffeeTin, 2)], &[(Heating, 1), (Generator, 1)], &[(MARA, 2)], "A chair and a kettle"),
                step(12 * HOUR, &[(Cash, 3500), (HandheldGame, 1), (VinylRecord, 2), (OldWhisky, 1), (WorkingScreen, 1), (PowerCord, 1)], &[(Heating, 2), (Generator, 2)], &[(CORWIN, 3)], "Music, and nowhere you have to be"),
            ] },
            Workbench => const { &[
                step(0, &[(Wood, 50), (Stone, 20), (IronOre, 10)], &[], &[], "Pistol and shotgun rounds, tools, metal parts"),
                step(4 * HOUR, &[(Cash, 1500), (RatchetSet, 1), (ToolRoll, 1), (LooseOil, 1), (Screws, 4)], &[(Generator, 1), (Lighting, 2)], &[(VOLE, 2)], "Rifle rounds, magazines, gun parts, a soft vest"),
                step(16 * HOUR, &[(Cash, 5000), (AngleGrinder, 1), (HandDrill, 1), (Multimeter, 1), (SolderingIron, 1), (WorkshopManual, 1), (Multitool, 2)], &[(Generator, 2), (Vents, 2)], &[(VOLE, 3), (VARLEY, 2)], "Armour-piercing rounds, sights, a suppressor, plates"),
            ] },
            Intel => const { &[
                step(0, &[(Wood, 40), (HandRadio, 1), (Batteries, 2), (SurveyMap, 1)], &[(Lighting, 1), (Security, 1)], &[], "Better prices, and you hear which drivers and lookouts have come"),
                step(8 * HOUR, &[(Cash, 3000), (IntelFolder, 2), (HandPhone, 2), (WorkingScreen, 1), (DiscDrive, 1), (SignalCable, 1)], &[(Generator, 1), (Security, 2)], &[(TALLOW, 2)], "In as a scav sooner. Insured things come back sooner. Tasks pay 5% more"),
                step(24 * HOUR, &[(Cash, 10000), (IntelFolder, 4), (LaptopComputer, 1), (PictureSender, 1), (SignalAmp, 1), (DataCassette, 2)], &[(Generator, 3), (Security, 3)], &[(TALLOW, 3)], "In as a scav sooner still. Tasks pay 15% more. Selling on the market costs less"),
            ] },
            Range => const { &[
                step(HOUR, &[(Planks, 2), (Stone, 60), (PaintTin, 1)], &[(Lighting, 1)], &[], "Bottles and boards at 15 metres"),
                step(4 * HOUR, &[(Cash, 1000), (Rope, 2), (BallBearings, 2), (LightBulbs, 4)], &[(Lighting, 2), (Generator, 1)], &[(CORWIN, 2)], "Paper targets that say where you hit"),
                step(10 * HOUR, &[(Cash, 3000), (ElectricMotor, 2), (Relay, 2), (CameraLens, 1), (PowerSupply, 1)], &[(Lighting, 3), (Generator, 2)], &[(CORWIN, 3)], "Targets that move"),
            ] },
            Rack => const { &[
                step(0, &[(Wood, 40), (Screws, 2)], &[], &[], "4 more rows"),
                step(3 * HOUR, &[(Cash, 1000), (Planks, 2), (Bolts, 2), (GunBits, 1), (GunOil, 1)], &[(Workbench, 2)], &[(TALLOW, 2)], "8 more rows"),
                step(8 * HOUR, &[(Cash, 3500), (SteelPipe, 3), (Bolts, 4), (CleaningKit, 1), (Padlock, 1)], &[(Workbench, 3), (Security, 2)], &[(TALLOW, 3)], "12 more rows"),
            ] },
            Wall => const { &[
                step(0, &[(Cloth, 4), (Bleach, 1)], &[(Vents, 2), (Water, 1)], &[], "The mould's off, and you can see the crack"),
                step(HOUR, &[(Cement, 1), (Planks, 1)], &[], &[], "It isn't going to fall on you"),
                step(HOUR, &[(Crowbar, 1)], &[], &[], "The loose bricks are out"),
                step(HOUR, &[(Sledgehammer, 1)], &[], &[], "A hole you could put a head through"),
                step(HOUR, &[(AngleGrinder, 1)], &[], &[], "The iron's cut. There's a room in there"),
                step(2 * HOUR, &[(Cash, 500), (Cement, 2), (Planks, 2)], &[], &[], "A doorway"),
            ] },
            Gym => const { &[step(6 * HOUR, &[(Cash, 1500), (SteelPipe, 2), (Bolts, 2), (HexNuts, 2), (Towel, 1)], &[(Wall, 6), (Lighting, 2)], &[], "Train, once every 8 hours, to carry more and run for longer")] },
            Library => const { &[step(16 * HOUR, &[(Cash, 5000), (Planks, 4), (Paperback, 8), (FirstEdition, 1), (WorkshopManual, 2), (CookeryBook, 1), (TeaTin, 1)], &[(Rest, 3)], &[(MARA, 3)], "You learn 15% more from every raid")] },
            Runner => const { &[step(12 * HOUR, &[(Cash, 5000), (StrongBox, 1), (Rope, 2), (Padlock, 1)], &[(Intel, 2)], &[(TALLOW, 2)], "Send somebody out for you")] },
            Cards => const { &[
                step(16 * HOUR, &[(Cash, 4000), (PowerSupply, 2), (CoolingFan, 5), (NetworkSwitch, 1), (Processor, 1)], &[(Intel, 2), (Generator, 2)], &[(VOLE, 3)], "Room for 10 cards"),
                step(24 * HOUR, &[(Cash, 8000), (PowerSupply, 4), (CoolingFan, 10), (PowerFilter, 1), (Processor, 1)], &[(Generator, 3)], &[(VOLE, 3)], "Room for 25 cards"),
                step(36 * HOUR, &[(Cash, 15000), (PowerSupply, 6), (ArmouredHose, 4), (ElectricMotor, 2), (LogicChip, 1), (MemorySticks, 4)], &[(Solar, 1), (Water, 3)], &[(VOLE, 4)], "Room for 50 cards"),
            ] },
            Solar => const { &[step(36 * HOUR, &[(Cash, 20000), (SolarPanel, 4), (PhaseConverter, 2), (ArmouredCable, 4), (PowerFilter, 2), (CarBattery, 2)], &[(Generator, 3), (Workbench, 3)], &[(VOLE, 4)], "Petrol lasts twice as long")] },
            Air => const { &[step(16 * HOUR, &[(Cash, 6000), (AirFilter, 2), (CoolingFan, 4), (ElectricMotor, 1), (Sealant, 2)], &[(Generator, 3), (Vents, 3)], &[(MARA, 3)], "You get fitter 40% faster, with a filter in")] },
            Still => const { &[step(8 * HOUR, &[(Cash, 2500), (SteelPipe, 2), (CopperWire, 2), (RubberTube, 2), (Decanter, 1), (PressureGauge, 1)], &[(Water, 2), (Kitchen, 2)], &[(CORWIN, 3)], "Moonshine")] },
            Trophies => const { &[
                step(0, &[(Wood, 30), (Nails, 1), (PaintTin, 1)], &[(Lighting, 1)], &[], "Room for 10 tags"),
                step(3 * HOUR, &[(Cash, 1500), (Planks, 2), (Canvas, 1), (LightBulbs, 2)], &[(Lighting, 2)], &[(VARLEY, 2)], "Room for 30 tags"),
                step(10 * HOUR, &[(Cash, 5000), (Planks, 4), (GiltCockerel, 1), (SilverCup, 1), (EcoLamp, 6)], &[(Lighting, 3)], &[(VARLEY, 3)], "Room for 60 tags"),
            ] },
            Circle => const { &[step(12 * HOUR, &[(Candles, 6), (PrayerBook, 1), (PaintedSaint, 1), (Stone, 80)], &[(Wall, 6)], &[], "Leave things for the stag")] },
        }
    }

    /// The level from which it's no use without power.
    fn plugged(self) -> u8 {
        match self {
            Spot::Cards | Spot::Air => 1,
            Spot::Vents | Spot::Lighting | Spot::Heating | Spot::Laboratory | Spot::Rest | Spot::Kitchen | Spot::Intel => 2,
            Spot::Security => 3,
            _ => u8::MAX,
        }
    }

    /// What you can keep putting into it.
    pub fn feeds_on(self) -> Option<ItemId> {
        match self {
            Spot::Generator => Some(FuelCan),
            Spot::Water => Some(WaterFilter),
            Spot::Air => Some(AirFilter),
            Spot::Cards => Some(GraphicsCard),
            Spot::Trophies => Some(DogTag),
            _ => None,
        }
    }
}

/// Something a station makes.
pub struct Craft {
    pub at: Spot,
    pub level: u8,
    pub out: (ItemId, u16),
    pub needs: Needs,
    pub secs: u32,
    /// Only while the generator's running.
    pub power: bool,
}

const fn make(at: Spot, level: u8, out: (ItemId, u16), needs: Needs, secs: u32) -> Craft {
    Craft { at, level, out, needs, secs, power: level > 1 }
}

pub const CRAFTS: &[Craft] = &[
    make(Spot::Workbench, 1, (MetalParts, 4), &[(IronOre, 5)], 10 * MIN),
    make(Spot::Workbench, 1, (Ammo9, 30), &[(MetalParts, 5), (Stone, 5)], 15 * MIN),
    make(Spot::Workbench, 1, (Ammo9x18, 30), &[(MetalParts, 5), (Stone, 4)], 15 * MIN),
    make(Spot::Workbench, 1, (Ammo12g, 12), &[(MetalParts, 4), (Stone, 4), (Cloth, 1)], 15 * MIN),
    make(Spot::Workbench, 1, (Pickaxe, 1), &[(Wood, 10), (MetalParts, 2)], 10 * MIN),
    make(Spot::Workbench, 1, (Gunpowder, 1), &[(Stone, 12), (CoalSack, 1)], 40 * MIN),
    make(Spot::Workbench, 1, (Planks, 2), &[(Wood, 24)], 20 * MIN),
    make(Spot::Workbench, 1, (Bolts, 2), &[(MetalParts, 5)], 20 * MIN),
    make(Spot::Workbench, 2, (Ammo762, 60), &[(MetalParts, 12), (Gunpowder, 1)], 50 * MIN),
    make(Spot::Workbench, 2, (Ammo545, 60), &[(MetalParts, 12), (Gunpowder, 1)], 50 * MIN),
    make(Spot::Workbench, 2, (Ammo556, 60), &[(MetalParts, 12), (Gunpowder, 1)], 50 * MIN),
    make(Spot::Workbench, 2, (Ammo12gSlug, 30), &[(MetalParts, 10), (Gunpowder, 1)], 50 * MIN),
    make(Spot::Workbench, 2, (MuzzleBrake, 1), &[(MetalParts, 8), (FileSet, 1)], HOUR),
    make(Spot::Workbench, 2, (Mag545x45, 1), &[(MetalParts, 6), (SpringSet, 1)], HOUR),
    make(Spot::Workbench, 2, (Mag762x45, 1), &[(MetalParts, 6), (SpringSet, 1)], HOUR),
    make(Spot::Workbench, 2, (CleaningKit, 1), &[(GunOil, 1), (Cloth, 4), (MetalParts, 3)], 40 * MIN),
    make(Spot::Workbench, 2, (CopperWire, 5), &[(ElectricMotor, 1)], HOUR),
    make(Spot::Workbench, 2, (SoftVest, 1), &[(Cloth, 30)], 2 * HOUR),
    make(Spot::Workbench, 2, (FragGrenade, 2), &[(MetalParts, 8), (Gunpowder, 1)], 2 * HOUR),
    make(Spot::Workbench, 3, (Ammo762Ap, 60), &[(MetalParts, 24), (Gunpowder, 2), (AngleGrinder, 1)], 3 * HOUR),
    make(Spot::Workbench, 3, (Ammo545Ap, 60), &[(MetalParts, 24), (Gunpowder, 2), (HandDrill, 1)], 3 * HOUR),
    make(Spot::Workbench, 3, (Ammo556Ap, 60), &[(MetalParts, 24), (Gunpowder, 2), (HandDrill, 1)], 3 * HOUR),
    make(Spot::Workbench, 3, (RedDot, 1), &[(CircuitBoard, 1), (Batteries, 1), (MetalParts, 6)], 2 * HOUR),
    make(Spot::Workbench, 3, (NightGoggles, 1), &[(ImageTube, 1), (Batteries, 2), (CircuitBoard, 1)], 5 * HOUR),
    make(Spot::Workbench, 3, (Suppressor762, 1), &[(SteelPipe, 1), (MetalParts, 12), (WeldingRods, 1)], 4 * HOUR),
    make(Spot::Workbench, 3, (Suppressor545, 1), &[(SteelPipe, 1), (MetalParts, 12), (WeldingRods, 1)], 4 * HOUR),
    make(Spot::Workbench, 3, (MilitiaCarrier, 1), &[(Cloth, 14), (MetalParts, 10), (AramidCloth, 1)], 6 * HOUR),
    make(Spot::Workbench, 3, (GraphicsCard, 1), &[(CircuitBoard, 4), (Processor, 1), (CoolingFan, 2), (MemorySticks, 1)], 12 * HOUR),
    make(Spot::Workbench, 1, (HexNuts, 4), &[(MetalParts, 5)], 20 * MIN),
    make(Spot::Workbench, 1, (Awl, 1), &[(Nails, 1), (Wood, 4)], 20 * MIN),
    make(Spot::Workbench, 2, (ToolRoll, 1), &[(Spanner, 1), (Pliers, 1), (Screwdriver, 1), (Canvas, 1)], HOUR),
    make(Spot::Workbench, 2, (GunBits, 1), &[(MetalParts, 8), (SpringSet, 1), (HexNuts, 1)], HOUR),
    make(Spot::Workbench, 2, (EcoLamp, 4), &[(LightBulbs, 4), (Capacitors, 1), (Relay, 1)], HOUR),
    make(Spot::Workbench, 2, (QuarryCharge, 1), &[(Gunpowder, 3), (Fertiliser, 1), (InsulatingTape, 1)], 3 * HOUR),
    make(Spot::Workbench, 3, (PlateKit, 1), &[(AramidCloth, 1), (ColdWeld, 2), (MetalParts, 20)], 4 * HOUR),
    make(Spot::Workbench, 3, (DoorCamera, 1), &[(CircuitBoard, 1), (BrokenScreen, 1), (Batteries, 1)], 3 * HOUR),
    make(Spot::Workbench, 3, (PowerFilter, 1), &[(Capacitors, 4), (CopperWire, 4), (PhaseConverter, 1)], 6 * HOUR),
    make(Spot::Workbench, 3, (ArmouredCable, 1), &[(SignalCable, 1), (CopperWire, 6), (Chain, 1)], 5 * HOUR),
    make(Spot::Workbench, 3, (ArmouredHose, 2), &[(Hose, 2), (MetalParts, 16), (ColdWeld, 1)], 3 * HOUR),
    make(Spot::Workbench, 3, (PhaseConverter, 1), &[(PowerSupply, 1), (Relay, 2), (CopperWire, 2)], 3 * HOUR),
    make(Spot::Laboratory, 1, (Bandage, 3), &[(Cloth, 3)], 5 * MIN),
    make(Spot::Laboratory, 1, (Tourniquet, 2), &[(Cloth, 2), (MetalParts, 1)], 10 * MIN),
    make(Spot::Laboratory, 1, (Splint, 1), &[(Wood, 4), (Cloth, 2)], 10 * MIN),
    make(Spot::Laboratory, 1, (Painkillers, 1), &[(Fiber, 12), (Water, 1)], 20 * MIN),
    make(Spot::Laboratory, 2, (ClottingGauze, 3), &[(Bandage, 3), (Peroxide, 1)], 30 * MIN),
    make(Spot::Laboratory, 2, (Medkit, 2), &[(Bandage, 4), (Painkillers, 1), (SurgicalSpirit, 1)], HOUR),
    make(Spot::Laboratory, 2, (SalineDrip, 2), &[(SalineBottle, 1), (Syringes, 1), (Hose, 1)], HOUR),
    make(Spot::Laboratory, 2, (SurgicalKit, 1), &[(Scissors, 1), (Bandage, 2), (Soap, 1), (SewingKit, 1)], 90 * MIN),
    make(Spot::Laboratory, 2, (Scalpels, 1), &[(Razor, 2), (Scissors, 1), (SurgicalSpirit, 1)], 2 * HOUR),
    make(Spot::Laboratory, 2, (Descaler, 2), &[(BakingSoda, 1), (Salt, 1), (EmptyBottle, 2)], 40 * MIN),
    make(Spot::Laboratory, 2, (DrainCleaner, 1), &[(Bleach, 1), (Salt, 1)], HOUR),
    make(Spot::Laboratory, 3, (Adrenaline, 2), &[(Syringes, 2), (Reagent, 1), (Vitamins, 1)], 2 * HOUR),
    make(Spot::Laboratory, 3, (ClotPen, 2), &[(ClottingGauze, 2), (Adrenaline, 1), (Reagent, 1)], 3 * HOUR),
    make(Spot::Laboratory, 3, (CourserPen, 2), &[(Adrenaline, 1), (EnergyDrink, 2), (TestTubes, 1)], 3 * HOUR),
    make(Spot::Laboratory, 3, (OxPen, 2), &[(Adrenaline, 1), (Vitamins, 1), (TestTubes, 1)], 3 * HOUR),
    make(Spot::Laboratory, 3, (MendPen, 2), &[(Medkit, 1), (Adrenaline, 1), (BloodPlasma, 1)], 4 * HOUR),
    make(Spot::Kitchen, 1, (HotStew, 2), &[(CannedStew, 2), (Wood, 2)], 5 * MIN),
    make(Spot::Kitchen, 1, (PineTea, 1), &[(Fiber, 4), (Water, 1), (Wood, 1)], 5 * MIN),
    make(Spot::Kitchen, 2, (Potatoes, 8), &[(SeedPacket, 1), (Water, 1)], 4 * HOUR),
    make(Spot::Kitchen, 2, (Cabbage, 3), &[(SeedPacket, 1), (Water, 1)], 3 * HOUR),
    make(Spot::Kitchen, 2, (Crackers, 3), &[(Potatoes, 2), (Salt, 1)], 30 * MIN),
    make(Spot::Kitchen, 2, (TomatoSoup, 3), &[(Cabbage, 1), (Beetroot, 1), (Salt, 1)], HOUR),
    make(Spot::Kitchen, 2, (Sugar, 1), &[(Beetroot, 3), (Wood, 4)], 2 * HOUR),
    make(Spot::Kitchen, 3, (Jerky, 3), &[(SausageRing, 1), (Salt, 1)], 3 * HOUR),
    make(Spot::Kitchen, 3, (RationPack, 2), &[(CannedStew, 2), (Crackers, 2), (Chocolate, 1)], 2 * HOUR),
    make(Spot::Kitchen, 3, (EnergyDrink, 5), &[(CoffeeTin, 1), (Sugar, 1), (Water, 2)], 90 * MIN),
    make(Spot::Wash, 1, (Cloth, 4), &[(Fiber, 10)], 10 * MIN),
    make(Spot::Wash, 1, (SlingBag, 1), &[(Cloth, 5), (Fiber, 3)], 20 * MIN),
    make(Spot::Wash, 1, (Satchel, 1), &[(Cloth, 7), (Fiber, 4)], 30 * MIN),
    make(Spot::Wash, 1, (Rope, 1), &[(Fiber, 20)], 30 * MIN),
    make(Spot::Wash, 2, (ChestRig, 1), &[(Cloth, 8), (Fiber, 4)], 45 * MIN),
    make(Spot::Wash, 2, (HikingPack, 1), &[(Cloth, 12), (Rope, 1)], HOUR),
    make(Spot::Wash, 2, (Canvas, 1), &[(Cloth, 10), (Twine, 1)], HOUR),
    make(Spot::Wash, 2, (Fleece, 1), &[(WoolBlanket, 1), (Twine, 1)], HOUR),
    make(Spot::Wash, 2, (NylonCloth, 1), &[(ParachuteSilk, 1), (Twine, 1)], HOUR),
    make(Spot::Wash, 2, (WaterFilter, 1), &[(FilterCartridge, 1), (Cloth, 3), (CoalSack, 1)], 2 * HOUR),
    make(Spot::Wash, 2, (AirFilter, 1), &[(FilterCartridge, 1), (Cloth, 4), (MetalParts, 2)], 2 * HOUR),
    make(Spot::Wash, 3, (BeltKit, 1), &[(Cloth, 14), (Canvas, 1), (MetalParts, 4)], 2 * HOUR),
    make(Spot::Wash, 3, (RaidPack, 1), &[(Cloth, 18), (Canvas, 1), (MetalParts, 8)], 3 * HOUR),
    make(Spot::Wash, 3, (PlateCarrier, 1), &[(Canvas, 1), (AramidCloth, 2), (MetalParts, 30)], 6 * HOUR),
    make(Spot::Intel, 2, (IntelFolder, 1), &[(HardDrive, 1), (WritingPaper, 1), (HandPhone, 1)], 4 * HOUR),
    make(Spot::Intel, 2, (FlashDrive, 2), &[(HardDrive, 1), (Screwdriver, 1)], 3 * HOUR),
    make(Spot::Intel, 3, (DataCassette, 1), &[(TapeRecorder, 1), (HardDrive, 2), (IntelFolder, 1)], 8 * HOUR),
    make(Spot::Intel, 3, (PictureSender, 1), &[(BodyCamera, 1), (SignalCable, 1), (LithiumCell, 1)], 8 * HOUR),
    make(Spot::Intel, 3, (SignalAmp, 1), &[(CircuitBoard, 2), (SignalCable, 1), (GoldChain, 1)], 6 * HOUR),
    make(Spot::Intel, 3, (SealedOrders, 1), &[(IntelFolder, 1), (RubberStamp, 1)], 8 * HOUR),
    make(Spot::Intel, 3, (SatPhone, 1), &[(HandPhone, 2), (SignalCable, 1), (CircuitBoard, 1), (LithiumCell, 1)], 8 * HOUR),
    make(Spot::Still, 1, (Moonshine, 1), &[(Sugar, 2), (Potatoes, 4), (Water, 1)], 3 * HOUR),
];

/// What you can give a runner, how long they're gone, and what what they bring back is worth, about.
pub struct Errand {
    pub pay: (ItemId, u16),
    pub secs: u32,
    pub worth: (u32, u32),
    pub says: &'static str,
}

pub const ERRANDS: [Errand; 5] = [
    Errand { pay: (Cash, 250), secs: 2 * HOUR + 30 * MIN, worth: (80, 500), says: "Somebody's nephew" },
    Errand { pay: (Cash, 1500), secs: 7 * HOUR, worth: (700, 2600), says: "Somebody who's done it before" },
    Errand { pay: (Cash, 9500), secs: 16 * HOUR, worth: (6000, 14500), says: "The best there is" },
    Errand { pay: (Moonshine, 1), secs: 12 * HOUR, worth: (500, 3000), says: "Four of them, singing" },
    Errand { pay: (IntelFolder, 1), secs: 14 * HOUR, worth: (700, 3600), says: "Somebody who knows where to look" },
];
/// How many things can be left in the circle, and the least they can be worth.
pub const GIFTS: usize = 5;
pub const LEAST: u32 = 300;

/// What a station's busy with.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Doing {
    Making(ItemId, u16),
    /// One of `ERRANDS`. Nobody's told what's come back until it's taken.
    Errand(u8),
    /// Something left in the circle, worth this much.
    Gift(u32),
}

/// Something under way.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Job {
    pub at: Spot,
    pub doing: Doing,
    /// Seconds still to go, and how long it is from start to finish.
    pub left: u32,
    pub secs: u32,
    pub power: bool,
}

/// Everything somebody has put up, as it was at `since`. `at` says how it is by now.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Hideout {
    pub up: Vec<(Spot, u8)>,
    /// Going up, and when it'll be done.
    pub rising: Vec<(Spot, u64)>,
    pub busy: Vec<Job>,
    /// In half seconds.
    pub petrol: u32,
    pub on: bool,
    /// How full the collector is, and how long its filter has left. Then the air's.
    pub barrel: u32,
    pub sieve: u32,
    pub air: u32,
    pub cards: u8,
    pub sums: u32,
    pub tags: u8,
    /// When you can use the gym again.
    pub sore: u64,
    /// How much stronger you are for it, and longer in the wind: hundredths of a level.
    pub strength: u32,
    pub wind: u32,
    pub since: u64,
    /// Where you've put it all, and what you've done to the walls.
    pub decor: super::decor::Decor,
    /// What your guild's hall has in it, for the good it does you.
    pub wings: Vec<(super::guild::Wing, u8)>,
}

/// What can be asked for there.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Work {
    Build(Spot),
    /// One of `CRAFTS`.
    Make(u16),
    /// What a station's finished with.
    Take(Spot),
    /// Something into it: petrol, a filter, a card, a tag.
    Feed(Spot),
    /// The generator, on or off.
    Power(bool),
    /// One of `ERRANDS`.
    Send(u8),
    /// These things from the stash into the circle, by their numbers.
    Leave([u32; GIFTS]),
    /// In the gym, and how well it went, out of 100.
    Train(u8),
}

/// What it all does for you. Hours are what you get back in one, at home.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Good {
    pub health: f32,
    pub energy: f32,
    pub water: f32,
    /// Shares added or taken off: 0.15 is 15%.
    pub learning: f32,
    pub fitness: f32,
    pub scav: f32,
    pub pay: f32,
    pub insured: f32,
    pub fee: f32,
    pub making: f32,
    pub mending: f32,
}

/// How many of something you have at home, on you or in the stash.
pub fn have(id: ItemId, inv: &Inventory, stash: &Grid) -> u32 {
    inv.count(id) + stash.count(id)
}

fn all_there(needs: Needs, inv: &Inventory, stash: &Grid) -> bool {
    needs.iter().all(|(id, n)| have(*id, inv, stash) >= *n as u32)
}

impl Hideout {
    pub fn level(&self, s: Spot) -> u8 {
        self.up.iter().find(|u| u.0 == s).map_or(0, |u| u.1)
    }

    /// The level it's any use at: nothing past what needs power, without it.
    pub fn works(&self, s: Spot) -> u8 {
        let l = self.level(s);
        if self.powered() { l } else { l.min(s.plugged().saturating_sub(1)) }
    }

    /// What the next of everything still wants, that there isn't enough of here yet.
    pub fn wants(&self, inv: &Inventory, stash: &Grid) -> Vec<ItemId> {
        let next = Spot::ALL.into_iter().filter_map(|s| s.steps().get(self.level(s) as usize));
        let mut all: Vec<ItemId> = next.flat_map(|s| s.needs).filter(|(id, n)| *id != Cash && have(*id, inv, stash) < *n as u32).map(|n| n.0).collect();
        all.sort_by_key(|i| *i as u32);
        all.dedup();
        all
    }

    pub fn powered(&self) -> bool {
        self.on && self.petrol > 0
    }

    /// Hours of petrol there are at the rate it's going, and jerrycans there's room for.
    pub fn hours(&self) -> f32 {
        self.petrol as f32 / (HOUR * self.burn()) as f32
    }

    fn burn(&self) -> u32 {
        if self.level(Spot::Solar) > 0 { 1 } else { 2 }
    }

    pub fn cans(&self) -> (u32, u32) {
        let most = TANK[self.level(Spot::Generator).min(3) as usize] / CAN;
        (self.petrol.div_ceil(CAN * PETROL), most)
    }

    pub fn job(&self, s: Spot) -> Option<&Job> {
        self.busy.iter().find(|j| j.at == s)
    }

    pub fn rows(&self) -> u8 {
        ROWS[self.level(Spot::Stash).min(4) as usize] + RACK[self.level(Spot::Rack).min(3) as usize]
    }

    /// Bottles in the collector, how many it holds, and seconds until there's another.
    pub fn bottles(&self) -> (u32, u32, Option<u32>) {
        let (l, n) = (self.level(Spot::Water).min(3), self.barrel / BOTTLE);
        let most = ROOM[l as usize];
        let rate = if l == 3 && self.sieve > 0 { 4 } else { l.min(2) as u32 };
        (n, most, (n < most && rate > 0).then(|| (BOTTLE - self.barrel % BOTTLE).div_ceil(rate)))
    }

    /// What the cards get through in a second. (The first does most of it, as in any office.)
    fn sums_a_second(&self) -> u32 {
        if self.cards == 0 { 0 } else { 1000 + 41 * (self.cards as u32 - 1) }
    }

    /// Bonds waiting, and seconds of power until there's another.
    pub fn bonds(&self) -> (u32, Option<u32>) {
        let (n, rate) = (self.sums / BOND, self.sums_a_second());
        (n, (n < BONDS && rate > 0).then(|| (BOND - self.sums % BOND).div_ceil(rate)))
    }

    /// Seconds until something's done, if it's getting anywhere.
    pub fn to_go(&self, j: &Job) -> Option<u32> {
        (!j.power || self.powered() || j.left == 0).then_some(j.left)
    }

    /// How it all is by now.
    pub fn at(&self, now: u64) -> Hideout {
        let mut h = self.clone();
        h.settle(now);
        h
    }

    /// Let the time since it was last looked at go by.
    pub fn settle(&mut self, now: u64) {
        // (Nothing's gone by for one that's never been looked at.)
        if self.since == 0 {
            self.since = now;
        }
        // What's finished going up part way through counts from then on.
        while self.since < now {
            let next = self.rising.iter().map(|r| r.1).min().filter(|t| *t < now).unwrap_or(now).max(self.since);
            self.pass((next - self.since).min(u32::MAX as u64 / 8) as u32);
            self.since = next;
            self.finish(next);
        }
        self.finish(now);
    }

    /// What's done going up by then is up.
    fn finish(&mut self, now: u64) {
        for (s, _) in self.rising.extract_if(.., |r| r.1 <= now).collect::<Vec<_>>() {
            let l = self.level(s) + 1;
            self.up.retain(|u| u.0 != s);
            self.up.push((s, l));
        }
    }

    fn pass(&mut self, secs: u32) {
        let burn = self.burn();
        let powered = if self.on { secs.min(self.petrol / burn) } else { 0 };
        if self.on {
            self.petrol -= powered * burn;
            if powered < secs || self.petrol < burn {
                (self.on, self.petrol) = (false, 0);
            }
        }
        for j in &mut self.busy {
            j.left = j.left.saturating_sub(if j.power { powered } else { secs });
        }
        let l = self.level(Spot::Water).min(3);
        if l > 0 {
            let clean = if l == 3 { secs.min(self.sieve) } else { 0 };
            let most = ROOM[l as usize] * BOTTLE;
            // (A full one's filter keeps.)
            if self.barrel < most {
                self.sieve -= clean;
            }
            self.barrel = (self.barrel as u64 + clean as u64 * 4 + (secs - clean) as u64 * l.min(2) as u64).min(most as u64) as u32;
        }
        self.sums = (self.sums as u64 + powered as u64 * self.sums_a_second() as u64).min(BONDS as u64 * BOND as u64) as u32;
        if self.level(Spot::Air) > 0 {
            self.air -= powered.min(self.air);
        }
    }

    /// What it does for you just now.
    pub fn good(&self) -> Good {
        let of = |s: Spot, by: [f32; 4]| by[self.works(s).min(3) as usize];
        let mut g = Good {
            health: of(Spot::Laboratory, [0.0, 30.0, 85.0, 175.0]) + of(Spot::Heating, [0.0, 0.0, 0.0, 25.0]),
            energy: of(Spot::Kitchen, [0.0, 4.0, 9.0, 18.0]) + of(Spot::Heating, [0.0, 3.0, 6.0, 12.0]),
            water: of(Spot::Kitchen, [0.0, 3.0, 6.0, 12.0]) + of(Spot::Water, [0.0, 4.0, 9.0, 18.0]),
            learning: of(Spot::Rest, [0.0, 0.02, 0.04, 0.07]) + of(Spot::Library, [0.0, 0.15, 0.15, 0.15]) + self.tags as f32 * 0.002,
            fitness: if self.works(Spot::Air) > 0 && self.air > 0 { 0.4 } else { 0.0 },
            scav: of(Spot::Intel, [0.0, 0.0, 0.15, 0.35]),
            pay: of(Spot::Intel, [0.0, 0.0, 0.05, 0.15]),
            insured: of(Spot::Intel, [0.0, 0.0, 0.2, 0.2]),
            fee: of(Spot::Intel, [0.0, 0.0, 0.0, 0.3]),
            making: of(Spot::Lighting, [0.0, 0.0, 0.05, 0.1]),
            mending: of(Spot::Workbench, [0.0, 0.0, 0.03, 0.06]) + of(Spot::Wash, [0.0, 0.0, 0.03, 0.06]),
        };
        super::guild::good(&self.wings, &mut g);
        g
    }

    /// Whether that can be done, and if not, why. (As it is by now: `at` first.)
    pub fn may(&self, w: Work, inv: &Inventory, stash: &Grid, deals: &Dealings) -> Result<(), String> {
        let short = |needs| if all_there(needs, inv, stash) { Ok(()) } else { Err("You haven't got everything that takes.".to_string()) };
        let no = |s: &str| Err(s.to_string());
        let free = |s: Spot| {
            if self.level(s) == 0 {
                return Err("You haven't built that.".to_string());
            }
            if self.job(s).is_some() { Err("There's something on already.".into()) } else { Ok(()) }
        };
        match w {
            Work::Build(s) => {
                let Some(next) = s.steps().get(self.level(s) as usize) else { return no("That's as good as it gets.") };
                if self.rising.iter().any(|r| r.0 == s) {
                    return no("It's going up already.");
                }
                if let Some((o, l)) = next.after.iter().find(|(o, l)| self.level(*o) < *l) {
                    return Err(format!("Needs the {} at level {l} first.", o.name().to_lowercase()));
                }
                if let Some((who, l)) = next.trust.iter().find(|(who, l)| deals.trust(*who) < *l as usize) {
                    return Err(format!("{} has to know you better first (loyalty {l}).", crate::story::PEOPLE[*who as usize].name));
                }
                short(next.needs)?;
                // (Something of yours could be standing where it's going to go.)
                let (now, mut then) = (Got::soon(self), Got::soon(self));
                then.up[super::decor::index(s)] += 1;
                self.decor.room_to_grow(&now, &then)
            }
            Work::Make(n) => {
                let Some(c) = CRAFTS.get(n as usize) else { return no("There's no such thing.") };
                if self.level(c.at) < c.level {
                    return Err(format!("Needs level {}.", c.level));
                }
                free(c.at)?;
                if c.power && !self.powered() {
                    return no("The generator isn't running.");
                }
                short(c.needs)
            }
            Work::Take(Spot::Water) => if self.bottles().0 > 0 { Ok(()) } else { no("It's empty.") },
            Work::Take(Spot::Cards) => if self.bonds().0 > 0 { Ok(()) } else { no("Nothing's come yet.") },
            Work::Take(s) => if self.job(s).is_some_and(|j| j.left == 0) { Ok(()) } else { no("It isn't ready.") },
            Work::Feed(s) => {
                let l = self.level(s).min(3) as usize;
                let Some(id) = s.feeds_on().filter(|_| l > 0) else { return no("You haven't built that.") };
                let room = match s {
                    Spot::Generator => self.petrol + CAN * PETROL <= TANK[l] * PETROL,
                    Spot::Water => l == 3 && self.sieve <= SIEVE,
                    Spot::Air => self.air <= AIR,
                    Spot::Cards => self.cards < CARDS[l],
                    _ => self.tags < TAGS[l],
                };
                if !room {
                    return no("There's no room for another.");
                }
                if have(id, inv, stash) == 0 {
                    return Err(format!("You haven't got one ({}).", id.def().name.to_lowercase()));
                }
                let now = Got::soon(self);
                if s == Spot::Cards { self.decor.room_to_grow(&now, &Got { cards: now.cards + 1, ..now }) } else { Ok(()) }
            }
            Work::Power(on) => {
                if self.level(Spot::Generator) == 0 {
                    return no("You haven't built that.");
                }
                if on && self.petrol == 0 { no("It's empty.") } else { Ok(()) }
            }
            Work::Send(n) => {
                let Some(e) = ERRANDS.get(n as usize) else { return no("There's no such thing.") };
                free(Spot::Runner)?;
                if have(e.pay.0, inv, stash) >= e.pay.1 as u32 { Ok(()) } else { no("You haven't got what they want.") }
            }
            Work::Leave(uids) => {
                free(Spot::Circle)?;
                if given(&uids, stash)? >= LEAST { Ok(()) } else { Err(format!("It wants to be worth {LEAST} notes at least.")) }
            }
            Work::Train(_) => {
                if self.level(Spot::Gym) == 0 {
                    return no("You haven't built that.");
                }
                if self.sore > self.since { no("Your arms want a rest.") } else { Ok(()) }
            }
        }
    }

    pub fn fill(&mut self, s: Spot) {
        match s {
            Spot::Generator => self.petrol += CAN * PETROL,
            Spot::Water => self.sieve += SIEVE,
            Spot::Air => self.air += AIR,
            Spot::Cards => self.cards += 1,
            _ => self.tags += 1,
        }
    }

    /// How a go in the gym went, out of 100. (Less to be had from it the better you get.)
    pub fn train(&mut self, score: u8) {
        let more = score.min(100) as f32 * (1.0 + self.good().fitness);
        for s in [&mut self.strength, &mut self.wind] {
            *s = (*s + (more / (1.0 + *s as f32 / 1000.0)) as u32).min(5000);
        }
    }

    /// Out of the collector, or the counting room.
    pub fn draw(&mut self, s: Spot, n: u32) {
        match s {
            Spot::Water => self.barrel -= n * BOTTLE,
            _ => self.sums -= n * BOND,
        }
    }
}

/// What the things with these numbers are worth, if they're all there (0 is none).
pub fn given(uids: &[u32; GIFTS], stash: &Grid) -> Result<u32, String> {
    let mut seen = Vec::new();
    let mut worth = 0;
    for u in uids.iter().filter(|u| **u != 0) {
        let Some(p) = stash.items.iter().find(|p| p.item.uid == *u).filter(|_| !seen.contains(u)) else { return Err("That isn't there.".into()) };
        seen.push(*u);
        // (Money doesn't mean anything to it, nor does something with things still in it.)
        if p.item.id == Cash || p.item.inside.as_ref().is_some_and(|g| !g.items.is_empty()) {
            return Err("It won't have that.".into());
        }
        worth += p.item.id.value() * p.item.count as u32;
    }
    Ok(worth)
}

fn clock() -> f64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64())
}

impl Raids {
    /// What the time is where the server is.
    pub fn now(&self) -> u64 {
        (clock() + self.ahead).max(0.0) as u64
    }

    pub(super) fn set_clock(&mut self, now: u64) {
        self.ahead = now as f64 - clock();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const T: u64 = 1_000_000;

    fn with(up: &[(Spot, u8)]) -> Hideout {
        Hideout { up: up.to_vec(), since: T, ..Default::default() }
    }

    fn hours(n: f32) -> u64 {
        T + (n * HOUR as f32) as u64
    }

    #[test]
    fn rain_fills_up_and_stops() {
        let mut h = with(&[(Spot::Water, 1)]);
        assert_eq!(h.at(hours(2.0) - 1).bottles(), (0, 3, Some(1)));
        assert_eq!(h.at(hours(100.0)).bottles(), (3, 3, None));
        // Emptied half way to the next, that half isn't lost.
        h.settle(hours(3.0));
        h.draw(Spot::Water, 1);
        assert_eq!(h.at(hours(4.0)).bottles().0, 1);
        // The best wants a filter, and is only as good as the last without one.
        let mut h = with(&[(Spot::Water, 3)]);
        assert_eq!(h.at(hours(3.0)).bottles().0, 3);
        h.fill(Spot::Water);
        assert_eq!(h.at(hours(3.0)).bottles().0, 6);
    }

    #[test]
    fn petrol_runs_out_and_the_work_waits() {
        let mut h = with(&[(Spot::Generator, 1), (Spot::Workbench, 2)]);
        h.fill(Spot::Generator);
        h.on = true;
        let job = |power| Job { at: Spot::Workbench, doing: Doing::Making(Ammo762, 60), left: 20 * HOUR, secs: 20 * HOUR, power };
        h.busy = vec![job(true), job(false)];
        assert_eq!(h.hours(), CAN as f32);
        // Looked at once or every minute, it's the same.
        let mut often = h.clone();
        for m in 0..=24 * 60 {
            often.settle(T + m * 60);
        }
        let h = h.at(hours(24.0));
        assert_eq!(often, h);
        assert!(!h.powered());
        assert_eq!((h.busy[0].left, h.busy[1].left), (8 * HOUR, 0));
        assert_eq!((h.to_go(&h.busy[0]), h.to_go(&h.busy[1])), (None, Some(0)));
    }

    #[test]
    fn the_sun_makes_it_last_from_when_the_panels_are_up() {
        let mut h = with(&[(Spot::Generator, 3)]);
        h.fill(Spot::Generator);
        h.on = true;
        h.rising = vec![(Spot::Solar, hours(4.0))];
        let h = h.at(hours(5.0));
        assert_eq!((h.level(Spot::Solar), h.rising.len()), (1, 0));
        assert_eq!(h.hours(), 15.0);
    }

    #[test]
    fn cards_count_only_with_the_power_on() {
        let mut h = with(&[(Spot::Generator, 3), (Spot::Cards, 1)]);
        for _ in 0..CARDS[1] {
            h.fill(Spot::Cards);
        }
        assert_eq!(h.at(hours(100.0)).bonds().0, 0);
        for _ in 0..6 {
            h.fill(Spot::Generator);
        }
        h.on = true;
        let next = h.bonds().1.unwrap() as u64;
        assert_eq!(h.at(T + next - 1).bonds().0, 0);
        assert_eq!(h.at(T + next).bonds().0, 1);
    }

    /// Nothing asks for more of something than can be found, or makes what isn't worth the making.
    #[test]
    fn what_it_makes_is_worth_the_trouble() {
        let mut bad = Vec::new();
        for c in CRAFTS {
            let (cost, worth) = (c.needs.iter().map(|(i, n)| i.value() * *n as u32).sum::<u32>(), c.out.0.value() * c.out.1 as u32);
            if worth * 3 < cost * 2 || worth > cost.max(8) * 6 {
                bad.push(format!("{:?}: {cost} for {worth}", c.out));
            }
        }
        assert!(bad.is_empty(), "{bad:#?}");
    }

    #[test]
    fn without_power_it_does_less() {
        let mut h = with(&[(Spot::Generator, 1), (Spot::Heating, 3), (Spot::Library, 1)]);
        let off = h.good();
        h.fill(Spot::Generator);
        h.on = true;
        let on = h.good();
        assert!(off.energy > 0.0 && on.energy > off.energy && on.learning == off.learning);
    }
}
