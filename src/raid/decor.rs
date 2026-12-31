//! Making the hideout your own: where everything stands, what's on the walls, and what you've put
//! round the place. Nothing here does anything for you but be yours.
//!
//! Every piece of every station can be picked up and stood somewhere else, and so can what you've
//! bought or knocked together to go with them. The server and the game both go by `may` to say what
//! fits and what it takes, so what you see go down stays down. The hideout itself is lair.rs, and
//! picking things up in it is arrange.rs. Lengths here are in centimetres, from the middle of the
//! floor, and turns in steps of fifteen degrees.

#![allow(deprecated)]

use super::hideout::{Hideout, N, Needs, Spot, have};
use crate::items::{Category, Grid, Inventory, Item, ItemId, ItemId::*};
use bevy::math::{Vec2, Vec3};
use serde::{Deserialize, Serialize};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// Half the main room each way, how high it is, and how thick its walls are.
pub const W: f32 = 10.5;
pub const D: f32 = 5.0;
pub const H: f32 = 3.0;
pub const T: f32 = 0.3;
/// How far back the rooms behind it go.
pub const BACK: f32 = -10.4;
/// The ways through the back wall, and into the range: from, to.
pub const TO_GYM: (f32, f32) = (-4.9, -3.6);
pub const TO_CARDS: (f32, f32) = (4.3, 5.5);
pub const LANE: (f32, f32) = (1.5, 4.9);

pub const TURNS: u8 = 24;
/// How much of your own there's room for.
pub const MOST: usize = 120;

/// Where something is.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Put {
    pub x: i16,
    pub z: i16,
    /// How much higher up the wall it's hung than it would be.
    pub y: i16,
    pub turn: u8,
}

impl Put {
    pub fn new(p: Vec3, yaw: f32) -> Self {
        let cm = |v: f32| (v * 100.0).round() as i16;
        Put { x: cm(p.x), z: cm(p.z), y: cm(p.y), turn: (yaw / TAU * TURNS as f32).round().rem_euclid(TURNS as f32) as u8 % TURNS }
    }

    pub fn at(self) -> Vec3 {
        Vec3::new(self.x as f32, self.y as f32, self.z as f32) * 0.01
    }

    pub fn yaw(self) -> f32 {
        self.turn as f32 * TAU / TURNS as f32
    }

    /// Somewhere on it, by its own left and right, front and back.
    pub fn to(self, x: f32, z: f32) -> Vec2 {
        let (s, c) = self.yaw().sin_cos();
        Vec2::new(self.x as f32 * 0.01 + x * c + z * s, self.z as f32 * 0.01 - x * s + z * c)
    }
}

/// Something that can be picked up: the nth piece of a station, or something of your own.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub enum What {
    Of(Spot, u8),
    Own(u16),
}

/// A box that something takes up, across, up and out from where it stands.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct B(pub i16, pub i16, pub i16, pub i16, pub i16, pub i16);

/// Where it can go.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Goes {
    /// Anywhere there's floor.
    Down,
    /// Flat on the floor, under the rest.
    Flat,
    /// On the floor with its back to a wall.
    Back,
    /// On a wall, as high as you like.
    Hung,
    /// From the ceiling.
    Over,
}

/// Where you stand to use each station, and which way it faces from there, before anything's moved.
pub fn stand(s: Spot) -> (Vec3, f32) {
    let (x, y, z, yaw) = match s {
        Spot::Wash => (-W, 1.0, -2.6, FRAC_PI_2),
        Spot::Air => (-W, 1.3, -0.4, FRAC_PI_2),
        Spot::Heating => (-W, 0.8, 1.6, FRAC_PI_2),
        Spot::Kitchen => (-6.1, 1.0, D, PI),
        Spot::Still => (-W, 0.9, 3.8, FRAC_PI_2),
        Spot::Water => (-3.0, 0.8, D, PI),
        Spot::Security => (0.95, 1.4, D, PI),
        Spot::Lighting => (1.45, 1.4, D, PI),
        Spot::Stash => (2.35, 1.4, D, PI),
        Spot::Library => (9.07, 1.2, D, PI),
        Spot::Laboratory => (-7.9, 1.0, -D, 0.0),
        Spot::Rack => (-2.7, 1.1, -D, 0.0),
        Spot::Workbench => (-0.7, 1.0, -D, 0.0),
        Spot::Intel => (2.5, 1.0, -D, 0.0),
        Spot::Generator => (7.6, 0.5, -D + 0.7, 0.0),
        Spot::Solar => (W, 1.4, -2.7, -FRAC_PI_2),
        Spot::Runner => (W, 0.5, -1.2, -FRAC_PI_2),
        Spot::Trophies => (W, 1.6, 0.4, -FRAC_PI_2),
        Spot::Range => (W, 1.2, LANE.0 + 0.2, -FRAC_PI_2),
        Spot::Vents => (-1.7, 1.9, D, PI),
        Spot::Rest => (3.2, 0.6, 0.0, 0.0),
        Spot::Wall => (TO_GYM.1 + 0.25, 1.3, -D, 0.0),
        Spot::Gym => (-4.6, 0.9, -8.0, 0.0),
        Spot::Circle => (-8.4, 0.4, -7.9, 0.0),
        Spot::Cards => (5.0, 1.1, BACK, 0.0),
    };
    (Vec3::new(x, y, z), yaw)
}

/// The same in a guild's hall, for what one can have in it.
fn stand_in_hall(s: Spot) -> (Vec3, f32) {
    let (x, y, z, yaw) = match s {
        Spot::Workbench => (-HALL_W, 1.0, 3.6, FRAC_PI_2),
        Spot::Laboratory => (-HALL_W, 1.0, -2.6, FRAC_PI_2),
        Spot::Kitchen => (HALL_W, 1.0, 2.2, -FRAC_PI_2),
        Spot::Intel => (HALL_W, 1.0, -3.4, -FRAC_PI_2),
        Spot::Stash => (2.6, 1.4, HALL_D, PI),
        Spot::Rack => (-4.4, 1.1, HALL_D, PI),
        Spot::Library => (-8.6, 1.2, HALL_D, PI),
        _ => return stand(s),
    };
    (Vec3::new(x, y, z), yaw)
}

/// One piece of a station.
pub struct Part {
    pub name: &'static str,
    /// The level it comes at.
    pub from: u8,
    /// Where it goes to begin with, from where its station is, and how it's turned.
    off: (i16, i16, i8),
    pub goes: Goes,
}

const fn part(name: &'static str, from: u8, off: (i16, i16, i8), goes: Goes) -> Part {
    Part { name, from, off, goes }
}

/// How many cards go in a rack.
pub const TO_A_RACK: u8 = 9;

