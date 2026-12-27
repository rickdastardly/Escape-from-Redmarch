//! Rowan's tasks. Nobody needs any of it done. It's hard and it's daft, and it's the only way to be
//! sold what Rowan's got.
//!
//! One at a time, in order. The server says when one's done, from what happened in the raid and not
//! from what anybody's game says happened.

use crate::items::{ItemId, ItemId::*};

pub struct Task {
    pub name: &'static str,
    pub says: &'static str,
    /// What to do, in so many words.
    pub what: &'static str,
    pub times: u16,
    pub notes: u32,
    pub gift: &'static [(ItemId, u16)],
}

const fn task(name: &'static str, says: &'static str, what: &'static str, times: u16, notes: u32, gift: &'static [(ItemId, u16)]) -> Task {
    Task { name, says, what, times, notes, gift }
}

pub const TASKS: [Task; 12] = [
    task("Firewood", "I've got wood. That isn't the point. I want to see you carry it.", "Cut 300 wood in one raid and get out with all of it", 1, 400, &[(Hatchet, 1)]),
    task("Last one out", "Anybody can leave early. Stay until they're locking up.", "Stay in for 20 minutes, and get out in the last 2", 1, 600, &[(FieldGlasses, 1)]),
    task("Empty pockets", "You're not a soldier. You're somebody in a lot of straps.", "Go in with no gun, helmet, armour, rig or pack, and get out 500 notes better off", 1, 900, &[(HikingPack, 1)]),
    task("Library voice", "Everybody I've buried was loud.", "Get out 1,500 notes better off, twice running, without firing a shot", 2, 1200, &[(Suppressor762, 1)]),
    task("Walk it off", "Bandages are for people who mean to be shot again.", "Lose half your health, use no medicine at all, and get out", 1, 1500, &[(No4, 1), (No4Mag, 2), (Ammo303, 20)]),
    task("One at a time", "That rifle won two wars with a bolt. You can manage a Tuesday.", "Kill 3 people with the Lee-Enfield", 3, 2000, &[(Ammo303, 40)]),
    task("Stone soup", "Don't ask what it's for. It isn't for anything.", "Bring out 200 stone, 50 iron ore and a tin of peaches in one go", 1, 1500, &[(FramePack, 1)]),
    task("Close enough to smell", "If you can't tell what they had for breakfast you're too far away.", "Kill 2 people with a shotgun from less than 5 metres", 2, 2500, &[(Saiga12, 1), (SaigaMag, 2)]),
    task("Peashooter", "Everybody hates that pistol. That's why it has to be that pistol.", "Kill 5 people with a P38 or a PM", 5, 3000, &[(SuppressorPistol, 1)]),
    task("Clockwork", "Once is luck. So's twice. I'll let you know when it isn't.", "Get out of 5 raids running, 1,000 notes better off each time", 5, 4000, &[(NightGoggles, 1)]),
    task("Over the rooftops", "Past where you can see them properly. That's where it starts to count.", "Kill somebody with a shot to the head from 150 metres or more", 1, 5000, &[(LongScope, 1), (Bipod, 1)]),
    task("The whole stupid lot", "All of it at once. I've never done it either.", "In with nothing on and no gun. No shots, no medicine. Out in the last 2 minutes, 3,000 notes better off", 1, 12000, &[(Vss, 1), (VssMag20, 2), (GoldBar, 1)]),
];
