//! Item definitions, Tarkov-style grid containers, the player's inventory and crafting recipes.
//!
//! Everything in here is plain data and logic with no rendering, so it can later be shared
//! with a dedicated server when multiplayer arrives.

use bevy::prelude::*;
use std::sync::atomic::{AtomicU32, Ordering};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, serde::Serialize, serde::Deserialize)]
pub enum ItemId {
    Wood,
    Stone,
    Fiber,
    Cloth,
    IronOre,
    MetalParts,
    Ammo762,
    Ammo9,
    Rifle,
    Pistol,
    Hatchet,
    Pickaxe,
    Bandage,
    Medkit,
    CannedStew,
    Crackers,
    Water,
    SlingBag,
    HikingPack,
    RaidPack,
    ChestRig,
    // Barter goods: worth carrying out for trade (traders come later), no use of their own.
    Cash,
    Wristwatch,
    GoldChain,
    Batteries,
    CircuitBoard,
    IntelFolder,
    // Gear added 20 Dec (more rigs, bigger backpacks).
    AssaultPack,
    FieldRucksack,
    DuffelBag,
    TacticalVest,
    PlateCarrier,
    ArmorCarrier,
    // Guns and their ammunition added 20 Dec (a lot more weapons, all modular).
    Ammo545,
    Ammo12g,
    Ammo9x39,
    Ammo9x18,
    Ak74m,
    Aks74u,
    Mr133,
    Vss,
    Makarov,
    // Field medicine added 22 Dec: each wound has its own treatment (health.rs).
    Tourniquet,
    ClottingGauze,
    Splint,
    Painkillers,
    SurgicalKit,
    SalineDrip,
    Adrenaline,
    // Special rounds added 22 Dec (ballistics.rs).
    Ammo762Ap,
    Ammo545Ap,
    Ammo12gSlug,
    // Gun parts added 22 Dec (guns.rs says what each one does and fits).
    Suppressor762,
    Suppressor545,
    SuppressorPistol,
    MuzzleBrake,
    Choke,
    RailHandguard,
    Foregrip,
    SideRail,
    RedDot,
    PrismSight,
    RubberGrip,
    FoldingStock,
    PolymerMag,
    Mag762x45,
    Mag545x45,
    VssMag20,
    ShellTube,
    WeaponLight,
    LaserSight,
    // Added 26 Dec.
    HoloSight,
    LongScope,
    Brake556,
    Bipod,
    HandStop,
    // Added 22 Dec (grenade.rs).
    FragGrenade,
    SmokeGrenade,
    // For cooking at a fire.
    EmptyBottle,
    LakeWater,
    HotStew,
    PineTea,
    // Helmets added 22 Dec: worn in `Slot::Head`, stop what they can (ballistics.rs).
    SteelHelmet,
    CompositeHelmet,
    AssaultHelmet,
    // Keys added 22 Dec (locks.rs says what each one opens).
    ChemistKey,
    CrateKey,
    SafeKey,
    /// Petrol, for a generator (power.rs).
    FuelCan,
    // The L1A1 added 22 Dec: a battle rifle, its round and its own parts.
    Slr,
    Ammo762x51,
    RailCover,
    SlrMag30,
    BlackFurniture,
    // The magazines guns come with, added 22 Dec (mags.rs): loaded by hand, changed in a reload.
    MagAkm,
    Mag545x30,
    VssMag10,
    SlrMag20,
    PistolMag,
    MakarovMag,
    /// Off a Garrison soldier (23 Dec). Varley wants them; Corwin pays for them.
    DogTag,
    // Four more guns, and what feeds them, added 24 Dec (arsenal.rs).
    Rpk74,
    Saiga12,
    Vityaz,
    Stechkin,
    SaigaMag,
    VityazMag,
    StechkinMag,
    // Things to find, keys and cases, added 24 Dec (goods.rs says what each one is).
    OldCoins, Locket, RingBox, PocketWatch, Medal, SilverCup, Candlestick, BrassStag,
    PaintedSaint, StampAlbum, MusicBox, GoldBar, OldWhisky, Cigarettes, Lighter, HandPhone,
    LaptopComputer, HardDrive, GraphicsCard, HandRadio, CopperWire, LightBulbs, SparkPlugs, CarBattery,
    PowerCell, Multimeter, GeigerCounter, GuidanceUnit, CodeBook, FieldDiary, SampleCase, DuctTape,
    Nails, Screws, Hammer, Screwdriver, Spanner, Pliers, HandDrill, Rope,
    PaintTin, Canvas, GasCylinder, WaterFilter, SeedPacket, Fertiliser, Soap, Matches,
    ToiletRoll, Chocolate, Peaches, Jerky, Honey, Lemonade, CoffeeTin, MilkTin,
    Potatoes, OfficeKey, WardKey, SchoolKey, CellKey, BarracksKey, HotelKey, FlatPines,
    FlatCinder, FlatOrrin, FlatMerrow, FlatVarn, FlatMarches, FlatFen, FlatWells, FlatBarrows,
    FlatHarrock, FlatWeald, FlatGrey, MarkedPines, MarkedCinder, MarkedOrrin, MarkedMerrow, MarkedVarn,
    MarkedMarches, MarkedFen, MarkedWells, MarkedBarrows, MarkedHarrock, MarkedWeald, MarkedGrey, KeyCase,
    AmmoCase, MedCase, WeaponCase, StrongBox, Cabbage, Beetroot,
    // From the other side of the sea, added 24 Dec for build 30 (tools/build_west.py).
    M4,
    M1911,
    Mp5,
    Sterling,
    M4Mag,
    M1911Mag,
    Mp5Mag,
    SterlingMag,
    Ammo556,
    Ammo45,
    L85,
    No4,
    No4Mag,
    Ammo303,
    // --- things to wear (gear.rs)
    Bandolier,
    FishingVest,
    MilitiaRig,
    BeltKit,
    MicroRig,
    ScoutVest,
    ReconRig,
    BreacherRig,
    MarksmanRig,
    AssaultRig,
    MilitiaCarrier,
    RaiderCarrier,
    AssaultCarrier,
    SoftVest,
    PoliceVest,
    FlakVest,
    SlickPlates,
    SiegeArmour,
    Drawstring,
    DayPack,
    SchoolBag,
    TacSling,
    Satchel,
    PatrolPack,
    MedicPack,
    MountainPack,
    ScoutRaid,
    FramePack,
    TrapperPack,
    RollTop,
    TankerCap,
    RiotHelmet,
    AirborneHelmet,
    HighCutHelmet,
    BunkerHelmet,
    FurHat,
    Beanie,
    Boonie,
    BallCap,
    PatrolHeadset,
    CrewHeadset,
    RaidHeadset,
    Balaclava,
    Shemagh,
    Bandana,
    Respirator,
    GasMask,
    FaceGuard,
    Sunglasses,
    ShootingGlasses,
    BallisticGoggles,
    WeldGoggles,
    // Added 26 Dec for build 33: injectors (pens.rs), and ways of seeing further (night.rs).
    CourserPen, OxPen, ClotPen, HawkPen, MendPen, NightGoggles, FieldGlasses, TripMine,
    // (Goods from here on: goods.rs. Co-op sends these by number, so new ones go last.)
    Bolts, SteelPipe, Planks, Glue, Cement, Hose, WeldingRods, TapeMeasure, RatchetSet, Hacksaw, PipeWrench,
    BoltCutters, SolderingIron, Whetstone, FileSet, Twine, GunOil, CleaningKit, AirFilter, FilterCartridge,
    MotorOil, LampOil, Gunpowder, PowerCord, Relay, Capacitors, Fuses, SolarPanel, ElectricMotor, PowerSupply,
    Processor, MemorySticks, CoolingFan, FlashDrive, OldCamera, HandheldGame, RadioValves, SignalCable,
    SatPhone, ThermalCore, Syringes, SurgicalSpirit, Peroxide, TestTubes, Antibiotics, SalineBottle, Reagent,
    Microscope, Stethoscope, Thermometer, RubberGloves, Defibrillator, XrayPlates, Towel, Bleach, WashingPowder,
    Toothpaste, Razor, Scissors, AlarmClock, Teapot, WritingPaper, Paperback, Sugar, TeaTin, Salt, ChinaCat,
    PlayingCards, ChessSet, VinylRecord, SilverSpoons, PearlNecklace, Brooch, Scent, EnamelEgg, OilPainting,
    PhotoAlbum, BrassCompass, TinGlobe, PrayerBook, Censer, SurveyMap, SealedOrders, Microfilm, RubberStamp,
    Sardines, TomatoSoup, OatBar, AppleJuice, BrownAle, Gherkins, RationPack, EnergyDrink, FishingReel, MessTin,
    BootPolish, RailwayLamp,
    // For the guns in armoury.rs: kit.rs.
    Tt33, M9, Deagle, Skorpion, Mp40, Ppsh, Ump, Mp7, Thompson, Uzi,
    Mac10, M870, M1014, Coach, Mosin, Kar98, Sv98, Sks, Garand, M14,
    Svd, Aug, Famas, Hk416, M16, Ak15, Ak104, M249, Mg3, TtMag,
    M9Mag, DeagleMag, SkorpionMag, Mp40Mag, PpshDrum, UmpMag, Mp7Mag, ThompsonDrum, UziMag, MacMag,
    Sv98Mag, M14Mag, SvdMag, AugMag, FamasMag, M249Box, Mg3Drum, Ammo44, Ammo46, Ammo762x25,
    Ammo3006, Ammo792, Ammo54R, Ammo54RAp, Ammo9Ap, Ammo9Hp, Ammo556Ap, Ammo556Hp, Ammo762x51Ap, Ammo45Ap,
    Ammo12gFlechette, BirdcageHider, ProngHider, TankBrake, VentedBrake, LongSuppressor, WideSuppressor, QuadHandguard, SlimHandguard, HeavyBarrel,
    LightBarrel, GasRegulator, StubbyGrip, TallGrip, FoldingGrip, MicroDot, CompactScope, HuntingScope, ScopeRail,
    CarbineStock, HeavyStock, CollapsingStock, RailStock, RubberisedGrip, StippledGrip, MouldedGrip, ErgoGrip, ScaledGrip, RecoilPad,
    CheekRest, QuickSling, MatchTrigger, StiffSpring, PolishedBolt, BigHandle, Magwell, GripTape, NightSights, LightHammer,
    PistolLight,
    // More to find: finds.rs.
    GoldWatch, SignetRing, CarriageClock, BronzeLion, ChinaVase, CigaretteCase, Decanter, FirstEdition, CarvedOwl,
    SilverTeapot, Banknotes, BearerBonds, WoodenHorse, OperaGlasses, Violin, BottledShip, FountainPen, FlightRecorder, RadarTile,
    ImageTube, GasAnalyser, BrokenScreen, PlugAdaptor, StrongMagnet, UvLamp, LithiumCell, HeatingElement, TabletComputer,
    BodyCamera, NetworkSwitch, LockedDrive, VeinFinder, TapeRecorder, InsulatingTape, Sealant, Chain, Padlock, BallBearings,
    AngleGrinder, SpiritLevel, FireExtinguisher, PressureGauge, Crowbar, TinSnips, Sandpaper, WoolBlanket, SewingKit, Kettle,
    FryingPan, InsectSpray, VacuumFlask, Firelighters, Thermite, CoalSack, FuelAdditive, Candles, WaterTablets, BloodPlasma,
    Vitamins, Ophthalmoscope, Ventilator, GreyFolder, Blueprints, IdPass, SpringSet, AramidCloth, ParachuteSilk, Noodles,
    RyeLoaf, FarmCheese, SausageRing, PeaTin, JamJar, Moonshine, Cordial,
    // More for guns: mods.rs.
    ThreadCap, FlameBooster, RadialBrake, ToothBrake, TriHider, ConeHider, ChamberBrake, WedgeComp, StubSuppressor, FlowSuppressor, HexSuppressor, OffsetSuppressor,
    PistolStub, PistolComp, DuckChoke, BreachBrake, ShotSuppressor, AngledGrip, RidgeGrip, KnobGrip, SkeletonFore, PodGrip, PanelGrip, FlaredGrip,
    LightGuard, ShellGuard, HexGuard, TanGuard, AkRailGuard, AkSlotGuard, AkWoodGuard, SteepGrip, SlimGrip, FluteGrip, HoleGrip, WideGrip,
    TailGrip, WoodGrip, MiniStock, RifleStock, LightStock, PrecisionStock, WireStock, TubeStock, PlankStock, ThumbholeStock, MiniDot, OpenDot,
    BoxDot, ScoutScope, HoloMagnifier, PatrolScope, FarScope, SmallLight, BigLight, GreenLaser, ComboLight, PistolLaser, PistolCombo, MatchBarrel,
    LinedBarrel, LowBlock, VentedTube, LightBolt, CoatedBolt, HeavyBuffer, CaptiveSpring, HairTrigger, TwoStageTrigger, LatchHandle, HookHandle, QuickRelease,
    CompetitionWell, RubberPanels, WoodPanels, FibreSights, TallSights, BobbedHammer, GelPad, LeatherCheek, PaddedSling, SnapSling, Mag556x20, Mag556x40,
    Mag556x60, Mag545x60, Mag762x10, Mp5Mag20, Mp5Mag50, M9Mag20, M1911Mag11, UziMag40, MacMag50, SkorpionMag30, Mp7Mag20, AugMag42,
    SaigaMag12, SvdMag20, M14Mag10,
    // More guns in armoury.rs.
    Ak74, Ak101, Ak103, Ak105, Ak12, Rpk, Saiga12k, M4Cqb, M16A2, Hk417, ThompsonM1, M21, M45, Mp5Sd, Mp5k, AsVal, Svds, SawnOff, Obrez, M9130, M590, M870Short, Pb,
    Ak101Mag, Hk417Mag, ThompsonMag,
    P17, Scar, Vector, G36, Ax, P17Mag, ScarMag, VectorMag, G36Mag, AxMag,
    // What a hideout's built with: makings.rs.
    EcoLamp, PowerFilter, ArmouredCable, WorkingScreen, DoorCamera, PictureSender, DiscDrive, SignalAmp, LogicChip, PhaseConverter,
    DataCassette, RubberTube, ArmouredHose, HexNuts, Fleece, NylonCloth, ColdWeld, BakingSoda, QuarryCharge, DrainCleaner,
    Descaler, WindowCleaner, LooseOil, ToolRoll, Multitool, Awl, WireCutters, Sledgehammer, GunBits, PlateKit,
    Scalpels, WorkshopManual, CookeryBook, CameraLens, GiltCockerel, Baubles, JunkBox, CoolBox, MagCase, GrenadeCase,
    MoneyTin, DocCase, TagCase,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Rarity {
    Common,
    Uncommon,
    Rare,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Category {
    Resource,
    Ammo,
    Weapon,
    Tool,
    Medical,
    Food,
    Backpack,
    Rig,
    Helmet,
    /// Body armour by itself, to go under a rig.
    Armour,
    Headset,
    Mask,
    Glasses,
    Valuable,
    Electronics,
    Part,
    Magazine,
    Key,
    /// Something small to keep other things in (goods.rs).
    Case,
}

pub struct ItemDef {
    pub name: &'static str,
    pub short: &'static str,
    pub w: u8,
    pub h: u8,
    pub stack: u16,
    pub cat: Category,
    pub desc: &'static str,
}

impl ItemId {
    pub fn def(self) -> ItemDef {
        use Category::*;
        use ItemId::*;
        let d = |name, short, w, h, stack, cat, desc| ItemDef { name, short, w, h, stack, cat, desc };
        match self {
            Wood => d("Wood", "WOOD", 1, 1, 100, Resource, "Split logs. Building and crafting."),
            Stone => d("Stone", "STONE", 1, 1, 100, Resource, "Chunks of granite."),
            Fiber => d("Plant fiber", "FIBER", 1, 1, 100, Resource, "Twisted into cloth and rope."),
            Cloth => d("Cloth", "CLOTH", 1, 1, 50, Resource, "Woven from fiber. Gear and bandages."),
            IronOre => d("Iron ore", "ORE", 1, 1, 50, Resource, "Smelted into metal parts at a workbench."),
            MetalParts => d("Metal parts", "METAL", 1, 1, 50, Resource, "Springs, pins and plates."),
            Ammo762 => d("7.62x39 rounds", "7.62", 1, 1, 60, Ammo, "Rifle ammunition."),
            Ammo9 => d("9x19 rounds", "9x19", 1, 1, 50, Ammo, "Pistol ammunition."),
            Rifle => d("AKM assault rifle", "AKM", 5, 2, 1, Weapon, "7.62x39, 30-round magazine, auto and semi. Moddable (K)."),
            Pistol => d("P38 service pistol", "P38", 2, 1, 1, Weapon, "9x19, 8-round magazine."),
            Ammo545 => d("5.45x39 rounds", "5.45", 1, 1, 60, Ammo, "Ammunition for the AK-74M and AKS-74U."),
            Ammo12g => d("12 gauge buckshot", "12GA", 1, 1, 20, Ammo, "Shotgun shells: eight pellets each."),
            Ammo9x39 => d("9x39 SP-5 rounds", "9x39", 1, 1, 40, Ammo, "Heavy subsonic rounds for the VSS."),
            Ammo9x18 => d("9x18 PM rounds", "9x18", 1, 1, 50, Ammo, "Ammunition for the PM pistol."),
            Ak74m => d("AK-74M assault rifle", "AK-74M", 5, 2, 1, Weapon, "5.45x39, 30-round magazine, auto and semi."),
            Aks74u => d("AKS-74U carbine", "AKS-74U", 4, 2, 1, Weapon, "5.45x39, 30 rounds, auto and semi. Short, handy and loud."),
            Rpk74 => d("RPK-74 light machine gun", "RPK-74", 6, 2, 1, Weapon, "5.45x39, 45-round magazine, auto and semi. Heavy, steady and in no hurry."),
            Saiga12 => d("Saiga-12 shotgun", "SAIGA-12", 5, 2, 1, Weapon, "12 gauge, 8-round magazine, a shell every time you pull the trigger."),
            Vityaz => d("PP-19-01 submachine gun", "PP-19-01", 4, 2, 1, Weapon, "9x19, 30-round magazine, auto and semi. Quick, flat and easy to hold."),
            Stechkin => d("Stechkin APS pistol", "APS", 2, 1, 1, Weapon, "9x18, 20-round magazine. A pistol with a full-auto setting."),
            M4 => d("M4A1 carbine", "M4A1", 5, 2, 1, Weapon, "5.56x45, 30-round magazine, auto and semi. American, light and very straight."),
            L85 => d("L85A2 rifle", "L85A2", 5, 2, 1, Weapon, "5.56x45, 30-round magazine, auto and semi. British. Takes the same magazines as the M4A1."),
            No4 => d("Lee-Enfield rifle", "SMLE", 6, 2, 1, Weapon, ".303, 10-round magazine, bolt action. British. One shot, one round the bolt, and it carries for ever."),
            No4Mag => d(".303 10-round magazine", "10 RD", 1, 1, 1, Magazine, ".303. For the Lee-Enfield."),
            Ammo303 => d(".303 rounds", ".303", 1, 1, 40, Ammo, "Big old rimmed rounds for the Lee-Enfield."),
            M1911 => d("M1911A1 pistol", "M1911", 2, 1, 1, Weapon, ".45 ACP, 7-round magazine. American. Seven is usually enough."),
            Mp5 => d("MP5A3 submachine gun", "MP5", 4, 2, 1, Weapon, "9x19, 30-round magazine, auto and semi. German, and as steady as they come."),
            Sterling => d("L34A1 silenced Sterling", "STERLING", 4, 2, 1, Weapon, "9x19, 34-round magazine out of the side, auto and semi. British, and silenced as it was built."),
            M4Mag => d("5.56 30-round magazine", "30 RD", 1, 2, 1, Magazine, "5.56x45. For the M4A1."),
            M1911Mag => d("M1911 7-round magazine", "7 RD", 1, 1, 1, Magazine, ".45 ACP. For the M1911A1."),
            Mp5Mag => d("MP5 30-round magazine", "30 RD", 1, 2, 1, Magazine, "9x19. For the MP5."),
            SterlingMag => d("Sterling 34-round magazine", "34 RD", 1, 2, 1, Magazine, "9x19. For the Sterling."),
            Ammo556 => d("5.56x45 rounds", "5.56", 1, 1, 60, Ammo, "Ammunition for the M4A1."),
            Ammo45 => d(".45 ACP rounds", ".45", 1, 1, 50, Ammo, "Fat, slow pistol rounds for the M1911A1."),
            SaigaMag => d("Saiga 8-shell magazine", "8 SH", 1, 2, 1, Magazine, "12 gauge. For the Saiga-12."),
            VityazMag => d("PP-19-01 30-round magazine", "30 RD", 1, 2, 1, Magazine, "9x19. For the PP-19-01."),
            StechkinMag => d("APS 20-round magazine", "20 RD", 1, 1, 1, Magazine, "9x18, twenty rounds. For the Stechkin."),
            Mr133 => d("MR-133 shotgun", "MR-133", 5, 1, 1, Weapon, "12 gauge pump action, 6 in the tube."),
            Vss => d("VSS Vintorez", "VSS", 5, 2, 1, Weapon, "9x39 suppressed rifle, 10 rounds, auto and semi."),
            Slr => d("L1A1 self-loading rifle", "L1A1", 5, 2, 1, Weapon, "7.62x51, 20-round magazine, semi only. Reaches further than anything else here."),
            Ammo762x51 => d("7.62x51 rounds", "7.62N", 1, 1, 40, Ammo, "Full-power rifle ammunition for the L1A1."),
            RailCover => d("L1A1 railed top cover", "COVER", 2, 1, 1, Part, "Replaces the L1A1's pressed cover. Sights go on it."),
            SlrMag30 => d("7.62x51 30-round magazine", "30 RD", 1, 2, 1, Magazine, "For the L1A1. Made for the machine gun: long, heavy and slower to change."),
            BlackFurniture => d("L1A1 synthetic furniture", "FURN", 3, 1, 1, Part, "Stock, grip and handguards in ribbed black plastic, for the L1A1."),
            Makarov => d("PM pistol", "PM", 2, 1, 1, Weapon, "9x18, 8-round magazine."),
            Hatchet => d("Hatchet", "AXE", 2, 1, 1, Tool, "Chops trees. Also a weapon."),
            Pickaxe => d("Pickaxe", "PICK", 3, 1, 1, Tool, "Breaks rock and ore."),
            Bandage => d("Bandage", "BAND", 1, 1, 5, Medical, "Stops light bleeding. 2.5 s."),
            Medkit => d("Medkit", "MED", 1, 2, 1, Medical, "Mends wounded flesh and stops light bleeding, until it runs out. 4 s a go."),
            Tourniquet => d("Tourniquet", "TQ", 1, 1, 3, Medical, "Stops heavy bleeding on an arm or a leg. 3 s."),
            ClottingGauze => d("Clotting gauze", "CLOT", 1, 1, 3, Medical, "Stops any bleeding, anywhere on the body. 4 s."),
            Splint => d("Splint", "SPLINT", 1, 2, 1, Medical, "Sets a broken arm or leg. 6 s."),
            Painkillers => d("Painkillers", "PAIN", 1, 1, 1, Medical, "Dulls pain for four minutes. 2 s."),
            SurgicalKit => d("Surgical kit", "SURG", 2, 1, 1, Medical, "Brings a ruined limb back into use. 14 s."),
            SalineDrip => d("Saline drip", "DRIP", 1, 2, 1, Medical, "Replaces lost blood. 8 s."),
            Adrenaline => d("Adrenaline pen", "ADREN", 1, 1, 1, Medical, "A minute of strength with no pain, then you pay for it. 1.5 s."),
            Ammo762Ap => d("7.62x39 AP rounds", "7.62AP", 1, 1, 60, Ammo, "Hardened core: goes through plates. Fits the AKM."),
            Ammo545Ap => d("5.45x39 AP rounds", "5.45AP", 1, 1, 60, Ammo, "Hardened core: goes through plates. Fits the AK-74M and AKS-74U."),
            Ammo12gSlug => d("12 gauge slugs", "SLUG", 1, 1, 20, Ammo, "One heavy lead slug a shell. Reaches where buckshot can't."),
            Suppressor762 => d("7.62 suppressor", "SUP 7.62", 2, 1, 1, Part, "For the AKM. A third of the noise, no flash, a little less kick."),
            Suppressor545 => d("5.45 suppressor", "SUP 5.45", 2, 1, 1, Part, "For the AK-74M and AKS-74U. A third of the noise and no flash."),
            SuppressorPistol => d("Pistol suppressor", "SUP 9", 2, 1, 1, Part, "For the P38 and the PM. A third of the noise and no flash."),
            MuzzleBrake => d("Two-port muzzle brake", "BRAKE", 1, 1, 1, Part, "For the AKM. A fifth less climb, but louder."),
            Choke => d("Full choke", "CHOKE", 1, 1, 1, Part, "For the MR-133. Keeps the pattern tight: buckshot reaches half as far again."),
            RailHandguard => d("Railed handguard", "RAILS", 2, 1, 1, Part, "For the AKM. Aluminium, with rails for a foregrip."),
            Foregrip => d("Vertical foregrip", "GRIP", 1, 1, 1, Part, "For the AKM's railed handguard. Less climb, quicker to swing."),
            SideRail => d("Sight mount", "MOUNT", 2, 1, 1, Part, "A rail that clamps to the receiver of most rifles and submachine guns. Sights go on it."),
            RedDot => d("Micro red dot", "RED DOT", 1, 1, 1, Part, "Quick to pick up. Needs a sight mount on most guns; fits the M4 and MR-133 as they are."),
            PrismSight => d("4x prism sight", "4x", 2, 1, 1, Part, "Four times magnification with drop marks. Needs a sight mount on most guns."),
            RubberGrip => d("Rubber pistol grip", "R-GRIP", 1, 1, 1, Part, "For the AKM. Quicker to bring up."),
            FoldingStock => d("Folding metal stock", "STOCK", 2, 1, 1, Part, "For the AKM. Straighter recoil, and a little lighter to handle."),
            PolymerMag => d("7.62 polymer magazine", "PMAG", 1, 2, 1, Magazine, "30 rounds for the AKM. Lighter, and quicker to change."),
            Mag762x45 => d("7.62 45-round magazine", "45 RD", 1, 2, 1, Magazine, "For the AKM. Long, heavy and slower to change."),
            Mag545x45 => d("5.45 45-round magazine", "45 RD", 1, 2, 1, Magazine, "For the AK-74M and AKS-74U. Long, heavy and slower to change."),
            VssMag20 => d("9x39 20-round magazine", "20 RD", 1, 2, 1, Magazine, "For the VSS. Twice as many as the short one."),
            MagAkm => d("AKM 30-round magazine", "30 RD", 1, 2, 1, Magazine, "7.62x39. For the AKM."),
            Mag545x30 => d("5.45 30-round magazine", "30 RD", 1, 2, 1, Magazine, "5.45x39. For the AK-74M and AKS-74U."),
            VssMag10 => d("VSS 10-round magazine", "10 RD", 1, 1, 1, Magazine, "9x39. For the VSS."),
            SlrMag20 => d("L1A1 20-round magazine", "20 RD", 1, 2, 1, Magazine, "7.62x51. For the L1A1."),
            PistolMag => d("P38 magazine", "8 RD", 1, 1, 1, Magazine, "9x19, eight rounds. For the P38."),
            MakarovMag => d("PM magazine", "8 RD", 1, 1, 1, Magazine, "9x18, eight rounds. For the PM."),
            ShellTube => d("Shell tube extension", "+2 TUBE", 2, 1, 1, Part, "For the MR-133. Two more shells in the tube."),
            WeaponLight => d("Weapon light", "LIGHT", 1, 1, 1, Part, "Fits any rifle or shotgun. L switches it on, and everyone can see it."),
            FragGrenade => d("Frag grenade", "FRAG", 1, 1, 1, Ammo, "Hold V, let go to throw. 3.6 s fuse, deadly to 5 m, dangerous to 15."),
            SmokeGrenade => d("Smoke grenade", "SMOKE", 1, 1, 1, Ammo, "Hold N, let go to throw. Hides a street's width for 25 seconds."),
            HoloSight => d("Holographic sight", "HOLO", 1, 1, 1, Part, "A ring and a dot in a wide window. Settles quicker than the irons, and holds steadier than the red dot."),
            LongScope => d("6x rifle scope", "6x", 3, 1, 1, Part, "Six times magnification with drop marks. Slow to bring up, and at its best lying down."),
            Brake556 => d("5.56 muzzle brake", "BRAKE", 1, 1, 1, Part, "For the M4 and the L85. A fifth less climb, but louder."),
            Bipod => d("Folding bipod", "BIPOD", 2, 1, 1, Part, "Clamps under the barrel. Halves the kick when you're lying down or resting the gun on something."),
            HandStop => d("Hand stop", "STOP", 1, 1, 1, Part, "Under the handguard. Something for the front hand to pull against: less climb and quicker to swing."),
            LaserSight => d("Laser sight", "LASER", 1, 1, 1, Part, "Fits any rifle or shotgun. Tighter shooting from the hip."),
            CannedStew => d("Canned stew", "STEW", 1, 1, 1, Food, "+45 energy."),
            EmptyBottle => d("Empty bottle", "BOTTLE", 1, 2, 1, Resource, "Fill it at the lake."),
            LakeWater => d("Lake water", "LAKE", 1, 2, 1, Food, "+40 hydration, and stomach cramps. Boil it at a fire first."),
            HotStew => d("Hot stew", "HOT", 1, 1, 1, Food, "+70 energy, +10 hydration, and eases pain."),
            PineTea => d("Pine needle tea", "TEA", 1, 2, 1, Food, "+45 hydration, +8 energy, and eases pain."),
            Crackers => d("Crackers", "CRACK", 1, 1, 3, Food, "+20 energy, -5 hydration."),
            Water => d("Water bottle", "WATER", 1, 2, 1, Food, "+50 hydration."),
            SlingBag => d("Sling bag", "SLING", 3, 3, 1, Backpack, "4x3 storage."),
            HikingPack => d("Canvas rucksack", "CANVAS", 3, 4, 1, Backpack, "5x5 storage. Carries 4 kg more comfortably."),
            AssaultPack => d("Assault pack", "ASSAULT", 4, 4, 1, Backpack, "5x6 storage. Carries 5 kg more comfortably."),
            RaidPack => d("Raid pack", "RAID", 4, 5, 1, Backpack, "6x7 storage. Carries 7 kg more comfortably."),
            FieldRucksack => d("Field rucksack", "FIELD", 5, 5, 1, Backpack, "7x8 storage. Carries 9 kg more comfortably."),
            DuffelBag => d("Duffel bag", "DUFFEL", 5, 3, 1, Backpack, "8x6 storage, but no help with the weight."),
            ChestRig => d("Chest rig", "RIG", 3, 2, 1, Rig, "4x2 quick-access storage. Carries 3 kg more comfortably."),
            TacticalVest => d("Tactical vest", "VEST", 3, 3, 1, Rig, "5x2 storage. Soft armour, chest and stomach: stops pistol rounds."),
            PlateCarrier => d("Plate carrier", "PLATES", 3, 3, 1, Rig, "5x3 storage. Steel plates over the chest: stops most rifle rounds."),
            ArmorCarrier => d("Armour carrier", "ARMOUR", 3, 3, 1, Rig, "4x2 storage. Ceramic plates, chest and stomach: the most you can wear."),
            SteelHelmet => d("Steel helmet", "STEEL", 2, 2, 1, Helmet, "Turns pistol rounds, buckshot and splinters."),
            CompositeHelmet => d("Composite helmet", "HELMET", 2, 2, 1, Helmet, "Light. Slows rifle rounds, stops most others."),
            AssaultHelmet => d("Assault helmet", "ASSAULT", 2, 2, 1, Helmet, "Titanium with a visor. Stops common rifle rounds while it's whole."),
            Cash => d("Banknotes", "CASH", 1, 1, 500, Valuable, "Old money. Traders still count it."),
            Wristwatch => d("Wristwatch", "WATCH", 1, 1, 1, Valuable, "Mechanical, still ticking. Good barter."),
            GoldChain => d("Gold chain", "GOLD", 1, 1, 3, Valuable, "Rare. Worth a lot to the right trader."),
            Batteries => d("Batteries", "BATT", 1, 1, 8, Electronics, "AA cells. Torches, radios, barter."),
            CircuitBoard => d("Circuit board", "PCB", 1, 1, 4, Electronics, "Salvaged electronics. Crafting and barter."),
            FuelCan => d("Jerrycan", "FUEL", 2, 2, 1, Resource, "Five litres of petrol. Runs a generator for a night."),
            ChemistKey => d("Chemist's key", "CHEMIST", 1, 1, 1, Key, "Opens medicine cabinets in chemists' shops."),
            CrateKey => d("Padlock key", "PADLOCK", 1, 1, 1, Key, "Opens the gun crates scavs keep on Market Row."),
            SafeKey => d("Iron safe key", "SAFE", 1, 1, 1, Key, "Rare. Opens the iron safes behind shop counters."),
            DogTag => d("Garrison tag", "TAG", 1, 1, 10, Valuable, "A soldier's name, number and blood group."),
            IntelFolder => d("Intel folder", "INTEL", 2, 1, 1, Valuable, "Scav orders and maps. Someone will pay for these."),
            other => crate::gear::find(other).map_or_else(|| crate::goods::find(other).def(), |w| w.def()),
        }
    }

    /// The longer write-up shown when you examine an item.
    pub fn lore(self) -> &'static str {
        use ItemId::*;
        match self {
            Wood => "Split pine logs, dry enough to burn. The backbone of any base: foundations, walls, floors and doors all start here.",
            Stone => "Fist-sized chunks of granite broken off the outcrops with a pickaxe. Goes into foundations, campfires and the workbench.",
            Fiber => "Long grass stripped and twisted by hand. Spun into cloth, and binds tool heads and sleeping bags together.",
            Cloth => "Coarse hand-woven fabric. Cut into bandages, stitched into rigs and packs, or rolled into a sleeping bag.",
            IronOre => "Rust-red rock from the outcrops. Worthless as it is, until a workbench smelts it into metal parts.",
            MetalParts => "Springs, pins, plates and screws. Every door hinge, every round of ammunition and every gun you build needs them.",
            Ammo762 => "7.62x39mm full metal jacket. The heavy, dependable round the AK was built around: it hits hard and drops quickly at range.",
            Ammo9 => "9x19mm Parabellum. A light, flat-shooting pistol round, best inside fifty metres.",
            Rifle => "A stamped-receiver AKM in 7.62x39mm. Crude, heavy and nearly unbreakable. With it in your hands, press K to strip and refit it: muzzle devices, railed handguards, grips, stocks, magazines and a red dot.",
            Pistol => "A wartime double-action service pistol in 9x19mm with an 8-round magazine. Quick to draw and quick to reload, for when the rifle runs dry.",
            Ammo545 => "5.45x39mm with a steel core. Small, fast and flat-shooting: less punch than 7.62, but far less recoil and lighter to carry.",
            Ammo12g => "12 gauge 8.5mm buckshot. Eight lead pellets a shell: devastating up close, useless past forty metres.",
            Ammo9x39 => "9x39mm SP-5 subsonic. A heavy bullet moving slowly, so it stays quiet through a suppressor and still hits hard.",
            Ammo9x18 => "9x18mm Makarov. The old Soviet pistol round: cheap, common and short on punch.",
            Ak74m => "The Russian army's AK-74M in 5.45x39mm, with a folding polymer stock and a side rail. Controllable on full auto and accurate in short bursts.",
            Aks74u => "A cut-down AKS-74U with a folding wire stock and an OKP-7 reflex sight. Short enough for rooms and vehicles, loud and lively on full auto.",
            Rpk74 => "The RPK-74: a Kalashnikov with a long heavy barrel, a bipod and a magazine that goes on and on. Built to sit at one end of a street and own the other. This one still has its laminated birch.",
            Saiga12 => "A Saiga-12, which is what you get when somebody asks a Kalashnikov to be a shotgun. Eight shells in a box, and all of them as fast as your finger. It climbs. Hold on.",
            Vityaz => "The PP-19-01 Vityaz, a police submachine gun on a short Kalashnikov receiver. Takes ordinary 9x19, hardly moves in your hands, and won't do much past the end of the road.",
            Stechkin => "The Stechkin APS, made for tank crews who'd have to climb out and fight. Twenty rounds of 9x18, and a selector that goes one further than a pistol's should.",
            SaigaMag => "Eight shells in a fat plastic box. Load it with buckshot, or slugs, and remember which.",
            M4 => "The M4A1, shipped over by the thousand before the ports shut. It hardly climbs, it reaches further than you'd think, and it likes to be kept clean.",
            L85 => "The L85A2, the British Army's own: magazine behind the trigger, so a full-length barrel in something you can swing round a doorway. Heavy, and very straight.",
            No4 => "The Lee-Enfield, Mark Three. Your great-grandfather could get fifteen aimed shots off in a minute with one of these. Start with one.",
            No4Mag => "Ten .303, stacked just so, so the rims don't catch.",
            Ammo303 => ".303 British. It went through two wars and most of an empire's deer.",
            M1911 => "The M1911A1. Somebody's grandfather brought it home and never mentioned it. One big slow .45 does what two nines do.",
            Mp5 => "The MP5A3, out of a police locker. It fires from a closed bolt, so the first round goes exactly where the rest will.",
            Sterling => "The Sterling L34A1: the gun every British driver, signaller and cook carried for forty years, with a silencer for a barrel. You hear the bolt and not much else. The magazine comes out of the left, so mind the door frames.",
            M4Mag => "A light alloy box for thirty 5.56. Dents if you kneel on it.",
            M1911Mag => "Seven fat .45s in a single row.",
            Mp5Mag => "Thirty 9x19 in a gentle curve.",
            SterlingMag => "Thirty-four 9x19 on two little rollers. The best magazine anybody ever made, and it goes in sideways.",
            Ammo556 => "5.56x45mm. Small, fast and flat, and light enough to carry a lot of.",
            Ammo45 => ".45 ACP. Heavy and slow: hits hard up close, and armour hardly notices it.",
            VityazMag => "A slim box for thirty 9x19. Nearly straight, because the rounds are.",
            StechkinMag => "Twenty short rounds in two rows. It gets stiff after fifteen.",
            Mr133 => "A Russian MR-133 pump-action 12 gauge with a wooden stock and pump. Holds six shells in the tube. Rack it, point it, end the argument.",
            Slr => "The L1A1, the old British service rifle: walnut, blued steel and a full-power 7.62x51 round. It came out of a farmhouse gun cabinet, not an armoury. One shot at a time, and one is usually enough, but it kicks and it's as long as a fence post.",
            Ammo762x51 => "7.62x51mm ball. Twice the powder of the short 7.62: it shoots flatter, hits harder and goes through timber, car doors and most plates.",
            RailCover => "A machined cover for the L1A1 with a rail down its spine. It slides in where the pressed one was, and holds its zero.",
            SlrMag30 => "Thirty rounds of 7.62x51 in a deep curved box, meant for the light machine gun version. It fits the rifle, if you can carry it.",
            BlackFurniture => "The later pattern of L1A1 stock, grip and handguards, in ribbed black plastic. Lighter than walnut and it doesn't swell in the rain.",
            Vss => "The VSS Vintorez: an integrally suppressed rifle in 9x39mm with a skeleton stock. Quiet, hard-hitting and made for close-in work.",
            Makarov => "The Makarov PM: the Soviet officer's pistol in 9x18mm. Simple, reliable and everywhere. Eight rounds in the grip.",
            Hatchet => "A forged hatchet on a hickory handle. Fells trees for wood, and does real damage up close in a pinch.",
            Pickaxe => "A heavy steel pick. Breaks boulders for stone, and the rusty outcrops for iron ore.",
            Bandage => "Sterile gauze, rolled tight. Stops the slow bleeding from grazes and shallow wounds, but a spurting one will soak straight through it.",
            Medkit => "A green first-aid tin: dressings, sutures and antiseptic. Works on one wound at a time until the tin is empty. It can't set a bone or stop heavy bleeding.",
            Tourniquet => "A webbing strap and a windlass. High and tight on an arm or a leg, and the bleeding stops. No use on the head, chest or stomach.",
            ClottingGauze => "Gauze soaked in a clotting agent. Pack it into the wound and lean on it. The only thing that stops heavy bleeding from the body.",
            Splint => "Two padded aluminium strips and a roll of tape. Enough to put weight on a broken leg, or to hold a rifle with a broken arm.",
            Painkillers => "Strong tablets in a brown glass bottle. They don't mend anything, but with a few inside you a broken leg will still run.",
            SurgicalKit => "Clamps, a scalpel, sutures and a head torch. Find somewhere quiet: it takes a while, and you'll want both hands.",
            SalineDrip => "A bag of saline and a line. Brings your blood volume back up after a bad wound, before the shakes and the grey edges take you.",
            Adrenaline => "A field injector. For a minute nothing hurts and you don't tire. After that your body wants it all back.",
            Ammo762Ap => "7.62x39mm with a hardened steel core. Kicks a little harder and does a little less to flesh, but plates won't save anyone from it.",
            Ammo545Ap => "5.45x39mm with a long hardened core. Rare, and worth saving for men in armour.",
            Ammo12gSlug => "A single one-ounce lead slug. Turns a shotgun into a rough rifle: slow, heavy and final out to a hundred metres.",
            Suppressor762 => "A welded stack of baffles in a heavy steel tube, with a knurled collar to lock it on. The crack of the bullet is still there, but nobody can tell where it came from.",
            Suppressor545 => "A fluted aluminium suppressor made for the small fast 5.45. It takes the bark and the flash off, and hardly changes the balance.",
            SuppressorPistol => "A short pistol can. Threads onto the barrel and turns a shot into a loud cough.",
            MuzzleBrake => "A machined steel brake with two big side ports. Sends the gas sideways to hold the muzzle down, and deafens whoever is standing next to you.",
            Choke => "A screw-in full choke. Squeezes the shot as it leaves the barrel so the pattern stays together for longer.",
            RailHandguard => "An aluminium handguard with rails all round, in place of the AKM's wooden one. Cooler to hold in a long fight, and there's somewhere to put a grip.",
            Foregrip => "A stubby vertical grip with a storage plug. Gives your left hand something to pull on when the muzzle wants to climb.",
            SideRail => "A bracket that locks onto the dovetail on the left of the receiver and carries a rail over the top. Comes off with one lever and goes back in the same place.",
            RedDot => "A compact tube sight with a small bright dot. Both eyes open, dot on the target, squeeze.",
            PrismSight => "A rugged fixed-power sight with an etched reticle: a chevron for a hundred metres and bars below it for the drop. Slower to bring up close in.",
            RubberGrip => "A hand-filling moulded grip at a better angle than the old bakelite one.",
            FoldingStock => "A tubular metal stock with a rubber pad and a cheek rest. Puts the recoil straight back into your shoulder.",
            PolymerMag => "A reinforced plastic magazine. Drops free, doesn't dent and doesn't rattle.",
            Mag762x45 => "The light machine gun's magazine: forty-five rounds in one long curve. You'll know it's there when you go prone.",
            Mag545x45 => "Forty-five rounds of 5.45 in one long bakelite curve. Fewer reloads, slower ones.",
            VssMag20 => "A twenty-round polymer magazine for the Vintorez. Ten was never enough.",
            MagAkm => "Stamped steel, thirty rounds, with ribs down its sides and most of its finish gone. Press rounds into it and it does the rest.",
            Mag545x30 => "Plum-coloured polymer, thirty rounds. Lighter than the steel ones, and it doesn't rust.",
            VssMag10 => "Ten heavy subsonic rounds in a short, square box. It lies flat in a pocket.",
            SlrMag20 => "A straight steel box for twenty full-power rounds. The floor plate has somebody's initials scratched in it.",
            PistolMag => "Eight rounds in a single stack, with holes down the side to count them by.",
            MakarovMag => "Eight short rounds. The spring is stiffer than you'd think: mind your thumb.",
            ShellTube => "A tube, a stronger spring and a clamp to hold it to the barrel. Two more shells before you have to feed it.",
            WeaponLight => "A thousand lumens in a hard aluminium body, clamped by the barrel. Rooms and cellars stop being a problem. Being seen becomes one.",
            FragGrenade => "A smooth steel egg with a notched wire coil inside. Get behind something solid: the pieces fly further than you can throw it.",
            SmokeGrenade => "A grey can that pours out thick smoke. Cross a road behind it, or break off a fight that's going badly.",
            HoloSight => "Battery box, hood and two panes of glass. The ring is easy to find with your heart going, and the dot in the middle of it does the rest.",
            LongScope => "A hunting scope from before, with somebody's tape still on the bell. Everything past two hundred metres gets a good deal closer, and everything nearer than fifty is a blur.",
            Brake556 => "Three slanted chambers cut in a steel sleeve. It holds a small rifle almost flat, and whoever's beside you will hate it.",
            Bipod => "Two sprung legs that fold along the barrel. Get down behind it and let the ground take the kick.",
            HandStop => "A short raked hook in hard polymer. It tells your hand where to be in the dark, and stops it sliding forward.",
            LaserSight => "A visible red laser in a tan housing, clamped by the barrel. Puts a dot where the gun points, so you needn't get the sights up in a doorway.",
            CannedStew => "Beef stew in a dented tin, years past its date and still the best meal you'll find out here.",
            EmptyBottle => "A plastic bottle with its cap still on. You'd never have kept one before the war.",
            LakeWater => "Cold, brown and full of things that swim. Boil it at a campfire and it's as good as any.",
            HotStew => "The same tin, heated on the embers. It makes all the difference.",
            PineTea => "Water boiled with green pine needles. Sharp, a bit like lemon, and good for you.",
            Crackers => "Dry army crackers. Filling enough, but they leave you thirsty.",
            Water => "A litre of clean water in a plastic bottle. Drink before you're thirsty.",
            SlingBag => "A small canvas sling bag: better than pockets alone. Drop it on the backpack slot to wear it.",
            HikingPack => "An old Soviet-pattern canvas rucksack with leather straps and two front pockets. Patched, faded and still going.",
            AssaultPack => "A three-day assault pack in digital camouflage, covered in webbing. Sits high and tight, so it rides well when you run.",
            RaidPack => "An olive military raid pack with a padded harness. Room for everything a long raid turns up, and it spreads the weight well.",
            FieldRucksack => "A big army field rucksack with a stiff frame and webbing on every side. The most you can carry and still move, and the frame takes a lot of the weight off your shoulders.",
            DuffelBag => "An air force kit duffel. Enormous, but it hangs off one shoulder and bangs against your legs: no help at all with heavy loads.",
            ChestRig => "A webbing chest rig with magazine pouches. Its quick-access pockets keep ammunition and meds within reach.",
            TacticalVest => "A multicam plate vest with a row of rifle magazine pouches. Soft armour panels front and back take the edge off a hit.",
            PlateCarrier => "A black plate carrier with steel plates front and back, padded shoulder straps and webbing all over. Heavy, but it can stop a rifle round.",
            SteelHelmet => "A pressed steel shell older than the war, repainted more than once. It won't stop a rifle, but it has saved plenty of people from everything else.",
            CompositeHelmet => "A layered fibre helmet in faded camouflage, with rails nobody has lamps for any more. Light enough to forget you're wearing it.",
            AssaultHelmet => "A heavy titanium helmet with an armoured visor, made for going through doors first. The nearest thing to safety you can put on your head, and it weighs like it.",
            ArmorCarrier => "A coyote armour carrier with thick ceramic plates and only a few pouches. The best protection you'll find, and you'll feel every gram.",
            Cash => "Bundles of old banknotes. The country that printed them is gone, but traders still count them.",
            Wristwatch => "A mechanical wristwatch that still keeps time. Small, light and always worth something in a trade.",
            GoldChain => "A heavy gold chain, taken from someone's neck. Light, compact and worth a great deal to the right trader.",
            Batteries => "AA cells, mostly still holding a charge. Torches, radios and night-vision gear all run on them, so everyone wants them.",
            CircuitBoard => "A salvaged control board with its components intact. Wanted for crafting electronics, and by traders.",
            FuelCan => "A steel jerrycan with about five litres left in it. The petrol is old, but a generator isn't fussy. One can sees you through a night.",
            ChemistKey => "A small steel key on a ring with a green tag. It fits the medicine cabinets behind the counter in chemists' shops. It doesn't wear out, so keep it.",
            CrateKey => "Scavs lock their gun crates with the same padlock all over the valley, and this opens it. The yellow tag has a number nobody remembers.",
            SafeKey => "A heavy iron key as long as your finger. Shopkeepers locked their takings away with it when the town emptied. Whoever runs Market Row usually has it on them.",
            DogTag => "Two stamped steel plates on a ball chain, off a Garrison soldier. Someone might want to know who they were. Someone else might pay to know how many you have.",
            IntelFolder => "Scav orders, patrol routes and hand-drawn maps in a battered folder. Someone will pay well for what's in here.",
            other => crate::gear::find(other).map_or_else(|| crate::goods::find(other).lore(), |w| w.lore()),
        }
    }

    /// So many of them, in words for the middle of a sentence: "a medkit", "3 cans of stew".
    pub fn counted(self, n: u32) -> String {
        use ItemId::*;
        let of = |one: &str, many: &str| if n == 1 { format!("a {one}") } else { format!("{n} {many}") };
        match self {
            CannedStew => return of("can of stew", "cans of stew"),
            HotStew => return of("tin of hot stew", "tins of hot stew"),
            Crackers => return of("pack of crackers", "packs of crackers"),
            Water => return of("bottle of water", "bottles of water"),
            LakeWater => return of("bottle of lake water", "bottles of lake water"),
            PineTea => return of("bottle of pine tea", "bottles of pine tea"),
            ClottingGauze => return of("pack of clotting gauze", "packs of clotting gauze"),
            Painkillers => return of("pack of painkillers", "packs of painkillers"),
            _ => {}
        }
        let name = self.def().name;
        // Names stay as they are; ordinary words lose their capital.
        let first = name.split(' ').next().unwrap_or_default();
        let plain = first.chars().skip(1).all(|c| c.is_ascii_lowercase() || c == '\'' || c == '-') && self != DogTag;
        let name = if plain { name[..1].to_lowercase() + &name[1..] } else { name.to_string() };
        let mass = matches!(self, Wood | Stone | Cloth | Fiber | IronOre | Ammo12g | BlackFurniture) || name.ends_with('s');
        if mass {
            if n == 1 { name } else { format!("{n} {name}") }
        } else if n == 1 {
            // (An "L", an "M" and an "A" said by themselves start with a vowel.)
            let an = name.starts_with(['a', 'e', 'i', 'o', 'u', 'A', 'M', 'L']);
            format!("{} {name}", if an { "an" } else { "a" })
        } else {
            format!("{n} {name}s")
        }
    }

    /// How hard it is to come by: rare finds take longer to turn up when searching and get a
    /// gold border in the inventory.
    pub fn rarity(self) -> Rarity {
        use ItemId::*;
        match self {
            GoldChain | IntelFolder | SafeKey | Rifle | RaidPack | FieldRucksack | PlateCarrier | ArmorCarrier | AssaultHelmet | Ak74m | M4 | L85 | No4 | Ammo303 | Ammo556 | Rpk74 | Saiga12 | Vss | Slr | Ammo762x51 | SlrMag30 | Ammo9x39 | SurgicalKit | Adrenaline | Ammo762Ap | Ammo545Ap | Suppressor762 | Suppressor545 | PrismSight | LongScope | Mag762x45 | Mag545x45 | VssMag20 | RailHandguard => Rarity::Rare,
            Wristwatch | FuelCan | ChemistKey | CrateKey | CircuitBoard | Pistol | Medkit | HikingPack | ChestRig | Ammo762 | AssaultPack | DuffelBag | TacticalVest | SteelHelmet | CompositeHelmet | RailCover | BlackFurniture | Aks74u | M1911 | Mp5 | Sterling | M4Mag | No4Mag | M1911Mag | Mp5Mag | SterlingMag | Ammo45 | Vityaz | Stechkin | SaigaMag | VityazMag | StechkinMag | Mr133 | Ammo545 | ClottingGauze | SalineDrip | Painkillers | Ammo12gSlug | SuppressorPistol | MuzzleBrake | Choke | Foregrip | SideRail | RedDot | HoloSight | Brake556 | Bipod | HandStop | RubberGrip | FoldingStock | PolymerMag | ShellTube | WeaponLight | LaserSight | FragGrenade | SmokeGrenade => Rarity::Uncommon,
            other => if let Some(w) = crate::gear::find(other) { w.rarity() } else if crate::goods::knows(other) { crate::goods::find(other).rarity() } else { Rarity::Common },
        }
    }

    /// What one is worth, in old banknotes (what traders charge and pay is worked out from this).
    pub fn value(self) -> u32 {
        use ItemId::*;
        match self {
            Cash | Wood | Stone | Fiber => 1,
            IronOre => 3,
            Cloth => 4,
            MetalParts => 8,
            Ammo9 | Ammo9x18 => 2,
            Ammo762 | Ammo545 | Ammo12g => 4,
            Ammo556 => 5,
            Ammo303 => 8,
            Ammo45 => 3,
            Ammo12gSlug => 6,
            Ammo9x39 | Ammo762x51 => 9,
            Ammo762Ap | Ammo545Ap => 11,
            Rifle => 900,
            Ak74m => 1000,
            Aks74u => 800,
            Mr133 => 480,
            Rpk74 => 1500,
            Saiga12 => 980,
            Vityaz => 820,
            M4 => 1350,
            L85 => 1300,
            No4 => 1100,
            No4Mag => 45,
            M1911 => 320,
            Mp5 => 980,
            Sterling => 700,
            M4Mag => 65,
            M1911Mag => 25,
            Mp5Mag => 50,
            SterlingMag => 50,
            Stechkin => 360,
            SaigaMag => 60,
            VityazMag => 45,
            StechkinMag => 30,
            Vss => 1700,
            Slr => 1450,
            Pistol => 180,
            Makarov => 170,
            Hatchet | Pickaxe => 60,
            Bandage => 15,
            Tourniquet => 30,
            Splint => 40,
            ClottingGauze => 45,
            Painkillers => 60,
            Medkit => 120,
            SalineDrip => 140,
            Adrenaline => 160,
            SurgicalKit => 320,
            PolymerMag => 60,
            MagAkm | Mag545x30 => 38,
            VssMag10 => 90,
            SlrMag20 => 70,
            PistolMag => 18,
            MakarovMag => 16,
            RubberGrip => 80,
            SideRail => 90,
            Choke => 110,
            Foregrip | ShellTube => 120,
            MuzzleBrake => 130,
            FoldingStock => 160,
            WeaponLight => 180,
            SuppressorPistol => 200,
            LaserSight => 210,
            HoloSight => 310,
            LongScope => 620,
            Brake556 => 140,
            Bipod => 160,
            HandStop => 70,
            FragGrenade => 85,
            SmokeGrenade => 55,
            RedDot | Mag762x45 | Mag545x45 | SlrMag30 => 240,
            RailCover => 170,
            BlackFurniture => 150,
            RailHandguard => 260,
            VssMag20 => 320,
            Suppressor545 => 400,
            Suppressor762 => 420,
            PrismSight => 460,
            EmptyBottle => 3,
            LakeWater => 5,
            HotStew => 32,
            PineTea => 24,
            Crackers => 12,
            Water => 15,
            CannedStew => 25,
            SlingBag => 40,
            HikingPack => 120,
            ChestRig => 150,
            DuffelBag => 220,
            AssaultPack => 260,
            TacticalVest => 420,
            RaidPack => 480,
            FieldRucksack => 750,
            PlateCarrier => 900,
            ArmorCarrier => 1300,
            SteelHelmet => 160,
            CompositeHelmet => 480,
            AssaultHelmet => 1100,
            Batteries => 30,
            CircuitBoard => 90,
            Wristwatch => 140,
            GoldChain => 320,
            DogTag => 95,
            IntelFolder => 450,
            FuelCan => 110,
            ChemistKey => 180,
            CrateKey => 240,
            SafeKey => 650,
            other => crate::gear::find(other).map_or_else(|| crate::goods::find(other).value(), |w| w.value()),
        }
    }

    /// Inner grid size for containers you can wear.
    pub fn grid(self) -> Option<(u8, u8)> {
        match self {
            ItemId::SlingBag => Some((4, 3)),
            ItemId::HikingPack => Some((5, 5)),
            ItemId::AssaultPack => Some((5, 6)),
            ItemId::RaidPack => Some((6, 7)),
            ItemId::FieldRucksack => Some((7, 8)),
            ItemId::DuffelBag => Some((8, 6)),
            ItemId::ChestRig => Some((4, 2)),
            ItemId::TacticalVest => Some((5, 2)),
            ItemId::PlateCarrier => Some((5, 3)),
            ItemId::ArmorCarrier => Some((4, 2)),
            _ => crate::gear::pouches(self).map(|r| (r[0].len() as u8, r.len() as u8)),
        }
    }

    /// Tile colour in the inventory screen, by category.
    pub fn tile_color(self) -> Color {
        match self.def().cat {
            Category::Resource => Color::srgb(0.20, 0.19, 0.16),
            Category::Ammo => Color::srgb(0.27, 0.24, 0.12),
            Category::Weapon => Color::srgb(0.13, 0.15, 0.17),
            Category::Tool => Color::srgb(0.19, 0.16, 0.13),
            Category::Medical => Color::srgb(0.30, 0.11, 0.11),
            Category::Food => Color::srgb(0.15, 0.21, 0.13),
            Category::Backpack | Category::Rig | Category::Helmet | Category::Armour | Category::Headset | Category::Mask | Category::Glasses => Color::srgb(0.17, 0.19, 0.13),
            Category::Valuable => Color::srgb(0.30, 0.25, 0.10),
            Category::Electronics => Color::srgb(0.10, 0.18, 0.24),
            Category::Part => Color::srgb(0.17, 0.17, 0.19),
            Category::Magazine => Color::srgb(0.20, 0.19, 0.14),
            Category::Key => Color::srgb(0.25, 0.19, 0.08),
            Category::Case => Color::srgb(0.13, 0.19, 0.18),
        }
    }

    /// Weight of one unit, in kg.
    pub fn weight(self) -> f32 {
        use ItemId::*;
        match self {
            // Building resources are kept light (a game choice, not a real weight), or gathering
            // enough to build would pin you to the spot.
            Wood => 0.1,
            Stone => 0.12,
            Fiber => 0.02,
            Cloth => 0.05,
            IronOre => 0.15,
            MetalParts => 0.08,
            Ammo762 => 0.016,
            Ammo9 => 0.012,
            Rifle => 3.6,
            Pistol => 0.95,
            Ammo545 => 0.011,
            Ammo12g => 0.045,
            Ammo9x39 => 0.023,
            Ammo9x18 => 0.010,
            Ak74m => 3.4,
            Aks74u => 2.7,
            Mr133 => 3.4,
            Rpk74 => 4.9,
            Saiga12 => 3.6,
            Vityaz => 2.9,
            M4 => 3.0,
            L85 => 3.9,
            No4 => 4.1,
            No4Mag => 0.16,
            Ammo303 => 0.025,
            M1911 => 1.1,
            Mp5 => 2.9,
            Sterling => 2.7,
            M4Mag => 0.12,
            M1911Mag => 0.07,
            Mp5Mag => 0.17,
            SterlingMag => 0.25,
            Ammo556 => 0.012,
            Ammo45 => 0.021,
            Stechkin => 1.02,
            SaigaMag => 0.25,
            VityazMag => 0.18,
            StechkinMag => 0.09,
            Vss => 2.6,
            Slr => 4.4,
            Ammo762x51 => 0.024,
            RailCover => 0.31,
            SlrMag30 => 0.45,
            BlackFurniture => 0.95,
            Makarov => 0.73,
            Hatchet => 0.9,
            Pickaxe => 2.2,
            Bandage => 0.05,
            Medkit => 0.6,
            Tourniquet => 0.1,
            ClottingGauze => 0.06,
            Splint => 0.35,
            Painkillers => 0.08,
            SurgicalKit => 0.7,
            SalineDrip => 0.55,
            Adrenaline => 0.04,
            Ammo762Ap => 0.017,
            Ammo545Ap => 0.012,
            Ammo12gSlug => 0.048,
            Suppressor762 => 0.55,
            Suppressor545 => 0.42,
            SuppressorPistol => 0.2,
            MuzzleBrake => 0.11,
            Choke => 0.09,
            RailHandguard => 0.48,
            Foregrip => 0.1,
            SideRail => 0.17,
            RedDot => 0.12,
            PrismSight => 0.41,
            RubberGrip => 0.11,
            FoldingStock => 0.52,
            PolymerMag => 0.19,
            MagAkm => 0.33,
            Mag545x30 => 0.23,
            VssMag10 => 0.12,
            SlrMag20 => 0.28,
            PistolMag => 0.08,
            MakarovMag => 0.05,
            Mag762x45 => 0.42,
            Mag545x45 => 0.3,
            VssMag20 => 0.18,
            ShellTube => 0.24,
            WeaponLight => 0.14,
            LaserSight => 0.1,
            HoloSight => 0.28,
            LongScope => 0.62,
            Brake556 => 0.1,
            Bipod => 0.34,
            HandStop => 0.05,
            FragGrenade => 0.38,
            SmokeGrenade => 0.5,
            CannedStew => 0.45,
            EmptyBottle => 0.05,
            LakeWater => 1.05,
            HotStew => 0.45,
            PineTea => 1.05,
            Crackers => 0.12,
            Water => 0.6,
            SlingBag => 0.5,
            HikingPack => 1.3,
            AssaultPack => 1.4,
            RaidPack => 2.4,
            FieldRucksack => 3.1,
            DuffelBag => 1.6,
            ChestRig => 1.1,
            TacticalVest => 4.2,
            PlateCarrier => 6.5,
            ArmorCarrier => 7.8,
            SteelHelmet => 1.3,
            CompositeHelmet => 1.4,
            AssaultHelmet => 3.6,
            Cash => 0.001,
            Wristwatch => 0.1,
            GoldChain => 0.05,
            Batteries => 0.025,
            CircuitBoard => 0.12,
            DogTag => 0.03,
            IntelFolder => 0.3,
            FuelCan => 4.4,
            ChemistKey | CrateKey => 0.03,
            SafeKey => 0.08,
            other => crate::gear::find(other).map_or_else(|| crate::goods::find(other).weight(), |w| w.weight()),
        }
    }

    pub fn magazine(self) -> Option<(u16, ItemId)> {
        match self {
            ItemId::Rifle => Some((30, ItemId::Ammo762)),
            ItemId::Pistol => Some((8, ItemId::Ammo9)),
            ItemId::Ak74m | ItemId::Aks74u => Some((30, ItemId::Ammo545)),
            ItemId::Mr133 => Some((6, ItemId::Ammo12g)),
            ItemId::Rpk74 => Some((45, ItemId::Ammo545)),
            ItemId::Saiga12 => Some((8, ItemId::Ammo12g)),
            ItemId::Vityaz => Some((30, ItemId::Ammo9)),
            ItemId::L85 => Some((30, ItemId::Ammo556)),
            ItemId::Stechkin => Some((20, ItemId::Ammo9x18)),
            ItemId::Vss => Some((10, ItemId::Ammo9x39)),
            ItemId::Slr => Some((20, ItemId::Ammo762x51)),
            ItemId::Makarov => Some((8, ItemId::Ammo9x18)),
            _ => crate::armoury::find(self).map(|g| (g.holds, g.rounds[0])),
        }
    }

    /// Every round a gun or a magazine takes, the ordinary one first.
    pub fn rounds(self) -> &'static [ItemId] {
        use ItemId::*;
        match self {
            Rifle | MagAkm | PolymerMag | Mag762x45 => &[Ammo762, Ammo762Ap],
            Ak74m | Aks74u | Rpk74 | Mag545x30 | Mag545x45 => &[Ammo545, Ammo545Ap],
            Mr133 | Saiga12 | SaigaMag => &[Ammo12g, Ammo12gSlug, Ammo12gFlechette],
            Vss | VssMag10 | VssMag20 => &[Ammo9x39],
            Slr | SlrMag20 | SlrMag30 => &[Ammo762x51, Ammo762x51Ap],
            Pistol | PistolMag | Vityaz | VityazMag => &[Ammo9, Ammo9Ap, Ammo9Hp],
            M4Mag | L85 => &[Ammo556, Ammo556Ap, Ammo556Hp],
            Makarov | MakarovMag | Stechkin | StechkinMag => &[Ammo9x18],
            _ if crate::mods::usual(self) != self => crate::mods::usual(self).rounds(),
            _ => crate::armoury::find(self).or_else(|| crate::armoury::magazine_of(self)).map_or(&[], |g| g.rounds),
        }
    }