/// What a station's made of. The first of them is where you go to use it. Some have none: they're
/// part of the place.
pub fn parts(s: Spot) -> &'static [Part] {
    use Goes::*;
    match s {
        Spot::Stash => const { &[part("Shelves", 0, (-75, 0, 0), Down), part("Shelves", 1, (-177, 0, 0), Down), part("Shelves", 2, (-279, 0, 0), Down), part("Shelves", 3, (-381, 0, 0), Down), part("Shelves", 4, (-483, 0, 0), Down), part("Long crate", 2, (-160, 140, 0), Down), part("Safe", 4, (-310, 140, 6), Down)] },
        Spot::Generator => const { &[part("Generator", 1, (0, 5, 0), Down), part("Jerrycans", 1, (-115, 0, 0), Down), part("Switch box", 2, (105, -70, 0), Back), part("Fuel drum", 3, (112, 45, 1), Down)] },
        Spot::Heating => const { &[part("Stove", 1, (0, 62, 0), Down), part("Gas bottle", 3, (80, 30, 0), Down)] },
        Spot::Water => const { &[part("Rain barrel", 1, (-35, 0, 0), Down), part("Rain barrel", 2, (40, 0, 0), Down)] },
        Spot::Wash => const { &[part("Basin", 1, (-35, 0, 0), Back), part("Toilet", 2, (85, 0, 0), Back), part("Washing machine", 3, (-115, 0, 0), Down)] },
        Spot::Laboratory => const { &[part("Laboratory bench", 1, (40, 0, 0), Back), part("Medicine cabinet", 2, (-118, 30, 0), Down), part("Chart", 2, (160, 0, 0), Hung)] },
        Spot::Kitchen => const { &[part("Kitchen", 1, (0, 0, 0), Back), part("Vegetable bed", 2, (-50, 400, 12), Down), part("Fridge", 3, (195, 0, 0), Down)] },
        Spot::Rest => const { &[part("Bed", 1, (0, -50, 0), Down), part("Armchair", 2, (175, 35, -8), Down), part("Low table", 2, (0, 25, 0), Down), part("Radio", 3, (-170, -110, 1), Down), part("Lamp", 3, (155, -120, 0), Down)] },
        Spot::Workbench => const { &[part("Workbench", 1, (0, 0, 0), Back), part("Tool chest", 2, (135, 0, 0), Down), part("Gas bottle", 3, (-125, 95, 0), Down), part("Long crate", 3, (10, 145, 0), Down)] },
        Spot::Intel => const { &[part("Desk", 1, (0, 42, 0), Down), part("Wall map", 1, (0, 0, 0), Hung), part("Noticeboard", 2, (-165, 0, 0), Hung), part("Radio rack", 3, (136, 45, 0), Down)] },
        Spot::Rack => const { &[part("Weapon rack", 1, (0, 20, 0), Down), part("Ammunition locker", 2, (0, 90, 0), Down)] },
        Spot::Gym => const { &[part("Weight bench", 1, (20, -90, 0), Down), part("Punch bag", 1, (195, -125, 6), Down), part("Pull-up bar", 1, (190, 150, 6), Down)] },
        Spot::Library => const { &[part("Bookcase", 1, (-94, 0, 0), Down), part("Bookcase", 1, (0, 0, 0), Down), part("Bookcase", 1, (94, 0, 0), Down)] },
        Spot::Runner => const { &[part("Runner's box", 1, (0, 42, 0), Down), part("Runner's picture", 1, (0, 0, 0), Hung)] },
        Spot::Cards => const { &[part("Counting rack", 1, (-160, 60, 0), Down), part("Counting rack", 1, (-94, 60, 0), Down), part("Counting rack", 1, (-28, 60, 0), Down), part("Counting rack", 1, (38, 60, 0), Down), part("Counting rack", 1, (104, 60, 0), Down), part("Counting rack", 1, (170, 60, 0), Down)] },
        Spot::Air => const { &[part("Air filter", 1, (0, 0, 0), Down)] },
        Spot::Still => const { &[part("Still", 1, (0, 18, 0), Down)] },
        Spot::Trophies => const { &[part("Trophy board", 1, (0, 0, 0), Hung)] },
        Spot::Circle => const { &[part("Stag circle", 1, (0, 0, 0), Down)] },
        Spot::Vents | Spot::Security | Spot::Lighting | Spot::Range | Spot::Wall | Spot::Solar => &[],
    }
}

/// What the nth piece of a station takes up, at a level.
pub fn takes(s: Spot, n: u8, level: u8) -> Vec<B> {
    let l = level as usize;
    match (s, n) {
        (Spot::Stash, 0..5) => vec![B(-49, 49, 0, 190, 0, 50)],
        (Spot::Stash, 5) | (Spot::Workbench, 3) => vec![B(-62, 62, 0, 58, -32, 32)],
        (Spot::Stash, _) => vec![B(-27, 27, 0, 86, -37, 37)],
        (Spot::Generator, 0) => vec![B(-50, 50, 0, 75, -36, 36), B(36, 50, 0, 300, -16, 0)],
        (Spot::Generator, 1) => vec![B(-36, 36, 0, 48, -56, 20)],
        (Spot::Generator, 2) => vec![B(-42, 42, 0, 130, 0, 52)],
        (Spot::Generator, _) => vec![B(-32, 32, 0, 92, -32, 32)],
        (Spot::Heating, 0) => vec![B(-40, 40, 0, 300, -40, 40)],
        (Spot::Heating, _) | (Spot::Workbench, 2) => vec![B(-18, 18, 0, 70, -18, 18)],
        (Spot::Water, _) => vec![B(-31, 31, 0, 92, 11, 73), B(-8, 8, 0, 300, 18, 32)],
        (Spot::Wash, 0) => vec![B(-30, 76, 0, 60, 0, 52), B(-30, 30, 0, 185, 0, 40)],
        (Spot::Wash, 1) => vec![B(-24, 24, 0, 110, 0, 70)],
        (Spot::Wash, _) => vec![B(-31, 31, 0, 88, 1, 64)],
        (Spot::Laboratory, 0) => vec![B(-96, 96, 0, 96, 0, 62), B(-96, 96, 96, if l >= 3 { 210 } else { 130 }, 0, 34)],
        (Spot::Laboratory, 1) => vec![B(-60, 60, 0, 122, -29, 29)],
        (Spot::Laboratory, _) => vec![B(-24, 24, 113, 207, 0, 4)],
        (Spot::Kitchen, 0) => {
            let half = [90, 90, 120, 150][l.min(3)];
            vec![B(-half, half, 0, 96, 0, 63), B(-half, half, 96, 220, 0, 38)]
        }
        (Spot::Kitchen, 1) => vec![B(-126, 126, 0, 60, -76, 76), B(-80, 80, 200, 300, -25, 25)],
        (Spot::Kitchen, _) => vec![B(-34, 34, 0, 175, 0, 68)],
        (Spot::Rest, 0) => if l >= 2 { vec![B(-80, 80, 0, 82, -84, -16)] } else { vec![B(-106, 106, 0, 70, -46, 66)] },
        (Spot::Rest, 1) => vec![B(-44, 44, 0, 100, -46, 42)],
        (Spot::Rest, 2) => vec![B(-91, 91, 0, 56, -34, 34)],
        (Spot::Rest, 3) => vec![B(-43, 43, 0, 100, -27, 27)],
        (Spot::Rest, _) => vec![B(-20, 20, 0, 175, -20, 20)],
        (Spot::Workbench, 0) => vec![B(-92, 92, 0, 90, 0, 72), B(-92, 92, 90, 215, 0, 20)],
        (Spot::Workbench, _) => vec![B(-35, 35, 0, 66, 4, 48)],
        (Spot::Intel, 0) => vec![B(-100, 100, 0, 125, -40, 48), B(-36, 36, 0, 105, 48, 110)],
        (Spot::Intel, 1) => vec![B(-59, 59, 101, 219, 0, 4)],
        (Spot::Intel, 2) => vec![B(-62, 62, 108, 202, 0, 5)],
        (Spot::Intel, _) | (Spot::Cards, _) => vec![B(-31, 31, 0, 200, -42, 42)],
        (Spot::Rack, 0) => vec![B(-62, 62, 0, 182, -20, 10)],
        (Spot::Rack, _) => vec![B(-43, 43, 0, 63, -26, 26)],
        (Spot::Gym, 0) => vec![B(-90, 90, 0, 120, -70, 78)],
        (Spot::Gym, 1) => vec![B(-101, 101, 0, 240, -51, 51)],
        (Spot::Gym, _) => vec![B(-78, 78, 0, 240, -30, 30)],
        (Spot::Library, _) => vec![B(-46, 46, 0, 192, 0, 30)],
        (Spot::Runner, 0) => vec![B(-63, 63, 0, 48, -27, 27)],
        (Spot::Runner, _) => vec![B(-30, 30, 148, 192, 0, 5)],
        (Spot::Air, _) => vec![B(-41, 41, 0, 180, 0, 65), B(-12, 12, 180, 300, 18, 42)],
        (Spot::Still, _) => vec![B(-25, 80, 0, 110, -18, 48)],
        (Spot::Trophies, _) => {
            let (half, up) = [(45, 35), (45, 35), (60, 45), (75, 55)][l.min(3)];
            let mut all = vec![B(-half, half, 155 - up, 155 + up, 0, 6)];
            if l >= 3 {
                all.push(B(-28, 28, 215, 265, 0, 6));
            }
            all
        }
        (Spot::Circle, _) => vec![B(-125, 125, 0, 40, -125, 125)],
        _ => Vec::new(),
    }
}

