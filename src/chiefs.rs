//! Whoever runs the streets of each city, and those who walk them with their chief: a name, a face,
//! a way of fighting and something on them you won't find anywhere else. (The Sexton, who has
//! Market Row, is in ai.rs with the rest of the gang.)
//!
//! They aren't about every day. When one is, people keep indoors, and you hear about it as you
//! come into town. Kill one and it's a few days before anybody takes the name again.

use crate::{
    Notify, UiMode, WorldRng,
    ai::{Role, Scav, ScavAssets, spawn_for},
    factions::Side,
    homes::{Homes, room},
    items::{Item, ItemId},
    ledger::Ledger,
    physics::Colliders,
    player::Player,
    sky::DayClock,
    story::Spot,
    terrain::Terrain,
    world::WorldAssets,
};
use ItemId::*;
use bevy::prelude::*;
use rand::rngs::StdRng;

pub struct Chief {
    pub name: &'static str,
    pub city: &'static str,
    pub face: &'static str,
    pub gun: ItemId,
    pub mods: &'static [ItemId],
    pub vest: ItemId,
    pub hat: Option<ItemId>,
    pub also: &'static [ItemId],
    pub hp: f32,
    pub frags: u8,
    /// How many keep them company, and with what.
    pub company: (usize, ItemId),
    /// What's on them besides what they wear and shoot with.
    pub has: &'static [(ItemId, u16)],
    /// What people say as you come into town.
    pub word: &'static str,
}

