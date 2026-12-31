//! More of the parts that go on guns, and longer and shorter magazines. Each says which of the
//! older parts it's `like`: it goes on whatever they go on, in the same place, and takes the same
//! things off (guns.rs). The models are in assets/guns/mods.glb (tools/build_mods.py); a magazine
//! is the gun's own, stretched.

use crate::{
    armoury::{self, Feed},
    goods::{Good, g},
    guns::Fit,
    items::{Category, ItemId::{self, *}, Rarity},
};
use bevy::prelude::*;

/// What it is, as far as it matters to anything but its numbers.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Is {
    /// How far it reaches past where it screws on.
    Muzzle(f32),
    /// Something under the handguard, and whether you close your hand round it.
    Under(bool),
    /// Bolted on, and there to be seen.
    Fixed,
    /// How high its line of aim is over the rail.
    Glass(f32),
    /// The same for one with a lit mark: where the window is in front of that, and half its size.
    Dot(f32, f32, (f32, f32)),
    /// Whether it lights the way, whether it puts a dot on things, and whether that's green.
    Beam(bool, bool, bool),
    Inside,
    /// Rounds, and how much it's stretched from the one it's like.
    Mag(u16, (f32, f32, f32)),
}

pub struct Mod {
    pub good: Good,
    pub is: Is,
    pub like: &'static [ItemId],
    pub fit: Fit,
}

const F: Fit = Fit { rise: 1.0, side: 1.0, spread: 1.0, hip: 1.0, speed: 1.0, reload: 1.0, handling: 1.0, loud: 1.0, pattern: 1.0, length: 0.0, zoom: 1.0, rested: 1.0 };
const C: Rarity = Rarity::Common;
const U: Rarity = Rarity::Uncommon;
const R: Rarity = Rarity::Rare;

#[allow(clippy::too_many_arguments)]
const fn p(id: ItemId, is: Is, like: &'static [ItemId], name: &'static str, short: &'static str, size: (u8, u8), rarity: Rarity, value: u32, kg: f32, fit: Fit, desc: &'static str, lore: &'static str) -> Mod {
    let cat = if matches!(is, Is::Mag(..)) { Category::Magazine } else { Category::Part };
    Mod { good: g(id, name, short, size, 1, cat, rarity, value, kg, desc, lore), is, like, fit }
}

const HIDERS: &[ItemId] = &[BirdcageHider];
const CANS: &[ItemId] = &[Suppressor545];
const AK_BRAKES: &[ItemId] = &[TankBrake];
const LONG: &[ItemId] = &[VentedBrake];
const PISTOLS: &[ItemId] = &[SuppressorPistol];
const SHOTGUNS: &[ItemId] = &[Choke];
const UNDER: &[ItemId] = &[HandStop];
const AR_GUARDS: &[ItemId] = &[QuadHandguard, SlimHandguard];
const AR_GRIPS: &[ItemId] = &[RubberisedGrip];
const AK_GRIPS: &[ItemId] = &[ErgoGrip, ScaledGrip];
const AR_STOCKS: &[ItemId] = &[CarbineStock, HeavyStock];
const AK_STOCKS: &[ItemId] = &[CollapsingStock, RailStock];
const DOTS: &[ItemId] = &[RedDot];
const SCOPES: &[ItemId] = &[CompactScope];
const LAMPS: &[ItemId] = &[WeaponLight];

