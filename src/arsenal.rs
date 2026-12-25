//! The downloaded guns (free Sketchfab models, credited in assets/textures/CREDITS.md and the
//! F1 help), each normalised by `tools/build_gun.py` into "grip space": metres, +Y up, muzzle
//! along -Z, origin at the top of the pistol grip where the web of the shooting hand sits.
//!
//! Every rifle is placed so its grip lands where the AKM kit's grip is, and pistols where the
//! service pistol's is. tools/pose_hands.py fits a pair of hands to each from there.

use crate::weapons::HandKind;
use bevy::prelude::*;

pub struct GunModel {
    pub kind: HandKind,
    pub path: &'static str,
    /// Height of the sight line (rear sight notch, or the reflex sight's centre) above the grip.
    pub sight: f32,
    /// The muzzle, in grip space.
    pub muzzle: Vec3,
    /// How much lighter to make its finish: some of the textures are nearly black, and a black gun
    /// under a grey sky is only an outline.
    pub lift: f32,
}

pub const MODELS: &[GunModel] = &[
    // FJH, "AK-74M Assault Rifle" (CC-BY-4.0).
    GunModel { kind: HandKind::Ak74m, path: "guns/ak74m.glb", sight: 0.081, muzzle: Vec3::new(0.0, 0.035, -0.6525), lift: 1.9 },
    // SpatialNeglect, "AKS-74U" (CC-BY-4.0): the sight line runs through the OKP-7's reticle.
    GunModel { kind: HandKind::Aks74u, path: "guns/aks74u.glb", sight: 0.095, muzzle: Vec3::new(0.0, 0.0303, -0.486), lift: 1.4 },
    // VITALIY MARUSEV, "Shotgun MR-133" (CC-BY-4.0): along the vent rib to the bead.
    GunModel { kind: HandKind::Mr133, path: "guns/mr133.glb", sight: 0.05, muzzle: Vec3::new(0.0, 0.0332, -0.84), lift: 1.3 },
    // Artem Goyko, "VSS Vintorez" (CC-BY-4.0).
    GunModel { kind: HandKind::Vss, path: "guns/vss.glb", sight: 0.051, muzzle: Vec3::new(0.0, 0.0186, -0.582), lift: 1.35 },
    // Aperture Aerospace, "L1A1 SLR" (CC-BY-4.0), put together by tools/build_slr.py: through the
    // ring to the tip of the front post.
    GunModel { kind: HandKind::Slr, path: "guns/slr.glb", sight: 0.0815, muzzle: Vec3::new(0.0, 0.030, -0.829), lift: 1.5 },
    // FractalStructure, "Makarov pistol" (CC-BY-4.0).
    GunModel { kind: HandKind::Makarov, path: "guns/makarov.glb", sight: 0.0315, muzzle: Vec3::new(0.0, 0.0165, -0.1235), lift: 1.3 },
    // Out of the pieces of the AK-74M and the Makarov above, by tools/build_family.py.
    GunModel { kind: HandKind::Rpk74, path: "guns/rpk74.glb", sight: 0.081, muzzle: Vec3::new(0.0, 0.035, -0.8175), lift: 1.9 },
    GunModel { kind: HandKind::Saiga12, path: "guns/saiga12.glb", sight: 0.081, muzzle: Vec3::new(0.0, 0.035, -0.633), lift: 1.8 },
    GunModel { kind: HandKind::Vityaz, path: "guns/vityaz.glb", sight: 0.081, muzzle: Vec3::new(0.0, 0.035, -0.497), lift: 1.9 },
    GunModel { kind: HandKind::Stechkin, path: "guns/stechkin.glb", sight: 0.0315, muzzle: Vec3::new(0.0, 0.0165, -0.1535), lift: 1.3 },
    // Made here from their measurements, by tools/build_west.py.
    GunModel { kind: HandKind::M4, path: "guns/m4.glb", sight: 0.103, muzzle: Vec3::new(0.0, 0.037, -0.5745), lift: 1.5 },
    GunModel { kind: HandKind::L85, path: "guns/l85.glb", sight: 0.110, muzzle: Vec3::new(0.0, 0.042, -0.440), lift: 1.5 },
    GunModel { kind: HandKind::No4, path: "guns/no4.glb", sight: 0.080, muzzle: Vec3::new(0.0, 0.044, -0.712), lift: 1.5 },
    GunModel { kind: HandKind::Mp5, path: "guns/mp5.glb", sight: 0.078, muzzle: Vec3::new(0.0, 0.030, -0.356), lift: 1.5 },
    GunModel { kind: HandKind::Sterling, path: "guns/sterling.glb", sight: 0.0715, muzzle: Vec3::new(0.0, 0.031, -0.3365), lift: 1.5 },
    GunModel { kind: HandKind::M1911, path: "guns/m1911.glb", sight: 0.0415, muzzle: Vec3::new(0.0, 0.024, -0.1745), lift: 1.4 },
];

/// Where the AKM kit's grip sits in the rifle view model (kit space, pushed back by
/// `AK_NOTCH_Z` like the kit itself).
pub const RIFLE_GRIP: Vec3 = Vec3::new(0.0, -0.064, 0.121 + crate::guns::AK_NOTCH_Z);
/// Where the service pistol's grip sits in the pistol view model.
pub const PISTOL_GRIP: Vec3 = Vec3::new(0.0, -0.0325, -0.132);
/// Eye to grip when aiming: the AKM's cheek weld, and the service pistol at arm's length.
const RIFLE_EYE_TO_GRIP: f32 = 0.339;
const PISTOL_EYE_TO_GRIP: f32 = 0.412;

pub fn model(kind: HandKind) -> Option<&'static GunModel> {
    MODELS.iter().find(|m| m.kind == kind)
}

impl GunModel {
    pub fn item(&self) -> crate::items::ItemId {
        crate::items::GUNS.into_iter().find(|g| HandKind::from_item(*g) == self.kind).unwrap_or(crate::items::ItemId::Rifle)
    }

    /// Where the gun's grip point goes in its view model.
    pub fn grip(&self) -> Vec3 {
        if self.kind.is_handgun() { PISTOL_GRIP } else { RIFLE_GRIP }
    }

    /// The view model's pose when aiming: the sight line on the eye, the grip at the cheek-weld
    /// distance.
    pub fn ads_pose(&self) -> Transform {
        let grip = self.grip();
        let reach = match self.kind {
            k if k.is_handgun() => PISTOL_EYE_TO_GRIP,
            // Its sight is a ring at the back of the receiver, to look through, not over.
            HandKind::Slr | HandKind::M4 | HandKind::L85 | HandKind::No4 | HandKind::Mp5 | HandKind::Sterling => 0.225,
            _ => RIFLE_EYE_TO_GRIP,
        };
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
        let akm = GunModel { kind: HandKind::Rifle, path: "", sight: 0.064, muzzle: Vec3::ZERO, lift: 1.0 };
        let tuned = Vec3::new(0.0, 0.0, -0.46 - crate::guns::AK_NOTCH_Z);
        assert!(akm.ads_pose().translation.distance(tuned) < 0.002);
    }
}