pub static CHIEFS: [Chief; 11] = [
    Chief { name: "The Stoker", city: "Cinderbrook", face: "scav_worker", gun: Rpk74, mods: &[SideRail, PrismSight], vest: SiegeArmour, hat: Some(BunkerHelmet), also: &[GasMask], hp: 210.0, frags: 1, company: (2, Mr133), has: &[(Cash, 900), (GasCylinder, 1), (Ammo545Ap, 40), (SilverCup, 1), (FlatCinder, 1)], word: "The furnaces are lit. The Stoker's out on the streets" },
    Chief { name: "The Miller", city: "Grindle", face: "scav_flannel", gun: Saiga12, mods: &[SideRail, RedDot], vest: PlateCarrier, hat: Some(SteelHelmet), also: &[Shemagh], hp: 170.0, frags: 2, company: (3, Pistol), has: &[(Cash, 700), (Ammo12gSlug, 20), (Honey, 2), (Fertiliser, 3), (FlatGrey, 1), (GoldChain, 1)], word: "The mill's stopped turning. The Miller's in town" },
    Chief { name: "Old Shepherd", city: "Harrock", face: "scav_woodsman", gun: No4, mods: &[ScopeRail, LongScope], vest: SoftVest, hat: Some(Boonie), also: &[], hp: 130.0, frags: 0, company: (1, Rifle), has: &[(Cash, 650), (Ammo303, 30), (LongScope, 1), (FlatHarrock, 1), (PocketWatch, 1)], word: "Keep off the skyline. Old Shepherd's come down from the hills" },
    Chief { name: "The Harbourmaster", city: "Port Merrow", face: "folk_skipper", gun: M4, mods: &[HoloSight, HandStop, Brake556], vest: ArmorCarrier, hat: None, also: &[], hp: 160.0, frags: 2, company: (3, Sterling), has: &[(Cash, 1100), (Ammo556, 60), (Lighter, 1), (OldWhisky, 1), (FlatMerrow, 1), (GoldBar, 1)], word: "Nothing sails today. The Harbourmaster's walking the quays" },
    Chief { name: "Brother Ash", city: "Saint Orrin", face: "scav_hoodie", gun: Vss, mods: &[SideRail, PrismSight, VssMag20], vest: SlickPlates, hat: None, also: &[Balaclava], hp: 140.0, frags: 1, company: (2, Vss), has: &[(Cash, 800), (Ammo9x39, 60), (PaintedSaint, 1), (Candlestick, 1), (FlatOrrin, 1)], word: "The bells haven't rung. Brother Ash is somewhere in the streets" },
    Chief { name: "The Eel", city: "Sallowmere", face: "scav_tracksuit", gun: Mp5, mods: &[SuppressorPistol, ScopeRail, RedDot], vest: TacticalVest, hat: None, also: &[Respirator], hp: 130.0, frags: 3, company: (4, Pistol), has: &[(Cash, 850), (SampleCase, 1), (Ammo9, 90), (FlatFen, 1), (RingBox, 1)], word: "Watch the water. The Eel's about" },
    Chief { name: "The Gravedigger", city: "Barrowgate", face: "folk_elder", gun: Mr133, mods: &[ShellTube, Choke], vest: FlakVest, hat: Some(FurHat), also: &[], hp: 190.0, frags: 0, company: (3, No4), has: &[(Cash, 600), (OldCoins, 18), (Medal, 2), (Locket, 1), (FlatBarrows, 1), (BrassStag, 1)], word: "There's fresh earth by the gate. The Gravedigger's at work" },
    Chief { name: "Colonel Reave", city: "Fort Aldous", face: "soldier_05", gun: Slr, mods: &[RailCover, PrismSight, SlrMag30], vest: ArmorCarrier, hat: Some(AssaultHelmet), also: &[RaidHeadset], hp: 180.0, frags: 3, company: (4, Ak74m), has: &[(Cash, 1300), (Ammo762x51, 60), (IntelFolder, 1), (CodeBook, 1), (FlatMarches, 1), (DogTag, 1)], word: "The gates are shut and the flag's up. Colonel Reave is in the fort" },
    Chief { name: "The Warden", city: "Elderholt", face: "folk_wood", gun: Ak74m, mods: &[Suppressor545, SideRail, RedDot], vest: SoftVest, hat: Some(Boonie), also: &[], hp: 150.0, frags: 1, company: (3, Ak74m), has: &[(Cash, 750), (Ammo545Ap, 30), (Jerky, 3), (FlatWeald, 1), (BrassStag, 1)], word: "The woods have gone quiet. The Warden's come into town" },
    Chief { name: "The Apothecary", city: "Queenswell", face: "folk_doctor", gun: Aks74u, mods: &[Mag545x45], vest: AssaultCarrier, hat: None, also: &[Respirator], hp: 230.0, frags: 1, company: (3, Vityaz), has: &[(Cash, 900), (SurgicalKit, 2), (SalineDrip, 1), (Adrenaline, 2), (FlatWells, 1), (SampleCase, 1)], word: "Nobody's drinking from the wells. The Apothecary is making calls" },
    Chief { name: "The Signalman", city: "Varnholt", face: "folk_rigger", gun: L85, mods: &[SideRail, HoloSight], vest: PlateCarrier, hat: Some(HighCutHelmet), also: &[CrewHeadset], hp: 150.0, frags: 2, company: (3, Aks74u), has: &[(Cash, 1000), (GraphicsCard, 1), (GuidanceUnit, 1), (Ammo556, 45), (FlatVarn, 1)], word: "Every light on the line's gone red. The Signalman's out" },
];

/// Something in their pockets.
pub fn leaves(n: u8) -> impl Iterator<Item = Item> {
    CHIEFS[n as usize].has.iter().map(|(id, n)| Item::new(*id, *n))
}

/// In how many days out of ten they're about.
const ABOUT: u64 = 5;
/// Days before somebody else has the name.
const BACK: f32 = 2.5;
const NEAR: f32 = 190.0;
const GONE: f32 = 270.0;

/// The ones who came with a chief.
#[derive(Component)]
struct With(u8);

/// Whether they're about that day. The same answer all day long.
fn out(n: usize, day: u32) -> bool {
    let h = (day as u64 * 0x9e37_79b9 ^ (n as u64 + 3) * 0x85eb_ca6b).wrapping_mul(0xc2b2_ae35_27d4_eb4f);
    (h >> 40) % 10 < ABOUT
}