// --- your own ------------------------------------------------------------------------------------

/// What can be shown on something.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shows {
    Guns,
    /// What you'd wear: a vest, a pack, a helmet.
    Worn,
    Anything,
}

impl Shows {
    pub fn takes(self, i: &Item) -> bool {
        let c = i.id.def().cat;
        match self {
            Shows::Guns => matches!(c, Category::Weapon) && crate::weapons::HandKind::from_item(i.id).is_gun(),
            Shows::Worn => matches!(c, Category::Armour | Category::Rig | Category::Backpack | Category::Helmet),
            // (What there's a model of, and it'd only be a bag of something if there isn't.)
            Shows::Anything => i.inside.is_none() && crate::drops::has_shape(i.id),
        }
    }
}

/// Which shelf of the page it's on.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Seats,
    Tables,
    Store,
    Lights,
    Walls,
    Odds,
    Show,
}

impl Kind {
    pub const ALL: [(Kind, &str); 7] = [(Kind::Seats, "Seats and beds"), (Kind::Tables, "Tables"), (Kind::Store, "Cupboards"), (Kind::Lights, "Lights"), (Kind::Walls, "On the wall"), (Kind::Odds, "Odds and ends"), (Kind::Show, "On show")];
}

macro_rules! furnishings {
    ($($id:ident, $name:literal, $kind:ident, $goes:ident, $level:literal, $looks:literal, $needs:expr, [$($b:expr),*], $shows:expr;)*) => {
        /// Something to put in it.
        #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
        pub enum Own { $($id),* }

        pub struct Furnishing {
            pub id: Own,
            pub name: &'static str,
            pub kind: Kind,
            pub goes: Goes,
            /// What you have to have learned before anybody'll part with it.
            pub level: u8,
            /// How many ways it comes.
            pub looks: u8,
            pub needs: Needs,
            takes: &'static [B],
            /// What goes on it, and how many of them.
            pub shows: Option<(Shows, u8)>,
        }

        pub const FURNISHINGS: &[Furnishing] = &[$(Furnishing { id: Own::$id, name: $name, kind: Kind::$kind, goes: Goes::$goes, level: $level, looks: $looks, needs: $needs, takes: &[$($b),*], shows: $shows }),*];
    };
}

furnishings! {
    // --- seats and beds
    Armchair, "Armchair", Seats, Down, 1, 1, &[(Cash, 250), (Cloth, 4)], [B(-44, 44, 0, 100, -46, 42)], None;
    Sofa, "Sofa", Seats, Down, 1, 1, &[(Cash, 400), (Cloth, 6)], [B(-80, 80, 0, 82, -33, 33)], None;
    Chair, "Kitchen chair", Seats, Down, 1, 4, &[(Wood, 8)], [B(-22, 22, 0, 95, -24, 22)], None;
    CafeChair, "Cafe chair", Seats, Down, 1, 1, &[(MetalParts, 3)], [B(-25, 25, 0, 90, -28, 28)], None;
    OfficeChair, "Office chair", Seats, Down, 3, 3, &[(Cash, 180)], [B(-36, 36, 0, 105, -36, 36)], None;
    Bed, "Double bed", Seats, Down, 5, 2, &[(Cash, 500), (Wood, 30), (WoolBlanket, 1)], [B(-75, 75, 0, 110, 0, 210)], None;
    Bunk, "Camp bed", Seats, Down, 1, 1, &[(Wood, 20), (Cloth, 4)], [B(-52, 52, 0, 70, -105, 105)], None;
    Bench, "Bench", Seats, Down, 1, 1, &[(Wood, 16), (Nails, 1)], [B(-90, 90, 0, 48, -17, 17)], None;
    Screen, "Folding screen", Seats, Down, 2, 1, &[(SteelPipe, 1), (Cloth, 6)], [B(-88, 95, 0, 172, -10, 45)], None;
    // --- tables
    Table, "Kitchen table", Tables, Down, 1, 2, &[(Wood, 20), (Nails, 1)], [B(-70, 70, 0, 100, -39, 39)], None;
    LongTable, "Long table", Tables, Down, 3, 2, &[(Wood, 40), (Nails, 2)], [B(-110, 110, 0, 100, -39, 39)], None;
    LowTable, "Low table", Tables, Down, 1, 1, &[(Wood, 12)], [B(-91, 91, 0, 56, -34, 34)], None;
    CafeTable, "Cafe table", Tables, Down, 1, 1, &[(MetalParts, 5)], [B(-40, 40, 0, 78, -40, 40)], None;
    Desk, "Desk", Tables, Down, 2, 2, &[(Cash, 200), (Wood, 20)], [B(-100, 100, 0, 125, -48, 48)], None;
    Computer, "Desk with a computer", Tables, Down, 6, 1, &[(Cash, 400), (LaptopComputer, 1), (Wood, 20)], [B(-100, 100, 0, 135, -48, 48)], None;
    Counter, "Counter", Tables, Down, 2, 3, &[(Planks, 2), (Screws, 1)], [B(-91, 91, 0, 97, 0, 62)], None;
    // --- cupboards
    Bookcase, "Bookcase", Store, Down, 1, 5, &[(Planks, 1), (Paperback, 2)], [B(-46, 46, 0, 192, 0, 30)], None;
    Cupboard, "Tall cupboard", Store, Down, 1, 1, &[(Cash, 150)], [B(-97, 97, 0, 190, -50, 50)], None;
    Drawers, "Chest of drawers", Store, Down, 1, 1, &[(Cash, 120)], [B(-58, 58, 0, 189, -26, 26)], None;
    Sideboard, "Sideboard", Store, Down, 2, 1, &[(Cash, 220)], [B(-123, 123, 0, 70, -27, 27)], None;
    Dresser, "Dresser", Store, Down, 3, 3, &[(Cash, 260), (Planks, 1)], [B(-62, 62, 0, 200, 0, 50)], None;
    ToolChest, "Tool chest", Store, Down, 2, 1, &[(MetalParts, 12)], [B(-35, 35, 0, 66, -22, 22)], None;
    Shelves, "Steel shelves", Store, Down, 1, 1, &[(MetalParts, 8)], [B(-49, 49, 0, 190, -23, 23)], None;
    Locker, "Steel locker", Store, Down, 2, 1, &[(MetalParts, 6)], [B(-42, 42, 0, 188, 0, 44)], None;
    Fridge, "Fridge", Store, Down, 3, 1, &[(Cash, 300)], [B(-34, 34, 0, 175, 0, 68)], None;
    // --- lights
    FloorLamp, "Standing lamp", Lights, Down, 1, 1, &[(LightBulbs, 1), (Cloth, 1)], [B(-20, 20, 0, 175, -20, 20)], None;
    Lantern, "Lantern", Lights, Down, 1, 1, &[(RailwayLamp, 1)], [B(-14, 14, 0, 36, -14, 14)], None;
    Candle, "Candles", Lights, Down, 1, 1, &[(Candles, 1)], [B(-18, 18, 0, 25, -18, 18)], None;
    Brazier, "Brazier", Lights, Down, 1, 1, &[(MetalParts, 6)], [B(-30, 30, 0, 95, -30, 30)], None;
    Pendant, "Hanging lamp", Lights, Over, 1, 1, &[(LightBulbs, 1), (CopperWire, 1)], [B(-20, 20, 235, 300, -20, 20)], None;
    WorksLamp, "Caged lamp", Lights, Over, 2, 1, &[(LightBulbs, 1), (MetalParts, 2)], [B(-16, 16, 235, 300, -16, 16)], None;
    WallLamp, "Wall lamp", Lights, Hung, 2, 1, &[(LightBulbs, 1), (CopperWire, 1)], [B(-14, 14, 175, 225, 0, 45)], None;
    // --- on the wall
    Painting, "Painting", Walls, Hung, 1, 4, &[(Cash, 120)], [B(-42, 42, 118, 182, 0, 5)], None;
    BigPainting, "Large painting", Walls, Hung, 6, 4, &[(Cash, 500)], [B(-80, 80, 100, 212, 0, 5)], None;
    Poster, "Poster", Walls, Hung, 1, 16, &[(Cash, 25)], [B(-34, 34, 108, 210, 0, 1)], None;
    Scrawl, "Painted slogan", Walls, Hung, 1, 16, &[(PaintTin, 1)], [B(-80, 80, 105, 205, 0, 1)], None;
    Clock, "Wall clock", Walls, Hung, 1, 1, &[(AlarmClock, 1)], [B(-16, 16, 184, 216, 0, 5)], None;
    Map, "Wall map", Walls, Hung, 1, 1, &[(SurveyMap, 1)], [B(-59, 59, 101, 219, 0, 4)], None;
    Notices, "Noticeboard", Walls, Hung, 1, 1, &[(Planks, 1)], [B(-62, 62, 108, 202, 0, 5)], None;
    Blackboard, "Blackboard", Walls, Hung, 2, 1, &[(Planks, 1), (PaintTin, 1)], [B(-84, 84, 90, 215, 0, 11)], None;
    Chart, "Hospital chart", Walls, Hung, 1, 2, &[(Cash, 40)], [B(-24, 24, 113, 207, 0, 4)], None;
    Banner, "Banner", Walls, Hung, 1, 1, &[(Cloth, 8)], [B(-42, 42, 62, 262, 0, 9)], None;
    Stag, "The red stag", Walls, Hung, 8, 1, &[(PaintTin, 2), (BrassStag, 1)], [B(-75, 75, 85, 235, 0, 1)], None;
    // --- odds and ends
    Rug, "Rug", Odds, Flat, 1, 2, &[(Cash, 150)], [B(-120, 120, 0, 2, -85, 85)], None;
    BigRug, "Large rug", Odds, Flat, 5, 2, &[(Cash, 400)], [B(-180, 180, 0, 2, -125, 125)], None;
    Globe, "Globe on a table", Odds, Down, 3, 1, &[(TinGlobe, 1), (Wood, 6)], [B(-25, 25, 0, 100, -25, 25)], None;
    Bin, "Wastepaper bin", Odds, Down, 1, 1, &[(MetalParts, 1)], [B(-16, 16, 0, 32, -16, 16)], None;
    Plant, "Pot plant", Odds, Down, 1, 1, &[(SeedPacket, 1), (Stone, 4)], [B(-24, 24, 0, 90, -24, 24)], None;
    Drum, "Oil drum", Odds, Down, 1, 1, &[(MetalParts, 4)], [B(-32, 32, 0, 92, -32, 32)], None;
    Tyres, "Stack of tyres", Odds, Down, 1, 1, &[(Cash, 30)], [B(-36, 36, 0, 80, -36, 36)], None;
    Crates, "Stack of crates", Odds, Down, 1, 1, &[(Wood, 10)], [B(-34, 34, 0, 100, -30, 30)], None;
    Boxes, "Cardboard boxes", Odds, Down, 1, 1, &[(Cash, 10)], [B(-40, 40, 0, 80, -36, 36)], None;
    WarCrate, "Weapon crate", Odds, Down, 4, 1, &[(Planks, 1), (Screws, 1)], [B(-62, 62, 0, 58, -32, 32)], None;
    Sandbags, "Sandbags", Odds, Down, 2, 1, &[(Canvas, 1), (Stone, 20)], [B(-95, 95, 0, 100, -35, 35)], None;
    Barrier, "Road barrier", Odds, Down, 2, 1, &[(Cement, 1), (Stone, 20)], [B(-110, 110, 0, 95, -35, 35)], None;
    Ladder, "Stepladder", Odds, Down, 1, 1, &[(Wood, 8)], [B(-30, 30, 0, 160, -50, 50)], None;
    Radio, "Radio set", Odds, Down, 2, 1, &[(HandRadio, 1), (Wood, 6)], [B(-43, 43, 0, 100, -27, 27)], None;
    Server, "Computer rack", Odds, Down, 7, 1, &[(MetalParts, 10), (BrokenScreen, 1), (CoolingFan, 1)], [B(-31, 31, 0, 200, -42, 42)], None;
    // --- on show
    GunPegs, "Gun pegs", Show, Hung, 1, 1, &[(Wood, 6), (Nails, 1)], [B(-55, 55, 125, 165, 0, 14)], Some((Shows::Guns, 1));
    GunBoard, "Gun board", Show, Hung, 4, 1, &[(Planks, 2), (Screws, 1)], [B(-70, 70, 85, 215, 0, 16)], Some((Shows::Guns, 4));
    Ledge, "Shelf", Show, Hung, 1, 1, &[(Planks, 1)], [B(-52, 52, 125, 165, 0, 26)], Some((Shows::Anything, 4));
    Case, "Glass case", Show, Down, 3, 1, &[(Planks, 1), (Cash, 200)], [B(-32, 32, 0, 135, -32, 32)], Some((Shows::Anything, 1));
    Cabinet, "Display cabinet", Show, Down, 6, 1, &[(Planks, 3), (LightBulbs, 1), (Cash, 400)], [B(-52, 52, 0, 200, 0, 42)], Some((Shows::Anything, 12));
    Dummy, "Mannequin", Show, Down, 2, 1, &[(Wood, 10), (Cloth, 4)], [B(-30, 30, 0, 185, -30, 30)], Some((Shows::Worn, 3));
}