    /// Doses, uses or points of healing in a fresh one, for medicine that isn't used up in one go.
    pub fn charges(self) -> Option<u16> {
        match self {
            ItemId::Medkit => Some(120),
            ItemId::Painkillers => Some(4),
            ItemId::SurgicalKit => Some(3),
            _ => None,
        }
    }

    /// Rifles and shotguns: they go in the primary and secondary slots.
    pub fn is_long_gun(self) -> bool {
        matches!(self, ItemId::Rifle | ItemId::Ak74m | ItemId::Aks74u | ItemId::Mr133 | ItemId::Vss | ItemId::Slr | ItemId::Rpk74 | ItemId::Saiga12 | ItemId::Vityaz | ItemId::L85) || crate::armoury::find(self).is_some_and(|g| !g.pistol())
    }

    /// Pistols: they go in the sidearm slot.
    pub fn is_handgun(self) -> bool {
        matches!(self, ItemId::Pistol | ItemId::Makarov | ItemId::Stechkin) || crate::armoury::find(self).is_some_and(|g| g.pistol())
    }
}

/// Every gun, for "fits" lists on ammunition.
#[rustfmt::skip]
pub const GUNS: [ItemId; 75] = [
    ItemId::L85, ItemId::No4, ItemId::Rifle, ItemId::Ak74m, ItemId::M4, ItemId::Mp5, ItemId::Sterling, ItemId::M1911, ItemId::Rpk74, ItemId::Aks74u, ItemId::Vityaz, ItemId::Slr, ItemId::Vss, ItemId::Mr133, ItemId::Saiga12, ItemId::Pistol, ItemId::Makarov, ItemId::Stechkin,
    ItemId::Tt33, ItemId::M9, ItemId::Deagle, ItemId::Skorpion, ItemId::Mp40, ItemId::Ppsh, ItemId::Ump, ItemId::Mp7, ItemId::Thompson, ItemId::Uzi, ItemId::Mac10, ItemId::M870, ItemId::M1014, ItemId::Coach, ItemId::Mosin, ItemId::Kar98, ItemId::Sv98, ItemId::Sks, ItemId::Garand, ItemId::M14, ItemId::Svd, ItemId::Aug, ItemId::Famas, ItemId::Hk416, ItemId::M16, ItemId::Ak15, ItemId::Ak104, ItemId::M249, ItemId::Mg3,
    ItemId::Ak74, ItemId::Ak101, ItemId::Ak103, ItemId::Ak105, ItemId::Ak12, ItemId::Rpk, ItemId::Saiga12k, ItemId::M4Cqb, ItemId::M16A2, ItemId::Hk417, ItemId::ThompsonM1, ItemId::M21, ItemId::M45, ItemId::Mp5Sd, ItemId::Mp5k, ItemId::AsVal, ItemId::Svds, ItemId::SawnOff, ItemId::Obrez, ItemId::M9130, ItemId::M590, ItemId::M870Short, ItemId::Pb,
    ItemId::P17, ItemId::Scar, ItemId::Vector, ItemId::G36, ItemId::Ax,
];

