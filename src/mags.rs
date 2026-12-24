//! Magazines. They're things you carry: press rounds into them in your own time (or in a hurry,
//! with the gun's own magazine in your lap), and a reload takes one out and puts another in. The
//! one that comes out goes back where the other was, with whatever's left in it.
//!
//! A gun always has a magazine in it. A magazine other than the one it was made with is one of the
//! gun's `mods` (guns.rs draws it), and what's in it is the gun's own `loaded` and `round`.
//! Shotguns with a tube have none of this: they're fed shell by shell.

use crate::{
    Notify, UiMode,
    audio::{Sfx, SfxKind},
    deeds::Deed,
    health::{Body, Medic},
    items::{Grid, GridRef, Inventory, Item, ItemId, Placed},
    player::Player,
    weapons::Hands,
};
use bevy::prelude::*;
use std::collections::VecDeque;

/// How many rounds a magazine holds. None if it isn't one.
pub fn holds(id: ItemId) -> Option<u16> {
    use ItemId::*;
    Some(match id {
        MagAkm | PolymerMag | Mag545x30 | SlrMag30 => 30,
        Mag762x45 | Mag545x45 => 45,
        VssMag10 => 10,
        VssMag20 | SlrMag20 | StechkinMag => 20,
        VityazMag | M4Mag | Mp5Mag => 30,
        SterlingMag => 34,
        M1911Mag => 7,
        No4Mag => 10,
        PistolMag | MakarovMag | SaigaMag => 8,
        _ => return None,
    })
}

/// The magazine a gun was made with.
pub fn factory(gun: ItemId) -> Option<ItemId> {
    use ItemId::*;
    Some(match gun {
        Rifle => MagAkm,
        Ak74m | Aks74u => Mag545x30,
        Rpk74 => Mag545x45,
        Saiga12 => SaigaMag,
        Vityaz => VityazMag,
        M4 | L85 => M4Mag,
        No4 => No4Mag,
        Mp5 => Mp5Mag,
        Sterling => SterlingMag,
        M1911 => M1911Mag,
        Stechkin => StechkinMag,
        Vss => VssMag10,
        Slr => SlrMag20,
        Pistol => PistolMag,
        Makarov => MakarovMag,
        _ => return None,
    })
}

/// Whether `mag` goes in `gun`.
pub fn goes_in(gun: ItemId, mag: ItemId) -> bool {
    holds(mag).is_some() && (factory(gun) == Some(mag) || crate::guns::takes(gun, mag))
}

/// The magazine in a gun now.
pub fn fitted(gun: &Item) -> Option<ItemId> {
    gun.mods.iter().copied().find(|m| holds(*m).is_some()).or_else(|| factory(gun.id))
}

/// Put magazine `new` in `gun`. Hands back the one that was in it, with its rounds, and a loose
/// round if the one in the chamber had to come out and there was no room for it.
pub fn swap(gun: &mut Item, new: Item) -> Vec<Item> {
    let Some(old_id) = fitted(gun).filter(|_| goes_in(gun.id, new.id)) else { return vec![new] };
    let round = gun.round();
    // One stays in the chamber, unless what's coming is a different round.
    let chamber = (gun.loaded > 0 && (new.loaded == 0 || new.round() == round)) as u16;
    let out = gun.loaded - chamber;
    let mut old = Item::new(old_id, 1);
    old.loaded = out.min(holds(old_id).unwrap_or(0));
    old.round = round;
    old.known = (gun.known == Some(gun.loaded)).then_some(old.loaded);
    let known = new.known == Some(new.loaded);
    let mut back = vec![];
    if let Some(r) = round.filter(|_| out > old.loaded) {
        back.push(Item::new(r, out - old.loaded));
    }
    back.insert(0, old);
    gun.mods.retain(|m| holds(*m).is_none());
    if factory(gun.id) != Some(new.id) {
        gun.mods.push(new.id);
    }
    if new.loaded > 0 {
        gun.round = new.round();
    }
    gun.loaded = new.loaded + chamber;
    gun.known = known.then_some(gun.loaded);
    back
}