#[rustfmt::skip]
pub const MODS: &[Mod] = &[
    // --- on the end of the barrel
    p(ThreadCap, Is::Muzzle(0.018), &[Suppressor545, TankBrake, VentedBrake, SuppressorPistol], "Thread protector", "CAP", (1, 1), C, 20, 0.03, Fit { handling: 1.02, ..F }, "Fits nearly everything. Shorter and lighter than whatever was there.", "A ring of steel to keep the thread clean. Most people lose it the first week."),
    p(FlameBooster, Is::Muzzle(0.080), &[Suppressor545], "Cone booster", "BOOSTER", (1, 1), U, 90, 0.19, Fit { rise: 0.90, side: 0.93, handling: 0.98, loud: 1.06, length: 0.02, ..F }, "5.45 and 5.56. For short barrels that need the help.", "A little trumpet with a chamber behind it. At night it lights up whoever's holding it."),
    p(RadialBrake, Is::Muzzle(0.062), HIDERS, "Radial brake", "BRAKE R", (1, 1), U, 140, 0.11, Fit { rise: 0.82, side: 0.80, handling: 0.97, loud: 1.16, length: 0.01, ..F }, "5.56. Holes all the way round, so it kicks straight.", "Drilled like a colander. Nobody wants to lie down next to it twice."),
    p(ToothBrake, Is::Muzzle(0.064), HIDERS, "Toothed brake", "BRAKE T", (1, 1), U, 125, 0.12, Fit { rise: 0.85, side: 0.88, handling: 0.99, loud: 1.12, length: 0.01, ..F }, "5.56. Ends in six teeth, for leaning on doors and people.", "The points have been filed sharp. Somebody had plans."),
    p(TriHider, Is::Muzzle(0.070), HIDERS, "Three-prong flash hider", "HIDER 3", (1, 1), U, 105, 0.09, Fit { rise: 0.97, spread: 0.96, loud: 0.93, length: 0.015, ..F }, "5.56. The least flash you can have without a suppressor.", "Three long fingers and nothing between them. It hums after every shot."),
    p(ConeHider, Is::Muzzle(0.076), LONG, "Conical flash hider", "HIDER C", (1, 1), U, 95, 0.15, Fit { rise: 0.95, side: 0.96, loud: 0.95, length: 0.03, ..F }, "For full-size rifles. Keeps a big flash out of your eyes.", "Flared like a bell, with five slots cut in it. Off a machine gun, once."),
    p(ChamberBrake, Is::Muzzle(0.090), &[TankBrake, VentedBrake], "Three-chamber brake", "BRAKE 3", (1, 1), R, 220, 0.24, Fit { rise: 0.72, side: 0.82, handling: 0.93, loud: 1.22, length: 0.04, ..F }, "Full-size rifles and AKs. The most kick you can take out with a lump of steel.", "Three rooms with big windows. Everybody else in the building gets the draught."),
    p(WedgeComp, Is::Muzzle(0.052), AK_BRAKES, "Slant compensator", "COMP S", (1, 1), C, 60, 0.09, Fit { rise: 0.88, side: 0.94, ..F }, "AK pattern. Cut on a slope, so the gas pushes the muzzle back down.", "The simplest idea anyone's had about recoil, and it still works."),
    p(StubSuppressor, Is::Muzzle(0.104), CANS, "Short suppressor", "SILENCER S", (1, 1), R, 460, 0.38, Fit { rise: 0.95, side: 0.96, spread: 0.98, handling: 0.94, loud: 0.45, length: 0.07, ..F }, "5.45 and 5.56. Half the noise, and you can still get through a door.", "Twelve grooves down it to let the heat out. Sand paint, mostly gone."),
    p(FlowSuppressor, Is::Muzzle(0.156), CANS, "Flow-through suppressor", "SILENCER F", (2, 1), R, 640, 0.49, Fit { rise: 0.90, side: 0.92, spread: 0.95, handling: 0.89, loud: 0.36, length: 0.13, ..F }, "5.45 and 5.56. Lets the gas out of the front and not in your face.", "Printed, not machined, and there's no way to see how it was done. It weighs next to nothing."),
    p(HexSuppressor, Is::Muzzle(0.192), &[Suppressor762, LongSuppressor], "Six-sided suppressor", "SILENCER 6", (3, 1), R, 620, 0.66, Fit { rise: 0.87, side: 0.92, spread: 0.95, speed: 1.01, handling: 0.84, loud: 0.30, length: 0.17, ..F }, "7.62 and up. Quiet, green and it won't roll off a table.", "Someone got tired of round ones. There's a dent for every time it's been used as a hammer."),
    p(OffsetSuppressor, Is::Muzzle(0.176), PISTOLS, "Low-slung suppressor", "SILENCER O", (2, 1), R, 340, 0.28, Fit { rise: 0.82, handling: 0.84, loud: 0.29, length: 0.17, ..F }, "Pistols and small submachine guns. Hangs low, so you can still see your sights.", "Looks like somebody's stuck a torch on upside down. It's the quietest thing you'll own."),
    p(PistolStub, Is::Muzzle(0.083), PISTOLS, "Stub suppressor", "SILENCER P", (1, 1), U, 170, 0.13, Fit { rise: 0.93, handling: 0.93, loud: 0.46, length: 0.08, ..F }, "Pistols and small submachine guns. Not that quiet, and not that long.", "Fits in a coat pocket next to the pistol, if you've cut the lining."),
    p(PistolComp, Is::Muzzle(0.040), PISTOLS, "Pistol compensator", "COMP P", (1, 1), U, 150, 0.07, Fit { rise: 0.76, side: 0.90, handling: 0.97, loud: 1.10, length: 0.04, ..F }, "Pistols and small submachine guns. Two ports on top that hold the muzzle down.", "Off a competition gun. There's still a sponsor's sticker on the side, rubbed white."),
    p(DuckChoke, Is::Muzzle(0.066), SHOTGUNS, "Duckbill choke", "DUCKBILL", (1, 1), U, 110, 0.17, Fit { hip: 0.82, pattern: 1.18, handling: 0.99, length: 0.066, ..F }, "12 gauge. Spreads the shot wide. Point it at the corridor.", "Squashed flat at the end, on purpose. It turns a pattern into a shelf."),
    p(BreachBrake, Is::Muzzle(0.080), SHOTGUNS, "Breaching brake", "BREACHER", (1, 1), U, 180, 0.26, Fit { rise: 0.80, side: 0.88, handling: 0.95, loud: 1.12, length: 0.08, ..F }, "12 gauge. Takes the kick down, and bites into whatever you push it against.", "Four slots across the end, chewed up by a great many hinges."),
    p(ShotSuppressor, Is::Muzzle(0.248), SHOTGUNS, "Shotgun suppressor", "SILENCER 12", (3, 1), R, 690, 0.95, Fit { rise: 0.84, side: 0.90, handling: 0.78, loud: 0.40, pattern: 0.94, length: 0.25, ..F }, "12 gauge. As long as your arm, and people still turn round.", "A box with a hole through it off-centre, so you can see over the top."),
    // --- under the handguard
    p(AngledGrip, Is::Under(false), UNDER, "Angled foregrip", "ANGLED", (1, 1), U, 125, 0.09, Fit { rise: 0.92, side: 0.93, hip: 0.95, handling: 1.08, ..F }, "Quick up to the shoulder. Your hand goes where it's told.", "A wedge of plastic that took a team of people two years to draw."),
    p(RidgeGrip, Is::Under(true), UNDER, "Ribbed foregrip", "RIBBED", (1, 1), C, 70, 0.10, Fit { rise: 0.92, side: 0.90, hip: 0.92, handling: 1.02, ..F }, "An upright handle with rings all the way down.", "Looks like it came off a bicycle. It may have."),
    p(KnobGrip, Is::Under(true), UNDER, "Ball foregrip", "BALL GRIP", (1, 1), U, 105, 0.11, Fit { rise: 0.93, side: 0.91, hip: 0.86, handling: 1.05, ..F }, "A fat round handle you can grab without looking.", "Black, rubbery, and about the shape of a pear. It's better than it sounds."),
    p(SkeletonFore, Is::Under(true), UNDER, "Skeleton foregrip", "SKEL. GRIP", (1, 1), U, 140, 0.06, Fit { rise: 0.94, side: 0.92, hip: 0.93, handling: 1.09, ..F }, "Bare alloy with windows in it. Weighs nothing.", "Cold in the winter and there's nowhere to keep your cigarettes."),
    p(PodGrip, Is::Under(true), UNDER, "Bipod foregrip", "POD GRIP", (1, 1), R, 260, 0.24, Fit { rise: 0.93, side: 0.92, hip: 0.95, handling: 0.98, rested: 0.62, ..F }, "A handle until you press the button, and then it has legs.", "The spring's so strong that it's best not to point it at your shins."),
    p(PanelGrip, Is::Under(false), UNDER, "Thumb stop", "THUMB", (1, 1), C, 45, 0.04, Fit { rise: 0.97, side: 0.94, handling: 1.05, ..F }, "A little hook to pull against.", "Nobody notices it's there until it's gone."),
    p(FlaredGrip, Is::Under(true), UNDER, "Flared foregrip", "FLARED", (1, 1), U, 115, 0.12, Fit { rise: 0.88, side: 0.90, hip: 0.91, handling: 1.01, ..F }, "Swells out at the bottom, so your hand can't slide off.", "Green plastic with a cap in the end, and spare batteries inside, dead."),
    // --- handguards
    p(LightGuard, Is::Fixed, AR_GUARDS, "Skeleton handguard", "GUARD L", (3, 1), R, 390, 0.24, Fit { spread: 0.94, handling: 1.09, ..F }, "AR pattern. More hole than handguard.", "Eight-sided, slotted down every face. Hot, if you hold the trigger down."),
    p(ShellGuard, Is::Fixed, AR_GUARDS, "Ribbed polymer handguard", "GUARD P", (3, 1), C, 90, 0.27, Fit { rise: 0.98, hip: 0.97, handling: 1.03, ..F }, "AR pattern. Two halves of plastic that never get hot.", "The first kind they made. It rattles like a cutlery drawer."),
    p(HexGuard, Is::Fixed, AR_GUARDS, "Six-sided handguard", "GUARD 6", (3, 1), U, 260, 0.33, Fit { rise: 0.95, spread: 0.95, handling: 1.02, ..F }, "AR pattern. Flat sides, so the gun sits still in your hand.", "Green, and drilled full of little windows like a honeycomb."),
    p(TanGuard, Is::Fixed, AR_GUARDS, "Railed sand handguard", "GUARD S", (3, 1), R, 330, 0.45, Fit { rise: 0.92, side: 0.95, handling: 0.99, ..F }, "AR pattern. Heavy, stiff, and there's a rail wherever you want one.", "Desert paint, though the nearest desert's three thousand kilometres off."),
    p(AkRailGuard, Is::Fixed, &[], "Railed handguard", "AK RAILS", (2, 1), U, 210, 0.36, Fit { rise: 0.95, side: 0.95, hip: 0.96, handling: 0.99, ..F }, "AK-74M pattern. Alloy, with rails on three sides.", "It doesn't fit until you've hit it, and then it never comes off."),
    p(AkSlotGuard, Is::Fixed, &[], "Slotted handguard", "AK SLOTS", (2, 1), U, 180, 0.22, Fit { side: 0.96, hip: 0.95, handling: 1.05, ..F }, "AK-74M pattern. Light, and cool to hold.", "Sand plastic with slots down it. It lets the air in, and the rain."),
    p(AkWoodGuard, Is::Fixed, &[], "Laminated handguard", "AK WOOD", (2, 1), C, 75, 0.29, Fit { rise: 0.96, handling: 1.02, ..F }, "AK-74M pattern. Warm in the hand, and it doesn't slip.", "Plywood and red varnish, off something older than you."),
    // --- pistol grips
    p(SteepGrip, Is::Fixed, AR_GRIPS, "Upright grip", "GRIP U", (1, 1), U, 85, 0.08, Fit { side: 0.95, hip: 0.96, handling: 1.05, ..F }, "AR pattern. Straight up and down, for standing square on.", "Sand coloured, and as rough as a brick."),
    p(SlimGrip, Is::Fixed, AR_GRIPS, "Slim grip", "GRIP T", (1, 1), C, 45, 0.05, Fit { handling: 1.05, ..F }, "AR pattern. For small hands and thick gloves.", "Three grooves down each side, and not much else."),
    p(FluteGrip, Is::Fixed, AR_GRIPS, "Fluted grip", "GRIP F", (1, 1), U, 90, 0.09, Fit { rise: 0.97, side: 0.93, handling: 1.04, ..F }, "AR pattern. A place for every finger.", "If your fingers are somebody else's, it's agony."),
    p(HoleGrip, Is::Fixed, AR_GRIPS, "Drilled alloy grip", "GRIP D", (1, 1), R, 150, 0.04, Fit { side: 0.97, handling: 1.09, ..F }, "AR pattern. Four holes and a bit of metal round them.", "Whoever made it had a new drill and a free afternoon."),
    p(WideGrip, Is::Fixed, AK_GRIPS, "Wide palm grip", "GRIP W", (1, 1), U, 85, 0.10, Fit { rise: 0.96, side: 0.93, handling: 1.04, ..F }, "AK pattern. Fills your whole hand, for once.", "Soft black rubber over steel. It's picked up everybody's fingerprints."),
    p(TailGrip, Is::Fixed, AK_GRIPS, "Beavertail grip", "GRIP B", (1, 1), R, 130, 0.09, Fit { side: 0.94, hip: 0.95, handling: 1.09, ..F }, "AK pattern. A tongue at the back that locks it into your hand.", "It puts your hand a finger's width higher, and that's all the difference."),
    p(WoodGrip, Is::Fixed, AK_GRIPS, "Walnut grip", "GRIP N", (1, 1), C, 60, 0.11, Fit { side: 0.96, handling: 1.03, ..F }, "AK pattern. Turned by hand, for one hand.", "Oiled so often it's nearly black. The thumb's worn a hollow in it."),
    // --- stocks
    p(MiniStock, Is::Fixed, AR_STOCKS, "Rod stock", "STOCK R", (2, 1), R, 280, 0.33, Fit { rise: 1.05, hip: 0.92, handling: 1.14, ..F }, "AR pattern. Two rods and a hook, and half the length of the ordinary one.", "Made for cars and stairwells. It isn't comfortable, and isn't meant to be."),
    p(RifleStock, Is::Fixed, AR_STOCKS, "Fixed rifle stock", "STOCK F", (2, 1), C, 95, 0.42, Fit { rise: 0.91, side: 0.94, handling: 0.97, ..F }, "AR pattern. One length, nothing to rattle.", "Hard plastic, a steel plate, and a little door with a cleaning kit missing from it."),
    p(LightStock, Is::Fixed, AR_STOCKS, "Cut-down stock", "STOCK L", (2, 1), U, 190, 0.24, Fit { rise: 0.97, side: 0.96, handling: 1.11, ..F }, "AR pattern. Everything taken away that didn't have to be there.", "You can see through it. The recoil can't tell."),
    p(PrecisionStock, Is::Fixed, AR_STOCKS, "Marksman's adjustable stock", "STOCK X", (2, 1), R, 420, 0.62, Fit { rise: 0.84, side: 0.88, spread: 0.94, handling: 0.94, ..F }, "AR pattern. Two wheels: one for your cheek, one for your shoulder.", "Somebody's marked their own settings on it in pencil. They were taller than you."),
    p(WireStock, Is::Fixed, AK_STOCKS, "Wire stock", "STOCK W", (2, 1), C, 80, 0.21, Fit { rise: 1.02, handling: 1.12, ..F }, "AK pattern. Bent steel rod, and it folds.", "You could hang a coat on it. People have."),
    p(TubeStock, Is::Fixed, AK_STOCKS, "Tube and stock", "STOCK T", (2, 1), U, 210, 0.38, Fit { rise: 0.93, side: 0.93, handling: 1.08, ..F }, "AK pattern. A western stock on an eastern rifle.", "Two armies that never agreed about anything, and an adaptor between them."),
    p(PlankStock, Is::Fixed, AK_STOCKS, "Laminated wooden stock", "STOCK N", (2, 1), C, 90, 0.52, Fit { rise: 0.90, side: 0.95, handling: 0.99, ..F }, "AK pattern. Solid, heavy and it'll break a door or a jaw.", "There's a row of notches along the bottom. You'd rather not count."),
    p(ThumbholeStock, Is::Fixed, AK_STOCKS, "Sharpshooter's wooden stock", "STOCK P", (2, 1), R, 310, 0.63, Fit { rise: 0.86, side: 0.90, spread: 0.95, handling: 0.96, ..F }, "AK pattern. Long, with a cheek piece and a rubber butt.", "Birch, sanded smooth by one person's face over a good many years."),
    // --- to aim with
    p(MiniDot, Is::Dot(0.0275, 0.0155, (0.0118, 0.0100)), DOTS, "Mini reflex sight", "MINI DOT", (1, 1), U, 290, 0.05, Fit { handling: 1.16, ..F }, "A pane of glass and a dot. You'll forget it's there.", "The size of a matchbox. There's a thumbprint on the lens that won't come off."),
    p(OpenDot, Is::Dot(0.0310, 0.0360, (0.0150, 0.0135)), DOTS, "Hooded reflex sight", "HOOD DOT", (2, 1), U, 260, 0.26, Fit { rise: 0.98, side: 0.96, handling: 1.09, ..F }, "A big window on a long steel body. Takes a beating.", "Three buttons in a language you've only seen on crates. The middle one's the one."),
    p(BoxDot, Is::Dot(0.0320, 0.0225, (0.0128, 0.0120)), DOTS, "Closed square sight", "BOX DOT", (1, 1), R, 410, 0.19, Fit { rise: 0.98, spread: 0.97, handling: 1.11, ..F }, "A square window, closed at both ends. Mud, snow, it doesn't mind.", "Somebody wrote FRONT on the front of it, which tells you something."),
    p(ScoutScope, Is::Glass(0.0360), SCOPES, "2.5x scout scope", "SCOPE 2.5", (2, 1), U, 330, 0.33, Fit { spread: 0.95, handling: 0.96, zoom: 2.5, ..F }, "Two and a half times, on low rings. Light enough to forget about.", "Green, short and simple. A gamekeeper's, before there was any other sort of game."),
    p(HoloMagnifier, Is::Glass(0.0340), SCOPES, "Holographic sight and magnifier", "HOLO 3X", (2, 1), R, 640, 0.58, Fit { side: 0.96, spread: 0.95, handling: 0.94, zoom: 3.0, ..F }, "A window with a second lens behind it. Three times closer.", "Two sights with one job. The hinge has been oiled more than most doors."),
    p(PatrolScope, Is::Glass(0.0390), SCOPES, "1-5x patrol scope", "SCOPE 1-5", (3, 1), R, 780, 0.55, Fit { spread: 0.90, handling: 0.90, zoom: 5.0, ..F }, "Turn it down for a room, and up for a street.", "Sand paint, and a lever to turn it with that somebody made from a spoon."),
    p(FarScope, Is::Glass(0.0470), &[HuntingScope], "12x long range scope", "SCOPE 12", (3, 1), R, 1250, 0.98, Fit { spread: 0.76, handling: 0.62, zoom: 12.0, ..F }, "Twelve times. For somebody who doesn't know you're there.", "The front of it's as wide as a teacup. You can see a man make up his mind."),
    // --- lights and lasers
    p(SmallLight, Is::Beam(true, false, false), LAMPS, "Compact weapon light", "LIGHT S", (1, 1), C, 110, 0.07, Fit { handling: 1.0, hip: 0.99, ..F }, "Half the size, and nearly as bright.", "A torch no longer than your finger, in a ring."),
    p(BigLight, Is::Beam(true, false, false), LAMPS, "Searchlight", "LIGHT L", (2, 1), R, 260, 0.29, Fit { handling: 0.95, hip: 0.94, ..F }, "Three batteries and a head like a saucer. Nobody will look at you.", "Off a police rifle. The switch says HIGH, HIGHER, and then it's worn off."),
    p(GreenLaser, Is::Beam(false, true, true), &[LaserSight], "Green laser", "LASER G", (1, 1), R, 320, 0.13, Fit { hip: 0.55, handling: 0.98, ..F }, "Tighter from the hip, and you can see it in daylight.", "The green one costs twice what the red one does. Everyone still wants it."),
    p(ComboLight, Is::Beam(true, true, false), LAMPS, "Light and laser box", "COMBO", (1, 1), R, 440, 0.21, Fit { hip: 0.60, handling: 0.96, ..F }, "A light and a laser in one box. Ctrl+T picks between them.", "Two caps, two switches and a warning about eyes, in four languages."),
    p(PistolLaser, Is::Beam(false, true, false), &[PistolLight], "Pistol laser", "P. LASER", (1, 1), U, 180, 0.05, Fit { hip: 0.64, handling: 0.99, ..F }, "Clips under a pistol's barrel.", "A button either side and a red dot on the wall. Cats hate it."),
    p(PistolCombo, Is::Beam(true, true, false), &[PistolLight], "Pistol light and laser", "P. COMBO", (1, 1), R, 330, 0.11, Fit { hip: 0.66, handling: 0.96, ..F }, "Clips under a pistol's barrel. A light on top and a laser under it.", "Bigger than some of the pistols it goes on."),
    // --- inside it
    p(MatchBarrel, Is::Inside, &[HeavyBarrel], "Match barrel", "BARREL M", (4, 1), R, 460, 0.35, Fit { spread: 0.74, rise: 0.97, handling: 0.95, ..F }, "Cut for one thing: putting them all through the same hole.", "Its own test card's still rolled up inside. Five shots, one ragged hole."),
    p(LinedBarrel, Is::Inside, &[HeavyBarrel], "Chrome-lined barrel", "BARREL C", (4, 1), U, 210, 0.30, Fit { rise: 0.96, side: 0.97, spread: 0.93, ..F }, "Shoots straighter than the one it came with, and for longer.", "Bright as a mirror all the way down."),
    p(LowBlock, Is::Inside, &[GasRegulator], "Low-profile gas block", "GAS LOW", (1, 1), U, 110, 0.04, Fit { rise: 0.96, handling: 1.04, ..F }, "Smaller and lighter, and out of the way.", "Two screws and a pin. Don't lose the pin."),
    p(VentedTube, Is::Inside, &[GasRegulator], "Vented gas tube", "GAS TUBE", (2, 1), R, 190, 0.07, Fit { rise: 0.88, side: 0.95, loud: 1.04, ..F }, "Lets some of the push out before it gets to you.", "A row of holes in a bit of tube, and an awful lot of arithmetic."),
    p(LightBolt, Is::Inside, &[PolishedBolt], "Lightened bolt", "BOLT L", (1, 1), R, 290, 0.2, Fit { rise: 0.95, handling: 1.06, ..F }, "Less going back and forth, so less to hold on to.", "Milled out from the inside. You can put your finger through it."),
    p(CoatedBolt, Is::Inside, &[PolishedBolt], "Slick-coated bolt", "BOLT S", (1, 1), U, 180, 0.3, Fit { reload: 0.92, ..F }, "Runs dry, runs dirty, runs quicker.", "A gold colour that isn't gold. It feels wet and it isn't."),
    p(HeavyBuffer, Is::Inside, &[StiffSpring], "Weighted buffer", "BUFFER", (1, 1), U, 130, 0.16, Fit { rise: 0.90, side: 0.97, handling: 0.98, ..F }, "A slug of tungsten that takes the snap out of it.", "Heavier than it looks, and it looks heavy."),
    p(CaptiveSpring, Is::Inside, &[StiffSpring], "Captive spring", "SPRING C", (1, 1), R, 200, 0.12, Fit { rise: 0.93, side: 0.92, handling: 1.02, ..F }, "Smooth and quiet. No twang.", "The spring's shut in a cage of its own. It's the twang you miss."),
    p(HairTrigger, Is::Inside, &[MatchTrigger], "Hair trigger", "TRIGGER H", (1, 1), R, 280, 0.05, Fit { spread: 0.96, handling: 1.07, ..F }, "Think about it and it's gone off.", "Tape over the box says NOT FOR SERVICE USE, twice."),
    p(TwoStageTrigger, Is::Inside, &[MatchTrigger], "Two-stage trigger", "TRIGGER 2", (1, 1), U, 150, 0.06, Fit { spread: 0.92, ..F }, "It comes back, stops, and waits for you to mean it.", "The first bit's for making up your mind."),
    p(LatchHandle, Is::Inside, &[BigHandle], "Two-sided charging handle", "HANDLE 2", (1, 1), U, 110, 0.06, Fit { reload: 0.94, handling: 1.02, ..F }, "Works from either side.", "Left-handers have wept over these."),
    p(HookHandle, Is::Inside, &[BigHandle], "Hooked charging handle", "HANDLE H", (1, 1), C, 45, 0.05, Fit { reload: 0.97, ..F }, "You can work it off the edge of a table.", "Somebody welded a hook to it. It isn't pretty, and it isn't coming off."),
    p(QuickRelease, Is::Inside, &[Magwell], "Extended magazine release", "RELEASE", (1, 1), U, 90, 0.02, Fit { reload: 0.92, handling: 1.01, ..F }, "A bigger button in a better place.", "Now you'll only drop the magazine when you want to. Mostly."),
    p(CompetitionWell, Is::Inside, &[Magwell], "Competition magazine well", "WELL C", (1, 1), R, 210, 0.12, Fit { reload: 0.85, handling: 0.98, ..F }, "A funnel the size of an egg cup.", "Bright blue, once. It was for sport."),
    p(RubberPanels, Is::Inside, &[GripTape], "Rubber grip panels", "PANELS R", (1, 1), U, 60, 0.05, Fit { rise: 0.96, side: 0.94, handling: 1.02, ..F }, "Soft, and it wraps right round the front.", "Finger grooves for a hand a bit smaller than yours."),
    p(WoodPanels, Is::Inside, &[GripTape], "Walnut grip panels", "PANELS W", (1, 1), U, 85, 0.06, Fit { side: 0.96, handling: 1.05, ..F }, "Cut with diamonds, and worn just enough.", "There's a set of initials burned into the inside, where only you'd know."),
    p(FibreSights, Is::Inside, &[NightSights], "Fibre optic sights", "FIBRE", (1, 1), C, 70, 0.02, Fit { handling: 1.07, ..F }, "A red rod in front and two green ones behind. Best in daylight.", "They drink up the light and hand it back to you."),
    p(TallSights, Is::Inside, &[NightSights], "Raised sights", "TALL", (1, 1), U, 90, 0.04, Fit { spread: 0.95, handling: 1.03, ..F }, "Tall enough to see over a suppressor.", "They catch on everything coming out of a pocket."),
    p(BobbedHammer, Is::Inside, &[LightHammer], "Bobbed hammer", "HAMMER B", (1, 1), U, 60, 0.02, Fit { handling: 1.06, ..F }, "Nothing to snag on your coat.", "Someone's taken a file to it, and been neat about it."),
    p(GelPad, Is::Inside, &[RecoilPad], "Gel recoil pad", "PAD G", (1, 1), U, 110, 0.15, Fit { rise: 0.91, side: 0.94, ..F }, "Like putting a cushion between you and the argument.", "It's soft, it's blue and it's slightly disgusting."),
    p(LeatherCheek, Is::Inside, &[CheekRest], "Laced leather cheek rest", "CHEEK L", (2, 1), U, 120, 0.21, Fit { spread: 0.92, rise: 0.98, ..F }, "A thick bit of hide laced round the stock.", "It smells of saddles. The lacing's been done by somebody who does boots."),
    p(PaddedSling, Is::Inside, &[QuickSling], "Padded sling", "SLING P", (2, 1), U, 110, 0.24, Fit { side: 0.96, hip: 0.95, handling: 1.03, rested: 0.94, ..F }, "Wide where it goes over your shoulder.", "A whole day's walk is a different thing with one of these."),
    p(SnapSling, Is::Inside, &[QuickSling], "Single-point sling", "SLING 1", (2, 1), C, 55, 0.12, Fit { hip: 0.90, handling: 1.04, ..F }, "One hook at the back. Drop the gun and it stays with you.", "It stays with you about where you'd least like it to."),
    // --- magazines
    p(Mag556x20, Is::Mag(20, (1.0, 0.72, 0.96)), &[M4Mag], "5.56 20-round magazine", "20 RD", (1, 1), U, 35, 0.09, Fit { reload: 0.93, handling: 1.03, ..F }, "5.56x45. Twenty rounds, and you can lie down properly.", "The first ones they ever made were this long. Somebody's grandfather trusted it."),
    p(Mag556x40, Is::Mag(40, (1.0, 1.32, 1.12)), &[M4Mag], "5.56 40-round magazine", "40 RD", (1, 2), R, 170, 0.17, Fit { reload: 1.06, handling: 0.96, ..F }, "5.56x45. Ten more than you're used to.", "It hits the ground before you do."),
    p(Mag556x60, Is::Mag(60, (1.9, 1.24, 1.08)), &[M4Mag], "5.56 60-round magazine", "60 RD", (1, 2), R, 390, 0.31, Fit { reload: 1.20, handling: 0.87, ..F }, "5.56x45. Four rows side by side where there used to be two.", "Fat as a brick, and full of springs that don't agree. When it works, it's wonderful."),
    p(Mag545x60, Is::Mag(60, (1.75, 1.30, 1.10)), &[Mag545x30], "5.45 60-round magazine", "60 RD", (1, 2), R, 360, 0.34, Fit { reload: 1.22, handling: 0.88, ..F }, "5.45x39. Two magazines in a trench coat.", "Black plastic, four rows, and a warning about filling it on a cold day."),
    p(Mag762x10, Is::Mag(10, (1.0, 0.45, 0.90)), &[MagAkm], "7.62 10-round magazine", "10 RD", (1, 1), C, 20, 0.12, Fit { reload: 0.92, handling: 1.05, ..F }, "7.62x39. Ten rounds, for hunting with, officially.", "It was the only kind you were allowed. That was a while ago."),
    p(Mp5Mag20, Is::Mag(20, (1.0, 0.70, 0.92)), &[Mp5Mag], "MP5 20-round magazine", "20 RD", (1, 1), U, 34, 0.11, Fit { reload: 0.93, handling: 1.04, ..F }, "9x19. Short and straight to the point.", "It fits in a jacket. That was the idea."),
    p(Mp5Mag50, Is::Mag(50, (1.0, 1.45, 1.24)), &[Mp5Mag], "MP5 50-round magazine", "50 RD", (1, 2), R, 240, 0.26, Fit { reload: 1.12, handling: 0.92, ..F }, "9x19. Curved like a banana, and fifty deep.", "Two old ones, sawn and welded. You can feel the join."),
    p(M9Mag20, Is::Mag(20, (1.0, 1.28, 1.05)), &[M9Mag], "M9 20-round magazine", "20 RD", (1, 1), U, 75, 0.12, Fit { reload: 1.03, handling: 0.98, ..F }, "9x19. Five more, sticking out of the bottom.", "The floor plate's been swapped for a bigger one with a skull on it."),
    p(M1911Mag11, Is::Mag(11, (1.0, 1.40, 1.05)), &[M1911Mag], "M1911 11-round magazine", "11 RD", (1, 1), U, 80, 0.12, Fit { reload: 1.04, handling: 0.97, ..F }, ".45. Four more than it was meant to have.", "It hangs out of the grip like a tongue."),
    p(UziMag40, Is::Mag(40, (1.0, 1.20, 1.0)), &[UziMag], "Uzi 40-round magazine", "40 RD", (1, 2), U, 90, 0.27, Fit { reload: 1.04, handling: 0.97, ..F }, "9x19. Longer, straighter, heavier.", "Whoever drew it wasn't thinking about lying down."),
    p(MacMag50, Is::Mag(50, (1.0, 1.48, 1.0)), &[MacMag], "M10 50-round magazine", "50 RD", (1, 2), R, 180, 0.3, Fit { reload: 1.08, handling: 0.94, ..F }, "9x19. Gives you nearly three seconds.", "As long as your forearm. You could dig with it."),
    p(SkorpionMag30, Is::Mag(30, (1.0, 1.35, 1.16)), &[SkorpionMag], "vz. 61 30-round magazine", "30 RD", (1, 1), U, 70, 0.14, Fit { reload: 1.04, handling: 0.96, ..F }, "9x18. Ten more, and it curls right round.", "There's a rubber band round the bottom of it, doing something important."),
    p(Mp7Mag20, Is::Mag(20, (1.0, 0.66, 1.0)), &[Mp7Mag], "MP7 20-round magazine", "20 RD", (1, 1), R, 50, 0.1, Fit { reload: 0.94, handling: 1.04, ..F }, "4.6x30. Goes in flush with the grip.", "For carrying under a coat, with the rest of it."),
    p(AugMag42, Is::Mag(42, (1.0, 1.32, 1.12)), &[AugMag], "AUG 42-round magazine", "42 RD", (1, 2), R, 190, 0.17, Fit { reload: 1.07, handling: 0.96, ..F }, "5.56x45. A window all the way down, and a lot to look at.", "The plastic's crazed, like an old plate. It still holds."),
    p(SaigaMag12, Is::Mag(12, (1.0, 1.42, 1.12)), &[SaigaMag], "12 gauge 12-round magazine", "12 RD", (1, 2), R, 210, 0.42, Fit { reload: 1.12, handling: 0.90, ..F }, "12 gauge. Half as many again.", "Loaded, it weighs what a brick does, and looks like one."),
    p(SvdMag20, Is::Mag(20, (1.0, 1.70, 1.24)), &[SvdMag], "SVD 20-round magazine", "20 RD", (1, 2), R, 260, 0.36, Fit { reload: 1.14, handling: 0.90, ..F }, "7.62x54R. Double what it was built for.", "Made for an automatic version hardly anybody saw. They fit, if you're firm."),
    p(M14Mag10, Is::Mag(10, (1.0, 0.55, 0.94)), &[M14Mag], "M14 10-round magazine", "10 RD", (1, 1), U, 45, 0.15, Fit { reload: 0.94, handling: 1.03, ..F }, "7.62x51. Out of the way when you're lying down.", "For target shooters, who had time."),
];

