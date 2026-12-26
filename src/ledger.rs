//! What the save keeps for everything added since demo build 33, all in one place, so that a new
//! thing to remember is a line here and nothing in `save.rs`.

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Resource, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Ledger {
    /// Cars you've had metal out of: how much is left in each, and the day (salvage.rs).
    pub stripped: Vec<(crate::mason::Stocked, f32, f32)>,
    /// What today's jobs were drawn from (jobs.rs).
    pub jobs: Vec<crate::jobs::Drawn>,
    /// City chiefs you've killed, and when somebody else has the name (chiefs.rs).
    pub chiefs: Vec<(u8, f32)>,
    /// Where your tripwires are, end to end (trips.rs).
    pub trips: Vec<(Vec3, Vec3)>,
    /// What people have brought back that hasn't been put away yet (forays.rs).
    pub hauls: Vec<(crate::items::ItemId, u16)>,
    /// What you've got up on the notice boards, what's waiting for you from those that sold, and
    /// which of today's you've had (board.rs).
    pub pinned: Vec<crate::board::Pinned>,
    pub owed: u32,
    pub had: Vec<(u32, u8)>,
    /// It's just come out of a save, so whatever's standing has to be looked at again.
    #[serde(skip)]
    pub again: bool,
}

pub struct LedgerPlugin;

impl Plugin for LedgerPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Ledger>().add_systems(Last, read);
    }
}

fn read(mut l: ResMut<Ledger>) {
    if l.again {
        l.bypass_change_detection().again = false;
    }
}