/// The best spare magazine for `gun`: one from your rig or pockets before one from your pack, and
/// the fullest of those. Whether it has to be dug out of the pack comes with it. With `asked`, only
/// ones loaded with that round count.
pub fn spare(inv: &Inventory, gun: &Item, asked: Option<ItemId>) -> Option<(u32, bool)> {
    let best = |g: Option<&Grid>| {
        g.into_iter()
            .flat_map(|g| g.items.iter())
            .map(|p| &p.item)
            .filter(|i| i.loaded > 0 && goes_in(gun.id, i.id) && asked.is_none_or(|a| i.round() == Some(a)))
            .max_by_key(|i| i.loaded)
            .map(|i| (i.uid, i.loaded))
    };
    let near = [GridRef::Rig, GridRef::Pockets].into_iter().filter_map(|r| best(inv.grid(r))).max_by_key(|b| b.1);
    let far = best(inv.grid(GridRef::Backpack));
    // Not worth it for fewer rounds than are in the gun already.
    let worth = |b: &(u32, u16)| asked.is_some_and(|a| gun.round() != Some(a)) || b.1 > gun.loaded.min(crate::guns::capacity(gun).unwrap_or(0));
    near.filter(worth).map(|b| (b.0, false)).or_else(|| far.filter(worth).map(|b| (b.0, true)))
}

/// Loaded and part-loaded spares for a gun, fullest first: rounds in each, and how full it feels.
pub fn spares(inv: &Inventory, gun: &Item) -> Vec<(u16, f32)> {
    let mut v: Vec<(u16, f32)> = [GridRef::Rig, GridRef::Pockets, GridRef::Backpack]
        .into_iter()
        .filter_map(|r| inv.grid(r))
        .flat_map(|g| g.items.iter())
        .filter(|p| goes_in(gun.id, p.item.id))
        .map(|p| (p.item.loaded, p.item.heft(holds(p.item.id).unwrap_or(1))))
        .collect();
    v.sort_by_key(|m| std::cmp::Reverse(m.0));
    v
}

/// Change the magazine in gun `gun` for `mag` from your bags. The old one goes where the new one
/// was, or anywhere it fits; what doesn't fit is handed back, and all of it if you don't mean to
/// `keep` it.
pub fn change(inv: &mut Inventory, gun: u32, mag: u32, keep: bool) -> Vec<Item> {
    let Some((r, i)) = whereabouts(inv, mag) else { return Vec::new() };
    if inv.find(gun).is_none() {
        return Vec::new();
    }
    let Some(new) = inv.grid_mut(r).map(|g| g.items.remove(i)) else { return Vec::new() };
    let Placed { item, x, y } = new;
    let rot = item.rot;
    let mut left = match inv.find_mut(gun) {
        Some(g) => swap(g, item),
        None => vec![item],
    };
    inv.dirty = true;
    if left.is_empty() || !keep {
        return left;
    }
    let mut old = left.remove(0);
    old.rot = rot;
    let old = match inv.grid_mut(r).map(|g| g.place(old.clone(), x, y)) {
        Some(Ok(())) => None,
        Some(Err(it)) => inv.stow(it),
        None => inv.stow(old),
    };
    left.into_iter().filter_map(|i| inv.stow(i)).chain(old).collect()
}

fn whereabouts(inv: &Inventory, uid: u32) -> Option<(GridRef, usize)> {
    [GridRef::Rig, GridRef::Pockets, GridRef::Backpack].into_iter().find_map(|r| inv.grid(r)?.items.iter().position(|p| p.item.uid == uid).map(|i| (r, i)))
}