pub fn find(id: ItemId) -> Option<&'static Mod> {
    static ALL: std::sync::LazyLock<bevy::platform::collections::HashMap<ItemId, &'static Mod>> = std::sync::LazyLock::new(|| MODS.iter().map(|m| (m.good.id, m)).collect());
    ALL.get(&id).copied()
}

/// Whether it's `part`, or goes where that does.
pub fn like(id: ItemId, part: ItemId) -> bool {
    id == part || find(id).is_some_and(|m| m.like.contains(&part))
}

/// Whether any of `mods` is one of `list`, or like one.
pub fn any_like(mods: &[ItemId], list: &[ItemId]) -> bool {
    mods.iter().any(|m| list.contains(m) || find(*m).is_some_and(|f| f.like.iter().any(|l| list.contains(l))))
}

/// The magazine this one is a longer or a shorter one of.
pub fn usual(mag: ItemId) -> ItemId {
    find(mag).filter(|m| matches!(m.is, Is::Mag(..))).map_or(mag, |m| m.like[0])
}

/// Rounds in one of these magazines.
pub fn holds(mag: ItemId) -> Option<u16> {
    match find(mag)?.is {
        Is::Mag(n, _) => Some(n),
        _ => None,
    }
}

/// How a magazine is stretched from the usual one, and about where: the part of it that's in the gun.
pub fn stretch(gun: ItemId, mag: ItemId) -> Option<(Vec3, Vec3)> {
    let Is::Mag(_, by) = find(mag)?.is else { return None };
    let about = match armoury::find(gun).map(|g| g.feed) {
        Some(Feed::Mag { low, high }) => Vec3::new(0.0, high.0 - 0.02, 0.5 * (low.1 + high.1)),
        // (Out of the bottom of the grip.)
        Some(Feed::Grip { low, high }) => Vec3::new(0.0, high.0 - 0.01, 0.5 * (low.1 + high.1)),
        _ if gun == Rifle => Vec3::new(0.0, -0.06, -0.05),
        _ => Vec3::new(0.0, 0.0, -0.13),
    };
    Some((about, by.into()))
}