static NEXT_UID: AtomicU32 = AtomicU32::new(1);

/// After loading a save, make sure new items never reuse a loaded item's id.
pub fn reserve_uids_above(max: u32) {
    NEXT_UID.fetch_max(max + 1, Ordering::Relaxed);
}

/// You've got so good at it that you always know how many rounds are left (skills.rs).
pub static COUNTS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Item {
    pub uid: u32,
    pub id: ItemId,
    pub count: u16,
    pub rot: bool,
    /// Rounds in it (guns and magazines).
    pub loaded: u16,
    /// Which round is in it (guns and magazines; none means the ordinary one).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub round: Option<ItemId>,
    /// How many rounds you last saw in it, if you've looked and haven't fired since.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub known: Option<u16>,
    /// What's left of a medkit or a bottle of tablets (see `ItemId::charges`).
    #[serde(default)]
    pub charge: u16,
    /// Wear on guns and armour: 1 is new, 0 is scrap.
    #[serde(default = "new_condition")]
    pub condition: f32,
    /// Parts fitted to a gun in place of its factory ones (guns.rs).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub mods: Vec<ItemId>,
    /// What's in it, for a case (goods.rs).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inside: Option<Box<Grid>>,
}

fn new_condition() -> f32 {
    1.0
}

impl Item {
    pub fn new(id: ItemId, count: u16) -> Self {
        Self { uid: NEXT_UID.fetch_add(1, Ordering::Relaxed), id, count, rot: false, loaded: 0, round: None, known: None, charge: id.charges().unwrap_or(0), condition: 1.0, mods: Vec::new(), inside: crate::goods::inside(id) }
    }
    /// One of somebody else's, from their game to this one, with a number of our own on it and on
    /// everything in it.
    pub fn again(mut self) -> Self {
        self.uid = NEXT_UID.fetch_add(1, Ordering::Relaxed);
        self.inside = self.inside.map(|g| Box::new(g.again()));
        self
    }
    pub fn loaded(id: ItemId, rounds: u16) -> Self {
        let mut it = Self::new(id, 1);
        it.loaded = rounds;
        it
    }
    /// A gun as found: worn, more or less.
    pub fn found(id: ItemId, rounds: u16, rng: &mut impl rand::Rng) -> Self {
        let mut it = Self::loaded(id, rounds);
        it.condition = rng.random_range(0.45..0.92);
        it
    }
    /// You've just looked: you know what's in it.
    pub fn counted(mut self) -> Self {
        self.known = Some(self.loaded);
        self
    }
    /// The highest number on it or on anything in it.
    pub fn top_uid(&self) -> u32 {
        self.inside.iter().flat_map(|g| g.items.iter()).map(|p| p.item.top_uid()).fold(self.uid, u32::max)
    }
    /// Whether you know how many rounds are in it. (A loose magazine's top round shows, so an
    /// empty one is plain to see.)
    pub fn sure(&self) -> bool {
        self.known == Some(self.loaded) || self.loaded == 0 && crate::mags::holds(self.id).is_some() || COUNTS.load(Ordering::Relaxed)
    }
    /// How many rounds are in it, as far as you know, out of `cap`.
    pub fn rounds_known(&self, cap: u16) -> String {
        if self.sure() { format!("{}/{cap}", self.loaded) } else { format!("?/{cap}") }
    }
    /// How full a magazine is, by its weight in the hand: to the nearest quarter, or exactly if you've counted.
    pub fn heft(&self, cap: u16) -> f32 {
        let f = self.loaded as f32 / cap.max(1) as f32;
        if self.sure() || self.loaded == 0 { f.min(1.0) } else { ((f * 4.0).round() / 4.0).clamp(0.2, 1.0) }
    }
    /// The round in the gun, or the one it would load by default.
    pub fn round(&self) -> Option<ItemId> {
        self.round.filter(|r| self.id.rounds().contains(r)).or_else(|| self.id.rounds().first().copied())
    }
    /// What's left of it out of what it started with. (Saves from before charges existed say 0
    /// for a full one; a used-up one is thrown away.)
    pub fn charge_left(&self) -> Option<(u16, u16)> {
        self.id.charges().map(|max| (if self.charge == 0 { max } else { self.charge.min(max) }, max))
    }
    /// Everything it weighs: the stack, the rounds in it and the parts on it.
    pub fn weight(&self) -> f32 {
        self.id.weight() * self.count as f32 + self.round().map_or(0.0, |a| a.weight() * self.loaded as f32) + self.mods.iter().map(|m| m.weight()).sum::<f32>() + self.inside.as_ref().map_or(0.0, |g| g.weight())
    }
    pub fn size(&self) -> (u8, u8) {
        let d = self.id.def();
        if self.rot { (d.h, d.w) } else { (d.w, d.h) }
    }
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Placed {
    pub item: Item,
    pub x: u8,
    pub y: u8,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Grid {
    pub w: u8,
    pub h: u8,
    pub items: Vec<Placed>,
    /// The case this is the inside of, which only takes what it's for.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub only: Option<ItemId>,
    /// The rig or the pack this is, on you: how it's split into pouches (gear.rs).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub of: Option<ItemId>,
}

impl Grid {
    /// See `Item::again`.
    pub fn again(mut self) -> Self {
        for p in &mut self.items {
            p.item = p.item.clone().again();
        }
        self
    }
    pub fn new(w: u8, h: u8) -> Self {
        Self { w, h, items: Vec::new(), only: None, of: None }
    }

    /// The inside of a rig or a pack that somebody's wearing.
    pub fn worn(id: ItemId) -> Option<Self> {
        id.grid().map(|(w, h)| Self { of: Some(id), ..Self::new(w, h) })
    }

    /// Whose pouches it has.
    pub fn split(&self) -> Option<ItemId> {
        self.of.or(self.only).filter(|id| crate::gear::pouches(*id).is_some())
    }

    /// Put anything that lies across two pouches where it'll go, if there's room for it all. (In a
    /// game from before they had any.)
    pub fn settle(&mut self) {
        let Some(id) = self.split() else { return };
        if self.items.iter().any(|p| !crate::gear::in_one(id, p.x, p.y, p.item.size().0, p.item.size().1)) {
            self.tidy();
        }
    }

    /// Whether this is somewhere `id` can go at all.
    pub fn takes(&self, id: ItemId) -> bool {
        self.only.is_none_or(|case| crate::goods::takes(case, id))
    }

    pub fn at(&self, x: u8, y: u8) -> Option<usize> {
        self.items.iter().position(|p| {
            let (w, h) = p.item.size();
            x >= p.x && x < p.x + w && y >= p.y && y < p.y + h
        })
    }

    pub fn fits(&self, w: u8, h: u8, x: u8, y: u8) -> bool {
        if x as u16 + w as u16 > self.w as u16 || y as u16 + h as u16 > self.h as u16 {
            return false;
        }
        if self.split().is_some_and(|id| !crate::gear::in_one(id, x, y, w, h)) {
            return false;
        }
        !self.items.iter().any(|p| {
            let (pw, ph) = p.item.size();
            x < p.x + pw && p.x < x + w && y < p.y + ph && p.y < y + h
        })
    }

    /// Put an item with its top-left corner at (x, y). Merges into a matching stack under the cursor.
    pub fn place(&mut self, mut item: Item, x: u8, y: u8) -> Result<(), Item> {
        if !self.takes(item.id) {
            return Err(item);
        }
        if let Some(i) = self.at(x, y) {
            let p = &mut self.items[i];
            let max = p.item.id.def().stack;
            if p.item.id == item.id && max > 1 && p.item.count < max {
                let n = item.count.min(max - p.item.count);
                p.item.count += n;
                item.count -= n;
                return if item.count == 0 { Ok(()) } else { Err(item) };
            }
            return Err(item);
        }
        let (w, h) = item.size();
        if self.fits(w, h, x, y) {
            self.items.push(Placed { item, x, y });
            Ok(())
        } else {
            Err(item)
        }
    }

    /// Stack onto existing piles first, then the first free spot (trying both rotations).
    pub fn insert(&mut self, mut item: Item) -> Option<Item> {
        if !self.takes(item.id) {
            return Some(item);
        }
        let max = item.id.def().stack;
        if max > 1 {
            for p in self.items.iter_mut().filter(|p| p.item.id == item.id) {
                let n = item.count.min(max.saturating_sub(p.item.count));
                p.item.count += n;
                item.count -= n;
                if item.count == 0 {
                    return None;
                }
            }
        }
        while item.count > 0 {
            let mut piece = item.clone();
            piece.count = item.count.min(max);
            let mut placed = false;
            'search: for rot in [false, true] {
                piece.rot = rot;
                let (w, h) = piece.size();
                for y in 0..self.h {
                    for x in 0..self.w {
                        if self.fits(w, h, x, y) {
                            item.count -= piece.count;
                            if item.count > 0 {
                                piece.uid = Item::new(piece.id, 1).uid;
                            }
                            self.items.push(Placed { item: piece.clone(), x, y });
                            placed = true;
                            break 'search;
                        }
                    }
                }
            }
            if !placed {
                return Some(item);
            }
        }
        None
    }

    /// Cells taken up, out of all there are.
    pub fn used(&self) -> (u16, u16) {
        let n = self.items.iter().map(|p| p.item.size()).map(|(w, h)| w as u16 * h as u16).sum();
        (n, self.w as u16 * self.h as u16)
    }

    /// Tidy up: stacks merged, big things first, like with like. Leaves everything where it was
    /// if it somehow doesn't all go back in.
    pub fn tidy(&mut self) {
        let before = self.items.clone();
        let mut all: Vec<Item> = std::mem::take(&mut self.items).into_iter().map(|p| p.item).collect();
        all.sort_by_key(|i| {
            let d = i.id.def();
            (std::cmp::Reverse(d.w as u16 * d.h as u16), d.cat as u8, d.name, std::cmp::Reverse(i.count))
        });
        for it in all {
            if self.insert(it).is_some() {
                self.items = before;
                return;
            }
        }
    }

    /// How many there are, in here and in any cases in here.
    pub fn count(&self, id: ItemId) -> u32 {
        self.items.iter().map(|p| if p.item.id == id { p.item.count as u32 } else { p.item.inside.as_ref().map_or(0, |g| g.count(id)) }).sum()
    }

    pub fn weight(&self) -> f32 {
        self.items.iter().map(|p| p.item.weight()).sum()
    }

    /// Everything in here, what's in the cases included.
    pub fn all(&self) -> Vec<&Item> {
        self.items.iter().flat_map(|p| std::iter::once(&p.item).chain(p.item.inside.iter().flat_map(|g| g.all()))).collect()
    }

    /// The case `uid` in here, open.
    pub fn case(&self, uid: u32) -> Option<&Grid> {
        self.items.iter().find_map(|p| if p.item.uid == uid { p.item.inside.as_deref() } else { p.item.inside.as_ref()?.case(uid) })
    }

    pub fn case_mut(&mut self, uid: u32) -> Option<&mut Grid> {
        self.items.iter_mut().find_map(|p| if p.item.uid == uid { p.item.inside.as_deref_mut() } else { p.item.inside.as_mut()?.case_mut(uid) })
    }

    fn find_mut(&mut self, uid: u32) -> Option<&mut Item> {
        self.items.iter_mut().find_map(|p| if p.item.uid == uid { Some(&mut p.item) } else { p.item.inside.as_mut()?.find_mut(uid) })
    }

    /// Take out the one numbered `uid`, however deep it is.
    fn pull(&mut self, uid: u32) -> Option<Item> {
        if let Some(i) = self.items.iter().position(|p| p.item.uid == uid) {
            return Some(self.items.remove(i).item);
        }
        self.items.iter_mut().find_map(|p| p.item.inside.as_mut()?.pull(uid))
    }

    /// Remove up to `n` of an item, returning how many were taken.
    pub fn take(&mut self, id: ItemId, mut n: u32) -> u32 {
        let mut taken = 0;
        for p in self.items.iter_mut().rev().filter(|p| p.item.id == id) {
            let t = (p.item.count as u32).min(n);
            p.item.count -= t as u16;
            n -= t;
            taken += t;
            if n == 0 {
                break;
            }
        }
        self.items.retain(|p| p.item.count > 0);
        for g in self.items.iter_mut().filter_map(|p| p.item.inside.as_mut()) {
            if n == 0 {
                break;
            }
            let t = g.take(id, n);
            n -= t;
            taken += t;
        }
        taken
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum GridRef {
    Pockets,
    Rig,
    Backpack,
    /// The prison pocket: small, out of sight, and still yours when you've been killed.
    Pouch,
    /// The case that's open on the screen (`Inventory::open`).
    Case,
    Loot,
}

/// Equipment slots on the character, Tarkov-style: weapons and harvesting tools worn ready to
/// draw (number keys), not packed in a grid.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, serde::Serialize, serde::Deserialize)]
pub enum Slot {
    Primary,
    Secondary,
    Sidearm,
    Axe,
    Pick,
    Head,
    /// Armour by itself. Not with a carrier, which has its own.
    Body,
    Ears,
    Face,
    Eyes,
}

impl Slot {
    pub const COUNT: usize = 10;
    pub const ALL: [Slot; Self::COUNT] = [Slot::Primary, Slot::Secondary, Slot::Sidearm, Slot::Axe, Slot::Pick, Slot::Head, Slot::Body, Slot::Ears, Slot::Face, Slot::Eyes];

    pub fn label(self) -> &'static str {
        match self {
            Slot::Primary => "ON SLING",
            Slot::Secondary => "ON BACK",
            Slot::Sidearm => "HOLSTER",
            Slot::Axe => "HATCHET",
            Slot::Pick => "PICKAXE",
            Slot::Head => "HEADWEAR",
            Slot::Body => "BODY ARMOUR",
            Slot::Ears => "EARPIECE",
            Slot::Face => "FACE COVER",
            Slot::Eyes => "EYEWEAR",
        }
    }

    /// What can go in the slot: long guns in primary and secondary, the pistol as the sidearm,
    /// and one harvesting tool each.
    pub fn accepts(self, id: ItemId) -> bool {
        match self {
            Slot::Primary | Slot::Secondary => id.is_long_gun(),
            Slot::Sidearm => id.is_handgun(),
            Slot::Axe => id == ItemId::Hatchet,
            Slot::Pick => id == ItemId::Pickaxe,
            Slot::Head => id.def().cat == Category::Helmet,
            Slot::Body => id.def().cat == Category::Armour,
            Slot::Ears => id.def().cat == Category::Headset,
            Slot::Face => id.def().cat == Category::Mask,
            Slot::Eyes => id.def().cat == Category::Glasses,
        }
    }

    pub fn idx(self) -> usize {
        self as usize
    }
}

/// The player's carried gear. A plain resource for now; with multiplayer it becomes a component per player.
#[derive(Resource, Clone, serde::Serialize, serde::Deserialize)]
pub struct Inventory {
    pub pockets: Grid,
    #[serde(default = "pouch")]
    pub pouch: Grid,
    pub rig: Option<(Item, Grid)>,
    pub backpack: Option<(Item, Grid)>,
    /// Weapons and tools equipped on the character, indexed by `Slot`. (Older saves have none:
    /// their weapons sit in the grids, and a number key equips them.)
    #[serde(default, deserialize_with = "some_slots")]
    pub slots: [Option<Item>; Slot::COUNT],
    /// uid of the item in the player's hands.
    pub hands: Option<u32>,
    #[serde(skip)]
    pub dirty: bool,
    /// Extra kg your own strength is good for (skills.rs).
    #[serde(skip)]
    pub back: f32,
    /// The case you've got open, by uid.
    #[serde(skip)]
    pub open: Option<u32>,
}

/// An empty prison pocket: three by three.
pub fn pouch() -> Grid {
    Grid::new(3, 3)
}

/// Saves from before a slot was added have fewer of them; the rest are empty.
fn some_slots<'de, D: serde::Deserializer<'de>>(d: D) -> Result<[Option<Item>; Slot::COUNT], D::Error> {
    struct Few;
    impl<'de> serde::de::Visitor<'de> for Few {
        type Value = [Option<Item>; Slot::COUNT];
        fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
            f.write_str("up to ten equipped items")
        }
        fn visit_seq<A: serde::de::SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
            let mut out: Self::Value = Default::default();
            for s in &mut out {
                match seq.next_element()? {
                    Some(it) => *s = it,
                    None => break,
                }
            }
            Ok(out)
        }
    }
    d.deserialize_tuple(Slot::COUNT, Few)
}

