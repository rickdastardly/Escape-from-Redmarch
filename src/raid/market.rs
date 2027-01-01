//! Buying and selling between raids, with the same people as in the story and at their prices.
//!
//! Everybody sticks to their own line, and what they have never changes, so you always know who to
//! go to. You can only have so much of it in a day. The further you've got, and the more of what they
//! ask of you you've done (jobs.rs), the more of what they have they'll sell you. Rowan goes by tasks
//! and nothing else (errands.rs). What it looks like is in stall_page.rs.

use super::errands::{TASKS, Task};
use crate::{
    items::{ItemId, ItemId::*},
    trade::Offer,
};
use serde::{Deserialize, Serialize};

/// One of them: who (their place in `PEOPLE`), what they're for, and what they have. That's always
/// the same: each thing, the loyalty it takes, how many come at once and how many times a day.
pub struct Stall {
    pub who: u8,
    pub line: &'static str,
    pub has: &'static [(ItemId, u8, u16, u16)],
    pub swaps: &'static [Swap],
}

/// Something they'd sooner have things for than notes: how many of it, the loyalty it takes, how many
/// times a day, and what for.
pub struct Swap {
    pub get: ItemId,
    pub lot: u16,
    pub rank: u8,
    pub most: u16,
    pub want: &'static [(ItemId, u16)],
}

const fn swap(get: ItemId, lot: u16, rank: u8, most: u16, want: &'static [(ItemId, u16)]) -> Swap {
    Swap { get, lot, rank, most, want }
}

/// The one who sets the tasks (errands.rs).
pub const ROWAN: u8 = 19;