/// The loose rounds you'd press into `mag` next: more of what's in it, else what was asked for,
/// else whatever you've most of.
pub fn loose(inv: &Inventory, mag: &Item, asked: Option<ItemId>) -> Option<ItemId> {
    let fits = mag.id.rounds();
    if mag.loaded > 0 && asked.is_none_or(|a| Some(a) == mag.round()) {
        return mag.round().filter(|r| inv.count(*r) > 0);
    }
    asked.filter(|a| fits.contains(a) && inv.count(*a) > 0).or_else(|| fits.iter().copied().filter(|r| inv.count(*r) > 0).max_by_key(|r| inv.count(*r)))
}

/// Seconds to press one round in, before skill. Long rifle rounds against a stiff spring are
/// slowest.
pub fn per_round(id: ItemId) -> f32 {
    use ItemId::*;
    match id {
        PistolMag | MakarovMag | StechkinMag | VityazMag | Mp5Mag | SterlingMag | M1911Mag | Mp5 | Sterling | M1911 | Pistol | Makarov | Stechkin | Vityaz => 0.42,
        SlrMag20 | SlrMag30 | Slr | SaigaMag | Saiga12 => 0.62,
        VssMag10 | VssMag20 | Vss => 0.58,
        _ => 0.52,
    }
}

/// One magazine to fill or empty.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Press {
    pub mag: u32,
    /// Fill it with this (or whatever there is), or empty it.
    pub with: Option<ItemId>,
    pub out: bool,
}

/// The magazines you're working through.
#[derive(Resource, Default)]
pub struct Pressing {
    pub jobs: VecDeque<Press>,
    t: f32,
    /// How long one takes, as things are.
    every: f32,
}

impl Pressing {
    pub fn start(&mut self, p: Press) {
        self.jobs.retain(|j| j.mag != p.mag);
        self.jobs.push_back(p);
    }

    pub fn stop(&mut self) {
        self.jobs.clear();
        self.t = 0.0;
    }

    /// How far along the round in your fingers is.
    pub fn along(&self) -> f32 {
        (self.t / self.every.max(0.05)).clamp(0.0, 1.0)
    }

    pub fn busy(&self) -> bool {
        !self.jobs.is_empty()
    }
}

/// Every magazine carried that there are rounds for, in the order they'd be filled.
pub fn fillable(inv: &Inventory, only: Option<ItemId>) -> Vec<Press> {
    [GridRef::Rig, GridRef::Pockets, GridRef::Backpack]
        .into_iter()
        .filter_map(|r| inv.grid(r))
        .flat_map(|g| g.items.iter())
        .map(|p| &p.item)
        .filter(|i| holds(i.id).is_some_and(|h| i.loaded < h))
        .filter(|i| loose(inv, i, None).is_some_and(|r| only.is_none_or(|o| i.id.rounds().contains(&o) && (i.loaded == 0 || r == o))))
        .map(|i| Press { mag: i.uid, with: only.filter(|_| i.loaded == 0), out: false })
        .collect()
}

/// One round in or out. None when there's nothing more to do for this magazine; otherwise whether
/// a pile of rounds appeared or ran out, so the grid has to be drawn again.
pub fn one_round(inv: &mut Inventory, job: Press) -> Option<bool> {
    let mag = inv.find(job.mag)?.clone();
    // (Or a gun, for its own magazine.)
    let cap = holds(mag.id).or_else(|| crate::guns::capacity(&mag))?;
    let round = mag.round()?;
    let piles = |inv: &Inventory| [GridRef::Rig, GridRef::Pockets, GridRef::Backpack].into_iter().filter_map(|r| inv.grid(r)).map(|g| g.items.len()).sum::<usize>();
    let before = piles(inv);
    // Emptying it, or making room for a different round.
    if job.out || mag.loaded > 0 && job.with.is_some_and(|w| w != round && inv.count(w) > 0) {
        if mag.loaded == 0 || inv.stow(Item::new(round, 1)).is_some() {
            return None;
        }
        let m = inv.find_mut(job.mag)?;
        m.known = m.known.filter(|k| *k == m.loaded).map(|k| k - 1);
        m.loaded -= 1;
    } else {
        let r = loose(inv, &mag, job.with).filter(|_| mag.loaded < cap)?;
        if inv.take(r, 1) == 0 {
            return None;
        }
        let m = inv.find_mut(job.mag)?;
        m.known = m.known.filter(|k| *k == m.loaded).or((m.loaded == 0).then_some(0)).map(|k| k + 1);
        m.loaded += 1;
        // Full is full, however many you thought there were.
        if m.loaded == cap {
            m.known = Some(cap);
        }
        m.round = Some(r);
    }
    Some(piles(inv) != before)
}