/// How heavy your load is and where the limits sit. Gentler than Tarkov's: nothing happens until
/// you're properly laden, a good backpack or rig raises every limit, and even badly overloaded
/// you can still walk home.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Load {
    pub kg: f32,
    /// Up to here: no effect at all.
    pub comfy: f32,
    /// From `comfy` to here: a little slower, and sprinting tires you a bit sooner.
    pub heavy: f32,
    /// From `heavy` to here: noticeably slower and sprinting is hard work. Past it: no sprinting
    /// or jumping, a slow walk.
    pub max: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoadTier {
    Light,
    Heavy,
    Overloaded,
    Critical,
}

impl Load {
    pub const BASE_COMFY: f32 = 35.0;

    pub fn tier(&self) -> LoadTier {
        if self.kg <= self.comfy {
            LoadTier::Light
        } else if self.kg <= self.heavy {
            LoadTier::Heavy
        } else if self.kg <= self.max {
            LoadTier::Overloaded
        } else {
            LoadTier::Critical
        }
    }

    /// 0 when comfortable, 1 at `heavy`, 2 at `max`, 3 well past it: one number for the effects.
    pub fn strain(&self) -> f32 {
        if self.kg <= self.comfy {
            0.0
        } else if self.kg <= self.heavy {
            (self.kg - self.comfy) / (self.heavy - self.comfy)
        } else if self.kg <= self.max {
            1.0 + (self.kg - self.heavy) / (self.max - self.heavy)
        } else {
            (2.0 + (self.kg - self.max) / 15.0).min(3.0)
        }
    }