impl Own {
    pub fn is(self) -> &'static Furnishing {
        &FURNISHINGS[self as usize]
    }
}

impl Furnishing {
    pub fn takes(&self) -> Vec<B> {
        self.takes.to_vec()
    }
}

// --- what the place is made of --------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Side {
    Walls,
    Lower,
    Floor,
    Ceiling,
    Light,
}

impl Side {
    pub const ALL: [(Side, &'static str); 5] = [(Side::Walls, "Walls"), (Side::Lower, "Lower wall"), (Side::Floor, "Floor"), (Side::Ceiling, "Ceiling"), (Side::Light, "Light")];
}


/// A way to do up a room. The first of each is however it comes, which gets better by itself.
pub struct Look {
    pub name: &'static str,
    pub level: u8,
    pub needs: Needs,
}

const fn look(name: &'static str, level: u8, needs: Needs) -> Look {
    Look { name, level, needs }
}

pub fn looks(s: Side) -> &'static [Look] {
    match s {
        Side::Walls => const {
            &[
                look("As it comes", 0, &[]),
                look("Cream", 1, &[(PaintTin, 2)]),
                look("Bare concrete", 1, &[(Cement, 1)]),
                look("Old limewash", 1, &[(Cement, 1), (PaintTin, 1)]),
                look("Sage green", 2, &[(PaintTin, 3)]),
                look("Ochre", 2, &[(PaintTin, 3)]),
                look("Faded blue", 2, &[(PaintTin, 3)]),
                look("Buff pink", 3, &[(PaintTin, 3)]),
                look("Chalk white", 3, &[(PaintTin, 4)]),
                look("Brick", 4, &[(Stone, 120), (Cement, 2)]),
                look("Dressed stone", 8, &[(Stone, 250), (Cement, 4)]),
                look("Wood panelling", 6, &[(Planks, 8), (Nails, 4)]),
                look("Striped paper", 5, &[(Cash, 500), (Glue, 2)]),
                look("Flowered paper", 5, &[(Cash, 500), (Glue, 2)]),
                look("Green paper", 5, &[(Cash, 500), (Glue, 2)]),
                look("Steel sheets", 10, &[(MetalParts, 60), (Bolts, 4)]),
            ]
        },
        Side::Lower => const {
            &[
                look("As it comes", 0, &[]),
                look("None", 1, &[]),
                look("Green gloss", 1, &[(PaintTin, 1)]),
                look("Red gloss", 1, &[(PaintTin, 1)]),
                look("Blue gloss", 2, &[(PaintTin, 1)]),
                look("Cream gloss", 2, &[(PaintTin, 1)]),
                look("Grey gloss", 1, &[(PaintTin, 1)]),
                look("Boards", 4, &[(Planks, 3), (Nails, 2)]),
                look("Steel", 7, &[(MetalParts, 30), (Bolts, 2)]),
            ]
        },
        Side::Floor => const {
            &[
                look("As it comes", 0, &[]),
                look("Painted concrete", 1, &[(PaintTin, 3)]),
                look("Shop tiles", 3, &[(Cement, 2), (Cash, 400)]),
                look("Warm tiles", 4, &[(Cement, 2), (Cash, 500)]),
                look("Checked tiles", 5, &[(Cement, 2), (Cash, 700)]),
                look("Light boards", 4, &[(Planks, 8), (Nails, 4)]),
                look("Dark boards", 6, &[(Planks, 8), (Nails, 4)]),
                look("Old planks", 1, &[(Wood, 120), (Nails, 4)]),
                look("Steel plate", 9, &[(MetalParts, 80), (WeldingRods, 1)]),
            ]
        },
        Side::Ceiling => const {
            &[
                look("As it comes", 0, &[]),
                look("Poured concrete", 1, &[(Cement, 1)]),
                look("White plaster", 3, &[(Cement, 1), (PaintTin, 2)]),
                look("Ceiling tiles", 5, &[(Cash, 600)]),
                look("Tin sheets", 4, &[(MetalParts, 40), (Screws, 2)]),
                look("Boards", 6, &[(Planks, 8), (Screws, 3)]),
            ]
        },
        Side::Light => const {
            &[
                look("As it comes", 0, &[]),
                look("Warm", 1, &[(LightBulbs, 2)]),
                look("Daylight", 2, &[(LightBulbs, 3)]),
                look("Amber", 3, &[(LightBulbs, 3)]),
                look("Red", 4, &[(LightBulbs, 3), (PaintTin, 1)]),
                look("Green", 6, &[(LightBulbs, 3), (PaintTin, 1)]),
                look("Blue", 6, &[(LightBulbs, 3), (PaintTin, 1)]),
            ]
        },
    }
}

/// One room's, in the order of `Side`.
pub type Style = [u8; 5];

/// Something of your own, and where.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Thing {
    pub id: u16,
    pub what: Own,
    #[serde(default)]
    pub look: u8,
    pub put: Put,
    /// What's on show on it, and which place on it that's in.
    #[serde(default)]
    pub on: Vec<(u8, Item)>,
}

