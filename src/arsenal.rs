//! The downloaded guns (free Sketchfab models, credited in assets/textures/CREDITS.md and the
//! F1 help), each normalised by `tools/build_gun.py` into "grip space": metres, +Y up, muzzle
//! along -Z, origin at the top of the pistol grip where the web of the shooting hand sits.
//!
//! Every rifle is placed so its grip lands where the AKM kit's grip is, so the rifle arms posed
//! on the AKM (tools/pose_arms.py) close on each rifle's grip; pistols likewise take the
//! service pistol's place in the pistol arms.

use crate::weapons::HandKind;
use bevy::prelude::*;

pub struct GunModel {
    pub kind: HandKind,
    pub path: &'static str,
    /// Height of the sight line (rear sight notch, or the reflex sight's centre) above the grip.
    pub sight: f32,
    /// The muzzle, in grip space.
    pub muzzle: Vec3,
}

pub const MODELS: &[GunModel] = &[
    // FJH, "AK-74M Assault Rifle" (CC-BY-4.0).
    GunModel { kind: HandKind::Ak74m, path: "guns/ak74m.glb", sight: 0.081, muzzle: Vec3::new(0.0, 0.035, -0.6525) },
    // SpatialNeglect, "AKS-74U" (CC-BY-4.0): the sight line runs through the OKP-7's reticle.
    GunModel { kind: HandKind::Aks74u, path: "guns/aks74u.glb", sight: 0.095, muzzle: Vec3::new(0.0, 0.034, -0.486) },
    // VITALIY MARUSEV, "Shotgun MR-133" (CC-BY-4.0): along the vent rib to the bead.
    GunModel { kind: HandKind::Mr133, path: "guns/mr133.glb", sight: 0.05, muzzle: Vec3::new(0.0, 0.038, -0.84) },
    // Artem Goyko, "VSS Vintorez" (CC-BY-4.0).
    GunModel { kind: HandKind::Vss, path: "guns/vss.glb", sight: 0.051, muzzle: Vec3::new(0.0, 0.025, -0.582) },
    // FractalStructure, "Makarov pistol" (CC-BY-4.0).
    GunModel { kind: HandKind::Makarov, path: "guns/makarov.glb", sight: 0.0315, muzzle: Vec3::new(0.0, 0.013, -0.1235) },
];

/// Where the AKM kit's grip sits in the rifle view model (kit space, pushed back by
/// `AK_NOTCH_Z` like the kit itself).
pub const RIFLE_GRIP: Vec3 = Vec3::new(0.0, -0.064, 0.121 + crate::guns::AK_NOTCH_Z);
/// Where the service pistol's grip sits in the pistol view model.
pub const PISTOL_GRIP: Vec3 = Vec3::new(0.0, -0.0325, -0.132);
/// Eye to grip when aiming: the AKM's cheek weld, and the service pistol at arm's length.
const RIFLE_EYE_TO_GRIP: f32 = 0.339;
const PISTOL_EYE_TO_GRIP: f32 = 0.252;

pub fn model(kind: HandKind) -> Option<&'static GunModel> {
    MODELS.iter().find(|m| m.kind == kind)
}

impl GunModel {
    /// Where the gun's grip point goes in its view model.
    pub fn grip(&self) -> Vec3 {
        if self.kind.is_handgun() { PISTOL_GRIP } else { RIFLE_GRIP }
    }

    /// The view model's pose when aiming: the sight line on the eye, the grip at the cheek-weld
    /// distance.
    pub fn ads_pose(&self) -> Transform {
        let grip = self.grip();
        let reach = if self.kind.is_handgun() { PISTOL_EYE_TO_GRIP } else { RIFLE_EYE_TO_GRIP };
        Transform::from_xyz(0.0, -(grip.y + self.sight), -reach - grip.z)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aiming_puts_the_sight_line_on_the_eye() {
        for m in MODELS {
            let ads = m.ads_pose();
            let sight = ads.translation + m.grip() + Vec3::Y * m.sight;
            assert!(sight.y.abs() < 1e-5, "{:?}", m.kind);
            assert!(sight.z < -0.1, "{:?}: the sight is in front of the eye", m.kind);
        }
        // The AKM kit (sight line 6.4 cm above its grip) comes out at its hand-tuned pose.
        let akm = GunModel { kind: HandKind::Rifle, path: "", sight: 0.064, muzzle: Vec3::ZERO };
        let tuned = Vec3::new(0.0, 0.0, -0.46 - crate::guns::AK_NOTCH_Z);
        assert!(akm.ads_pose().translation.distance(tuned) < 0.002);
    }
}