pub const STALLS: &[Stall] = &[
    Stall { who: 0, line: "Medic", has: &[
        (Bandage, 1, 1, 10), (Tourniquet, 1, 1, 5), (Splint, 1, 1, 5), (Painkillers, 1, 1, 5), (Medkit, 1, 1, 3),
        (ClottingGauze, 2, 1, 5), (SalineDrip, 2, 1, 3), (MedCase, 2, 1, 1),
        (SurgicalKit, 3, 1, 2), (Adrenaline, 3, 1, 2), (ClotPen, 3, 1, 2), (CourserPen, 3, 1, 1),
        (MendPen, 4, 1, 1), (OxPen, 4, 1, 1), (HawkPen, 4, 1, 1),
        (Scalpels, 4, 1, 1),
    ], swaps: &[
        swap(Medkit, 2, 1, 2, &[(SurgicalSpirit, 2), (Bandage, 4), (Syringes, 1)]),
        swap(SurgicalKit, 1, 2, 1, &[(Peroxide, 2), (Scissors, 3), (RubberGloves, 2)]),
        swap(MedCase, 1, 3, 1, &[(Antibiotics, 1), (Stethoscope, 2), (Thermometer, 4)]),
        swap(MendPen, 1, 4, 2, &[(BloodPlasma, 1)]),
    ] },
    Stall { who: 1, line: "AKs and shotguns", has: &[
        (Mr133, 1, 1, 2), (Ammo12g, 1, 10, 8), (Aks74u, 1, 1, 1), (Mag545x30, 1, 1, 6), (Ammo545, 1, 30, 6),
        (Rifle, 2, 1, 1), (MagAkm, 2, 1, 6), (Ammo762, 2, 30, 6), (Ak74m, 2, 1, 1), (Sks, 2, 1, 1),
        (Saiga12, 3, 1, 1), (SaigaMag, 3, 1, 4), (Mag545x45, 3, 1, 2), (Mag762x45, 3, 1, 2), (Ak104, 3, 1, 1),
        (Rpk74, 4, 1, 1), (Ammo545Ap, 4, 20, 2), (Ammo762Ap, 4, 20, 2), (Ak15, 4, 1, 1),
        (GunOil, 2, 1, 3), (GunBits, 3, 1, 1),
        // (The newer ones.)
        (Mag762x10, 1, 1, 6), (Ak74, 2, 1, 1), (Ak105, 2, 1, 1), (Ak103, 3, 1, 1), (Ak101, 3, 1, 1), (Ak101Mag, 3, 1, 5), (Rpk, 3, 1, 1), (Saiga12k, 4, 1, 1), (Ak12, 4, 1, 1),
        (Mag545x60, 4, 1, 1), (SaigaMag12, 4, 1, 2),
        (AkWoodGuard, 1, 1, 2), (WireStock, 1, 1, 2), (PlankStock, 1, 1, 2), (WoodGrip, 1, 1, 2), (WedgeComp, 1, 1, 2), (AkRailGuard, 2, 1, 1), (AkSlotGuard, 2, 1, 1), (WideGrip, 2, 1, 1),
        (TubeStock, 3, 1, 1), (TailGrip, 3, 1, 1), (TankBrake, 2, 1, 1), (ThumbholeStock, 4, 1, 1),
    ], swaps: &[
        swap(Aks74u, 1, 1, 1, &[(CleaningKit, 3), (GunOil, 4)]),
        swap(Ammo762, 60, 2, 3, &[(Gunpowder, 1), (Bolts, 2)]),
        swap(Ak74m, 1, 2, 1, &[(SpringSet, 3), (GunBits, 2)]),
        swap(Suppressor762, 1, 3, 1, &[(SteelPipe, 3), (WeldingRods, 2)]),
        swap(Rpk74, 1, 4, 1, &[(BrassStag, 2), (Medal, 2)]),
    ] },
    Stall { who: 4, line: "Guns, and only guns", has: &[
        (Pistol, 1, 1, 3), (Makarov, 1, 1, 3), (M1911, 1, 1, 2), (Sterling, 1, 1, 1), (Tt33, 1, 1, 3), (Mac10, 1, 1, 2),
        (Stechkin, 2, 1, 1), (Vityaz, 2, 1, 1), (Mp5, 2, 1, 1), (M9, 2, 1, 2), (Skorpion, 2, 1, 1), (Uzi, 2, 1, 1), (Mp40, 2, 1, 1),
        (L85, 3, 1, 1), (M4, 3, 1, 1), (Ppsh, 3, 1, 1), (Thompson, 3, 1, 1), (Ump, 3, 1, 1), (M16, 3, 1, 1),
        (Slr, 4, 1, 1), (Famas, 4, 1, 1), (Aug, 4, 1, 1), (M14, 4, 1, 1),
        // (The newer ones.)
        (Mp5k, 2, 1, 1), (P17, 2, 1, 2), (ThompsonM1, 2, 1, 1), (M45, 3, 1, 1), (Pb, 3, 1, 1), (M16A2, 3, 1, 1), (G36, 3, 1, 1), (Mp5Sd, 3, 1, 1),
        (M4Cqb, 4, 1, 1), (Vector, 4, 1, 1), (M21, 4, 1, 1), (Hk417, 4, 1, 1), (Scar, 4, 1, 1),
    ], swaps: &[
        swap(Mp5, 1, 2, 1, &[(Wristwatch, 4), (CigaretteCase, 1)]),
        swap(M4, 1, 3, 1, &[(Locket, 4), (SignetRing, 1)]),
        swap(Slr, 1, 4, 1, &[(PaintedSaint, 1), (SilverCup, 2)]),
        swap(WeaponCase, 1, 4, 1, &[(GoldWatch, 1), (BearerBonds, 1)]),
    ] },
    Stall { who: 18, line: "Shotguns and shotgun parts", has: &[
        (Mr133, 1, 1, 3), (Ammo12g, 1, 10, 10), (Choke, 1, 1, 2), (Coach, 1, 1, 2),
        (ShellTube, 2, 1, 2), (Ammo12gSlug, 2, 5, 6), (Saiga12, 2, 1, 1), (SaigaMag, 2, 1, 6), (M870, 2, 1, 1),
        (WeaponLight, 3, 1, 1), (LaserSight, 3, 1, 1),
        (RedDot, 4, 1, 1), (M1014, 4, 1, 1), (Ammo12gFlechette, 4, 5, 3),
        (CleaningKit, 2, 1, 1),
        // (The newer ones.)
        (SawnOff, 1, 1, 2), (DuckChoke, 1, 1, 1), (M590, 2, 1, 1), (M870Short, 2, 1, 1), (BreachBrake, 2, 1, 1), (ShotSuppressor, 4, 1, 1),
    ], swaps: &[
        swap(Ammo12g, 20, 1, 4, &[(Firelighters, 1), (BrownAle, 1)]),
        swap(Saiga12, 1, 2, 1, &[(Decanter, 1), (OldWhisky, 2)]),
        swap(M1014, 1, 4, 1, &[(Violin, 1), (Moonshine, 2)]),
    ] },
    Stall { who: 2, line: "Rounds and magazines", has: &[
        (Ammo9, 1, 30, 8), (Ammo9x18, 1, 30, 8), (Ammo45, 1, 30, 5), (PistolMag, 1, 1, 6), (MakarovMag, 1, 1, 6), (M1911Mag, 1, 1, 6), (SterlingMag, 1, 1, 4), (Ammo762x25, 1, 30, 6),
        (TtMag, 1, 1, 6), (MacMag, 1, 1, 6),
        (StechkinMag, 2, 1, 4), (VityazMag, 2, 1, 4), (Mp5Mag, 2, 1, 4), (AmmoCase, 2, 1, 1), (M9Mag, 2, 1, 6), (SkorpionMag, 2, 1, 4), (UziMag, 2, 1, 4), (Mp40Mag, 2, 1, 4),
        (Ammo9Hp, 2, 30, 4), (SmokeGrenade, 2, 1, 4),
        (Ammo556, 3, 30, 6), (M4Mag, 3, 1, 6), (Ammo762x51, 3, 20, 4), (SlrMag20, 3, 1, 4), (PpshDrum, 3, 1, 2), (ThompsonDrum, 3, 1, 2), (UmpMag, 3, 1, 4), (Ammo556Hp, 3, 30, 4), (FragGrenade, 3, 1, 3),
        (SlrMag30, 4, 1, 2), (FamasMag, 4, 1, 4), (AugMag, 4, 1, 4), (M14Mag, 4, 1, 4), (Ammo9Ap, 4, 20, 2),
        (MagCase, 4, 1, 1),
        // (The newer ones.)
        (P17Mag, 2, 1, 6), (ThompsonMag, 2, 1, 5), (Mp5Mag20, 2, 1, 4), (Mag556x20, 3, 1, 4), (G36Mag, 3, 1, 5), (M9Mag20, 3, 1, 2), (M1911Mag11, 3, 1, 2), (UziMag40, 3, 1, 2), (SkorpionMag30, 3, 1, 2),
        (Hk417Mag, 4, 1, 4), (ScarMag, 4, 1, 4), (VectorMag, 4, 1, 4), (M14Mag10, 4, 1, 3), (Mag556x40, 4, 1, 2), (Mp5Mag50, 4, 1, 1), (MacMag50, 4, 1, 1), (AugMag42, 4, 1, 1), (Mag556x60, 4, 1, 1),
    ], swaps: &[
        swap(AmmoCase, 1, 2, 1, &[(DogTag, 8), (Medal, 1)]),
        swap(Ammo545Ap, 60, 3, 2, &[(Gunpowder, 3), (BallBearings, 2)]),
        swap(Ammo762Ap, 40, 3, 2, &[(Gunpowder, 2), (SteelPipe, 1)]),
        swap(MagCase, 1, 3, 1, &[(DogTag, 10), (Medal, 4)]),
        swap(GrenadeCase, 1, 4, 1, &[(DogTag, 8), (SealedOrders, 1), (Medal, 1)]),
    ] },
    Stall { who: 10, line: "Sights and rifle parts", has: &[
        (RubberGrip, 1, 1, 2), (SideRail, 1, 1, 2), (MuzzleBrake, 1, 1, 2), (HandStop, 1, 1, 2), (StubbyGrip, 1, 1, 2), (GripTape, 1, 1, 3), (RecoilPad, 1, 1, 2),
        (RedDot, 2, 1, 1), (FoldingStock, 2, 1, 1), (Foregrip, 2, 1, 2), (RailHandguard, 2, 1, 1), (Brake556, 2, 1, 2), (PolymerMag, 2, 1, 4), (WeaponLight, 2, 1, 1), (ScopeRail, 2, 1, 2),
        (CarbineStock, 2, 1, 1), (CheekRest, 2, 1, 1),
        (HoloSight, 3, 1, 1), (LaserSight, 3, 1, 1), (Bipod, 3, 1, 1), (RailCover, 3, 1, 1), (SuppressorPistol, 3, 1, 1), (BlackFurniture, 3, 1, 1), (MicroDot, 3, 1, 1), (QuadHandguard, 3, 1, 1),
        (CompactScope, 3, 1, 1),
        (Suppressor545, 4, 1, 1), (Suppressor762, 4, 1, 1), (PrismSight, 4, 1, 1), (HeavyStock, 4, 1, 1), (HuntingScope, 4, 1, 1), (LongSuppressor, 4, 1, 1), (MatchTrigger, 4, 1, 1),
        (CameraLens, 4, 1, 1),
        // (The newer ones, and the rest of the older.)
        (ThreadCap, 1, 1, 2), (RidgeGrip, 1, 1, 2), (PanelGrip, 1, 1, 2), (ShellGuard, 1, 1, 2), (SlimGrip, 1, 1, 2), (RifleStock, 1, 1, 2), (SmallLight, 1, 1, 2), (HookHandle, 1, 1, 2),
        (FibreSights, 1, 1, 2), (SnapSling, 1, 1, 2), (BirdcageHider, 1, 1, 2), (ProngHider, 1, 1, 2), (StippledGrip, 1, 1, 2), (MouldedGrip, 1, 1, 2), (QuickSling, 1, 1, 2),
        (RadialBrake, 2, 1, 2), (ToothBrake, 2, 1, 2), (TriHider, 2, 1, 2), (ConeHider, 2, 1, 2), (PistolComp, 2, 1, 2), (FlameBooster, 2, 1, 2), (AngledGrip, 2, 1, 2), (KnobGrip, 2, 1, 2),
        (SkeletonFore, 2, 1, 2), (FlaredGrip, 2, 1, 2), (SteepGrip, 2, 1, 2), (FluteGrip, 2, 1, 2), (LowBlock, 2, 1, 2), (HeavyBuffer, 2, 1, 2), (TwoStageTrigger, 2, 1, 2), (LatchHandle, 2, 1, 2),
        (QuickRelease, 2, 1, 2), (RubberPanels, 2, 1, 2), (WoodPanels, 2, 1, 2), (TallSights, 2, 1, 2), (BobbedHammer, 2, 1, 2), (GelPad, 2, 1, 2), (LeatherCheek, 2, 1, 2), (PaddedSling, 2, 1, 2),
        (VentedBrake, 2, 1, 2), (TallGrip, 2, 1, 2), (CollapsingStock, 2, 1, 2), (ErgoGrip, 2, 1, 2), (StiffSpring, 2, 1, 2), (BigHandle, 2, 1, 2), (Magwell, 2, 1, 2), (NightSights, 2, 1, 2),
        (LightHammer, 2, 1, 2), (PistolLight, 2, 1, 2),
        (ChamberBrake, 3, 1, 1), (PistolStub, 3, 1, 1), (HexGuard, 3, 1, 1), (HoleGrip, 3, 1, 1), (LightStock, 3, 1, 1), (MiniDot, 3, 1, 1), (OpenDot, 3, 1, 1), (ScoutScope, 3, 1, 1),
        (PistolLaser, 3, 1, 1), (LinedBarrel, 3, 1, 1), (VentedTube, 3, 1, 1), (CoatedBolt, 3, 1, 1), (CaptiveSpring, 3, 1, 1), (CompetitionWell, 3, 1, 1), (SlimHandguard, 3, 1, 1), (GasRegulator, 3, 1, 1),
        (FoldingGrip, 3, 1, 1), (RailStock, 3, 1, 1), (PolishedBolt, 3, 1, 1),
        (StubSuppressor, 4, 1, 1), (FlowSuppressor, 4, 1, 1), (HexSuppressor, 4, 1, 1), (OffsetSuppressor, 4, 1, 1), (PodGrip, 4, 1, 1), (LightGuard, 4, 1, 1), (TanGuard, 4, 1, 1), (MiniStock, 4, 1, 1),
        (PrecisionStock, 4, 1, 1), (BoxDot, 4, 1, 1), (HoloMagnifier, 4, 1, 1), (PatrolScope, 4, 1, 1), (FarScope, 4, 1, 1), (BigLight, 4, 1, 1), (GreenLaser, 4, 1, 1), (ComboLight, 4, 1, 1),
        (PistolCombo, 4, 1, 1), (MatchBarrel, 4, 1, 1), (LightBolt, 4, 1, 1), (HairTrigger, 4, 1, 1), (HeavyBarrel, 4, 1, 1), (WideSuppressor, 4, 1, 1),
    ], swaps: &[
        swap(RedDot, 1, 1, 1, &[(OldCamera, 1)]),
        swap(HoloSight, 1, 2, 1, &[(UvLamp, 1), (Batteries, 1)]),
        swap(PrismSight, 1, 3, 1, &[(CameraLens, 1), (Screwdriver, 2)]),
        swap(LongScope, 1, 4, 1, &[(CameraLens, 1), (OperaGlasses, 1)]),
    ] },
    Stall { who: 11, line: "Armour, rigs and helmets", has: &[
        (ChestRig, 1, 1, 2), (SteelHelmet, 1, 1, 2), (SoftVest, 1, 1, 2), (MilitiaRig, 1, 1, 1),
        (FlakVest, 2, 1, 1), (TacticalVest, 2, 1, 1), (CompositeHelmet, 2, 1, 1), (CrewHeadset, 2, 1, 1),
        (PlateCarrier, 3, 1, 1), (HighCutHelmet, 3, 1, 1), (RaidHeadset, 3, 1, 1),
        (ArmorCarrier, 4, 1, 1), (AssaultHelmet, 4, 1, 1),
        (NylonCloth, 2, 1, 2), (AramidCloth, 3, 1, 1), (PlateKit, 4, 1, 1),
    ], swaps: &[
        swap(PlateCarrier, 1, 2, 1, &[(AramidCloth, 2), (SewingKit, 1)]),
        swap(ArmorCarrier, 1, 3, 1, &[(AramidCloth, 3), (ParachuteSilk, 1)]),
        swap(AssaultHelmet, 1, 4, 1, &[(PlateKit, 1)]),
    ] },
    Stall { who: 3, line: "Tools, packs and materials", has: &[
        (Hatchet, 1, 1, 3), (Pickaxe, 1, 1, 3), (SlingBag, 1, 1, 2), (Water, 1, 1, 6), (CannedStew, 1, 1, 6), (Nails, 1, 1, 6), (Soap, 1, 1, 3), (Rope, 1, 1, 2), (SeedPacket, 1, 1, 3), (FuelCan, 1, 1, 3),
        (HikingPack, 2, 1, 1), (Screws, 2, 1, 6), (DuctTape, 2, 1, 3), (Hammer, 2, 1, 1), (Pliers, 2, 1, 1), (Spanner, 2, 1, 1), (Fertiliser, 2, 1, 2), (SparkPlugs, 2, 1, 2), (Canvas, 2, 1, 2),
        (AssaultPack, 3, 1, 1), (CopperWire, 3, 1, 3), (WaterFilter, 3, 1, 1), (CarBattery, 3, 1, 1), (HandDrill, 3, 1, 1),
        (RaidPack, 4, 1, 1), (GasCylinder, 4, 1, 1),
        (RubberTube, 1, 1, 3), (HexNuts, 1, 5, 4), (EcoLamp, 1, 1, 4), (BakingSoda, 1, 1, 3), (Descaler, 1, 1, 2), (Awl, 1, 1, 2),
        (ColdWeld, 2, 1, 3), (WireCutters, 2, 1, 2), (Fleece, 2, 1, 2), (DrainCleaner, 2, 1, 2), (LooseOil, 2, 1, 2), (Bolts, 2, 1, 6),
        (ToolRoll, 3, 1, 1), (ArmouredHose, 3, 1, 1), (Sledgehammer, 3, 1, 1), (PowerSupply, 3, 1, 1),
        (PhaseConverter, 4, 1, 1), (CoolBox, 4, 1, 1),
    ], swaps: &[
        swap(AssaultPack, 1, 1, 1, &[(Canvas, 2), (Twine, 2)]),
        swap(RaidPack, 1, 2, 1, &[(NylonCloth, 1), (SewingKit, 2)]),
        swap(MoneyTin, 1, 2, 1, &[(Banknotes, 5), (OldCoins, 10)]),
        swap(CoolBox, 1, 3, 1, &[(VacuumFlask, 6), (SolarPanel, 2)]),
        swap(JunkBox, 1, 4, 1, &[(ToolRoll, 3), (RatchetSet, 4), (AngleGrinder, 4)]),
    ] },
    Stall { who: ROWAN, line: "Daft tasks, rare rifles", has: &[
        (Ammo303, 1, 10, 4), (FieldGlasses, 1, 1, 1), (Mosin, 1, 1, 1), (Ammo54R, 1, 10, 4),
        (No4, 2, 1, 1), (No4Mag, 2, 1, 4), (Kar98, 2, 1, 1), (Ammo792, 2, 10, 4),
        (NightGoggles, 3, 1, 1), (LongScope, 3, 1, 1), (Ammo9x39, 3, 20, 4), (VssMag10, 3, 1, 4), (Garand, 3, 1, 1), (Ammo3006, 3, 8, 4),
        (Vss, 4, 1, 1), (VssMag20, 4, 1, 2), (Svd, 4, 1, 1), (SvdMag, 4, 1, 4), (Sv98, 4, 1, 1), (Sv98Mag, 4, 1, 4), (Ammo54RAp, 4, 10, 2),
        // (The newer ones.)
        (Obrez, 1, 1, 1), (M9130, 2, 1, 1), (AsVal, 3, 1, 1), (Svds, 4, 1, 1), (Ax, 4, 1, 1), (AxMag, 4, 1, 3), (SvdMag20, 4, 1, 2),
    ], swaps: &[
        swap(KeyCase, 1, 2, 1, &[(Padlock, 6), (OfficeKey, 2), (Chain, 2)]),
        swap(TagCase, 1, 2, 1, &[(DogTag, 11)]),
        swap(DocCase, 1, 3, 1, &[(IntelFolder, 3), (Microfilm, 1)]),
        swap(StrongBox, 1, 4, 1, &[(GoldBar, 1), (PearlNecklace, 1), (Brooch, 1)]),
    ] },
];