impl PartialEq for Thing {
    fn eq(&self, o: &Self) -> bool {
        (self.id, self.what, self.look, self.put, self.on.len()) == (o.id, o.what, o.look, o.put, o.on.len()) && self.on.iter().zip(&o.on).all(|(a, b)| (a.0, a.1.uid, a.1.id) == (b.0, b.1.uid, b.1.id))
    }
}

/// Everything about it that's down to you.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Decor {
    /// It's a guild's hall that this is, and not a hideout.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub hall: bool,
    pub style: [Style; 3],
    /// What you've paid for already, to use anywhere.
    pub bought: Vec<(Side, u8)>,
    pub moved: Vec<(What, Put)>,
    pub things: Vec<Thing>,
    /// What's been taken down, to put out again.
    pub away: Vec<(Own, u16)>,
    pub next: u16,
}

/// Something you want done to it.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Change {
    Paint { room: u8, side: Side, nth: u8 },
    /// Somewhere else, or back where it was.
    Move { what: What, put: Option<Put> },
    New { what: Own, look: u8, put: Put },
    Look { id: u16, look: u8 },
    Away(u16),
    /// Out of the stash and on show, and back again.
    Show { id: u16, slot: u8, uid: u32 },
    Take { id: u16, slot: u8 },
    /// Every station back where it was.
    Tidy,
}

/// The rooms, each from and to: across, then back to front.
pub const FLOORS: [(f32, f32, f32, f32); 3] = [(-W, W, -D, D), (1.9, 7.9, BACK, -D - T), (-W, -2.0, BACK, -D - T)];

/// The way to the guild's hall: in the wall beside the generator.
pub const WAY: (f32, f32) = (W, -4.1);

/// Across, up in centimetres, back to front, and why.
type Clear = (f32, f32, i16, i16, f32, f32, &'static str);

/// Where nothing can go, and why.
const CLEAR: [Clear; 9] = [
    (W - 1.0, W, 0, 235, WAY.1 - 0.62, WAY.1 + 0.62, "That's in front of the door to the hall."),
    (-0.95, 0.95, 0, 235, 3.7, 5.0, "You couldn't get out of the door."),
    (0.95, 2.2, 100, 200, 4.8, 5.0, "There's a box on the wall there."),
    (TO_GYM.0 - 0.1, TO_GYM.1 + 0.1, 0, 230, -6.2, -4.2, "That's in the way through."),
    (TO_CARDS.0 - 0.1, TO_CARDS.1 + 0.1, 0, 230, -6.2, -4.2, "That's in the way through."),
    (9.4, W, 0, 250, LANE.0 + 0.2, LANE.1 - 0.4, "That's in the way of the range."),
    (W - 0.7, W, 0, 200, -3.15, -2.25, "The solar panels come in there."),
    (-2.1, -0.7, 195, 260, 4.7, 5.0, "That would block the vent."),
    (-W, W, 238, 276, 4.2, 4.7, "The duct's in the way."),
];

/// A place to do up: its rooms, how high they are, and what's to be kept clear.
pub struct Plan {
    pub floors: &'static [(f32, f32, f32, f32)],
    pub names: &'static [&'static str],
    pub high: f32,
    clear: &'static [Clear],
}

pub const LAIR: Plan = Plan { floors: &FLOORS, names: &["Main room", "Counting room", "Back room"], high: H, clear: &CLEAR };

/// A guild's hall: half as wide and as deep as it is, how high, and how far back the passage goes.
pub const HALL_W: f32 = 14.0;
pub const HALL_D: f32 = 6.5;
pub const HALL_H: f32 = 3.6;
pub const PASSAGE: f32 = -10.2;
/// The two ways through from the hall to the passage: half as wide, and how far along.
pub const ARCH: f32 = 1.2;
pub const ARCHES: f32 = 8.0;

/// Where everybody's doors are, along the passage: across, back, and which way they face.
pub const DOORS: [(f32, f32, u8); 16] = {
    const FAR: f32 = PASSAGE;
    const NEAR: f32 = -HALL_D - T;
    [
        (-8.0, FAR, 0), (8.0, FAR, 0), (-4.8, FAR, 0), (4.8, FAR, 0), (-11.2, FAR, 0), (11.2, FAR, 0), (-1.6, FAR, 0), (1.6, FAR, 0),
        (-4.8, NEAR, 12), (4.8, NEAR, 12), (-1.6, NEAR, 12), (1.6, NEAR, 12), (-11.2, NEAR, 12), (11.2, NEAR, 12),
        (-HALL_W, -8.5, 6), (HALL_W, -8.5, 18),
    ]
};

/// What's to be kept clear in front of one.
const fn before(n: usize) -> Clear {
    const WHY: &str = "That's in front of somebody's door.";
    let (x, z, turn) = DOORS[n];
    match turn {
        0 => (x - 0.75, x + 0.75, 0, 285, z, z + 0.5, WHY),
        12 => (x - 0.75, x + 0.75, 0, 285, z - 0.5, z, WHY),
        6 => (x, x + 0.5, 0, 285, z - 0.75, z + 0.75, WHY),
        _ => (x - 0.5, x, 0, 285, z - 0.75, z + 0.75, WHY),
    }
}

/// What holds the roof up.
pub const PILLARS: [(f32, f32); 4] = [(-5.6, -2.9), (5.6, -2.9), (-5.6, 2.9), (5.6, 2.9)];

const fn round(n: usize) -> Clear {
    let (x, z) = PILLARS[n];
    (x - 0.24, x + 0.24, 0, 360, z - 0.24, z + 0.24, "There's a pillar there.")
}