    /// Walking and running speed multiplier.
    pub fn speed(&self) -> f32 {
        let s = self.strain();
        if s <= 1.0 { 1.0 - 0.08 * s } else if s <= 2.0 { 0.92 - 0.17 * (s - 1.0) } else { 0.75 - 0.07 * (s - 2.0) }
    }

    /// Sprint stamina drain multiplier.
    pub fn stamina_drain(&self) -> f32 {
        1.0 + 0.4 * self.strain().min(2.0)
    }

    pub fn can_sprint(&self) -> bool {
        self.kg <= self.max
    }
}

impl ItemId {
    /// Extra kg a backpack or rig lets you carry comfortably, by spreading the weight.
    pub fn load_bearing(self) -> f32 {
        use ItemId::*;
        match self {
            SlingBag => 0.0,
            HikingPack => 4.0,
            AssaultPack => 5.0,
            RaidPack => 7.0,
            FieldRucksack => 9.0,
            DuffelBag => 0.0,
            ChestRig => 3.0,
            // Armour carriers spread their own weight and some more.
            TacticalVest => 5.0,
            PlateCarrier => 7.0,
            ArmorCarrier => 7.0,
            _ => match crate::gear::find(self).map(|w| w.good) {
                Some(crate::gear::Good::Carry(kg, _)) => kg,
                _ => 0.0,
            },
        }
    }

    /// How much penetration a worn rig's armour stops when new (ballistics.rs), and whether it
    /// covers the belly as well as the chest.
    pub fn armour(self) -> Option<(f32, bool)> {
        use ItemId::*;
        match self {
            TacticalVest => Some((22.0, true)),
            PlateCarrier => Some((38.0, false)),
            ArmorCarrier => Some((46.0, true)),
            MilitiaCarrier => Some((30.0, false)),
            RaiderCarrier => Some((40.0, false)),
            AssaultCarrier => Some((50.0, true)),
            _ => match crate::gear::find(self)?.good {
                crate::gear::Good::Plates(stops, belly) => Some((stops, belly)),
                _ => None,
            },
        }
    }

    /// How much penetration a helmet or a face guard stops when new.
    pub fn helmet(self) -> Option<f32> {
        match self {
            ItemId::SteelHelmet => Some(17.0),
            ItemId::CompositeHelmet => Some(28.0),
            ItemId::AssaultHelmet => Some(42.0),
            _ => match crate::gear::find(self)?.good {
                crate::gear::Good::Shell(stops) => Some(stops),
                _ => None,
            },
        }
    }

    /// Something worn that stops bullets, and wears out doing it.
    pub fn is_armour(self) -> bool {
        self.armour().is_some() || self.helmet().is_some()
    }
}

impl Inventory {
    /// A game from before rigs had pouches: give them theirs, and put what's in them where it'll go.
    pub fn settle(&mut self) {
        for (it, g) in [&mut self.rig, &mut self.backpack].into_iter().flatten() {
            g.of = Some(it.id);
            g.settle();
        }
    }

    /// The weight carried and the limits that apply with the backpack and rig worn now.
    pub fn load(&self) -> Load {
        let bonus: f32 = [&self.rig, &self.backpack].into_iter().flatten().map(|(it, _)| it.id.load_bearing()).sum();
        let comfy = Load::BASE_COMFY + bonus + self.back;
        Load { kg: self.weight(), comfy, heavy: comfy + 20.0, max: comfy + 40.0 }
    }

    /// Everything carried, in kg: every item in pockets, rig and backpack, plus the rig and
    /// backpack themselves. Loaded rounds count too.
    pub fn weight(&self) -> f32 {
        let grid = |g: &Grid| g.weight();
        let mut w = grid(&self.pockets) + grid(&self.pouch);
        for (it, g) in [&self.rig, &self.backpack].into_iter().flatten() {
            w += it.id.weight() + grid(g);
        }
        for it in self.slots.iter().flatten() {
            w += it.weight();
        }
        w + 0.0 // an empty sum is -0.0, which would show as "-0.0 kg"
    }

    /// The starting kit, plus building materials when `HOLDOUT_DEV_KIT` is set (for testing
    /// building without gathering first).
    pub fn starter_for_run() -> Self {
        let mut inv = Self::starter();
        if std::env::var("HOLDOUT_DEV_KIT").is_ok() {
            let _ = inv.equip_container(Item::new(ItemId::RaidPack, 1));
            let _ = inv.equip_container(Item::new(ItemId::PlateCarrier, 1));
            for (id, n) in [(ItemId::Wood, 100), (ItemId::Wood, 100), (ItemId::Stone, 100), (ItemId::MetalParts, 20), (ItemId::Cloth, 20), (ItemId::Fiber, 30), (ItemId::FragGrenade, 1), (ItemId::FragGrenade, 1), (ItemId::SmokeGrenade, 1)] {
                inv.add(Item::new(id, n));
            }
            // One of every gun, loaded, with spare rounds. HOLDOUT_DEV_KIT=2 puts the AKS-74U,
            // MR-133 and PM in the slots instead.
            let second = std::env::var("HOLDOUT_DEV_KIT").is_ok_and(|v| v == "2");
            if second {
                let pm = Item::loaded(ItemId::Makarov, 8);
                inv.hands = Some(pm.uid);
                if let Some(p) = inv.slots[Slot::Sidearm.idx()].replace(pm) {
                    inv.add(p);
                }
            }
            let order = if second { [ItemId::Aks74u, ItemId::Mr133, ItemId::Ak74m, ItemId::Vss, ItemId::Makarov] } else { [ItemId::Ak74m, ItemId::Vss, ItemId::Aks74u, ItemId::Mr133, ItemId::Makarov] };
            for id in order {
                if second && id == ItemId::Makarov {
                    continue;
                }
                let cap = id.magazine().map_or(0, |(c, _)| c);
                inv.add(Item::loaded(id, cap));
            }
            for (id, n) in [(ItemId::Mag545x30, 30), (ItemId::Mag545x30, 17), (ItemId::MagAkm, 0)] {
                inv.add(Item::loaded(id, n));
            }
            for (id, n) in [(ItemId::Ammo545, 60), (ItemId::Ammo9x39, 40), (ItemId::Ammo762x51, 40), (ItemId::Ammo12g, 20), (ItemId::Ammo9x18, 24), (ItemId::Ammo556, 60), (ItemId::Ammo303, 20), (ItemId::Ammo45, 21)] {
                inv.add(Item::new(id, n));
            }
        }
        inv
    }

    pub fn starter() -> Self {
        let mut inv = Inventory {
            pockets: Grid::new(4, 1),
            pouch: pouch(),
            rig: None,
            backpack: Some((Item::new(ItemId::SlingBag, 1), Grid { of: Some(ItemId::SlingBag), ..Grid::new(4, 3) })),
            slots: Default::default(),
            hands: None,
            dirty: true,
            back: 0.0,
            open: None,
        };
        let pistol = Item::loaded(ItemId::Pistol, 8).counted();
        inv.hands = Some(pistol.uid);
        for it in [
            pistol,
            Item::new(ItemId::Hatchet, 1),
            Item::new(ItemId::Pickaxe, 1),
            Item::loaded(ItemId::PistolMag, 8).counted(),
            Item::loaded(ItemId::PistolMag, 8).counted(),
            Item::new(ItemId::Ammo9, 16),
            Item::new(ItemId::Bandage, 3),
            Item::new(ItemId::Tourniquet, 1),
            Item::new(ItemId::CannedStew, 1),
            Item::new(ItemId::Water, 1),
        ] {
            let id = it.id;
            assert!(inv.add(it).is_none(), "starter kit item {id:?} doesn't fit");
        }
        inv
    }

    pub fn grid(&self, r: GridRef) -> Option<&Grid> {
        match r {
            GridRef::Pockets => Some(&self.pockets),
            GridRef::Rig => self.rig.as_ref().map(|(_, g)| g),
            GridRef::Backpack => self.backpack.as_ref().map(|(_, g)| g),
            GridRef::Pouch => Some(&self.pouch),
            GridRef::Case => self.open.and_then(|u| self.grids().find_map(|g| g.case(u))),
            GridRef::Loot => None,
        }
    }

    pub fn grid_mut(&mut self, r: GridRef) -> Option<&mut Grid> {
        match r {
            GridRef::Pockets => Some(&mut self.pockets),
            GridRef::Rig => self.rig.as_mut().map(|(_, g)| g),
            GridRef::Backpack => self.backpack.as_mut().map(|(_, g)| g),
            GridRef::Pouch => Some(&mut self.pouch),
            GridRef::Case => {
                let u = self.open?;
                self.grids_mut().find_map(|g| g.case_mut(u))
            }
            GridRef::Loot => None,
        }
    }

    fn grids_mut(&mut self) -> impl Iterator<Item = &mut Grid> {
        let Inventory { pockets, rig, backpack, pouch, .. } = self;
        rig.as_mut().map(|(_, g)| g).into_iter().chain(Some(pockets)).chain(backpack.as_mut().map(|(_, g)| g)).chain(Some(pouch))
    }

    pub fn grids(&self) -> impl Iterator<Item = &Grid> {
        self.rig.as_ref().map(|(_, g)| g).into_iter().chain(Some(&self.pockets)).chain(self.backpack.as_ref().map(|(_, g)| g)).chain(Some(&self.pouch))
    }

    /// Add an item: weapons and tools go straight into an empty equipment slot that takes them,
    /// anything else anywhere it fits in the grids. Returns what did not fit.
    pub fn add(&mut self, item: Item) -> Option<Item> {
        if let Some(s) = Slot::ALL.into_iter().find(|s| s.accepts(item.id) && self.slots[s.idx()].is_none() && self.clash(item.id).is_none()) {
            self.slots[s.idx()] = Some(item);
            self.dirty = true;
            return None;
        }
        self.stow(item)
    }

    /// Put an item in the grids (never an equipment slot). Returns what did not fit.
    pub fn stow(&mut self, item: Item) -> Option<Item> {
        self.dirty = true;
        // Magazines go where you can get at them.
        let small = item.size() == (1, 1) || item.id.def().cat == Category::Magazine;
        let mut rest = Some(item);
        // A key goes on a hook, if you've a case for them.
        if rest.as_ref().is_some_and(|i| i.id.def().cat == Category::Key) {
            for case in self.grids_mut().flat_map(|g| g.items.iter_mut()).filter(|p| p.item.id == ItemId::KeyCase).filter_map(|p| p.item.inside.as_mut()) {
                rest = rest.and_then(|i| case.insert(i));
            }
        }
        // Small things prefer the rig and pockets, big things go straight to the backpack.
        let order: [GridRef; 3] = if small {
            [GridRef::Rig, GridRef::Pockets, GridRef::Backpack]
        } else {
            [GridRef::Backpack, GridRef::Rig, GridRef::Pockets]
        };
        for r in order {
            let Some(it) = rest.take() else { break };
            rest = match self.grid_mut(r) {
                Some(g) => g.insert(it),
                None => Some(it),
            };
        }
        rest
    }

    pub fn count(&self, id: ItemId) -> u32 {
        self.grids().map(|g| g.count(id)).sum()
    }

    pub fn take(&mut self, id: ItemId, n: u32) -> u32 {
        self.dirty = true;
        let mut left = n;
        for g in self.grids_mut() {
            left -= g.take(id, left);
            if left == 0 {
                break;
            }
        }
        n - left
    }

    /// The same for handing over a vest, a pack or a case: an empty one if there is one, or what
    /// was in it goes to `spill`.
    pub fn take_emptied(&mut self, id: ItemId, n: u32, spill: &mut Vec<Item>) -> u32 {
        if crate::goods::inside(id).is_none() {
            return self.take(id, n);
        }
        let mut all: Vec<(usize, u32)> = self.grids().flat_map(|g| g.all()).filter(|i| i.id == id).map(|i| (i.inside.as_ref().map_or(0, |g| g.items.len()), i.uid)).collect();
        all.sort();
        all.truncate(n as usize);
        for (_, uid) in &all {
            if let Some(it) = self.grids_mut().find_map(|g| g.pull(*uid)) {
                spill.extend(it.inside.into_iter().flat_map(|g| g.items).map(|p| p.item));
            }
        }
        self.dirty = true;
        all.len() as u32
    }

    pub fn has_all(&self, needs: &[(ItemId, u16)]) -> bool {
        needs.iter().all(|(id, n)| self.count(*id) >= *n as u32)
    }

    pub fn find(&self, uid: u32) -> Option<&Item> {
        self.slots.iter().flatten().find(|i| i.uid == uid).or_else(|| self.grids().flat_map(|g| g.all()).find(|i| i.uid == uid))
    }

    pub fn find_mut(&mut self, uid: u32) -> Option<&mut Item> {
        if let Some(i) = self.slots.iter().position(|s| s.as_ref().is_some_and(|i| i.uid == uid)) {
            return self.slots[i].as_mut();
        }
        let Inventory { pockets, rig, backpack, pouch, .. } = self;
        let mut grids = vec![pockets, pouch];
        for (it, g) in [rig, backpack].into_iter().flatten() {
            if it.uid == uid {
                return Some(it);
            }
            grids.push(g);
        }
        grids.into_iter().find_map(|g| g.find_mut(uid))
    }

    /// Everything carried that has seen better days, worn things first, with what mending takes:
    /// half the metal, with a socket set or a roll of files to do it properly.
    pub fn repairs(&self) -> Vec<(&Item, Vec<(ItemId, u16)>)> {
        let handy = self.count(RatchetSet) + self.count(FileSet) > 0;
        let worn = self.slots.iter().flatten().chain([&self.rig, &self.backpack].into_iter().flatten().map(|(i, _)| i));
        worn.chain(self.grids().flat_map(|g| g.items.iter()).map(|p| &p.item)).filter_map(|i| repair_cost(i).map(|c| (i, c.into_iter().map(|(id, n)| (id, if id == MetalParts && handy { n.div_ceil(2) } else { n })).collect()))).collect()
    }

    /// One fewer of the item `uid` in the grids, gone when it was the last.
    pub fn use_up(&mut self, uid: u32) {
        for g in self.grids_mut() {
            let Some(it) = g.find_mut(uid) else { continue };
            it.count = it.count.saturating_sub(1);
            if it.count == 0 {
                g.pull(uid);
            }
            break;
        }
        self.dirty = true;
    }

    /// The first `id` in the grids.
    pub fn packed(&self, id: ItemId) -> Option<u32> {
        self.grids().flat_map(|g| g.items.iter()).find(|p| p.item.id == id).map(|p| p.item.uid)
    }

    /// The first `id` carried, equipped ones first.
    pub fn first_of(&self, id: ItemId) -> Option<u32> {
        self.slots.iter().flatten().find(|i| i.id == id).map(|i| i.uid).or_else(|| self.grids().flat_map(|g| g.items.iter()).find(|p| p.item.id == id).map(|p| p.item.uid))
    }

    pub fn slot(&self, s: Slot) -> Option<&Item> {
        self.slots[s.idx()].as_ref()
    }

    /// Put `item` in slot `s`, handing back what was there. Refused (item returned) if the slot
    /// doesn't take it. Whatever was in your hands from that slot is put away.
    pub fn equip(&mut self, s: Slot, item: Item) -> Result<Option<Item>, Item> {
        if !s.accepts(item.id) || self.clash(item.id).is_some() {
            return Err(item);
        }
        let old = self.slots[s.idx()].replace(item);
        if let Some(o) = &old {
            if self.hands == Some(o.uid) {
                self.hands = None;
            }
        }
        self.dirty = true;
        Ok(old)
    }