#[allow(clippy::too_many_arguments)]
fn walk(
    mut commands: Commands,
    time: Res<Time>,
    (clock, mode): (Res<DayClock>, Res<UiMode>),
    (assets, terrain, colliders, server): (Res<ScavAssets>, Res<Terrain>, Res<Colliders>, Res<AssetServer>),
    (homes, place, friends, haven): (Res<Homes>, crate::menu::Place, Res<crate::coop::Friends>, Res<crate::haven::Haven>),
    mut ledger: ResMut<Ledger>,
    me: Query<&Transform, bevy::ecs::query::With<Player>>,
    scavs: Query<(Entity, &Scav, &Transform)>,
    company: Query<(Entity, &With, &Scav, &Transform)>,
    mut rng: ResMut<WorldRng>,
    mut notify: MessageWriter<Notify>,
    (mut wait, mut told, mut seen): (Local<f32>, Local<Option<(usize, u32)>>, Local<Option<u8>>),
) {
    *wait -= time.delta_secs();
    if *wait > 0.0 || crate::trailer::active() || *mode == UiMode::Menu {
        return;
    }
    *wait = 1.0;
    let Ok(me) = me.single().map(|t| t.translation) else { return };
    let now = clock.now();
    // One that's just gone down.
    let here = scavs.iter().find_map(|(_, s, _)| s.chief.map(|c| (c, s.dead)));
    if let Some((c, true)) = here
        && seen.take() == Some(c)
    {
        let i = &CHIEFS[c as usize];
        ledger.chiefs.retain(|x| x.0 != c);
        ledger.chiefs.push((c, now + BACK));
        notify.write(Notify(format!("{} is dead. {} can breathe out, for now.", i.name, i.city)));
    }
    let alive = here.filter(|h| !h.1).map(|h| h.0);
    if alive.is_some() {
        *seen = alive;
    }
    // Put away once you've gone.
    let mut left = false;
    for (e, s, t) in scavs.iter().filter(|(_, s, _)| s.chief.is_some() && !s.dead) {
        if t.translation.distance(me) > GONE && s.afar.is_none() {
            commands.entity(e).despawn();
            left = true;
        }
    }
    if left {
        *seen = None;
    }
    for (e, w, s, t) in &company {
        if !s.dead && t.translation.distance(me) > GONE && alive.is_none_or(|a| a != w.0 || left) {
            commands.entity(e).despawn();
        }
    }
    let Some((n, c)) = CHIEFS.iter().enumerate().find(|(_, c)| Spot::In(c.city.into()).holds(me.xz(), 120.0)) else { return };
    // (For looking at them: always out, and just up the road.)
    let shown = cfg!(debug_assertions) && std::env::var_os("HOLDOUT_CHIEF").is_some();
    if !shown && (!out(n, clock.day) || clock.day < 2) || ledger.chiefs.iter().any(|x| x.0 as usize == n && now < x.1 && now > x.1 - BACK - 0.1) {
        return;
    }
    if *told != Some((n, clock.day)) {
        *told = Some((n, clock.day));
        notify.write(Notify(c.word.into()));
    }
    if alive.is_some() || !friends.first_about(me.xz()) {
        return;
    }
    // Somewhere people live, a different one each day.
    let city = Spot::In(c.city.into());
    let doors: Vec<Vec2> = homes.within(&city).map(|h| h.0).filter(|p| !haven.holds(*p, 20.0)).collect();
    if doors.is_empty() {
        return;
    }
    let at = doors[(clock.day as usize * 7 + n) % doors.len()];
    let at = if shown { me.xz() + Vec2::new(0.0, -13.0) } else { at };
    if !shown && !(55.0..NEAR).contains(&at.distance(me.xz())) || !place.stands(at) {
        return;
    }
    let k = n as u8;
    let all = bring(&mut commands, &assets, &server, (&terrain, &colliders), k, at, if shown { Vec2::splat(1e6) } else { me.xz() }, &mut rng.0);
    for e in all.into_iter().skip(1) {
        commands.entity(e).insert(With(k));
    }
}