pub const HALL: Plan = Plan {
    floors: &[(-HALL_W, HALL_W, -HALL_D, HALL_D), (-HALL_W, HALL_W, PASSAGE, -HALL_D - T)],
    names: &["Hall", "Passage"],
    high: HALL_H,
    clear: &[
        (-1.3, 1.3, 0, 260, 5.0, HALL_D, "Nobody could get out of the door."),
        (-ARCHES - 1.4, -ARCHES + 1.4, 0, 300, -7.4, -5.2, "That's in the way through."),
        (ARCHES - 1.4, ARCHES + 1.4, 0, 300, -7.4, -5.2, "That's in the way through."),
        (-2.7, 2.7, 0, 360, -HALL_D, -5.6, "The guild's own wall is to be kept clear."),
        (-HALL_W, HALL_W, 0, 230, PASSAGE + 0.35, -HALL_D - T - 0.35, "Nobody could get by."),
        round(0), round(1), round(2), round(3),
        before(0), before(1), before(2), before(3), before(4), before(5), before(6), before(7), before(8), before(9), before(10), before(11), before(12), before(13), before(14), before(15),
    ],
};

/// Which wall something with its back to it faces away from: a room, and which way it's turned.
fn against(p: Put, plan: &Plan) -> Option<usize> {
    let (x, z) = (p.x as f32 * 0.01, p.z as f32 * 0.01);
    plan.floors.iter().position(|f| {
        let (on, along, from, to) = match p.turn {
            0 => (z - f.2, x, f.0, f.1),
            12 => (z - f.3, x, f.0, f.1),
            6 => (x - f.0, z, f.2, f.3),
            18 => (x - f.1, z, f.2, f.3),
            _ => return false,
        };
        on.abs() < 0.03 && along > from && along < to
    })
}

/// The nearest place to `p` on the walls of the room that it's in, for something with a back to it.
pub fn to_wall(p: Vec3, plan: &Plan) -> Option<Put> {
    let f = plan.floors.iter().find(|f| p.x > f.0 - T && p.x < f.1 + T && p.z > f.2 - T * 0.5 && p.z < f.3 + T * 0.5)?;
    let walls = [(p.z - f.2, Vec3::new(p.x, p.y, f.2), 0), (p.x - f.0, Vec3::new(f.0, p.y, p.z), 6), (f.3 - p.z, Vec3::new(p.x, p.y, f.3), 12), (f.1 - p.x, Vec3::new(f.1, p.y, p.z), 18)];
    let (_, at, turn) = walls.into_iter().min_by(|a, b| a.0.total_cmp(&b.0))?;
    Some(Put { turn, ..Put::new(at, 0.0) })
}

/// The corners of a box where it stands.
pub fn corners(p: Put, b: &B) -> [Vec2; 4] {
    let (x0, x1, z0, z1) = (b.0 as f32 * 0.01, b.1 as f32 * 0.01, b.4 as f32 * 0.01, b.5 as f32 * 0.01);
    [p.to(x0, z0), p.to(x1, z0), p.to(x1, z1), p.to(x0, z1)]
}

/// Whether two of them are in each other's way (a couple of centimetres doesn't count).
fn meet(a: &[Vec2; 4], b: &[Vec2; 4]) -> bool {
    let apart = |a: &[Vec2; 4], b: &[Vec2; 4]| {
        (0..2).any(|i| {
            let n = (a[i + 1] - a[i]).normalize_or(Vec2::X);
            let span = |q: &[Vec2; 4]| q.iter().map(|p| p.dot(n)).fold((f32::MAX, f32::MIN), |s, v| (s.0.min(v), s.1.max(v)));
            let (p, q) = (span(a), span(b));
            p.1 < q.0 + 0.025 || q.1 < p.0 + 0.025
        })
    };
    !apart(a, b) && !apart(b, a)
}

fn high(p: Put, b: &B) -> (i16, i16) {
    (b.2 + p.y, b.3 + p.y)
}

/// How far everything's got: a level for each station, and how many cards are in the racks.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Got {
    pub up: [u8; N],
    pub cards: u8,
    /// It's a guild's hall, that only some of them can be in.
    pub hall: bool,
}

impl Got {
    /// What's in a guild's hall.
    pub fn hall(up: &[(super::guild::Wing, u8)]) -> Self {
        let mut g = Got { up: [0; N], cards: 0, hall: true };
        for (s, n) in up.iter().filter_map(|(w, n)| Some((w.looks()?, *n))) {
            // (There's more of it than there is in anybody's own.)
            g.up[index(s)] = if s == Spot::Stash && n > 0 { n + 1 } else { n };
        }
        g
    }

    pub fn of(h: &Hideout) -> Self {
        Got { up: std::array::from_fn(|i| h.level(Spot::ALL[i])), cards: h.cards, hall: false }
    }

    /// With what's going up counted as if it were there.
    pub fn soon(h: &Hideout) -> Self {
        let mut g = Got::of(h);
        for (s, _) in &h.rising {
            g.up[index(*s)] += 1;
        }
        g
    }

    pub fn level(&self, s: Spot) -> u8 {
        self.up[index(s)]
    }

    /// Whether that piece of it's there.
    pub fn has(&self, s: Spot, n: u8) -> bool {
        let l = self.level(s);
        if self.hall && (l == 0 || (s, n) == (Spot::Kitchen, 1)) {
            return false;
        }
        parts(s).get(n as usize).is_some_and(|p| l >= p.from) && (s != Spot::Cards || n < self.cards.div_ceil(TO_A_RACK).max(1)) && (!matches!(s, Spot::Gym | Spot::Circle) || self.level(Spot::Wall) >= 6)
    }
}

pub fn index(s: Spot) -> usize {
    Spot::ALL.iter().position(|o| *o == s).unwrap_or(0)
}

