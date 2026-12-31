//! Pictures of every item for the inventory grid, rendered from 3D models by
//! `tools/render_icons.py` (Blender, Eevee) at 96 px per grid cell and embedded in the binary.

use crate::items::{Category, ItemId};
use bevy::{
    asset::RenderAssetUsages,
    image::{CompressedImageFormats, ImageSampler, ImageType},
    prelude::*,
};
use std::{collections::HashMap, sync::OnceLock};

macro_rules! icons {
    ($($id:ident => $file:literal),* $(,)?) => {
        const ICON_PNGS: &[(ItemId, &[u8])] = &[$((ItemId::$id, include_bytes!(concat!("../assets/icons/", $file, ".png")))),*];

        /// What an item's picture is called, and its model if it's something you wear.
        pub fn file(id: ItemId) -> Option<&'static str> {
            #[allow(unreachable_patterns)]
            match id {
                $(ItemId::$id => Some($file),)*
                _ => None,
            }
        }
    };
}

icons! {
    Wood => "wood", Stone => "stone", Fiber => "fiber", Cloth => "cloth", IronOre => "ironore",
    MetalParts => "metalparts", Ammo762 => "ammo762", Ammo9 => "ammo9", Rifle => "rifle",
    Pistol => "pistol", Hatchet => "hatchet", Pickaxe => "pickaxe", Bandage => "bandage",
    Medkit => "medkit", CannedStew => "cannedstew", Crackers => "crackers", Water => "water",
    SlingBag => "slingbag", HikingPack => "hikingpack", RaidPack => "raidpack", ChestRig => "chestrig",
    Cash => "cash", Wristwatch => "wristwatch", GoldChain => "goldchain", Batteries => "batteries",
    CircuitBoard => "circuitboard", IntelFolder => "intelfolder", DogTag => "dogtag",
    AssaultPack => "assaultpack", FieldRucksack => "fieldrucksack", DuffelBag => "duffelbag",
    TacticalVest => "tacticalvest", PlateCarrier => "platecarrier", ArmorCarrier => "armorcarrier",
    SteelHelmet => "steelhelmet", CompositeHelmet => "compositehelmet", AssaultHelmet => "assaulthelmet",
    Ammo545 => "ammo545", Ammo12g => "ammo12g", Ammo9x39 => "ammo9x39", Ammo9x18 => "ammo9x18",
    Ak74m => "ak74m", Aks74u => "aks74u", Mr133 => "mr133", Vss => "vss", Slr => "slr", Ammo762x51 => "ammo762x51", RailCover => "railcover", SlrMag30 => "slrmag30", BlackFurniture => "blackfurniture", Makarov => "makarov",
    Tourniquet => "tourniquet", ClottingGauze => "clottinggauze", Splint => "splint", Painkillers => "painkillers",
    SurgicalKit => "surgicalkit", SalineDrip => "salinedrip", Adrenaline => "adrenaline",
    Suppressor762 => "suppressor762", Suppressor545 => "suppressor545", SuppressorPistol => "suppressorpistol",
    MuzzleBrake => "muzzlebrake", Choke => "choke", RailHandguard => "railhandguard", Foregrip => "foregrip",
    SideRail => "siderail", RedDot => "reddot", PrismSight => "prismsight", RubberGrip => "rubbergrip",
    FoldingStock => "foldingstock", PolymerMag => "polymermag", Mag762x45 => "mag762x45", Mag545x45 => "mag545x45",
    Rpk74 => "rpk74", Saiga12 => "saiga12", Vityaz => "vityaz", M4 => "m4", L85 => "l85", No4 => "no4", No4Mag => "magno4", Ammo303 => "ammo303", M1911 => "m1911", Mp5 => "mp5", Sterling => "sterling", M4Mag => "magm4", M1911Mag => "magm1911", Mp5Mag => "magmp5", SterlingMag => "magsterling", Ammo556 => "ammo556", Ammo45 => "ammo45", Stechkin => "stechkin", SaigaMag => "magsaiga", VityazMag => "magvityaz", StechkinMag => "magaps",
    MagAkm => "magakm", Mag545x30 => "mag545", VssMag10 => "vssmag10", SlrMag20 => "slrmag20", PistolMag => "magp38", MakarovMag => "magpm",
    VssMag20 => "vssmag20", ShellTube => "shelltube", WeaponLight => "weaponlight", LaserSight => "lasersight",
    HoloSight => "holosight", LongScope => "longscope", Brake556 => "brake556", Bipod => "bipod", HandStop => "handstop",
    FragGrenade => "fraggrenade", SmokeGrenade => "smokegrenade",
    FuelCan => "fuelcan", ChemistKey => "chemistkey", CrateKey => "cratekey", SafeKey => "safekey",
    EmptyBottle => "emptybottle", LakeWater => "lakewater", HotStew => "hotstew", PineTea => "pinetea",
    // tools/gun_icons.py and tools/kit_icons.py
    Tt33 => "tt33", M9 => "m9", Deagle => "deagle", Skorpion => "skorpion", Mp40 => "mp40", Ppsh => "ppsh",
    Ump => "ump", Mp7 => "mp7", Thompson => "thompson", Uzi => "uzi", Mac10 => "mac10", M870 => "m870",
    M1014 => "m1014", Coach => "coach", Mosin => "mosin", Kar98 => "kar98", Sv98 => "sv98", Sks => "sks",
    Ak74 => "ak74", Ak101 => "ak101", Ak103 => "ak103", Ak105 => "ak105", Ak12 => "ak12", Rpk => "rpk", Saiga12k => "saiga12k", M4Cqb => "m4cqb", M16A2 => "m16a2", Hk417 => "hk417", ThompsonM1 => "thompsonm1", M21 => "m21", M45 => "m45", Mp5Sd => "mp5sd", Mp5k => "mp5k", AsVal => "asval", Svds => "svds", SawnOff => "sawnoff", Obrez => "obrez", M9130 => "m9130", M590 => "m590", M870Short => "m870short", Pb => "pb",
    Ak101Mag => "ak101mag", Hk417Mag => "hk417mag", ThompsonMag => "thompsonmag",
    P17 => "p17", Scar => "scar", Vector => "vector", G36 => "g36", Ax => "ax", P17Mag => "p17mag", ScarMag => "scarmag", VectorMag => "vectormag", G36Mag => "g36mag", AxMag => "axmag",
    Garand => "garand", M14 => "m14", Svd => "svd", Aug => "aug", Famas => "famas", Hk416 => "hk416",
    M16 => "m16", Ak15 => "ak15", Ak104 => "ak104", M249 => "m249", Mg3 => "mg3", TtMag => "magtt",
    M9Mag => "magm9", DeagleMag => "magdeagle", SkorpionMag => "magskorpion", Mp40Mag => "magmp40", PpshDrum => "magppsh", UmpMag => "magump",
    Mp7Mag => "magmp7", ThompsonDrum => "magthompson", UziMag => "maguzi", MacMag => "magmac", Sv98Mag => "magsv98", M14Mag => "magm14",
    SvdMag => "magsvd", AugMag => "magaug", FamasMag => "magfamas", M249Box => "magm249", Mg3Drum => "magmg3", Ammo44 => "ammo44",
    Ammo46 => "ammo46", Ammo762x25 => "ammo762x25", Ammo3006 => "ammo3006", Ammo792 => "ammo792", Ammo54R => "ammo54r", Ammo54RAp => "ammo54rap",
    Ammo9Ap => "ammo9ap", Ammo9Hp => "ammo9hp", Ammo556Ap => "ammo556ap", Ammo556Hp => "ammo556hp", Ammo762x51Ap => "ammo762x51ap", Ammo45Ap => "ammo45ap",
    Ammo12gFlechette => "ammo12gflechette", BirdcageHider => "birdcagehider", ProngHider => "pronghider", TankBrake => "tankbrake", VentedBrake => "ventedbrake", LongSuppressor => "longsuppressor",
    WideSuppressor => "widesuppressor", QuadHandguard => "quadhandguard", SlimHandguard => "slimhandguard", HeavyBarrel => "heavybarrel", LightBarrel => "lightbarrel", GasRegulator => "gasregulator",
    StubbyGrip => "stubbygrip", TallGrip => "tallgrip", FoldingGrip => "foldinggrip", MicroDot => "microdot", CompactScope => "compactscope", HuntingScope => "huntingscope",
    ScopeRail => "scoperail", CarbineStock => "carbinestock", HeavyStock => "heavystock", CollapsingStock => "collapsingstock", RailStock => "railstock", RubberisedGrip => "rubberisedgrip",
    StippledGrip => "stippledgrip", MouldedGrip => "mouldedgrip", ErgoGrip => "ergogrip", ScaledGrip => "scaledgrip", RecoilPad => "recoilpad", CheekRest => "cheekrest",
    QuickSling => "quicksling", MatchTrigger => "matchtrigger", StiffSpring => "stiffspring", PolishedBolt => "polishedbolt", BigHandle => "bighandle", Magwell => "magwell",
    GripTape => "griptape", NightSights => "nightsights", LightHammer => "lighthammer", PistolLight => "pistollight",
    // src/finds.rs, tools/goods_more.py
    GoldWatch => "goldwatch", SignetRing => "signetring", CarriageClock => "carriageclock", BronzeLion => "bronzelion", ChinaVase => "chinavase",
    CigaretteCase => "cigarettecase", Decanter => "decanter", FirstEdition => "firstedition", CarvedOwl => "carvedowl", SilverTeapot => "silverteapot", Banknotes => "banknotes",
    BearerBonds => "bearerbonds", WoodenHorse => "woodenhorse", OperaGlasses => "operaglasses", Violin => "violin", BottledShip => "bottledship", FountainPen => "fountainpen",
    FlightRecorder => "flightrecorder", RadarTile => "radartile", ImageTube => "imagetube", GasAnalyser => "gasanalyser", BrokenScreen => "brokenscreen",
    PlugAdaptor => "plugadaptor", StrongMagnet => "strongmagnet", UvLamp => "uvlamp", LithiumCell => "lithiumcell", HeatingElement => "heatingelement", TabletComputer => "tabletcomputer",
    BodyCamera => "bodycamera", NetworkSwitch => "networkswitch", LockedDrive => "lockeddrive", VeinFinder => "veinfinder", TapeRecorder => "taperecorder", InsulatingTape => "insulatingtape",
    Sealant => "sealant", Chain => "chain", Padlock => "padlock", BallBearings => "ballbearings", AngleGrinder => "anglegrinder", SpiritLevel => "spiritlevel",
    FireExtinguisher => "fireextinguisher", PressureGauge => "pressuregauge", Crowbar => "crowbar", TinSnips => "tinsnips", Sandpaper => "sandpaper", WoolBlanket => "woolblanket",
    SewingKit => "sewingkit", Kettle => "kettle", FryingPan => "fryingpan", InsectSpray => "insectspray", VacuumFlask => "vacuumflask", Firelighters => "firelighters",
    Thermite => "thermite", CoalSack => "coalsack", FuelAdditive => "fueladditive", Candles => "candles", WaterTablets => "watertablets", BloodPlasma => "bloodplasma",
    Vitamins => "vitamins", Ophthalmoscope => "ophthalmoscope", Ventilator => "ventilator", GreyFolder => "greyfolder", Blueprints => "blueprints", IdPass => "idpass",
    SpringSet => "springset", AramidCloth => "aramidcloth", ParachuteSilk => "parachutesilk", Noodles => "noodles", RyeLoaf => "ryeloaf", FarmCheese => "farmcheese",
    SausageRing => "sausagering", PeaTin => "peatin", JamJar => "jamjar", Moonshine => "moonshine", Cordial => "cordial",
    // src/makings.rs, tools/goods_makings.py
    EcoLamp => "ecolamp", PowerFilter => "powerfilter", ArmouredCable => "armouredcable", WorkingScreen => "workingscreen", DoorCamera => "doorcamera", PictureSender => "picturesender",
    DiscDrive => "discdrive", SignalAmp => "signalamp", LogicChip => "logicchip", PhaseConverter => "phaseconverter", DataCassette => "datacassette", RubberTube => "rubbertube",
    ArmouredHose => "armouredhose", HexNuts => "hexnuts", Fleece => "fleece", NylonCloth => "nyloncloth", ColdWeld => "coldweld", BakingSoda => "bakingsoda",
    QuarryCharge => "quarrycharge", DrainCleaner => "draincleaner", Descaler => "descaler", WindowCleaner => "windowcleaner", LooseOil => "looseoil", ToolRoll => "toolroll",
    Multitool => "multitool", Awl => "awl", WireCutters => "wirecutters", Sledgehammer => "sledgehammer", GunBits => "gunbits", PlateKit => "platekit",
    Scalpels => "scalpels", WorkshopManual => "workshopmanual", CookeryBook => "cookerybook", CameraLens => "cameralens", GiltCockerel => "giltcockerel", Baubles => "baubles",
    JunkBox => "junkbox", CoolBox => "coolbox", MagCase => "magcase", GrenadeCase => "grenadecase", MoneyTin => "moneytin", DocCase => "doccase",
    TagCase => "tagcase",
    // tools/goods_icons.py
    OldCoins => "oldcoins", Locket => "locket", RingBox => "ringbox", PocketWatch => "pocketwatch", Medal => "medal",
    SilverCup => "silvercup", Candlestick => "candlestick", BrassStag => "brassstag", PaintedSaint => "paintedsaint", StampAlbum => "stampalbum",
    MusicBox => "musicbox", GoldBar => "goldbar", OldWhisky => "oldwhisky", Cigarettes => "cigarettes", Lighter => "lighter",
    HandPhone => "handphone", LaptopComputer => "laptopcomputer", HardDrive => "harddrive", GraphicsCard => "graphicscard", HandRadio => "handradio",
    CopperWire => "copperwire", LightBulbs => "lightbulbs", SparkPlugs => "sparkplugs", CarBattery => "carbattery", PowerCell => "powercell",
    Multimeter => "multimeter", GeigerCounter => "geigercounter", GuidanceUnit => "guidanceunit", CodeBook => "codebook", FieldDiary => "fielddiary",
    SampleCase => "samplecase", DuctTape => "ducttape", Nails => "nails", Screws => "screws", Hammer => "hammer",
    Screwdriver => "screwdriver", Spanner => "spanner", Pliers => "pliers", HandDrill => "handdrill", Rope => "rope",
    PaintTin => "painttin", Canvas => "canvas", GasCylinder => "gascylinder", WaterFilter => "waterfilter", SeedPacket => "seedpacket",
    Fertiliser => "fertiliser", Soap => "soap", Matches => "matches", ToiletRoll => "toiletroll", Chocolate => "chocolate",
    Peaches => "peaches", Jerky => "jerky", Honey => "honey", Lemonade => "lemonade", CoffeeTin => "coffeetin",
    MilkTin => "milktin", Potatoes => "potatoes", OfficeKey => "officekey", WardKey => "wardkey", SchoolKey => "schoolkey",
    CellKey => "cellkey", BarracksKey => "barrackskey", HotelKey => "hotelkey", FlatPines => "flatpines", FlatCinder => "flatcinder",
    FlatOrrin => "flatorrin", FlatMerrow => "flatmerrow", FlatVarn => "flatvarn", FlatMarches => "flatmarches", FlatFen => "flatfen",
    FlatWells => "flatwells", FlatBarrows => "flatbarrows", FlatHarrock => "flatharrock", FlatWeald => "flatweald", FlatGrey => "flatgrey",
    MarkedPines => "markedpines", MarkedCinder => "markedcinder", MarkedOrrin => "markedorrin", MarkedMerrow => "markedmerrow", MarkedVarn => "markedvarn",
    MarkedMarches => "markedmarches", MarkedFen => "markedfen", MarkedWells => "markedwells", MarkedBarrows => "markedbarrows", MarkedHarrock => "markedharrock",
    MarkedWeald => "markedweald", MarkedGrey => "markedgrey", KeyCase => "keycase", AmmoCase => "ammocase", MedCase => "medcase",
    WeaponCase => "weaponcase", StrongBox => "strongbox", Cabbage => "cabbage", Beetroot => "beetroot",
    CourserPen => "courserpen", OxPen => "oxpen", ClotPen => "clotpen", HawkPen => "hawkpen", MendPen => "mendpen",
    NightGoggles => "nightgoggles", FieldGlasses => "fieldglasses", TripMine => "tripmine",
    Bolts => "bolts", SteelPipe => "steelpipe", Planks => "planks", Glue => "superglue", Cement => "cement",
    Hose => "hose", WeldingRods => "weldingrods", TapeMeasure => "tapemeasure", RatchetSet => "ratchetset",
    Hacksaw => "hacksaw", PipeWrench => "pipewrench", BoltCutters => "boltcutters",
    SolderingIron => "solderingiron", Whetstone => "whetstone", FileSet => "fileset", Twine => "twine",
    GunOil => "gunoil", CleaningKit => "cleaningkit", AirFilter => "airfilter",
    FilterCartridge => "filtercartridge", MotorOil => "motoroil", LampOil => "lampoil",
    Gunpowder => "gunpowder", PowerCord => "powercord", Relay => "relay", Capacitors => "capacitors",
    Fuses => "fuses", SolarPanel => "solarpanel", ElectricMotor => "electricmotor",
    PowerSupply => "powersupply", Processor => "processor", MemorySticks => "memorysticks",
    CoolingFan => "coolingfan", FlashDrive => "flashdrive", OldCamera => "oldcamera",
    HandheldGame => "gamepad", RadioValves => "radiovalve", SignalCable => "militarycable",
    SatPhone => "satphone", ThermalCore => "thermalcore", Syringes => "syringes",
    SurgicalSpirit => "surgicalspirit", Peroxide => "peroxide", TestTubes => "testtubes",
    Antibiotics => "antibiotics", SalineBottle => "salinebottle", Reagent => "reagent",
    Microscope => "microscope", Stethoscope => "stethoscope", Thermometer => "thermometer",
    RubberGloves => "rubbergloves", Defibrillator => "defibrillator", XrayPlates => "xrayplates",
    Towel => "towel", Bleach => "bleach", WashingPowder => "washingpowder", Toothpaste => "toothpaste",
    Razor => "razor", Scissors => "scissors", AlarmClock => "alarmclock", Teapot => "teapot",
    WritingPaper => "writingpaper", Paperback => "paperback", Sugar => "sugar", TeaTin => "teabox",
    Salt => "salt", ChinaCat => "chinacat", PlayingCards => "playingcards", ChessSet => "chessset",
    VinylRecord => "vinylrecord", SilverSpoons => "silverspoons", PearlNecklace => "pearlnecklace",
    Brooch => "brooch", Scent => "scent", EnamelEgg => "enamelegg", OilPainting => "oilpainting",
    PhotoAlbum => "photoalbum", BrassCompass => "brasscompass", TinGlobe => "tinglobe",
    PrayerBook => "prayerbook", Censer => "incense", SurveyMap => "surveymap", SealedOrders => "sealedorders",
    Microfilm => "microfilm", RubberStamp => "rubberstamp", Sardines => "sardines", TomatoSoup => "souptin",
    OatBar => "oatbar", AppleJuice => "juicecarton", BrownAle => "beer", Gherkins => "gherkins",
    RationPack => "rationpack", EnergyDrink => "energydrink", FishingReel => "fishingreel",
    MessTin => "messtin", BootPolish => "bootpolish", RailwayLamp => "raillamp",
    Ammo762Ap => "ammo762ap", Ammo545Ap => "ammo545ap", Ammo12gSlug => "ammo12gslug",
    // src/mods.rs, tools/kit_icons.py
    ThreadCap => "threadcap", FlameBooster => "flamebooster", RadialBrake => "radialbrake", ToothBrake => "toothbrake", TriHider => "trihider", ConeHider => "conehider",
    ChamberBrake => "chamberbrake", WedgeComp => "wedgecomp", StubSuppressor => "stubsuppressor", FlowSuppressor => "flowsuppressor", HexSuppressor => "hexsuppressor", OffsetSuppressor => "offsetsuppressor",
    PistolStub => "pistolstub", PistolComp => "pistolcomp", DuckChoke => "duckchoke", BreachBrake => "breachbrake", ShotSuppressor => "shotsuppressor", AngledGrip => "angledgrip",
    RidgeGrip => "ridgegrip", KnobGrip => "knobgrip", SkeletonFore => "skeletonfore", PodGrip => "podgrip", PanelGrip => "panelgrip", FlaredGrip => "flaredgrip",
    LightGuard => "lightguard", ShellGuard => "shellguard", HexGuard => "hexguard", TanGuard => "tanguard", AkRailGuard => "akrailguard", AkSlotGuard => "akslotguard",
    AkWoodGuard => "akwoodguard", SteepGrip => "steepgrip", SlimGrip => "slimgrip", FluteGrip => "flutegrip", HoleGrip => "holegrip", WideGrip => "widegrip",
    TailGrip => "tailgrip", WoodGrip => "woodgrip", MiniStock => "ministock", RifleStock => "riflestock", LightStock => "lightstock", PrecisionStock => "precisionstock",
    WireStock => "wirestock", TubeStock => "tubestock", PlankStock => "plankstock", ThumbholeStock => "thumbholestock", MiniDot => "minidot", OpenDot => "opendot",
    BoxDot => "boxdot", ScoutScope => "scoutscope", HoloMagnifier => "holomagnifier", PatrolScope => "patrolscope", FarScope => "farscope", SmallLight => "smalllight",
    BigLight => "biglight", GreenLaser => "greenlaser", ComboLight => "combolight", PistolLaser => "pistollaser", PistolCombo => "pistolcombo", MatchBarrel => "matchbarrel",
    LinedBarrel => "linedbarrel", LowBlock => "lowblock", VentedTube => "ventedtube", LightBolt => "lightbolt", CoatedBolt => "coatedbolt", HeavyBuffer => "heavybuffer",
    CaptiveSpring => "captivespring", HairTrigger => "hairtrigger", TwoStageTrigger => "twostagetrigger", LatchHandle => "latchhandle", HookHandle => "hookhandle", QuickRelease => "quickrelease",
    CompetitionWell => "competitionwell", RubberPanels => "rubberpanels", WoodPanels => "woodpanels", FibreSights => "fibresights", TallSights => "tallsights", BobbedHammer => "bobbedhammer",
    GelPad => "gelpad", LeatherCheek => "leathercheek", PaddedSling => "paddedsling", SnapSling => "snapsling", Mag556x20 => "mag556x20", Mag556x40 => "mag556x40",
    Mag556x60 => "mag556x60", Mag545x60 => "mag545x60", Mag762x10 => "mag762x10", Mp5Mag20 => "mp5mag20", Mp5Mag50 => "mp5mag50", M9Mag20 => "m9mag20",
    M1911Mag11 => "m1911mag11", UziMag40 => "uzimag40", MacMag50 => "macmag50", SkorpionMag30 => "skorpionmag30", Mp7Mag20 => "mp7mag20", AugMag42 => "augmag42",
    SaigaMag12 => "saigamag12", SvdMag20 => "svdmag20", M14Mag10 => "m14mag10",
    // tools/make_gear.py
    Bandolier => "bandolier", FishingVest => "fishingvest", MilitiaRig => "militiarig", BeltKit => "beltkit", MicroRig => "microrig", ScoutVest => "scoutvest", ReconRig => "reconrig", BreacherRig => "breacherrig", MarksmanRig => "marksmanrig", AssaultRig => "assaultrig", MilitiaCarrier => "militiacarrier", RaiderCarrier => "raidercarrier", AssaultCarrier => "assaultcarrier", SoftVest => "softvest", PoliceVest => "policevest", FlakVest => "flakvest", SlickPlates => "slickplates", SiegeArmour => "siegearmour", Drawstring => "drawstring", DayPack => "daypack", SchoolBag => "schoolbag", TacSling => "tacsling", Satchel => "satchel", PatrolPack => "patrolpack", MedicPack => "medicpack", MountainPack => "mountainpack", ScoutRaid => "scoutraid", FramePack => "framepack", TrapperPack => "trapperpack", RollTop => "rolltop", TankerCap => "tankercap", RiotHelmet => "riothelmet", AirborneHelmet => "airbornehelmet", HighCutHelmet => "highcuthelmet", BunkerHelmet => "bunkerhelmet", FurHat => "furhat", Beanie => "beanie", Boonie => "boonie", BallCap => "ballcap", PatrolHeadset => "patrolheadset", CrewHeadset => "crewheadset", RaidHeadset => "raidheadset", Balaclava => "balaclava", Shemagh => "shemagh", Bandana => "bandana", Respirator => "respirator", GasMask => "gasmask", FaceGuard => "faceguard", Sunglasses => "sunglasses", ShootingGlasses => "shootingglasses", BallisticGoggles => "ballisticgoggles", WeldGoggles => "weldgoggles",
}