/// The chief of that number, by `at` but not right by `clear_of`, and then whoever keeps them
/// company. Nobody, if there's no room.
#[allow(clippy::too_many_arguments)]
pub fn bring(commands: &mut Commands, assets: &ScavAssets, server: &AssetServer, (terrain, colliders): (&Terrain, &Colliders), k: u8, at: Vec2, clear_of: Vec2, rng: &mut StdRng) -> Vec<Entity> {
    let c = &CHIEFS[k as usize];
    let Some(at) = room(at, 8.0, clear_of, terrain, colliders, rng) else { return Vec::new() };
    let face = server.load(GltfAssetLabel::Scene(0).from_asset(format!("characters/{}.glb", c.face)));
    let chief = spawn_for(commands, assets, terrain, at, at, false, Role::Scav, Side::Loose, Some(face), Some(c.gun), rng);
    dress(commands, chief, k);
    commands.entity(chief).insert(Name::new(c.name));
    let mut all = vec![chief];
    for g in 0..c.company.0 {
        let by = at.xz() + Vec2::from_angle(g as f32 * 2.1) * 2.8;
        if let Some(by) = room(by, 3.0, clear_of, terrain, colliders, rng) {
            all.push(spawn_for(commands, assets, terrain, by, by, false, Role::Guard(chief), Side::Loose, None, Some(c.company.1), rng));
        }
    }
    all
}

/// Make somebody the chief of that number: what they wear, carry and can take.
pub fn dress(commands: &mut Commands, chief: Entity, k: u8) {
    commands.queue(move |w: &mut World| {
        if let Some(mut s) = w.get_mut::<Scav>(chief) {
            let c = &CHIEFS[k as usize];
            s.chief = Some(k);
            s.hp = c.hp;
            s.vest = Some((c.vest, 0.97));
            s.helmet = c.hat.map(|h| (h, 0.97));
            s.also = c.also.to_vec();
            s.mods = c.mods.to_vec();
            (s.frags, s.pack) = (c.frags, None);
        }
        // Their own things on them, and their own parts on the gun.
        w.entity_mut(chief).insert(crate::ai::Undressed);
        let Some(gun) = w.get::<crate::ai::HeldGun>(chief).map(|h| h.gun) else { return };
        w.entity_mut(gun).despawn_related::<Children>();
        w.resource_scope(|w, a: Mut<ScavAssets>| {
            let c = &CHIEFS[k as usize];
            w.commands().entity(gun).with_children(|g| a.arm(g, c.gun, c.mods));
        });
        w.flush();
    });
}

pub struct ChiefsPlugin;

impl Plugin for ChiefsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, walk.run_if(resource_exists::<ScavAssets>.and_then(resource_exists::<WorldAssets>)).run_if(crate::raid::offline));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_city_has_one_and_they_can_carry_what_they_carry() {
        for (n, c) in CHIEFS.iter().enumerate() {
            assert!(Spot::In(c.city.into()).round().is_some(), "{} has nowhere to walk", c.name);
            assert!(c.gun.magazine().is_some() && c.company.1.magazine().is_some(), "{}", c.name);
            assert!(c.vest.armour().is_some(), "{}'s vest", c.name);
            let slots = crate::guns::slots(c.gun);
            for m in c.mods {
                let at = slots.iter().find(|s| s.takes.contains(m));
                assert!(at.is_some_and(|s| s.needs.is_none_or(|n| c.mods.contains(&n))), "{m:?} on {:?}", c.gun);
            }
            let days = (2..102).filter(|d| out(n, *d)).count();
            assert!((30..70).contains(&days), "{} is about {days} days in a hundred", c.name);
            assert!(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("assets/characters/{}.glb", c.face)).exists());
            for (id, n) in c.has {
                assert!(*n <= id.def().stack * 45, "{id:?}");
            }
        }
    }
}