impl Decor {
    pub fn plan(&self) -> &'static Plan {
        if self.hall { &HALL } else { &LAIR }
    }

    /// Where it is just now.
    pub fn place(&self, what: What) -> Option<Put> {
        match what {
            What::Own(id) => self.things.iter().find(|t| t.id == id).map(|t| t.put),
            What::Of(s, n) => self.moved.iter().find(|m| m.0 == what).map(|m| m.1).or_else(|| self.first(s, n)),
        }
    }

    /// Where a piece of a station goes before anybody's moved it.
    pub fn first(&self, s: Spot, n: u8) -> Option<Put> {
        let p = parts(s).get(n as usize)?;
        let (at, yaw) = if self.hall { stand_in_hall(s) } else { stand(s) };
        let from = Put { y: 0, ..Put::new(at, yaw) };
        let to = from.to(p.off.0 as f32 * 0.01, p.off.1 as f32 * 0.01);
        Some(Put { turn: (from.turn as i8 + p.off.2).rem_euclid(TURNS as i8) as u8, ..Put::new(Vec3::new(to.x, 0.0, to.y), 0.0) })
    }

    pub fn goes(&self, what: What) -> Option<Goes> {
        match what {
            What::Own(id) => self.things.iter().find(|t| t.id == id).map(|t| t.what.is().goes),
            What::Of(s, n) => parts(s).get(n as usize).map(|p| p.goes),
        }
    }

    pub fn takes(&self, what: What, got: &Got) -> Vec<B> {
        match what {
            What::Own(id) => self.things.iter().find(|t| t.id == id).map(|t| t.what.is().takes()).unwrap_or_default(),
            What::Of(s, n) => takes(s, n, got.level(s)),
        }
    }

    pub fn name(&self, what: What) -> &'static str {
        match what {
            What::Own(id) => self.things.iter().find(|t| t.id == id).map_or("", |t| t.what.is().name),
            What::Of(Spot::Rest, 0) => "Bed or sofa",
            What::Of(s, n) => parts(s).get(n as usize).map_or("", |p| p.name),
        }
    }

    /// Everything that's standing, hanging or lying in it.
    pub fn all(&self, got: &Got) -> Vec<What> {
        let of = Spot::ALL.into_iter().flat_map(|s| (0..parts(s).len() as u8).filter(move |n| got.has(s, *n)).map(move |n| What::Of(s, n)));
        of.chain(self.things.iter().map(|t| What::Own(t.id))).collect()
    }

    /// Whether something that size can go there, with everything else where it is.
    pub fn fits(&self, got: &Got, goes: Goes, takes: &[B], at: Put, but: Option<What>) -> Result<(), String> {
        let no = |s: &str| Err(s.to_string());
        if at.turn >= TURNS || at.x.unsigned_abs() > 2000 || at.z.unsigned_abs() > 2000 {
            return no("There's nowhere there.");
        }
        if goes != Goes::Hung && at.y != 0 {
            return no("It won't stay up there.");
        }
        let plan = self.plan();
        let beyond = got.level(Spot::Wall) >= 6;
        let all: Vec<_> = takes.iter().map(|b| (corners(at, b), high(at, b))).collect();
        let room = plan.floors.iter().position(|f| all.iter().all(|(c, _)| c.iter().all(|p| p.x > f.0 - 0.02 && p.x < f.1 + 0.02 && p.y > f.2 - 0.02 && p.y < f.3 + 0.02)));
        let Some(room) = room.filter(|r| *r != 2 || beyond) else { return no("There isn't room for it there.") };
        if matches!(goes, Goes::Back | Goes::Hung) && against(at, plan) != Some(room) {
            return no("It wants its back to a wall.");
        }
        if all.iter().any(|(_, (lo, hi))| *lo < 0 || *hi > (plan.high * 100.0) as i16) {
            return no("It won't go up there.");
        }
        if goes == Goes::Flat {
            return Ok(());
        }
        let over = |a: (i16, i16), b: (i16, i16)| a.0 < b.1 && b.0 < a.1;
        // (A picture's so thin that it'd be in nobody's way, flat against somebody's door.)
        let thick = |b: &B| B(b.0, b.1, b.2, b.3, b.4, b.5.max(b.4 + 8));
        let thin = all;
        let all: Vec<_> = takes.iter().map(|b| (corners(at, &thick(b)), high(at, b))).collect();
        for c in plan.clear {
            let q = [Vec2::new(c.0, c.4), Vec2::new(c.1, c.4), Vec2::new(c.1, c.5), Vec2::new(c.0, c.5)];
            // (The duct isn't there until it's been put in.)
            if c.6.starts_with("The duct") && got.level(Spot::Vents) < 2 {
                continue;
            }
            if all.iter().any(|(p, y)| over(*y, (c.2, c.3)) && meet(p, &q)) {
                return no(c.6);
            }
        }
        for w in self.all(got) {
            if Some(w) == but || self.goes(w) == Some(Goes::Flat) {
                continue;
            }
            let Some(p) = self.place(w) else { continue };
            // (Nor over another picture. Something can stand right up against one.)
            let both = goes == Goes::Hung && self.goes(w) == Some(Goes::Hung);
            let (all, like) = if both { (&all, true) } else { (&thin, false) };
            if self.takes(w, got).iter().any(|b| all.iter().any(|(c, y)| over(*y, high(p, b)) && meet(c, &corners(p, &if like { thick(b) } else { *b })))) {
                return Err(format!("The {} is in the way.", self.name(w).to_lowercase()));
            }
        }
        Ok(())
    }

    /// Whether a station has room to get any bigger, with things where you've put them.
    pub fn room_to_grow(&self, now: &Got, then: &Got) -> Result<(), String> {
        for w in self.all(then) {
            let (Some(p), Some(goes)) = (self.place(w), self.goes(w)) else { continue };
            let new = matches!(w, What::Of(s, n) if !now.has(s, n));
            let takes = self.takes(w, then);
            if !new && takes == self.takes(w, now) {
                continue;
            }
            if let Err(why) = self.fits(then, goes, &takes, p, Some(w)) {
                return Err(format!("There's no room for the {}. {why}", self.name(w).to_lowercase()));
            }
        }
        Ok(())
    }

    pub fn has(&self, side: Side, nth: u8) -> bool {
        looks(side).get(nth as usize).is_some_and(|l| l.needs.is_empty()) || self.bought.contains(&(side, nth))
    }

    pub fn put_away(&self, what: Own) -> u16 {
        self.away.iter().find(|a| a.0 == what).map_or(0, |a| a.1)
    }

    /// What it would cost you.
    pub fn costs(&self, c: Change) -> Needs {
        match c {
            Change::Paint { side, nth, .. } if !self.has(side, nth) => looks(side).get(nth as usize).map_or(&[], |l| l.needs),
            Change::New { what, .. } if self.put_away(what) == 0 => what.is().needs,
            _ => &[],
        }
    }

    /// Whether you can have that done. `level` is how much you've learned from raids.
    pub fn may(&self, c: Change, got: &Got, level: u8, inv: &Inventory, stash: &Grid) -> Result<(), String> {
        let no = |s: &str| Err(s.to_string());
        let gone = || "That isn't there any more.".to_string();
        let mine = |id: u16| self.things.iter().find(|t| t.id == id).ok_or_else(gone);
        let learned = |l: u8| if level >= l { Ok(()) } else { Err(format!("You need to be level {l}.")) };
        match c {
            Change::Paint { room, side, nth } => {
                let l = looks(side).get(nth as usize).filter(|_| (room as usize) < self.plan().floors.len()).ok_or_else(gone)?;
                if room == 2 && got.level(Spot::Wall) < 6 {
                    return no("You haven't got through to it yet.");
                }
                if !self.has(side, nth) {
                    learned(l.level)?;
                }
            }
            Change::Move { what, put } => {
                if let What::Of(s, n) = what
                    && !got.has(s, n)
                    && !(n == 0 && !parts(s).is_empty())
                {
                    return Err(gone());
                }
                let goes = self.goes(what).ok_or_else(gone)?;
                let to = match put {
                    Some(p) => p,
                    None => match what {
                        What::Of(s, n) => self.first(s, n).ok_or_else(gone)?,
                        What::Own(_) => return Err(gone()),
                    },
                };
                self.fits(got, goes, &self.takes(what, got), to, Some(what))?;
            }
            Change::New { what, look, put } => {
                let f = what.is();
                if look >= f.looks {
                    return Err(gone());
                }
                if self.put_away(what) == 0 {
                    learned(f.level)?;
                }
                if self.things.len() >= MOST {
                    return no("There's enough in here already.");
                }
                self.fits(got, f.goes, f.takes, put, None)?;
            }
            Change::Look { id, look } => {
                if look >= mine(id)?.what.is().looks {
                    return Err(gone());
                }
            }
            Change::Away(id) => {
                if !mine(id)?.on.is_empty() {
                    return no("Take what's on it down first.");
                }
            }
            Change::Show { id, slot, uid } => {
                let t = mine(id)?;
                let (of, n) = t.what.is().shows.ok_or("Nothing goes on that.")?;
                if slot >= n || t.on.iter().any(|o| o.0 == slot) {
                    return no("There's something there already.");
                }
                let i = stash.items.iter().find(|p| p.item.uid == uid).ok_or("That isn't in your stash.")?;
                if !of.takes(&i.item) {
                    return no("That doesn't go on there.");
                }
                // (One vest, one pack and one helmet.)
                if of == Shows::Worn && t.on.iter().any(|o| worn(o.1.id) == worn(i.item.id)) {
                    return no("It's got one of those on.");
                }
            }
            Change::Take { id, slot } => {
                if !mine(id)?.on.iter().any(|o| o.0 == slot) {
                    return Err(gone());
                }
            }
            Change::Tidy => {
                let as_it_was = Decor { moved: Vec::new(), ..self.clone() };
                for w in as_it_was.all(got).into_iter().filter(|w| matches!(w, What::Of(..))) {
                    let (Some(p), Some(goes)) = (as_it_was.place(w), as_it_was.goes(w)) else { continue };
                    as_it_was.fits(got, goes, &as_it_was.takes(w, got), p, Some(w))?;
                }
            }
        }
        if self.costs(c).iter().any(|(id, n)| have(*id, inv, stash) < *n as u32) {
            return no("You haven't got everything that takes.");
        }
        Ok(())
    }

    /// Do it. What it costs, and what's moved to or from the stash (`with`, for `Show`), is seen to by
    /// whoever asks: this gives back what's come down.
    pub fn change(&mut self, c: Change, with: Option<Item>) -> Option<Item> {
        match c {
            Change::Paint { room, side, nth } => {
                if !self.has(side, nth) {
                    self.bought.push((side, nth));
                }
                if let Some(s) = self.style.get_mut(room as usize) {
                    s[side as usize] = nth;
                }
            }
            Change::Move { what, put } => match what {
                What::Own(id) => {
                    if let (Some(t), Some(p)) = (self.things.iter_mut().find(|t| t.id == id), put) {
                        t.put = p;
                    }
                }
                What::Of(s, n) => {
                    self.moved.retain(|m| m.0 != what);
                    let first = self.first(s, n);
                    self.moved.extend(put.filter(|p| first != Some(*p)).map(|p| (what, p)));
                }
            },
            Change::New { what, look, put } => {
                if let Some(a) = self.away.iter_mut().find(|a| a.0 == what) {
                    a.1 -= 1;
                }
                self.away.retain(|a| a.1 > 0);
                while self.things.iter().any(|t| t.id == self.next) {
                    self.next = self.next.wrapping_add(1);
                }
                self.things.push(Thing { id: self.next, what, look, put, on: Vec::new() });
                self.next = self.next.wrapping_add(1);
            }
            Change::Look { id, look } => {
                if let Some(t) = self.things.iter_mut().find(|t| t.id == id) {
                    t.look = look;
                }
            }
            Change::Away(id) => {
                if let Some(i) = self.things.iter().position(|t| t.id == id) {
                    let t = self.things.remove(i);
                    match self.away.iter_mut().find(|a| a.0 == t.what) {
                        Some(a) => a.1 += 1,
                        None => self.away.push((t.what, 1)),
                    }
                }
            }
            Change::Show { id, slot, .. } => {
                if let (Some(t), Some(i)) = (self.things.iter_mut().find(|t| t.id == id), with) {
                    t.on.push((slot, i));
                }
            }
            Change::Take { id, slot } => {
                let t = self.things.iter_mut().find(|t| t.id == id)?;
                let i = t.on.iter().position(|o| o.0 == slot)?;
                return Some(t.on.remove(i).1);
            }
            Change::Tidy => self.moved.clear(),
        }
        None
    }
}