#[allow(clippy::too_many_arguments)]
fn work(
    time: Res<Time>,
    mode: Res<UiMode>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut p: ResMut<Pressing>,
    mut inv: ResMut<Inventory>,
    (hands, medic, body): (Res<Hands>, Res<Medic>, Res<Body>),
    players: Query<&Player>,
    (mut notify, mut sfx, mut deeds): (MessageWriter<Notify>, MessageWriter<Sfx>, MessageWriter<Deed>),
) {
    let Some(&job) = p.jobs.front() else { return };
    let Ok(you) = players.single() else { return };
    match *mode {
        UiMode::Inventory => {}
        // You can walk about while you do it, but not run or fight.
        UiMode::Play => {
            if you.sprinting || mouse.any_just_pressed([MouseButton::Left, MouseButton::Right]) || hands.reload.is_some() || hands.throwing || medic.job.is_some() || hands.swing.is_some() {
                p.stop();
                notify.write(Notify("Stopped loading magazines".into()));
                return;
            }
        }
        _ => {
            p.stop();
            return;
        }
    }
    let Some(id) = inv.find(job.mag).map(|m| m.id) else {
        // (Being moved about under the mouse: it waits.)
        if *mode != UiMode::Inventory {
            p.jobs.pop_front();
        }
        return;
    };
    let one = per_round(id) * you.knack.press * body.clumsy() * if job.out { 0.55 } else { 1.0 };
    p.every = one;
    p.t += time.delta_secs();
    while p.t >= one {
        p.t -= one;
        // Drawn again only if piles came or went: the counts change by themselves (`Count`).
        let dirty = inv.dirty;
        match one_round(&mut inv, job) {
            Some(piles) => {
                inv.dirty = dirty || piles;
                sfx.write(Sfx { kind: if job.out { SfxKind::Unpress } else { SfxKind::Press }, at: None });
                deeds.write(Deed::Pressed(id));
            }
            None => {
                p.jobs.pop_front();
                p.t = 0.0;
                inv.dirty = true;
                if let Some(m) = inv.find(job.mag) {
                    let cap = holds(id).unwrap_or(0);
                    notify.write(Notify(if job.out { format!("{} empty", id.def().name) } else if m.loaded < cap { format!("{}: {} of {cap}, no more rounds", id.def().name, m.loaded) } else { format!("{} full", id.def().name) }));
                }
                return;
            }
        }
    }
}

pub struct MagsPlugin;