    /// Why `id` can't go on over what you're wearing: it's armour, and so is something else.
    pub fn clash(&self, id: ItemId) -> Option<&'static str> {
        match id.def().cat {
            Category::Armour if self.rig.as_ref().is_some_and(|r| r.0.id.armour().is_some()) => Some("Your carrier has its own plates: take it off first"),
            Category::Rig if id.armour().is_some() && self.slot(Slot::Body).is_some() => Some("That has its own plates: take your body armour off first"),
            _ => None,
        }
    }

    /// Take the item out of slot `s` (putting it away if it was in your hands).
    pub fn unequip(&mut self, s: Slot) -> Option<Item> {
        let it = self.slots[s.idx()].take()?;
        if self.hands == Some(it.uid) {
            self.hands = None;
        }
        self.dirty = true;
        Some(it)
    }

    /// Equip the first item in the grids that slot `s` takes (for an empty slot), so a number
    /// key still finds a weapon that's only packed away.
    pub fn equip_from_grids(&mut self, s: Slot) -> bool {
        if self.slots[s.idx()].is_some() {
            return false;
        }
        let found = self.grids_mut().find_map(|g| g.items.iter().position(|p| s.accepts(p.item.id)).map(|i| g.items.remove(i).item));
        let Some(it) = found else { return false };
        self.slots[s.idx()] = Some(it);
        self.dirty = true;
        true
    }

    pub fn hand_item(&self) -> Option<&Item> {
        self.hands.and_then(|u| self.find(u))
    }

    /// Take off your vest or your backpack, with everything still in it.
    pub fn take_off(&mut self, worn: Category) -> Option<Item> {
        let (it, grid) = if worn == Category::Rig { self.rig.take() } else { self.backpack.take() }?;
        // Whatever of its contents was in your hands goes with it.
        if self.hands.is_some_and(|u| self.find(u).is_none()) {
            self.hands = None;
        }
        self.dirty = true;
        Some(filled(it, grid))
    }

    /// Put a vest or a pack back on, if you've nothing on in its place.
    pub fn back_on(&mut self, item: Item) -> Option<Item> {
        let free = match item.id.def().cat {
            Category::Rig => self.rig.is_none(),
            Category::Backpack => self.backpack.is_none(),
            _ => false,
        };
        if free { self.equip_container(item).err() } else { Some(item) }
    }

    /// Swap in a new backpack or rig. What was in the old one moves across if the new one's empty
    /// and has room for it all; if not, each keeps what's in it. Returns the old one.
    pub fn equip_container(&mut self, mut item: Item) -> Result<Option<Item>, Item> {
        let Some(empty) = Grid::worn(item.id).filter(|_| self.clash(item.id).is_none()) else { return Err(item) };
        let is_rig = item.id.def().cat == Category::Rig;
        let slot = if is_rig { &mut self.rig } else { &mut self.backpack };
        let mut grid = Grid { items: item.inside.take().map(|g| g.items).unwrap_or_default(), ..empty };
        grid.settle();
        if let Some((_, old)) = slot.as_mut().filter(|_| grid.items.is_empty()) {
            let mut all = grid.clone();
            if old.items.iter().all(|p| all.insert(p.item.clone()).is_none()) {
                grid = all;
                old.items.clear();
            }
        }
        let old = slot.replace((item, grid)).map(|(it, g)| filled(it, g));
        self.dirty = true;
        Ok(old)
    }
}