/// Whether a part lights the way, and whether it puts a dot on things.
pub fn beam(part: ItemId) -> (bool, bool) {
    match part {
        WeaponLight | PistolLight => (true, false),
        LaserSight => (false, true),
        _ => match find(part).map(|m| m.is) {
            Some(Is::Beam(lamp, dot, _)) => (lamp, dot),
            _ => (false, false),
        },
    }
}

/// The same for all of a gun's parts together.
pub fn beams(mods: &[ItemId]) -> (bool, bool) {
    mods.iter().map(|m| beam(*m)).fold((false, false), |a, b| (a.0 || b.0, a.1 || b.1))
}

pub fn green(part: ItemId) -> bool {
    matches!(find(part).map(|m| m.is), Some(Is::Beam(_, _, true)))
}

/// Everything here that's a longer or shorter magazine, or a part.
pub fn goods() -> impl Iterator<Item = &'static Good> {
    MODS.iter().map(|m| &m.good)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::items::{GUNS, Item};

    #[test]
    fn each_goes_somewhere_and_does_something() {
        let mut seen = std::collections::HashSet::new();
        for m in MODS {
            let id = m.good.id;
            assert!(seen.insert(id), "{id:?} is here twice");
            let on: Vec<ItemId> = GUNS.into_iter().filter(|g| crate::guns::takes(*g, id)).collect();
            assert!(!on.is_empty(), "{id:?} fits nothing");
            assert_ne!(m.fit, F, "{id:?} does nothing");
            for g in on {
                match m.is {
                    Is::Mag(n, _) => {
                        let mut it = Item::loaded(g, 0);
                        crate::mags::swap(&mut it, Item::loaded(id, n));
                        assert_eq!((crate::guns::capacity(&it), it.loaded), (Some(n), n), "{id:?} in {g:?}");
                        assert!(stretch(g, id).is_some() && id.rounds() == g.rounds());
                    }
                    Is::Inside => assert!(crate::guns::unseen(id)),
                    _ => assert!(crate::guns::place(g, id).is_some(), "{id:?} isn't seen on {g:?}"),
                }
            }
        }
    }

    /// They're all in the file, by the names they're looked for under.
    #[test]
    fn the_models_are_there() {
        let d = std::fs::read("assets/guns/mods.glb").unwrap();
        let n = u32::from_le_bytes(d[12..16].try_into().unwrap()) as usize;
        let json = String::from_utf8_lossy(&d[20..20 + n]).into_owned();
        for m in MODS.iter().filter(|m| !matches!(m.is, Is::Inside | Is::Mag(..))) {
            assert!(json.contains(&format!("\"part/{:?}\"", m.good.id)), "{:?}", m.good.id);
        }
    }
}