/// Skills and level badges (tools/skill_icons.py), 160 px, light on nothing.
macro_rules! emblems {
    ($($name:literal),* $(,)?) => {
        const EMBLEM_PNGS: &[(&str, &[u8])] = &[$(($name, include_bytes!(concat!("../assets/icons/skills/", $name, ".png")))),*];
    };
}

emblems! {
    "armour", "awareness", "badge0", "badge1", "badge2", "badge3", "badge4", "badge5", "badge6", "badge7", "bartering", "building", "crafting", "driving", "endurance", "felling", "grit", "guncare", "handling", "leadership", "m_ak74m", "m_aks74u", "m_makarov", "m_mr133", "m_pistol", "m_rifle", "m_slr", "m_vss", "magazines", "marksmanship", "medicine", "melee", "metabolism", "recoil", "scavenging", "stealth", "strength", "throwing", "vitality",
}

static EMBLEMS: OnceLock<HashMap<&'static str, Handle<Image>>> = OnceLock::new();
static ICONS: OnceLock<HashMap<ItemId, Handle<Image>>> = OnceLock::new();

/// What an older pack, rig or helmet is called in the models of things people wear.
fn worn_layer(id: ItemId) -> Option<&'static str> {
    Some(match id {
        ItemId::HikingPack => "hikingpack",
        ItemId::AssaultPack => "assaultpack",
        ItemId::RaidPack => "raidpack",
        ItemId::FieldRucksack => "fieldrucksack",
        ItemId::DuffelBag => "duffelbag",
        ItemId::ChestRig => "chestrig",
        ItemId::TacticalVest => "tacticalvest",
        ItemId::PlateCarrier => "platecarrier",
        ItemId::ArmorCarrier => "armorcarrier",
        ItemId::SteelHelmet => "steelhelmet",
        ItemId::CompositeHelmet => "compositehelmet",
        ItemId::AssaultHelmet => "assaulthelmet",
        // (The small picture by a saved game only has these: whatever's most like it.)
        _ => match crate::gear::find(id)?.def() {
            d if d.cat == Category::Backpack => if d.h > 3 { "raidpack" } else { "assaultpack" },
            d if d.cat == Category::Rig => if id.armour().is_some() { "platecarrier" } else { "chestrig" },
            d if d.cat == Category::Helmet && id.helmet().is_some() => "steelhelmet",
            _ => return None,
        },
    })
}