/// Before somebody will trust you further: the level you've got to, and how you stand with them, in
/// hundredths. With Rowan it's tasks done.
pub const TRUST: [(u32, u16); 3] = [(5, 15), (12, 40), (20, 80)];
pub const TASKS_FOR: [u32; 3] = [3, 6, 10];
pub const NUMERALS: [&str; 4] = ["I", "II", "III", "IV"];

/// What's been bought and sold.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Dealings {
    /// Notes changed hands with each of them, ever.
    pub traded: Vec<(u8, u32)>,
    /// What a head for a bargain's worth (skills.rs), in hundredths.
    #[serde(default)]
    pub haggle: u8,
    /// What's been bought on this day, a lot at a time.
    pub day: u32,
    pub bought: Vec<(u8, ItemId, u16)>,
    /// Rowan's tasks done, and how far you are with the next.
    #[serde(default)]
    pub done: u8,
    #[serde(default)]
    pub got: u16,
    /// How you stand with each of them, in hundredths, for what you've done for them.
    #[serde(default)]
    pub standing: Vec<(u8, u16)>,
    /// The level you've got to (after.rs).
    #[serde(default)]
    pub level: u32,
    /// Swaps made on this day: who with, and which.
    #[serde(default)]
    pub swapped: Vec<(u8, u8, u16)>,
    /// What the scavs make of you (street.rs).
    #[serde(default)]
    pub street: i16,
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Deal {
    /// So many lots of something.
    Buy(u8, ItemId, u16),
    /// One of their swaps, so many times over.
    Swap(u8, u8, u16),
    /// The things in the stash with these numbers.
    Sell(u8, Vec<u32>),
    /// What Rowan owes you for a task.
    Collect,
}