impl Plugin for MagsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Pressing>().add_systems(Update, work);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ItemId::*;

    fn total(inv: &Inventory, r: ItemId) -> u32 {
        let guns: u32 = inv.slots.iter().flatten().filter(|i| i.round() == Some(r)).map(|i| i.loaded as u32).sum();
        let mags: u32 = [GridRef::Pockets, GridRef::Rig, GridRef::Backpack].into_iter().filter_map(|g| inv.grid(g)).flat_map(|g| g.items.iter()).filter(|p| holds(p.item.id).is_some() && p.item.round() == Some(r)).map(|p| p.item.loaded as u32).sum();
        guns + mags + inv.count(r)
    }

    #[test]
    fn every_gun_but_the_shotgun_has_a_magazine_that_fits() {
        for g in crate::items::GUNS {
            let Some(f) = factory(g) else {
                assert_eq!(g, Mr133);
                continue;
            };
            assert!(goes_in(g, f));
            assert_eq!(holds(f), crate::guns::capacity(&Item::new(g, 1)), "{g:?}");
            assert_eq!(f.rounds(), g.rounds(), "{g:?}");
            for m in crate::icons::every_item().into_iter().filter(|m| holds(*m).is_some() && goes_in(g, *m)) {
                let mut gun = Item::loaded(g, 0);
                swap(&mut gun, Item::loaded(m, 1));
                assert_eq!(crate::guns::capacity(&gun), holds(m), "{m:?} in {g:?}");
                assert_eq!(fitted(&gun), Some(m));
            }
        }
        assert!(!goes_in(Rifle, Mag545x30) && goes_in(Aks74u, Mag545x45));
    }

    #[test]
    fn a_change_keeps_one_in_the_chamber_and_loses_nothing() {
        let mut gun = Item::loaded(Rifle, 12);
        let old = swap(&mut gun, Item::loaded(Mag762x45, 45));
        assert_eq!((gun.loaded, gun.mods.as_slice()), (46, &[Mag762x45][..]));
        assert_eq!((old.len(), old[0].id, old[0].loaded), (1, MagAkm, 11));
        // Back to the steel one, with a different round: the one in the chamber comes out too.
        let mut ap = Item::loaded(MagAkm, 30);
        ap.round = Some(Ammo762Ap);
        let old = swap(&mut gun, ap);
        assert_eq!((gun.loaded, gun.round(), gun.mods.len()), (30, Some(Ammo762Ap), 0));
        assert_eq!((old[0].id, old[0].loaded), (Mag762x45, 45));
        assert_eq!((old[1].id, old[1].count), (Ammo762, 1));
    }

    #[test]
    fn a_reload_takes_the_fullest_from_the_rig_first() {
        let mut inv = Inventory::starter();
        let gun = inv.hands.unwrap();
        inv.find_mut(gun).unwrap().loaded = 0;
        let all = total(&inv, Ammo9);
        let (mag, packed) = spare(&inv, inv.find(gun).unwrap(), None).expect("the starter kit has spares");
        assert!(!packed);
        assert!(change(&mut inv, gun, mag, true).is_empty());
        assert_eq!(inv.find(gun).unwrap().loaded, 8);
        assert_eq!(total(&inv, Ammo9), all);
        // With eight in the gun an eight-round spare is no better.
        assert!(spare(&inv, inv.find(gun).unwrap(), None).is_none());
    }

    #[test]
    fn rounds_go_in_one_at_a_time_and_come_out_again() {
        let mut inv = Inventory::starter();
        let empty = Item::new(PistolMag, 1);
        let uid = empty.uid;
        assert!(inv.stow(empty).is_none());
        let all = total(&inv, Ammo9);
        let job = Press { mag: uid, with: None, out: false };
        assert!(fillable(&inv, None).contains(&job));
        let mut n = 0;
        while one_round(&mut inv, job).is_some() {
            n += 1;
            assert_eq!(total(&inv, Ammo9), all);
        }
        assert_eq!((n, inv.find(uid).unwrap().loaded), (8, 8));
        while one_round(&mut inv, Press { out: true, ..job }).is_some() {}
        assert_eq!(inv.find(uid).unwrap().loaded, 0);
        assert_eq!(total(&inv, Ammo9), all);
    }

    #[test]
    fn asking_for_another_round_empties_it_first() {
        let mut inv = Inventory::starter();
        let _ = inv.equip_container(Item::new(RaidPack, 1));
        let mag = Item::loaded(MagAkm, 5);
        let uid = mag.uid;
        inv.stow(mag);
        inv.stow(Item::new(Ammo762Ap, 10));
        while one_round(&mut inv, Press { mag: uid, with: Some(Ammo762Ap), out: false }).is_some() {}
        let m = inv.find(uid).unwrap();
        assert_eq!((m.loaded, m.round()), (10, Some(Ammo762Ap)));
        assert_eq!(inv.count(Ammo762), 5);
    }
}