/// What it's called in the models of things people wear (`ai::worn_parts`), if it's one of them.
pub fn model(id: ItemId) -> Option<&'static str> {
    if crate::gear::find(id).is_some() { file(id) } else { worn_layer(id) }
}

/// The picture of a skill or a badge, by name.
pub fn skill(name: &str) -> Option<Handle<Image>> {
    EMBLEMS.get().and_then(|m| m.get(name).cloned())
}

/// The picture for an item, once `load_icons` has run.
/// Every item there is (each has a picture).
pub fn every_item() -> Vec<ItemId> {
    ICON_PNGS.iter().map(|(id, _)| *id).collect()
}

pub fn icon(id: ItemId) -> Option<Handle<Image>> {
    ICONS.get().and_then(|m| m.get(&id).cloned())
}

pub fn load_icons(mut images: ResMut<Assets<Image>>) {
    let mut map = HashMap::new();
    for (id, bytes) in ICON_PNGS {
        match Image::from_buffer(bytes, ImageType::Extension("png"), CompressedImageFormats::NONE, true, ImageSampler::linear(), RenderAssetUsages::RENDER_WORLD) {
            Ok(img) => {
                map.insert(*id, images.add(img));
            }
            Err(e) => warn!("item icon for {id:?}: {e}"),
        }
    }
    let _ = ICONS.set(map);
    let mut emblems = HashMap::new();
    for (name, bytes) in EMBLEM_PNGS {
        match Image::from_buffer(bytes, ImageType::Extension("png"), CompressedImageFormats::NONE, true, ImageSampler::linear(), RenderAssetUsages::RENDER_WORLD) {
            Ok(img) => {
                emblems.insert(*name, images.add(img));
            }
            Err(e) => warn!("skill picture {name}: {e}"),
        }
    }
    let _ = EMBLEMS.set(emblems);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_item_has_a_picture_of_the_right_shape() {
        for (id, bytes) in ICON_PNGS {
            let img = Image::from_buffer(bytes, ImageType::Extension("png"), CompressedImageFormats::NONE, true, ImageSampler::linear(), RenderAssetUsages::RENDER_WORLD).unwrap();
            let d = id.def();
            assert_eq!((img.width(), img.height()), (d.w as u32 * 96, d.h as u32 * 96), "{id:?}");
        }
    }
}