pub fn day(now: u64) -> u32 {
    (now / 86_400) as u32
}

pub fn stall(who: u8) -> Option<&'static Stall> {
    STALLS.iter().find(|s| s.who == who)
}

impl Dealings {
    /// One to four.
    pub fn trust(&self, who: u8) -> usize {
        if who == ROWAN {
            return 1 + TASKS_FOR.iter().take_while(|t| self.done as u32 >= **t).count();
        }
        let n = self.stands(who);
        1 + TRUST.iter().take_while(|t| self.level >= t.0 && n >= t.1).count()
    }

    /// How you stand with them, in hundredths.
    pub fn stands(&self, who: u8) -> u16 {
        self.standing.iter().find(|t| t.0 == who).map_or(0, |t| t.1)
    }

    /// You've done something for them.
    pub fn thanked(&mut self, who: u8, by: u16) {
        match self.standing.iter_mut().find(|t| t.0 == who) {
            Some(t) => t.1 = t.1.saturating_add(by),
            None => self.standing.push((who, by)),
        }
    }

    /// What's off the price for being known, and for knowing things (the intel centre).
    pub fn off(&self, who: u8, intel: u8) -> f32 {
        (self.trust(who) - 1) as f32 * 0.03 + intel as f32 * 0.02 + self.haggle as f32 * 0.01
    }