/// A vest or a pack that's come off, with what's in it.
fn filled(mut it: Item, grid: Grid) -> Item {
    it.inside = Some(Box::new(Grid { only: Some(it.id), of: None, ..grid }));
    it
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Station {
    Hand,
    Workbench,
    /// Any fire will do.
    Fire,
}

pub struct Recipe {
    pub out: ItemId,
    pub qty: u16,
    pub needs: &'static [(ItemId, u16)],
    pub station: Station,
}

use ItemId::*;
pub const RECIPES: &[Recipe] = &[
    Recipe { out: Water, qty: 1, needs: &[(LakeWater, 1)], station: Station::Fire },
    Recipe { out: PineTea, qty: 1, needs: &[(LakeWater, 1), (Fiber, 3)], station: Station::Fire },
    Recipe { out: HotStew, qty: 1, needs: &[(CannedStew, 1)], station: Station::Fire },
    Recipe { out: Cloth, qty: 1, needs: &[(Fiber, 3)], station: Station::Hand },
    Recipe { out: Bandage, qty: 2, needs: &[(Cloth, 1)], station: Station::Hand },
    Recipe { out: Pickaxe, qty: 1, needs: &[(Wood, 10), (Fiber, 5)], station: Station::Hand },
    Recipe { out: Hatchet, qty: 1, needs: &[(Wood, 8), (Stone, 4)], station: Station::Hand },
    Recipe { out: ChestRig, qty: 1, needs: &[(Cloth, 6), (Fiber, 4)], station: Station::Hand },
    Recipe { out: HikingPack, qty: 1, needs: &[(Cloth, 10), (Fiber, 8), (Wood, 4)], station: Station::Hand },
    Recipe { out: MetalParts, qty: 2, needs: &[(IronOre, 3)], station: Station::Workbench },
    Recipe { out: Ammo9, qty: 10, needs: &[(MetalParts, 2), (Stone, 2)], station: Station::Workbench },
    Recipe { out: Ammo762, qty: 10, needs: &[(MetalParts, 3), (Stone, 2)], station: Station::Workbench },
    Recipe { out: Ammo545, qty: 10, needs: &[(MetalParts, 3), (Stone, 2)], station: Station::Workbench },
    Recipe { out: Ammo762x51, qty: 5, needs: &[(MetalParts, 3), (Stone, 2)], station: Station::Workbench },
    Recipe { out: Ammo9x18, qty: 10, needs: &[(MetalParts, 2), (Stone, 2)], station: Station::Workbench },
    Recipe { out: Ammo12g, qty: 6, needs: &[(MetalParts, 2), (Stone, 2), (Cloth, 1)], station: Station::Workbench },
    Recipe { out: PistolMag, qty: 1, needs: &[(MetalParts, 2)], station: Station::Workbench },
    Recipe { out: MakarovMag, qty: 1, needs: &[(MetalParts, 2)], station: Station::Workbench },
    Recipe { out: StechkinMag, qty: 1, needs: &[(MetalParts, 4)], station: Station::Workbench },
    Recipe { out: Ammo556, qty: 10, needs: &[(MetalParts, 3), (Stone, 2)], station: Station::Workbench },
    Recipe { out: Ammo303, qty: 6, needs: &[(MetalParts, 3), (Stone, 2)], station: Station::Workbench },
    Recipe { out: No4Mag, qty: 1, needs: &[(MetalParts, 3)], station: Station::Workbench },
    Recipe { out: Ammo45, qty: 8, needs: &[(MetalParts, 2), (Stone, 2)], station: Station::Workbench },
    Recipe { out: M1911Mag, qty: 1, needs: &[(MetalParts, 2)], station: Station::Workbench },
    Recipe { out: M4Mag, qty: 1, needs: &[(MetalParts, 5)], station: Station::Workbench },
    Recipe { out: Mp5Mag, qty: 1, needs: &[(MetalParts, 4)], station: Station::Workbench },
    Recipe { out: SterlingMag, qty: 1, needs: &[(MetalParts, 5)], station: Station::Workbench },
    Recipe { out: VityazMag, qty: 1, needs: &[(MetalParts, 4)], station: Station::Workbench },
    Recipe { out: SaigaMag, qty: 1, needs: &[(MetalParts, 5)], station: Station::Workbench },
    Recipe { out: MagAkm, qty: 1, needs: &[(MetalParts, 5)], station: Station::Workbench },
    Recipe { out: Mag545x30, qty: 1, needs: &[(MetalParts, 5)], station: Station::Workbench },
    Recipe { out: SlrMag20, qty: 1, needs: &[(MetalParts, 6)], station: Station::Workbench },
    Recipe { out: Tourniquet, qty: 1, needs: &[(Cloth, 1), (MetalParts, 1)], station: Station::Hand },
    Recipe { out: Splint, qty: 1, needs: &[(Wood, 2), (Cloth, 1)], station: Station::Hand },
    Recipe { out: Medkit, qty: 1, needs: &[(Cloth, 4), (Bandage, 2)], station: Station::Workbench },
    Recipe { out: Ammo12gSlug, qty: 5, needs: &[(MetalParts, 3), (Stone, 2)], station: Station::Workbench },
    Recipe { out: SideRail, qty: 1, needs: &[(MetalParts, 8)], station: Station::Workbench },
    Recipe { out: MuzzleBrake, qty: 1, needs: &[(MetalParts, 6)], station: Station::Workbench },
    Recipe { out: ShellTube, qty: 1, needs: &[(MetalParts, 8)], station: Station::Workbench },
    Recipe { out: RaidPack, qty: 1, needs: &[(Cloth, 16), (MetalParts, 6)], station: Station::Workbench },
    Recipe { out: Drawstring, qty: 1, needs: &[(Cloth, 3), (Fiber, 2)], station: Station::Hand },
    Recipe { out: Bandana, qty: 1, needs: &[(Cloth, 1)], station: Station::Hand },
    Recipe { out: Shemagh, qty: 1, needs: &[(Cloth, 3)], station: Station::Hand },
    Recipe { out: Balaclava, qty: 1, needs: &[(Cloth, 2)], station: Station::Hand },
    Recipe { out: Bandolier, qty: 1, needs: &[(Cloth, 4), (Fiber, 2)], station: Station::Hand },
    Recipe { out: Satchel, qty: 1, needs: &[(Cloth, 7), (Fiber, 4)], station: Station::Hand },
    Recipe { out: MilitiaRig, qty: 1, needs: &[(Cloth, 9), (Fiber, 4), (MetalParts, 1)], station: Station::Workbench },
    Recipe { out: BeltKit, qty: 1, needs: &[(Cloth, 12), (Fiber, 6), (MetalParts, 3)], station: Station::Workbench },
    Recipe { out: TrapperPack, qty: 1, needs: &[(Cloth, 16), (Fiber, 10), (MetalParts, 2)], station: Station::Workbench },
    Recipe { out: SoftVest, qty: 1, needs: &[(Cloth, 18), (MetalParts, 6)], station: Station::Workbench },
    Recipe { out: MilitiaCarrier, qty: 1, needs: &[(Cloth, 14), (MetalParts, 24)], station: Station::Workbench },
    Recipe { out: FaceGuard, qty: 1, needs: &[(MetalParts, 12), (Cloth, 1)], station: Station::Workbench },
    Recipe { out: Pistol, qty: 1, needs: &[(MetalParts, 12), (Wood, 4)], station: Station::Workbench },
    Recipe { out: Rifle, qty: 1, needs: &[(MetalParts, 25), (Wood, 10)], station: Station::Workbench },
    // Out of what turns up in cupboards and garages (goods.rs).
    Recipe { out: MetalParts, qty: 5, needs: &[(SteelPipe, 1)], station: Station::Workbench },
    Recipe { out: MetalParts, qty: 3, needs: &[(Bolts, 4)], station: Station::Hand },
    Recipe { out: Wood, qty: 20, needs: &[(Planks, 1)], station: Station::Hand },
    Recipe { out: CircuitBoard, qty: 1, needs: &[(Capacitors, 2), (Relay, 1), (CopperWire, 1)], station: Station::Workbench },
    Recipe { out: Ammo9, qty: 40, needs: &[(Gunpowder, 1), (MetalParts, 4)], station: Station::Workbench },
    Recipe { out: Ammo545, qty: 40, needs: &[(Gunpowder, 1), (MetalParts, 6)], station: Station::Workbench },
    Recipe { out: Ammo762, qty: 40, needs: &[(Gunpowder, 1), (MetalParts, 6)], station: Station::Workbench },
    Recipe { out: Ammo12g, qty: 20, needs: &[(Gunpowder, 1), (MetalParts, 4), (Cloth, 1)], station: Station::Workbench },
    Recipe { out: ClottingGauze, qty: 2, needs: &[(Cloth, 2), (Peroxide, 1)], station: Station::Hand },
    Recipe { out: SalineDrip, qty: 1, needs: &[(SalineBottle, 1), (Syringes, 1)], station: Station::Hand },
    Recipe { out: SurgicalKit, qty: 1, needs: &[(Scissors, 1), (SurgicalSpirit, 1), (Syringes, 2), (RubberGloves, 1), (Bandage, 2)], station: Station::Workbench },
    Recipe { out: TripMine, qty: 1, needs: &[(FragGrenade, 1), (Twine, 1)], station: Station::Hand },
    Recipe { out: FuelCan, qty: 1, needs: &[(LampOil, 1), (MotorOil, 1)], station: Station::Workbench },
    Recipe { out: WaterFilter, qty: 1, needs: &[(FilterCartridge, 1), (Hose, 1), (Cloth, 1)], station: Station::Workbench },
    Recipe { out: Respirator, qty: 1, needs: &[(FilterCartridge, 1), (Cloth, 2), (Glue, 1)], station: Station::Workbench },
    Recipe { out: Jerky, qty: 3, needs: &[(CannedStew, 1), (Salt, 1)], station: Station::Fire },
    Recipe { out: HotStew, qty: 1, needs: &[(TomatoSoup, 1)], station: Station::Fire },
    Recipe { out: Cloth, qty: 5, needs: &[(Towel, 1)], station: Station::Hand },
    Recipe { out: Stone, qty: 80, needs: &[(Cement, 1), (LakeWater, 1)], station: Station::Hand },
    Recipe { out: CopperWire, qty: 1, needs: &[(PowerCord, 2)], station: Station::Hand },
    Recipe { out: Batteries, qty: 2, needs: &[(CoolingFan, 1), (Fuses, 1)], station: Station::Workbench },
    Recipe { out: CircuitBoard, qty: 2, needs: &[(PowerSupply, 1)], station: Station::Workbench },
    Recipe { out: CircuitBoard, qty: 3, needs: &[(MemorySticks, 1), (HandheldGame, 1)], station: Station::Workbench },
    Recipe { out: PowerCell, qty: 1, needs: &[(CarBattery, 1), (SolarPanel, 1), (PowerCord, 1)], station: Station::Workbench },
    Recipe { out: HandRadio, qty: 1, needs: &[(RadioValves, 1), (Relay, 1), (Batteries, 1)], station: Station::Workbench },
    Recipe { out: PatrolHeadset, qty: 1, needs: &[(HandRadio, 1), (SignalCable, 1)], station: Station::Workbench },
    Recipe { out: WeaponLight, qty: 1, needs: &[(LightBulbs, 1), (Batteries, 2), (MetalParts, 6), (Glue, 1)], station: Station::Workbench },
    Recipe { out: RedDot, qty: 1, needs: &[(OldCamera, 1), (Glue, 1), (Batteries, 1)], station: Station::Workbench },
    Recipe { out: HoloSight, qty: 1, needs: &[(OldCamera, 1), (CircuitBoard, 1), (Batteries, 1)], station: Station::Workbench },
    Recipe { out: PrismSight, qty: 1, needs: &[(Microscope, 1), (MetalParts, 6)], station: Station::Workbench },
    Recipe { out: NightGoggles, qty: 1, needs: &[(ThermalCore, 1), (Batteries, 2)], station: Station::Workbench },
    Recipe { out: Suppressor545, qty: 1, needs: &[(AirFilter, 1), (SteelPipe, 1), (WeldingRods, 2)], station: Station::Workbench },
    Recipe { out: Suppressor762, qty: 1, needs: &[(AirFilter, 1), (SteelPipe, 1), (WeldingRods, 2), (MetalParts, 4)], station: Station::Workbench },
    Recipe { out: GunOil, qty: 1, needs: &[(MotorOil, 1)], station: Station::Hand },
    Recipe { out: CleaningKit, qty: 1, needs: &[(GunOil, 1), (Toothpaste, 1), (Cloth, 2), (Twine, 1)], station: Station::Hand },
    Recipe { out: Medkit, qty: 1, needs: &[(SurgicalSpirit, 1), (Bandage, 2)], station: Station::Hand },
    Recipe { out: Adrenaline, qty: 1, needs: &[(Syringes, 1), (EnergyDrink, 2)], station: Station::Workbench },
    Recipe { out: MendPen, qty: 1, needs: &[(Reagent, 1), (Antibiotics, 1), (Syringes, 1)], station: Station::Workbench },
    Recipe { out: ClotPen, qty: 1, needs: &[(Reagent, 1), (ClottingGauze, 1), (Syringes, 1)], station: Station::Workbench },
    Recipe { out: Fertiliser, qty: 1, needs: &[(WashingPowder, 1), (Potatoes, 4)], station: Station::Hand },
];

impl Recipe {
    /// Which heading it's found under in the crafting panel.
    pub fn group(&self) -> CraftGroup {
        match self.out.def().cat {
            Category::Medical => CraftGroup::Medical,
            Category::Food => CraftGroup::Food,
            Category::Ammo => CraftGroup::Ammo,
            Category::Weapon | Category::Tool | Category::Part | Category::Magazine => CraftGroup::Guns,
            _ => CraftGroup::Gear,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum CraftGroup {
    #[default]
    All,
    Medical,
    Food,
    Ammo,
    Guns,
    Gear,
    Repair,
}

impl CraftGroup {
    pub const ALL: [CraftGroup; 7] = [CraftGroup::All, CraftGroup::Medical, CraftGroup::Food, CraftGroup::Ammo, CraftGroup::Guns, CraftGroup::Gear, CraftGroup::Repair];

    pub fn label(self) -> &'static str {
        match self {
            CraftGroup::All => "ALL",
            CraftGroup::Medical => "MEDICAL",
            CraftGroup::Food => "FOOD",
            CraftGroup::Ammo => "ROUNDS",
            CraftGroup::Guns => "GUNS & TOOLS",
            CraftGroup::Gear => "GEAR",
            CraftGroup::Repair => "REPAIR",
        }
    }
}

/// As good as a workbench can make something again.
pub const REPAIRED: f32 = 0.96;

/// What it takes to put a worn gun or damaged armour right at a workbench. None if it's fine, or
/// isn't something that wears.
pub fn repair_cost(it: &Item) -> Option<Vec<(ItemId, u16)>> {
    let armour = it.id.is_armour();
    if (it.id.magazine().is_none() && !armour) || it.condition >= REPAIRED - 0.01 {
        return None;
    }
    let worn = REPAIRED - it.condition;
    let n = |k: f32| (worn * k).ceil().max(1.0) as u16;
    Some(if armour { vec![(MetalParts, n(10.0)), (Cloth, n(4.0))] } else { vec![(MetalParts, n(8.0)), (Cloth, 1)] })
}

/// Random loot tables for crates and bodies.
pub fn roll_loot(kind: LootTable, rng: &mut impl rand::Rng) -> Vec<Item> {
    roll_loot_in(kind, None, rng)
}

/// The same, in territory `land`: the keys in it are mostly for there.
pub fn roll_loot_in(kind: LootTable, land: Option<usize>, rng: &mut impl rand::Rng) -> Vec<Item> {
    let mut out = usual_loot(kind, land, rng);
    out.extend(crate::kit::more(kind, rng));
    out
}

fn usual_loot(kind: LootTable, land: Option<usize>, rng: &mut impl rand::Rng) -> Vec<Item> {
    let mut out = Vec::new();
    let notes: u16 = rng.random_range(40..260);
    // Guns turn up worn, more or less.
    let wear: f32 = rng.random_range(0.45..0.92);
    let worn = |id, rounds| Item { condition: wear, ..Item::loaded(id, rounds) };
    let mut maybe = |p: f32, it: Item, out: &mut Vec<Item>| {
        if rng.random::<f32>() < p {
            out.push(it);
        }
    };
    match kind {
        LootTable::Military => {
            maybe(0.85, Item::new(Ammo762, 30), &mut out);
            maybe(0.5, Item::new(Ammo9, 25), &mut out);
            maybe(0.35, worn(Rifle, 0), &mut out);
            maybe(0.4, Item::new(Medkit, 1), &mut out);
            maybe(0.35, Item::new(Tourniquet, 1), &mut out);
            maybe(0.25, Item::new(ClottingGauze, 1), &mut out);
            maybe(0.12, Item::new(Adrenaline, 1), &mut out);
            maybe(0.35, Item::new(FragGrenade, 1), &mut out);
            maybe(0.2, Item::new(FragGrenade, 1), &mut out);
            maybe(0.3, Item::new(SmokeGrenade, 1), &mut out);
            maybe(0.18, Item::new(Ammo762Ap, 20), &mut out);
            maybe(0.18, Item::new(Ammo545Ap, 20), &mut out);
            maybe(0.1, Item::new(Ammo12gSlug, 6), &mut out);
            maybe(0.4, Item::new(MetalParts, 8), &mut out);
            maybe(0.2, Item::new(RaidPack, 1), &mut out);
            maybe(0.25, Item::new(ChestRig, 1), &mut out);
            maybe(0.18, Item::new(AssaultPack, 1), &mut out);
            maybe(0.08, Item::new(FieldRucksack, 1), &mut out);
            maybe(0.15, Item::new(TacticalVest, 1), &mut out);
            maybe(0.1, Item::new(PlateCarrier, 1), &mut out);
            maybe(0.05, Item::new(ArmorCarrier, 1), &mut out);
            maybe(0.14, Item::new(SteelHelmet, 1), &mut out);
            maybe(0.09, Item::new(CompositeHelmet, 1), &mut out);
            maybe(0.04, Item::new(AssaultHelmet, 1), &mut out);
            maybe(0.12, Item::new(IntelFolder, 1), &mut out);
            maybe(0.18, worn(Ak74m, 0), &mut out);
            maybe(0.12, worn(Aks74u, 0), &mut out);
            maybe(0.07, worn(Rpk74, 0), &mut out);
            maybe(0.12, worn(Vityaz, 0), &mut out);
            maybe(0.1, worn(M4, 0), &mut out);
            maybe(0.12, worn(L85, 0), &mut out);
            maybe(0.1, worn(No4, 0), &mut out);
            maybe(0.2, Item::new(Ammo303, 20), &mut out);
            maybe(0.1, Item::new(No4Mag, 1), &mut out);
            maybe(0.1, worn(Mp5, 0), &mut out);
            maybe(0.1, worn(Sterling, 0), &mut out);
            maybe(0.3, Item::new(Ammo556, 30), &mut out);
            maybe(0.15, Item::new(M4Mag, 1), &mut out);
            maybe(0.1, Item::new(Mp5Mag, 1), &mut out);
            maybe(0.1, Item::new(SterlingMag, 1), &mut out);
            maybe(0.05, worn(Saiga12, 0), &mut out);
            maybe(0.12, Item::new(VityazMag, 1), &mut out);
            maybe(0.06, Item::new(Mag545x45, 1), &mut out);
            maybe(0.05, worn(Vss, 0), &mut out);
            maybe(0.08, worn(Slr, 0), &mut out);
            maybe(0.2, Item::new(Ammo762x51, 20), &mut out);
            maybe(0.5, Item::new(Ammo545, 30), &mut out);
            maybe(0.35, Item::new(MagAkm, 1), &mut out);
            maybe(0.3, Item::new(Mag545x30, 1), &mut out);
            maybe(0.1, Item::new(SlrMag20, 1), &mut out);
            maybe(0.06, Item::new(VssMag10, 1), &mut out);
            maybe(0.15, Item::new(Ammo9x39, 20), &mut out);
            maybe(0.2, Item::new(Ammo12g, 12), &mut out);
        }
        LootTable::Civilian => {
            maybe(0.7, Item::new(CannedStew, 1), &mut out);
            maybe(0.6, Item::new(Water, 1), &mut out);
            maybe(0.5, Item::new(Crackers, 2), &mut out);
            maybe(0.5, Item::new(Cloth, 4), &mut out);
            maybe(0.5, Item::new(Bandage, 2), &mut out);
            maybe(0.3, Item::new(Ammo9, 15), &mut out);
            maybe(0.25, Item::new(Pickaxe, 1), &mut out);
            maybe(0.15, Item::new(HikingPack, 1), &mut out);
            maybe(0.08, Item::new(DuffelBag, 1), &mut out);
            maybe(0.2, Item::new(Batteries, 2), &mut out);
            maybe(0.08, Item::new(Wristwatch, 1), &mut out);
        }
        LootTable::Medical => {
            maybe(0.8, Item::new(Bandage, 3), &mut out);
            maybe(0.4, Item::new(Medkit, 1), &mut out);
            maybe(0.4, Item::new(Painkillers, 1), &mut out);
            maybe(0.35, Item::new(Tourniquet, 1), &mut out);
            maybe(0.3, Item::new(Splint, 1), &mut out);
            maybe(0.25, Item::new(ClottingGauze, 1), &mut out);
            maybe(0.2, Item::new(SalineDrip, 1), &mut out);
            maybe(0.3, Item::new(Water, 1), &mut out);
        }
        LootTable::Industrial => {
            maybe(0.7, Item::new(MetalParts, 6), &mut out);
            maybe(0.35, Item::new(Cloth, 4), &mut out);
            maybe(0.2, Item::new(Hatchet, 1), &mut out);
            maybe(0.2, Item::new(Pickaxe, 1), &mut out);
            maybe(0.25, Item::new(Ammo9, 20), &mut out);
            maybe(0.15, Item::new(Ammo762, 20), &mut out);
            maybe(0.2, Item::new(Ammo12g, 8), &mut out);
            maybe(0.06, worn(Mr133, 0), &mut out);
            maybe(0.3, Item::new(CircuitBoard, 1), &mut out);
            maybe(0.3, Item::new(Batteries, 4), &mut out);
            maybe(0.22, Item::new(FuelCan, 1), &mut out);
        }
        LootTable::Scav => {
            maybe(0.6, Item::new(CannedStew, 1), &mut out);
            maybe(0.5, Item::new(Water, 1), &mut out);
            maybe(0.4, Item::new(Bandage, 1), &mut out);
            maybe(0.35, Item::new(MetalParts, 3), &mut out);
            maybe(0.3, Item::new(Cloth, 3), &mut out);
            maybe(0.12, Item::new(Medkit, 1), &mut out);
            maybe(0.2, Item::new(Tourniquet, 1), &mut out);
            maybe(0.12, Item::new(Painkillers, 1), &mut out);
            maybe(0.1, Item::new(Splint, 1), &mut out);
            maybe(0.15, Item::new(Cash, 60), &mut out);
            // (Armour and packs aren't rolled here: a scav drops what they were wearing, see ai.rs.)
            maybe(0.12, Item::new(ChestRig, 1), &mut out);
            maybe(0.25, Item::new(Ammo545, 15), &mut out);
            maybe(0.25, Item::new(Ammo9x18, 12), &mut out);
            maybe(0.06, worn(Makarov, 0), &mut out);
            maybe(0.05, Item::new(ChemistKey, 1), &mut out);
            maybe(0.05, Item::new(CrateKey, 1), &mut out);
        }
        LootTable::Till => {
            maybe(0.07, Item::new(ChemistKey, 1), &mut out);
            maybe(0.05, Item::new(SafeKey, 1), &mut out);
            maybe(0.9, Item::new(Cash, notes), &mut out);
            maybe(0.25, Item::new(Batteries, 4), &mut out);
            maybe(0.1, Item::new(Wristwatch, 1), &mut out);
            maybe(0.04, Item::new(GoldChain, 1), &mut out);
        }
        LootTable::Groceries => {
            maybe(0.55, Item::new(CannedStew, 1), &mut out);
            maybe(0.5, Item::new(Crackers, 2), &mut out);
            maybe(0.5, Item::new(Water, 1), &mut out);
            maybe(0.2, Item::new(Water, 1), &mut out);
            maybe(0.15, Item::new(Batteries, 2), &mut out);
            maybe(0.05, Item::new(Cash, 20), &mut out);
        }
        LootTable::MedCabinet => {
            maybe(0.85, Item::new(Bandage, 4), &mut out);
            maybe(0.55, Item::new(Medkit, 1), &mut out);
            maybe(0.6, Item::new(Painkillers, 1), &mut out);
            maybe(0.4, Item::new(ClottingGauze, 2), &mut out);
            maybe(0.4, Item::new(Splint, 1), &mut out);
            maybe(0.35, Item::new(SalineDrip, 1), &mut out);
            maybe(0.22, Item::new(SurgicalKit, 1), &mut out);
            maybe(0.15, Item::new(Adrenaline, 1), &mut out);
            maybe(0.2, Item::new(Water, 1), &mut out);
            maybe(0.1, Item::new(Cash, 40), &mut out);
        }
        LootTable::Marked => {
            maybe(1.0, Item::new(Cash, notes * 2 + 200), &mut out);
            maybe(0.4, Item::new(GoldChain, 2), &mut out);
            maybe(0.5, Item::new(IntelFolder, 1), &mut out);
            maybe(0.3, Item { condition: 0.97, ..Item::loaded(Vss, 10) }, &mut out);
            maybe(0.25, Item { condition: 0.97, ..Item::loaded(Rpk74, 45) }, &mut out);
            maybe(0.25, Item { condition: 0.97, ..Item::loaded(M4, 30) }, &mut out);
            maybe(0.25, Item { condition: 0.97, ..Item::loaded(L85, 30) }, &mut out);
            maybe(0.25, Item { condition: 0.98, ..Item::loaded(Mp5, 30) }, &mut out);
            maybe(0.25, Item { condition: 0.97, ..Item::loaded(Slr, 20) }, &mut out);
            maybe(0.3, Item::new(ArmorCarrier, 1), &mut out);
            maybe(0.3, Item::new(AssaultHelmet, 1), &mut out);
            maybe(0.6, Item::new(Ammo545Ap, 60), &mut out);
            maybe(0.6, Item::new(Ammo762Ap, 60), &mut out);
            maybe(0.5, Item::new(SurgicalKit, 1), &mut out);
            maybe(0.5, Item::new(Adrenaline, 1), &mut out);
            maybe(0.4, Item::new(SafeKey, 1), &mut out);
        }
        LootTable::Locked => {
            maybe(0.8, Item::new(Cash, notes), &mut out);
            maybe(0.35, Item::new(GoldChain, 1), &mut out);
            maybe(0.4, Item::new(Wristwatch, 1), &mut out);
            maybe(0.4, Item::new(Medkit, 1), &mut out);
            maybe(0.3, worn(Pistol, 8), &mut out);
            maybe(0.2, worn(Stechkin, 20), &mut out);
            maybe(0.18, worn(Vityaz, 30), &mut out);
            maybe(0.15, worn(M1911, 7), &mut out);
            maybe(0.12, worn(Sterling, 34), &mut out);
            maybe(0.18, worn(Mr133, 6), &mut out);
            maybe(0.3, Item::new(Ammo9, 50), &mut out);
            maybe(0.3, Item::new(Ammo12g, 20), &mut out);
            maybe(0.1, Item::new(SafeKey, 1), &mut out);
            maybe(0.2, Item::new(IntelFolder, 1), &mut out);
        }
        LootTable::Fuel => maybe(0.6, Item::new(FuelCan, 1), &mut out),
        LootTable::Safe => {
            maybe(1.0, Item::new(Cash, notes + 160), &mut out);
            maybe(0.7, Item::new(GoldChain, 1), &mut out);
            maybe(0.35, Item::new(GoldChain, 2), &mut out);
            maybe(0.6, Item::new(Wristwatch, 1), &mut out);
            maybe(0.45, Item::new(IntelFolder, 1), &mut out);
            maybe(0.3, Item::new(Adrenaline, 1), &mut out);
            maybe(0.35, worn(Makarov, 8), &mut out);
            maybe(0.2, worn(M1911, 7), &mut out);
            maybe(0.15, worn(No4, 10), &mut out);
            maybe(0.3, Item::new(Ammo45, 21), &mut out);
            maybe(0.15, worn(Stechkin, 20), &mut out);
            maybe(0.3, Item::new(Ammo545Ap, 30), &mut out);
            maybe(0.3, Item::new(Ammo762Ap, 30), &mut out);
        }
        LootTable::Tools => {
            maybe(0.06, Item::new(CrateKey, 1), &mut out);
            maybe(0.8, Item::new(MetalParts, 8), &mut out);
            maybe(0.4, Item::new(MetalParts, 4), &mut out);
            maybe(0.2, Item::new(Hatchet, 1), &mut out);
            maybe(0.15, Item::new(Pickaxe, 1), &mut out);
            maybe(0.35, Item::new(Batteries, 4), &mut out);
            maybe(0.35, Item::new(CircuitBoard, 1), &mut out);
            maybe(0.15, Item::new(Ammo9, 20), &mut out);
        }
        LootTable::Wardrobe => {
            maybe(0.6, Item::new(Cloth, 6), &mut out);
            maybe(0.25, Item::new(SlingBag, 1), &mut out);
            maybe(0.15, Item::new(HikingPack, 1), &mut out);
            maybe(0.12, Item::new(ChestRig, 1), &mut out);
            maybe(0.3, Item::new(Cash, 80), &mut out);
            maybe(0.12, Item::new(Wristwatch, 1), &mut out);
            maybe(0.05, Item::new(GoldChain, 1), &mut out);
            // Someone kept a pistol in the wardrobe.
            maybe(0.05, worn(Makarov, 4), &mut out);
            maybe(0.06, Item::loaded(MakarovMag, 6), &mut out);
        }
        LootTable::Suitcase => {
            maybe(0.6, Item::new(Cloth, 4), &mut out);
            maybe(0.35, Item::new(Cash, notes / 2 + 10), &mut out);
            maybe(0.15, Item::new(Wristwatch, 1), &mut out);
            maybe(0.06, Item::new(GoldChain, 1), &mut out);
            maybe(0.3, Item::new(Crackers, 1), &mut out);
            maybe(0.3, Item::new(Water, 1), &mut out);
            maybe(0.25, Item::new(Bandage, 2), &mut out);
        }
        LootTable::Stash => {
            maybe(0.8, Item::new(Ammo762, 30), &mut out);
            maybe(0.5, Item::new(Ammo9, 24), &mut out);
            maybe(0.6, Item::new(Cash, notes), &mut out);
            maybe(0.3, Item::new(IntelFolder, 1), &mut out);
            maybe(0.35, Item::new(Medkit, 1), &mut out);
            maybe(0.2, worn(Pistol, 0), &mut out);
            maybe(0.1, Item::new(GoldChain, 1), &mut out);
            maybe(0.15, worn(Mr133, 0), &mut out);
            maybe(0.07, worn(Saiga12, 0), &mut out);
            maybe(0.12, Item::new(SaigaMag, 1), &mut out);
            maybe(0.1, worn(Vityaz, 0), &mut out);
            maybe(0.08, worn(Mp5, 0), &mut out);
            maybe(0.12, worn(No4, 0), &mut out);
            maybe(0.2, Item::new(Ammo303, 10), &mut out);
            maybe(0.08, worn(L85, 0), &mut out);
            maybe(0.1, worn(M1911, 0), &mut out);
            maybe(0.2, Item::new(Ammo45, 14), &mut out);
            maybe(0.1, Item::new(M1911Mag, 1), &mut out);
            maybe(0.1, worn(Sterling, 0), &mut out);
            maybe(0.2, Item::new(Ammo556, 20), &mut out);
            maybe(0.1, worn(Stechkin, 0), &mut out);
            maybe(0.15, Item::new(StechkinMag, 1), &mut out);
            maybe(0.25, worn(Makarov, 0), &mut out);
            maybe(0.4, Item::new(Ammo9x18, 24), &mut out);
            maybe(0.3, Item::new(MakarovMag, 1), &mut out);
            maybe(0.3, Item::new(PistolMag, 1), &mut out);
            maybe(0.35, Item::new(MagAkm, 1), &mut out);
            maybe(0.3, Item::new(Ammo12g, 10), &mut out);
        }
        LootTable::Desk => {
            maybe(0.07, Item::new(ChemistKey, 1), &mut out);
            maybe(0.06, Item::new(SafeKey, 1), &mut out);
            maybe(0.5, Item::new(Cash, 30), &mut out);
            maybe(0.4, Item::new(Batteries, 2), &mut out);
            maybe(0.3, Item::new(CircuitBoard, 1), &mut out);
            maybe(0.15, Item::new(Wristwatch, 1), &mut out);
            maybe(0.06, Item::new(GoldChain, 1), &mut out);
            maybe(0.3, Item::new(Crackers, 1), &mut out);
        }
        LootTable::Kitchen => {
            maybe(0.45, Item::new(CannedStew, 1), &mut out);
            maybe(0.35, Item::new(Crackers, 2), &mut out);
            maybe(0.3, Item::new(Water, 1), &mut out);
            maybe(0.12, Item::new(Batteries, 2), &mut out);
            maybe(0.05, Item::new(Cash, 20), &mut out);
        }
        LootTable::Fridge => {
            maybe(0.55, Item::new(Water, 1), &mut out);
            maybe(0.25, Item::new(Water, 1), &mut out);
            maybe(0.1, Item::new(CannedStew, 1), &mut out);
        }
        LootTable::Bedroom => {
            maybe(0.5, Item::new(Cloth, 4), &mut out);
            maybe(0.35, Item::new(Cash, 40), &mut out);
            maybe(0.12, Item::new(Wristwatch, 1), &mut out);
            maybe(0.07, Item::new(GoldChain, 1), &mut out);
            maybe(0.2, Item::new(Painkillers, 1), &mut out);
            maybe(0.05, worn(Makarov, 4), &mut out);
        }
        LootTable::Bookcase => {
            maybe(0.12, Item::new(Cash, 30), &mut out);
            maybe(0.03, Item::new(SafeKey, 1), &mut out);
            maybe(0.05, Item::new(IntelFolder, 1), &mut out);
        }
        LootTable::Office => {
            maybe(0.05, Item::new(ChemistKey, 1), &mut out);
            maybe(0.07, Item::new(SafeKey, 1), &mut out);
            maybe(0.35, Item::new(Cash, 30), &mut out);
            maybe(0.3, Item::new(Batteries, 2), &mut out);
            maybe(0.25, Item::new(CircuitBoard, 1), &mut out);
            maybe(0.1, Item::new(IntelFolder, 1), &mut out);
            maybe(0.25, Item::new(Crackers, 1), &mut out);
        }
        LootTable::Computer => {
            maybe(0.4, Item::new(CircuitBoard, 1), &mut out);
            maybe(0.25, Item::new(CopperWire, 1), &mut out);
            maybe(0.03, Item::new(IntelFolder, 1), &mut out);
        }
        LootTable::Gaming => {
            maybe(0.35, Item::new(CircuitBoard, 1), &mut out);
            maybe(0.2, Item::new(CopperWire, 1), &mut out);
        }
        LootTable::Servers => {
            maybe(0.6, Item::new(CircuitBoard, 2), &mut out);
            maybe(0.5, Item::new(CopperWire, 2), &mut out);
            maybe(0.08, Item::new(IntelFolder, 1), &mut out);
        }
        LootTable::Classroom => {
            maybe(0.3, Item::new(Batteries, 2), &mut out);
            maybe(0.3, Item::new(Crackers, 1), &mut out);
            maybe(0.2, Item::new(Bandage, 1), &mut out);
            maybe(0.15, Item::new(Cash, 15), &mut out);
        }
        LootTable::Laboratory => {
            maybe(0.5, Item::new(Bandage, 3), &mut out);
            maybe(0.35, Item::new(ClottingGauze, 1), &mut out);
            maybe(0.4, Item::new(SalineDrip, 1), &mut out);
            maybe(0.3, Item::new(SurgicalKit, 1), &mut out);
            maybe(0.25, Item::new(Adrenaline, 1), &mut out);
            maybe(0.4, Item::new(Painkillers, 1), &mut out);
        }
        LootTable::Locker => {
            maybe(0.4, Item::new(Cloth, 4), &mut out);
            maybe(0.3, Item::new(Bandage, 2), &mut out);
            maybe(0.25, Item::new(Cash, 40), &mut out);
            maybe(0.3, Item::new(Ammo545, 30), &mut out);
            maybe(0.2, Item::new(Mag545x30, 1), &mut out);
            maybe(0.15, Item::new(ChestRig, 1), &mut out);
            maybe(0.1, Item::new(AssaultPack, 1), &mut out);
            maybe(0.05, Item::new(CrateKey, 1), &mut out);
        }
        LootTable::Evidence => {
            maybe(0.5, Item::new(Cash, notes), &mut out);
            maybe(0.3, worn(Pistol, 0), &mut out);
            maybe(0.2, worn(Makarov, 0), &mut out);
            maybe(0.1, worn(M1911, 0), &mut out);
            maybe(0.12, worn(Mr133, 0), &mut out);
            maybe(0.4, Item::new(Ammo9, 20), &mut out);
            maybe(0.25, Item::new(Ammo9x18, 16), &mut out);
            maybe(0.2, Item::new(GoldChain, 1), &mut out);
            maybe(0.2, Item::new(IntelFolder, 1), &mut out);
        }
        LootTable::Church => {
            maybe(0.4, Item::new(Cash, 60), &mut out);
            maybe(0.5, Item::new(Cloth, 4), &mut out);
            maybe(0.05, Item::new(GoldChain, 1), &mut out);
        }
        LootTable::Bin => {
            maybe(0.35, Item::new(Cloth, 2), &mut out);
            maybe(0.3, Item::new(MetalParts, 2), &mut out);
            maybe(0.15, Item::new(Water, 1), &mut out);
            maybe(0.15, Item::new(Crackers, 1), &mut out);
            maybe(0.1, Item::new(CannedStew, 1), &mut out);
            maybe(0.1, Item::new(Batteries, 1), &mut out);
            maybe(0.04, Item::new(CrateKey, 1), &mut out);
            maybe(0.04, Item::new(ChemistKey, 1), &mut out);
        }
        LootTable::Boot => {
            maybe(0.4, Item::new(MetalParts, 4), &mut out);
            maybe(0.35, Item::new(Water, 1), &mut out);
            maybe(0.25, Item::new(CannedStew, 1), &mut out);
            maybe(0.3, Item::new(Cloth, 4), &mut out);
            maybe(0.3, Item::new(Bandage, 2), &mut out);
            maybe(0.08, Item::new(Medkit, 1), &mut out);
            maybe(0.15, Item::new(FuelCan, 1), &mut out);
            maybe(0.2, Item::new(Ammo9, 15), &mut out);
            maybe(0.12, Item::new(HikingPack, 1), &mut out);
            maybe(0.08, Item::new(DuffelBag, 1), &mut out);
            maybe(0.1, Item::new(Hatchet, 1), &mut out);
        }
        LootTable::Cargo => {
            maybe(0.6, Item::new(MetalParts, 8), &mut out);
            maybe(0.4, Item::new(Cloth, 6), &mut out);
            maybe(0.3, Item::new(CannedStew, 2), &mut out);
            maybe(0.25, Item::new(Batteries, 4), &mut out);
            maybe(0.25, Item::new(CircuitBoard, 1), &mut out);
            maybe(0.15, Item::new(FuelCan, 1), &mut out);
            maybe(0.15, Item::new(Medkit, 1), &mut out);
            maybe(0.2, Item::new(Ammo12g, 12), &mut out);
        }
        // (Only what `goods::more` has for them.)
        LootTable::OnDesk | LootTable::OnTable | LootTable::OnBench | LootTable::OnMantel | LootTable::OnBedside | LootTable::OnCounter | LootTable::OnAltar | LootTable::OnBunk => {}
    }
    // Gun parts turn up where guns and tools do, and some guns come with parts already on them.
    let mut p: f32 = match kind {
        LootTable::Military => 0.55,
        LootTable::Stash => 0.5,
        LootTable::Safe => 0.7,
        LootTable::Marked => 0.95,
        LootTable::Locked => 0.3,
        LootTable::Tools | LootTable::Industrial | LootTable::Evidence | LootTable::Locker => 0.2,
        LootTable::Scav => 0.12,
        _ => 0.0,
    };
    while rng.random::<f32>() < p {
        out.push(Item::new(PARTS[rng.random_range(0..PARTS.len())], 1));
        p *= 0.45;
    }
    out.extend(crate::goods::more(kind, land, rng));
    out.extend(crate::gear::found(kind, rng).map(|id| Item::new(id, 1)));
    // Now and then somebody's been here first; and now and then nobody ever has.
    if land.is_some() && kind.ordinary() {
        match rng.random::<f32>() {
            p if p < 0.09 => out.truncate(rng.random_range(0..2)),
            p if p > 0.93 => (0..2).for_each(|_| out.extend(crate::goods::more(kind, land, rng))),
            _ => {}
        }
    }
    for it in &mut out {
        it.mods = crate::guns::random_parts(it.id, 0.3, rng);
    }
    out
}

/// Every gun part, for loot.
pub const PARTS: [ItemId; 27] = [
    Suppressor762, Suppressor545, SuppressorPistol, MuzzleBrake, Choke, RailHandguard, Foregrip, SideRail, RedDot, PrismSight, RubberGrip, FoldingStock, PolymerMag, Mag762x45,
    Mag545x45, VssMag20, ShellTube, WeaponLight, LaserSight, RailCover, SlrMag30, BlackFurniture,
    HoloSight, LongScope, Brake556, Bipod, HandStop,
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LootTable {
    Military,
    Civilian,
    Scav,
    /// Pharmacies: dressings and kits.
    Medical,
    /// Garages and workshops: parts, tools, the odd box of rounds.
    Industrial,
    /// Shop tills: banknotes, and now and then something better.
    Till,
    /// Desks and cabinets in flats: small valuables and electronics.
    Desk,
    /// Shop and cafe shelves and kitchen cupboards: food and drink.
    Groceries,
    /// The pharmacy's locked cabinet: the good medical supplies.
    MedCabinet,
    /// Garage tool chests: parts, tools, electronics.
    Tools,
    /// Sideboards and wardrobes in flats: clothes, bags, the family silver.
    Wardrobe,
    /// Suitcases left behind when people fled: a bit of everything.
    Suitcase,
    /// Scav stashes: ammunition, money and the odd intel folder.
    Stash,
    /// Iron safes in the shops: takings, jewellery, and what somebody hid there since.
    Safe,
    /// The chest in a marked room: what somebody painted a stag on the door for.
    Marked,
    /// A room somebody locked when they left, and hoped to come back to.
    Locked,
    /// Jerrycans standing about in garages: some still have something in them.
    Fuel,
    /// Cupboards over a sink: tins, tea, and what cleans the floor.
    Kitchen,
    /// Cold once: things to drink, mostly.
    Fridge,
    /// Chests of drawers by a bed: what people didn't leave out.
    Bedroom,
    /// Books, records and games.
    Bookcase,
    /// Council desks and filing cabinets: paper, and what was kept on discs.
    Office,
    /// What's inside an office computer.
    Computer,
    /// And inside one somebody saved up for.
    Gaming,
    /// A rack of servers.
    Servers,
    /// A teacher's desk, with what was taken off the class.
    Classroom,
    /// The cupboard the nurses had to sign for.
    Laboratory,
    /// A soldier's own things.
    Locker,
    /// What the police took off people.
    Evidence,
    /// A vestry sideboard.
    Church,
    /// What people threw away.
    Bin,
    /// The backs of cars.
    Boot,
    /// Crates and boxes on their way somewhere, by boat or by rail.
    Cargo,
    // Out on top of things, one at a time (`lying`).
    OnDesk, OnTable, OnBench, OnMantel, OnBedside, OnCounter, OnAltar, OnBunk,
}

impl LootTable {
    /// Not in anything: something left out on a desk, a table or a bench. One thing or nothing.
    pub fn lying(self) -> bool {
        use LootTable::*;
        matches!(self, OnDesk | OnTable | OnBench | OnMantel | OnBedside | OnCounter | OnAltar | OnBunk)
    }

    /// Something anyone might have been through, or missed. (Not what's locked up or in somebody's
    /// pockets.)
    fn ordinary(self) -> bool {
        use LootTable::*;
        !self.lying() && !matches!(self, Safe | Marked | Locked | Fuel | Till | Scav | Bin | Laboratory)
    }

    pub const ALL: [LootTable; 41] = {
        use LootTable::*;
        [Military, Civilian, Scav, Medical, Industrial, Till, Desk, Groceries, MedCabinet, Tools, Wardrobe, Suitcase, Stash, Safe, Marked, Locked, Fuel, Kitchen, Fridge, Bedroom, Bookcase, Office, Computer, Gaming, Servers, Classroom, Laboratory, Locker, Evidence, Church, Bin, Boot, Cargo, OnDesk, OnTable, OnBench, OnMantel, OnBedside, OnCounter, OnAltar, OnBunk]
    };
}

/// A container in the world: supply crates, bodies, storage boxes.
#[derive(Component)]
pub struct LootBox {
    pub name: String,
    pub grid: Grid,
    /// Items not yet found, by uid, in the order a search turns them up (Tarkov-style: you
    /// rummage and items appear one at a time). Anything you put in is visible at once.
    pub hidden: Vec<u32>,
    /// Seconds spent on the item currently being searched for.
    pub search_t: f32,
}

impl LootBox {
    /// A container that has to be searched before its contents show.
    pub fn filled(name: &str, w: u8, h: u8, items: Vec<Item>) -> Self {
        let mut b = Self::open(name, w, h, items);
        // Top-left first, row by row, like eyes scanning a shelf.
        let mut order: Vec<_> = b.grid.items.iter().map(|p| (p.y, p.x, p.item.uid)).collect();
        order.sort();
        b.hidden = order.into_iter().map(|(_, _, u)| u).collect();
        b
    }

    /// A container whose contents you already know (your own storage, dropped items, your body).
    pub fn open(name: &str, w: u8, h: u8, items: Vec<Item>) -> Self {
        let mut grid = Grid::new(w, h);
        for mut it in items {
            // Never leaves anything out: it gets deeper if it has to.
            while let Some(rest) = grid.insert(it) {
                if grid.h > 120 {
                    break;
                }
                grid.h += 1;
                it = rest;
            }
        }
        Self { name: name.to_string(), grid, hidden: Vec::new(), search_t: 0.0 }
    }

    pub fn is_hidden(&self, uid: u32) -> bool {
        self.hidden.contains(&uid)
    }

    /// How long finding an item takes: bigger things take a little longer to dig out.
    pub fn search_time(item: &Item) -> f32 {
        let (w, h) = item.size();
        let extra = match item.id.rarity() {
            Rarity::Common => 0.0,
            Rarity::Uncommon => 0.4,
            Rarity::Rare => 1.0,
        };
        0.55 + 0.18 * (w as f32 * h as f32).min(8.0) + extra
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn things_are_counted_in_plain_words() {
        for (id, n, say) in [(ItemId::Medkit, 1, "a medkit"), (ItemId::Medkit, 2, "2 medkits"), (ItemId::CannedStew, 3, "3 cans of stew"), (ItemId::Wood, 50, "50 wood"), (ItemId::DogTag, 2, "2 Garrison tags"), (ItemId::Ak74m, 1, "an AK-74M assault rifle"), (ItemId::Batteries, 2, "2 batteries"), (ItemId::AssaultHelmet, 1, "an assault helmet"), (ItemId::Ammo545, 60, "60 5.45x39 rounds")] {
            assert_eq!(id.counted(n), say);
        }
    }

    #[test]
    fn every_gun_and_its_magazine_take_the_same_rounds() {
        for g in GUNS {
            let (n, round) = g.magazine().unwrap_or_else(|| panic!("{g:?} holds nothing"));
            assert_eq!(g.rounds().first(), Some(&round), "{g:?}");
            if let Some(m) = crate::mags::factory(g) {
                assert_eq!(m.rounds(), g.rounds(), "{m:?} for {g:?}");
                assert_eq!(crate::mags::holds(m), Some(n), "{m:?} for {g:?}");
            }
        }
    }

    #[test]
    fn weapons_and_tools_go_to_their_slots() {
        let mut inv = Inventory::starter();
        // The starting pistol, hatchet and pickaxe are worn, not packed, and the pistol is drawn.
        assert_eq!(inv.slot(Slot::Sidearm).map(|i| i.id), Some(ItemId::Pistol));
        assert_eq!(inv.slot(Slot::Axe).map(|i| i.id), Some(ItemId::Hatchet));
        assert_eq!(inv.slot(Slot::Pick).map(|i| i.id), Some(ItemId::Pickaxe));
        assert_eq!(inv.hand_item().map(|i| i.id), Some(ItemId::Pistol));
        assert_eq!(inv.count(ItemId::Pistol), 0, "nothing equipped is left in the grids");
        // Rifles fill primary, then secondary, then the bags (a raid pack has room for one).
        assert!(inv.equip_container(Item::new(ItemId::RaidPack, 1)).is_ok());
        for _ in 0..3 {
            assert!(inv.add(Item::loaded(ItemId::Rifle, 30)).is_none());
        }
        assert!(inv.slot(Slot::Primary).is_some() && inv.slot(Slot::Secondary).is_some());
        assert_eq!(inv.count(ItemId::Rifle), 1);
        // A slot only takes what it's for, and swapping hands back what was there.
        let axe = Item::new(ItemId::Hatchet, 1);
        let axe = inv.equip(Slot::Sidearm, axe).unwrap_err();
        let old = inv.equip(Slot::Axe, axe).unwrap().unwrap();
        assert_eq!(old.id, ItemId::Hatchet);
        // Taking the drawn pistol off puts it away.
        assert!(inv.unequip(Slot::Sidearm).is_some());
        assert!(inv.hands.is_none());
        // A number key equips a packed weapon into an empty slot.
        assert!(inv.stow(Item::loaded(ItemId::Pistol, 5)).is_none());
        assert!(inv.equip_from_grids(Slot::Sidearm));
        assert_eq!(inv.slot(Slot::Sidearm).map(|i| i.loaded), Some(5));
        // Weight counts what's worn.
        let w0 = inv.weight();
        inv.unequip(Slot::Primary);
        assert!(inv.weight() < w0);
    }

    #[test]
    fn whatever_you_make_fits_in_your_hand_and_makes_nobody_rich() {
        for r in RECIPES {
            assert!(r.qty >= 1 && r.qty <= r.out.def().stack, "{} of {:?} is more than a stack", r.qty, r.out);
            assert!(r.needs.iter().all(|(id, n)| *id != r.out && *n > 0 && *n as u32 <= id.def().stack as u32 * 8), "{:?}", r.out);
        }
        // Bought at the worst price and sold at the best, out of what turns up in cupboards.
        let first = RECIPES.iter().position(|r| r.out == HotStew && r.needs[0].0 == TomatoSoup).unwrap();
        for r in &RECIPES[first..] {
            let (cost, worth) = (r.needs.iter().map(|(i, n)| i.value() * *n as u32).sum::<u32>() as f32, (r.out.value() * r.qty as u32) as f32);
            assert!(worth * 0.85 <= cost * 1.25 && worth >= cost * 0.25, "{:?} is worth {worth} and costs {cost}", r.out);
        }
    }

    #[test]
    fn every_container_table_turns_things_up() {
        let mut rng = rand::rng();
        for t in [LootTable::Groceries, LootTable::MedCabinet, LootTable::Tools, LootTable::Wardrobe, LootTable::Suitcase, LootTable::Stash, LootTable::Safe] {
            let n: usize = (0..200).map(|_| roll_loot(t, &mut rng).len()).sum();
            assert!(n > 150, "{t:?} is nearly always empty");
            // Everything rolled fits a stack.
            for it in roll_loot(t, &mut rng) {
                assert!(it.count >= 1 && it.count <= it.id.def().stack, "{t:?}: {:?} x{}", it.id, it.count);
            }
        }
        assert_eq!(ItemId::GoldChain.rarity(), Rarity::Rare);
    }

    #[test]
    fn load_is_forgiving_and_packs_help() {
        let mut inv = Inventory::starter();
        let l = inv.load();
        assert_eq!(l.tier(), LoadTier::Light);
        assert_eq!(l.speed(), 1.0);
        assert_eq!(l.stamina_drain(), 1.0);
        // A big pack raises the limits.
        let before = l.comfy;
        let _ = inv.equip_container(Item::new(ItemId::RaidPack, 1));
        assert!(inv.load().comfy > before);
        // Even far past the limit you can still walk at a fair pace.
        let worst = Load { kg: 500.0, comfy: 35.0, heavy: 55.0, max: 75.0 };
        assert_eq!(worst.tier(), LoadTier::Critical);
        assert!(worst.speed() >= 0.6 && !worst.can_sprint());
        // Speed never jumps as weight goes up.
        let mut last = 1.0;
        for kg in 0..200 {
            let v = Load { kg: kg as f32, comfy: 35.0, heavy: 55.0, max: 75.0 }.speed();
            assert!(v <= last + 1e-6 && last - v < 0.02, "{kg}");
            last = v;
        }
    }

    #[test]
    fn carried_weight_adds_up() {
        let inv = Inventory::starter();
        let w = inv.weight();
        // Sling bag, pistol with 12 loaded, hatchet, pickaxe, 24 rounds, bandages, stew, water...
        assert!(w > 4.0 && w < 12.0, "starter kit weighs {w} kg");
        let mut heavy = Inventory::starter();
        let before = heavy.weight();
        heavy.add(Item::new(ItemId::Stone, 10));
        assert!((heavy.weight() - before - 1.2).abs() < 0.01);
    }

    #[test]
    fn grid_insert_stacks_and_rotates() {
        let mut g = Grid::new(2, 5);
        assert!(g.insert(Item::new(ItemId::Wood, 150)).is_none());
        assert_eq!(g.count(ItemId::Wood), 150);
        assert_eq!(g.items.len(), 2);
        // A 5x2 rifle only fits rotated in the remaining 2x4 space? No: it needs 2x5 free.
        let mut g2 = Grid::new(2, 5);
        assert!(g2.insert(Item::new(ItemId::Rifle, 1)).is_none());
        assert!(g2.items[0].item.rot);
    }

    #[test]
    fn inventory_take_across_grids() {
        let mut inv = Inventory::starter();
        inv.add(Item::new(ItemId::Wood, 30));
        assert_eq!(inv.take(ItemId::Wood, 20), 20);
        assert_eq!(inv.count(ItemId::Wood), 10);
    }

    #[test]
    fn equip_bigger_pack_moves_contents() {
        let mut inv = Inventory::starter();
        let before = inv.count(ItemId::Ammo9);
        let old = inv.equip_container(Item::new(ItemId::HikingPack, 1)).unwrap();
        assert_eq!(old.unwrap().id, ItemId::SlingBag);
        assert_eq!(inv.count(ItemId::Ammo9), before);
        assert_eq!(inv.backpack.as_ref().unwrap().1.w, 5);
    }

    #[test]
    fn a_vest_keeps_what_is_in_it_on_and_off() {
        let mut inv = Inventory::starter();
        let mut vest = Item::new(ItemId::ChestRig, 1);
        assert!(vest.inside.as_mut().unwrap().insert(Item::new(ItemId::Bandage, 2)).is_none());
        assert!(vest.inside.as_mut().unwrap().insert(Item::new(ItemId::ChestRig, 1)).is_some(), "no vest in a vest");
        let was = inv.count(ItemId::Bandage);
        // On, off, into a storage box and through a save.
        let old = inv.equip_container(vest).unwrap();
        assert_eq!(inv.count(ItemId::Bandage), was + 2);
        let kg = inv.weight();
        let off = inv.take_off(Category::Rig).unwrap();
        assert_eq!(inv.count(ItemId::Bandage), was);
        assert!((inv.weight() + off.weight() - kg).abs() < 1e-3);
        let mut chest = Grid::new(6, 5);
        let uid = off.uid;
        assert!(chest.insert(off).is_none());
        let mut chest: Grid = ron::from_str(&ron::to_string(&chest).unwrap()).unwrap();
        assert!(chest.case_mut(uid).unwrap().insert(Item::new(ItemId::Water, 1)).is_none());
        assert_eq!((chest.count(ItemId::Bandage), chest.count(ItemId::Water)), (2, 1));
        // Swapping full ones, each keeps its own.
        let mut other = Item::new(ItemId::PlateCarrier, 1);
        other.inside.as_mut().unwrap().insert(Item::new(ItemId::Cloth, 1));
        assert!(inv.equip_container(chest.items.remove(0).item).is_ok());
        let back = inv.equip_container(other).unwrap().unwrap();
        assert_eq!(back.inside.as_ref().unwrap().count(ItemId::Water), 1);
        assert_eq!(inv.count(ItemId::Bandage), was);
        assert!(inv.back_on(back).is_some(), "there's one on already");
        drop(old);
    }
}