/// Where on you something's worn, as far as a dummy goes.
pub fn worn(id: ItemId) -> u8 {
    match id.def().cat {
        Category::Backpack => 1,
        Category::Helmet => 2,
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::{Rng, SeedableRng, rngs::StdRng};

    fn at(level: u8) -> Got {
        Got { up: std::array::from_fn(|i| level.min(Spot::ALL[i].steps().len() as u8)), cards: level * 16, hall: false }
    }

    /// As it comes, there's room for all of it, however far it's got.
    #[test]
    fn it_all_fits_to_begin_with() {
        let d = Decor::default();
        let mut bad = Vec::new();
        for level in [1, 2, 3, 4, 6] {
            let got = at(level);
            for w in d.all(&got) {
                if let Err(e) = d.fits(&got, d.goes(w).unwrap(), &d.takes(w, &got), d.place(w).unwrap(), Some(w)) {
                    bad.push(format!("{level} {w:?} {} {:?}: {e}", d.name(w), d.place(w).unwrap()));
                }
            }
        }
        assert!(bad.is_empty(), "{bad:#?}");
    }

    #[test]
    fn every_furnishing_can_go_somewhere() {
        let d = Decor::default();
        let got = Got { up: [0; N], cards: 0, hall: false };
        let mut dice = StdRng::seed_from_u64(4);
        for (i, f) in FURNISHINGS.iter().enumerate() {
            assert_eq!(f.id as usize, i);
            assert!(f.looks > 0 && f.level <= 20 && !f.needs.is_empty(), "{}", f.name);
            let ok = (0..4000).any(|_| {
                let p = Vec3::new(dice.random_range(-W..W), 0.0, dice.random_range(-D..D));
                let p = if matches!(f.goes, Goes::Back | Goes::Hung) { to_wall(p, &LAIR).unwrap() } else { Put::new(p, 0.0) };
                d.fits(&got, f.goes, f.takes, p, None).is_ok()
            });
            assert!(ok, "{} won't go anywhere", f.name);
        }
    }

    /// Whatever anybody asks for, nothing's ever left in a doorway, in a wall or in something else.
    #[test]
    fn nothing_ends_up_in_anything_else() {
        let mut dice = StdRng::seed_from_u64(9);
        let (inv, mut stash) = (Inventory::starter(), Grid::new(10, 60));
        for n in FURNISHINGS.iter().flat_map(|f| f.needs).chain(Side::ALL.iter().flat_map(|s| looks(s.0)).flat_map(|l| l.needs)) {
            if stash.count(n.0) < 60_000 {
                stash.items.push(crate::items::Placed { item: Item { count: 60_000, ..Item::new(n.0, 1) }, x: 0, y: 0 });
            }
        }
        for level in [1, 3, 6] {
            let got = at(level);
            let mut d = Decor::default();
            let mut done = 0;
            for _ in 0..6000 {
                let p = Vec3::new(dice.random_range(-W..W), 0.0, dice.random_range(BACK..D));
                let put = |goes, dice: &mut StdRng| if matches!(goes, Goes::Back | Goes::Hung) { to_wall(p, &LAIR).unwrap_or_default() } else { Put { turn: dice.random_range(0..TURNS), ..Put::new(p, 0.0) } };
                let c = match dice.random_range(0..18) {
                    0..12 => {
                        let f = &FURNISHINGS[dice.random_range(0..FURNISHINGS.len())];
                        Change::New { what: f.id, look: dice.random_range(0..f.looks), put: put(f.goes, &mut dice) }
                    }
                    12..17 => {
                        let all = d.all(&got);
                        let w = all[dice.random_range(0..all.len())];
                        Change::Move { what: w, put: Some(put(d.goes(w).unwrap(), &mut dice)) }
                    }
                    _ => match d.things.first() {
                        Some(t) => Change::Away(t.id),
                        None => continue,
                    },
                };
                if d.may(c, &got, 40, &inv, &stash).is_ok() {
                    d.change(c, None);
                    done += 1;
                }
            }
            assert!(done > 40 && d.things.len() > 15, "{done}");
            for w in d.all(&got) {
                assert_eq!(d.fits(&got, d.goes(w).unwrap(), &d.takes(w, &got), d.place(w).unwrap(), Some(w)), Ok(()), "{}", d.name(w));
            }
            // And it's the same when it's been written down and read back.
            let back: Decor = serde_json::from_str(&serde_json::to_string(&d).unwrap()).unwrap();
            assert_eq!(back, d);
        }
    }

    #[test]
    fn a_wall_is_the_nearest_one() {
        assert_eq!(to_wall(Vec3::new(-6.0, 0.0, -4.0), &LAIR), Some(Put { x: -600, z: -500, y: 0, turn: 0 }));
        assert_eq!(to_wall(Vec3::new(10.0, 0.0, -1.0), &LAIR), Some(Put { x: 1050, z: -100, y: 0, turn: 18 }));
        // (Nowhere at all is nowhere.)
        assert_eq!(to_wall(Vec3::new(0.0, 0.0, -8.0), &LAIR), None);
    }

    #[test]
    fn what_you_have_paid_for_is_yours() {
        let (inv, mut stash) = (Inventory::starter(), Grid::new(10, 10));
        let got = at(1);
        let mut d = Decor::default();
        let c = Change::Paint { room: 0, side: Side::Walls, nth: 1 };
        assert!(d.may(c, &got, 1, &inv, &stash).is_err());
        stash.insert(Item::new(PaintTin, 1));
        stash.insert(Item::new(PaintTin, 1));
        assert_eq!(d.may(c, &got, 1, &inv, &stash), Ok(()));
        assert_eq!(d.costs(c).len(), 1);
        d.change(c, None);
        assert!(d.costs(Change::Paint { room: 1, side: Side::Walls, nth: 1 }).is_empty());
        // Taken down, it's still yours.
        let p = Put { x: -200, z: 0, y: 0, turn: 3 };
        let new = Change::New { what: Own::Chair, look: 0, put: p };
        d.change(new, None);
        let id = d.things[0].id;
        assert!(!d.costs(new).is_empty());
        d.change(Change::Away(id), None);
        assert!(d.costs(new).is_empty() && d.things.is_empty());
    }
}