    /// The task you're on, unless you've done them all.
    pub fn task(&self) -> Option<&'static Task> {
        TASKS.get(self.done as usize)
    }

    /// Whether it's done, and only wants collecting for.
    pub fn owed(&self) -> bool {
        self.task().is_some_and(|t| self.got >= t.times)
    }

    /// How many lots there still are for you.
    pub fn left(&self, who: u8, o: &Offer, day: u32) -> u16 {
        let had = if self.day == day { self.bought.iter().find(|b| (b.0, b.1) == (who, o.id)).map_or(0, |b| b.2) } else { 0 };
        o.left.saturating_sub(had)
    }

    /// And how many times there's still a swap to be had.
    pub fn swaps_left(&self, who: u8, n: u8, day: u32) -> u16 {
        let had = if self.day == day { self.swapped.iter().find(|b| (b.0, b.1) == (who, n)).map_or(0, |b| b.2) } else { 0 };
        stall(who).and_then(|s| s.swaps.get(n as usize)).map_or(0, |s| s.most.saturating_sub(had))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_gun_they_sell_can_be_fed_and_nothings_there_twice() {
        let all: Vec<ItemId> = STALLS.iter().flat_map(|s| s.has.iter().map(|h| h.0)).collect();
        let hungry: Vec<ItemId> = all.iter().copied().filter(|g| g.magazine().is_some_and(|(_, round)| !all.contains(&round))).collect();
        assert!(hungry.is_empty(), "nobody sells rounds for {hungry:?}");
        for s in STALLS {
            for (n, h) in s.has.iter().enumerate() {
                assert!(s.has[..n].iter().all(|b| b.0 != h.0), "{:?}", h.0);
                assert!(h.0.value() > 0 && (1..=4).contains(&h.1) && h.2 <= h.0.def().stack && h.3 > 0, "{:?}", h.0);
            }
        }
    }

    #[test]
    fn swaps_are_worth_it_to_both() {
        let mut bad = vec![];
        for s in STALLS {
            assert!(s.swaps.len() > 2, "{}", s.who);
            for w in s.swaps {
                assert!((1..=4).contains(&w.rank) && w.most > 0 && w.lot <= w.get.def().stack * 2, "{:?}", w.get);
                let (gets, gives) = (w.get.value() * w.lot as u32, w.want.iter().map(|(id, n)| id.value() * *n as u32).sum::<u32>());
                let k = gives as f32 / gets as f32;
                if !(0.78..=1.05).contains(&k) {
                    bad.push(format!("{:?}: {gets} for {gives}, {k:.2}", w.get));
                }
            }
        }
        assert!(bad.is_empty(), "{bad:#?}");
    }

    #[test]
    fn it_takes_a_level_and_a_few_jobs_to_be_trusted() {
        let mut d = Dealings { level: 50, ..Default::default() };
        assert_eq!(d.trust(0), 1);
        for (n, rank) in [(14, 1), (1, 2), (25, 3), (39, 3), (1, 4)] {
            d.thanked(0, n);
            assert_eq!(d.trust(0), rank);
        }
        d.level = 9;
        assert_eq!((d.trust(0), d.trust(1)), (2, 1));
    }
}
