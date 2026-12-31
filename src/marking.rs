//! What's stamped into a gun: what it is and what it fires, and under that its own number, no two
//! alike. The letters are cut from one picture (`tools/gun_letters.py`) and laid on the flattest
//! piece of the receiver's left side, which `tools/gun_marks.py` found.

use crate::{
    guns::{GunKit, PlayerGun},
    items::{Inventory, ItemId},
};
use bevy::{asset::RenderAssetUsages, light::{NotShadowCaster, NotShadowReceiver}, mesh::{Indices, PrimitiveTopology}, prelude::*};

/// How they number them where it was made.
#[derive(Clone, Copy)]
enum Way {
    /// Two letters and four figures, struck one at a time by hand.
    East,
    /// The word, then a long number.
    West,
    /// Just a long number, U.S. Army fashion.
    States,
    /// Up to four figures and a small letter, begun again every month.
    Old,
}

struct Spot {
    gun: ItemId,
    says: &'static str,
    way: Way,
    /// Its model (for the tool).
    #[allow(dead_code)]
    file: &'static str,
    /// The middle of the flat, in the gun's own space, which way it faces, and how wide and high it is.
    at: Vec3,
    out: Vec3,
    size: Vec2,
}

const fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

const SPOTS: &[Spot] = &[
    Spot { gun: ItemId::Ak74m, says: "~ 5.45x39", way: Way::East, file: "ak74m", at: v(-0.01742, 0.0322, -0.0907), out: v(-1.000, -0.007, -0.000), size: Vec2::new(0.062, 0.0080) },
    Spot { gun: ItemId::Rpk74, says: "~ 5.45x39", way: Way::East, file: "rpk74", at: v(-0.01742, 0.0322, -0.0907), out: v(-1.000, -0.007, -0.000), size: Vec2::new(0.062, 0.0080) },
    Spot { gun: ItemId::Saiga12, says: "~ 12x70  SAIGA-12", way: Way::East, file: "saiga12", at: v(-0.01734, 0.0192, -0.0892), out: v(-1.000, 0.000, 0.000), size: Vec2::new(0.062, 0.0135) },
    Spot { gun: ItemId::Vityaz, says: "~ 9x19 PP-19-01", way: Way::East, file: "vityaz", at: v(-0.01742, 0.0322, -0.0907), out: v(-1.000, -0.007, -0.000), size: Vec2::new(0.062, 0.0080) },
    Spot { gun: ItemId::Aks74u, says: "~ 5.45x39", way: Way::East, file: "aks74u", at: v(-0.01300, 0.0212, -0.1182), out: v(-1.000, 0.000, 0.000), size: Vec2::new(0.062, 0.0135) },
    Spot { gun: ItemId::Mr133, says: "MR-133  12x76", way: Way::East, file: "mr133", at: v(-0.01753, 0.0112, -0.0793), out: v(-1.000, -0.000, 0.000), size: Vec2::new(0.062, 0.0135) },
    Spot { gun: ItemId::Vss, says: "9x39  VSS", way: Way::East, file: "vss", at: v(-0.01200, -0.0072, -0.1273), out: v(-1.000, -0.000, -0.000), size: Vec2::new(0.04, 0.0135) },
    Spot { gun: ItemId::Slr, says: "RIFLE 7.62 MM L1A1", way: Way::West, file: "slr", at: v(-0.01510, 0.0323, -0.0403), out: v(-1.000, 0.000, -0.000), size: Vec2::new(0.05, 0.0135) },
    Spot { gun: ItemId::L85, says: "RIFLE 5.56 MM L85A1", way: Way::West, file: "l85", at: v(-0.01720, 0.0312, 0.0912), out: v(-1.000, 0.000, 0.000), size: Vec2::new(0.062, 0.0135) },
    Spot { gun: ItemId::Makarov, says: "9x18  PM", way: Way::East, file: "makarov", at: v(-0.01147, -0.0025, 0.0023), out: v(-1.000, -0.000, -0.000), size: Vec2::new(0.04, 0.0065) },
    Spot { gun: ItemId::Stechkin, says: "9x18  APS", way: Way::East, file: "stechkin", at: v(-0.01147, -0.0025, 0.0023), out: v(-1.000, -0.000, -0.000), size: Vec2::new(0.04, 0.0065) },
    Spot { gun: ItemId::Rifle, says: "~ 7.62x39", way: Way::East, file: "ak_kit", at: v(-0.01715, -0.0382, -0.0113), out: v(-1.000, 0.000, -0.000), size: Vec2::new(0.05, 0.0135) },
    Spot { gun: ItemId::M4, says: "CARBINE CAL 5.56 MM M4A1", way: Way::West, file: "m4", at: v(-0.01360, -0.0008, -0.1147), out: v(-1.000, -0.000, -0.000), size: Vec2::new(0.062, 0.0135) },
    Spot { gun: ItemId::Mp5, says: "KAL. 9 MM x 19", way: Way::Old, file: "mp5", at: v(-0.01781, 0.0772, -0.0993), out: v(-1.000, -0.000, 0.000), size: Vec2::new(0.062, 0.0105) },
    Spot { gun: ItemId::Sterling, says: "GUN SUB-MACHINE 9 MM L34A1", way: Way::West, file: "sterling", at: v(-0.00363, 0.0182, -0.0373), out: v(-1.000, -0.001, 0.000), size: Vec2::new(0.062, 0.0105) },
    Spot { gun: ItemId::No4, says: "No 4 MK 1  .303", way: Way::West, file: "no4", at: v(-0.01225, 0.0489, -0.1150), out: v(-1.000, 0.000, 0.000), size: Vec2::new(0.062, 0.0050) },
    Spot { gun: ItemId::M1911, says: "U.S. PROPERTY  M1911A1", way: Way::States, file: "m1911", at: v(-0.00799, 0.0055, -0.0847), out: v(-1.000, 0.024, -0.001), size: Vec2::new(0.062, 0.0065) },
    Spot { gun: ItemId::Tt33, says: "~ 1943", way: Way::East, file: "tt33", at: v(-0.00877, 0.0035, -0.0718), out: v(-1.000, -0.001, -0.000), size: Vec2::new(0.05, 0.0065) },
    Spot { gun: ItemId::M9, says: "9 MM  M9", way: Way::States, file: "m9", at: v(-0.00671, 0.0338, -0.0643), out: v(-0.922, 0.388, -0.000), size: Vec2::new(0.05, 0.005) },
    Spot { gun: ItemId::Deagle, says: ".44 MAGNUM", way: Way::West, file: "deagle", at: v(-0.01250, 0.0025, -0.0513), out: v(-1.000, 0.007, -0.011), size: Vec2::new(0.032, 0.0065) },
    Spot { gun: ItemId::Skorpion, says: "VZ. 61  CAL 7.65", way: Way::Old, file: "skorpion", at: v(-0.01840, 0.0382, -0.0427), out: v(-1.000, -0.000, 0.000), size: Vec2::new(0.062, 0.0135) },
    Spot { gun: ItemId::Mp40, says: "MP 40", way: Way::Old, file: "mp40", at: v(-0.02209, 0.0448, -0.0993), out: v(-1.000, -0.001, -0.000), size: Vec2::new(0.062, 0.0135) },
    Spot { gun: ItemId::Ppsh, says: "_ 1943", way: Way::East, file: "ppsh", at: v(-0.02050, 0.0427, -0.0620), out: v(-1.000, 0.000, 0.000), size: Vec2::new(0.04, 0.0055) },
    Spot { gun: ItemId::Ump, says: "KAL. .45 ACP", way: Way::Old, file: "ump", at: v(-0.01978, 0.0628, -0.0907), out: v(-1.000, -0.000, 0.000), size: Vec2::new(0.062, 0.0135) },
    Spot { gun: ItemId::Mp7, says: "KAL. 4.6x30", way: Way::Old, file: "mp7", at: v(-0.01395, 0.0262, -0.0793), out: v(-1.000, -0.002, 0.000), size: Vec2::new(0.062, 0.0135) },
    Spot { gun: ItemId::Thompson, says: "SUBMACHINE GUN CAL .45 M1A1", way: Way::States, file: "thompson", at: v(-0.02095, 0.0457, -0.0408), out: v(-1.000, -0.005, -0.000), size: Vec2::new(0.062, 0.0135) },
    Spot { gun: ItemId::Uzi, says: "9 MM P.", way: Way::West, file: "uzi", at: v(-0.02057, 0.0163, -0.0648), out: v(-1.000, -0.000, -0.000), size: Vec2::new(0.025, 0.0135) },
    Spot { gun: ItemId::Mac10, says: "M10  CAL .45 AUTO", way: Way::West, file: "mac11", at: v(-0.01618, 0.0108, -0.0363), out: v(-1.000, -0.000, 0.000), size: Vec2::new(0.062, 0.0135) },
    Spot { gun: ItemId::M870, says: "12 GA. 2 3/4 OR 3 IN.", way: Way::West, file: "m870", at: v(-0.01528, 0.0248, -0.0333), out: v(-1.000, -0.001, 0.005), size: Vec2::new(0.062, 0.0135) },
    Spot { gun: ItemId::M1014, says: "M1014  12 GA. 3 IN.", way: Way::West, file: "m1014", at: v(-0.01399, 0.0262, -0.0903), out: v(-1.000, -0.005, 0.001), size: Vec2::new(0.062, 0.0135) },
    Spot { gun: ItemId::Coach, says: "12 GA. 2 3/4 IN.", way: Way::West, file: "coach", at: v(-0.02675, 0.0300, -0.1010), out: v(-1.000, 0.000, 0.000), size: Vec2::new(0.030, 0.0135) },
    Spot { gun: ItemId::Mosin, says: "_ 1943", way: Way::East, file: "mosin", at: v(-0.01515, 0.0492, -0.1930), out: v(-0.940, 0.330, 0.000), size: Vec2::new(0.05, 0.0060) },
    Spot { gun: ItemId::Kar98, says: "MOD. 98", way: Way::Old, file: "kar98", at: v(-0.01815, 0.0580, -0.0833), out: v(-1.000, 0.000, 0.000), size: Vec2::new(0.038, 0.0085) },
    Spot { gun: ItemId::Sv98, says: "SV-98  7.62x54R", way: Way::East, file: "sv98", at: v(-0.01176, 0.0338, -0.1092), out: v(-0.997, 0.076, -0.000), size: Vec2::new(0.062, 0.0135) },
    Spot { gun: ItemId::Sks, says: "~ 1954", way: Way::East, file: "sks", at: v(-0.01130, 0.0458, -0.1492), out: v(-1.000, 0.020, 0.000), size: Vec2::new(0.062, 0.0105) },
    Spot { gun: ItemId::Garand, says: "U.S. RIFLE CAL .30 M1", way: Way::States, file: "garand", at: v(-0.01905, 0.0540, -0.0790), out: v(-1.000, 0.000, 0.000), size: Vec2::new(0.055, 0.0085) },
    Spot { gun: ItemId::M14, says: "U.S. RIFLE 7.62 MM M14", way: Way::States, file: "m14", at: v(-0.01995, 0.0607, -0.0617), out: v(-1.000, 0.003, 0.001), size: Vec2::new(0.062, 0.0135) },
    Spot { gun: ItemId::Svd, says: "~ SVD 7.62x54R", way: Way::East, file: "svd", at: v(-0.01073, 0.0090, -0.1053), out: v(-1.000, -0.021, 0.005), size: Vec2::new(0.062, 0.0085) },
    Spot { gun: ItemId::Aug, says: "STG 77  5.56x45", way: Way::Old, file: "aug", at: v(-0.02284, 0.0442, 0.0192), out: v(-0.897, 0.441, 0.001), size: Vec2::new(0.062, 0.0105) },
    Spot { gun: ItemId::Famas, says: "FA MAS 5.56 F1", way: Way::Old, file: "famas", at: v(-0.02231, 0.0208, 0.0532), out: v(-1.000, 0.000, 0.000), size: Vec2::new(0.062, 0.0135) },
    Spot { gun: ItemId::Hk416, says: "KAL. 5.56x45  416", way: Way::Old, file: "hk416", at: v(-0.01435, 0.0203, -0.1298), out: v(-1.000, -0.000, 0.000), size: Vec2::new(0.04, 0.0135) },
    Spot { gun: ItemId::M16, says: "RIFLE CAL 5.56 MM M16A2", way: Way::States, file: "m16", at: v(-0.01423, 0.0132, -0.1427), out: v(-1.000, 0.001, 0.000), size: Vec2::new(0.04, 0.0135) },
    Spot { gun: ItemId::Ak15, says: "~ 7.62x39  AK-15", way: Way::East, file: "ak12", at: v(-0.01622, 0.0338, -0.1192), out: v(-1.000, -0.000, 0.000), size: Vec2::new(0.062, 0.0135) },
    Spot { gun: ItemId::Ak104, says: "~ 7.62x39  AK-104", way: Way::East, file: "ak105", at: v(-0.01354, 0.0287, -0.1108), out: v(-1.000, 0.000, -0.000), size: Vec2::new(0.062, 0.0135) },
    Spot { gun: ItemId::M249, says: "M249 5.56 MM", way: Way::States, file: "m249", at: v(-0.01301, 0.0607, -0.0592), out: v(-1.000, -0.000, -0.000), size: Vec2::new(0.062, 0.0135) },
    Spot { gun: ItemId::Mg3, says: "MG3  7.62x51", way: Way::Old, file: "mg3", at: v(-0.03492, 0.0798, -0.0437), out: v(-1.000, -0.000, 0.000), size: Vec2::new(0.062, 0.0135) },
    Spot { gun: ItemId::Ak74, says: "~ 5.45x39", way: Way::East, file: "ak74", at: v(-0.01742, 0.0322, -0.0907), out: v(-1.000, -0.007, -0.000), size: Vec2::new(0.062, 0.0080) },
    Spot { gun: ItemId::Ak101, says: "~ 5.56x45", way: Way::East, file: "ak101", at: v(-0.01742, 0.0322, -0.0907), out: v(-1.000, -0.007, -0.000), size: Vec2::new(0.062, 0.0080) },
    Spot { gun: ItemId::Ak103, says: "~ 7.62x39", way: Way::East, file: "ak103", at: v(-0.01742, 0.0322, -0.0907), out: v(-1.000, -0.007, -0.000), size: Vec2::new(0.062, 0.0080) },
    Spot { gun: ItemId::Ak105, says: "~ 5.45x39", way: Way::East, file: "ak105s", at: v(-0.01742, 0.0322, -0.0907), out: v(-1.000, -0.007, -0.000), size: Vec2::new(0.062, 0.0080) },
    Spot { gun: ItemId::Ak12, says: "~ 5.45x39", way: Way::East, file: "ak12b", at: v(-0.01622, 0.0338, -0.1192), out: v(-1.000, -0.000, 0.000), size: Vec2::new(0.062, 0.0135) },
    Spot { gun: ItemId::Rpk, says: "~ 7.62x39", way: Way::East, file: "rpk", at: v(-0.01742, 0.0322, -0.0907), out: v(-1.000, -0.007, -0.000), size: Vec2::new(0.062, 0.0080) },
    Spot { gun: ItemId::Saiga12k, says: "~ 12/76", way: Way::East, file: "saiga12k", at: v(-0.01742, 0.0322, -0.0907), out: v(-1.000, -0.007, -0.000), size: Vec2::new(0.062, 0.0080) },
    Spot { gun: ItemId::M4Cqb, says: "CAL 5.56 MM MK 18 MOD 1", way: Way::West, file: "m4cqb", at: v(-0.01360, -0.0008, -0.1147), out: v(-1.000, -0.000, -0.000), size: Vec2::new(0.062, 0.0135) },
    Spot { gun: ItemId::M16A2, says: "CAL 5.56 MM M16A2", way: Way::West, file: "m16a2", at: v(-0.01423, 0.0132, -0.1427), out: v(-1.000, 0.001, 0.000), size: Vec2::new(0.04, 0.0135) },
    Spot { gun: ItemId::Hk417, says: "KAL. 7.62 MM x 51", way: Way::West, file: "hk417", at: v(-0.01375, 0.0450, -0.1245), out: v(-1.000, -0.019, 0.000), size: Vec2::new(0.05, 0.0105) },
    Spot { gun: ItemId::ThompsonM1, says: "CAL .45 M1A1", way: Way::West, file: "thompson_m1", at: v(-0.02095, 0.0457, -0.0408), out: v(-1.000, -0.005, -0.000), size: Vec2::new(0.062, 0.0135) },
    Spot { gun: ItemId::M21, says: "7.62 MM M21", way: Way::West, file: "m21", at: v(-0.01995, 0.0607, -0.0617), out: v(-1.000, 0.003, 0.001), size: Vec2::new(0.062, 0.0135) },
    Spot { gun: ItemId::M45, says: "CAL .45 M45A1", way: Way::West, file: "m45", at: v(-0.00799, 0.0055, -0.0847), out: v(-1.000, 0.024, -0.001), size: Vec2::new(0.062, 0.0065) },
    Spot { gun: ItemId::Mp5Sd, says: "KAL. 9 MM x 19", way: Way::Old, file: "mp5sd", at: v(-0.01781, 0.0772, -0.0993), out: v(-1.000, -0.000, 0.000), size: Vec2::new(0.062, 0.0105) },
    Spot { gun: ItemId::Mp5k, says: "KAL. 9 MM x 19", way: Way::Old, file: "mp5k", at: v(-0.01781, 0.0772, -0.0993), out: v(-1.000, -0.000, 0.000), size: Vec2::new(0.062, 0.0105) },
    Spot { gun: ItemId::AsVal, says: "~ 9x39", way: Way::East, file: "asval", at: v(-0.01200, -0.0072, -0.1273), out: v(-1.000, -0.000, -0.000), size: Vec2::new(0.04, 0.0135) },
    Spot { gun: ItemId::Svds, says: "~ 7.62x54", way: Way::East, file: "svds", at: v(-0.01073, 0.0090, -0.1053), out: v(-1.000, -0.021, 0.005), size: Vec2::new(0.062, 0.0085) },
    Spot { gun: ItemId::SawnOff, says: "12 GA.", way: Way::West, file: "sawnoff", at: v(-0.02675, 0.0300, -0.1010), out: v(-1.000, 0.000, 0.000), size: Vec2::new(0.030, 0.0135) },
    Spot { gun: ItemId::Obrez, says: "~ 1938", way: Way::East, file: "obrez", at: v(-0.01515, 0.0492, -0.1930), out: v(-0.940, 0.330, 0.000), size: Vec2::new(0.05, 0.0060) },
    Spot { gun: ItemId::M9130, says: "~ 1932", way: Way::East, file: "m9130", at: v(-0.01515, 0.0492, -0.1930), out: v(-0.940, 0.330, 0.000), size: Vec2::new(0.05, 0.0060) },
    Spot { gun: ItemId::M590, says: "12 GA. 2 3/4 OR 3 IN.", way: Way::West, file: "m590", at: v(-0.01528, 0.0248, -0.0333), out: v(-1.000, -0.001, 0.005), size: Vec2::new(0.062, 0.0135) },
    Spot { gun: ItemId::M870Short, says: "12 GA. 2 3/4 OR 3 IN.", way: Way::West, file: "m870short", at: v(-0.01528, 0.0248, -0.0333), out: v(-1.000, -0.001, 0.005), size: Vec2::new(0.062, 0.0135) },
    Spot { gun: ItemId::Pb, says: "~ 9x18", way: Way::East, file: "pb", at: v(-0.01147, -0.0025, 0.0023), out: v(-1.000, -0.000, -0.000), size: Vec2::new(0.04, 0.0065) },
    Spot { gun: ItemId::P17, says: "9x19", way: Way::West, file: "p17", at: v(-0.01200, -0.0023, -0.0653), out: v(-1.000, 0.000, -0.000), size: Vec2::new(0.032, 0.0090) },
    Spot { gun: ItemId::Scar, says: "CAL 7.62 MM MK 17", way: Way::West, file: "scar", at: v(-0.0195, 0.0350, -0.0700), out: v(-1.000, 0.000, 0.000), size: Vec2::new(0.050, 0.0085) },
    Spot { gun: ItemId::Vector, says: "CAL .45", way: Way::West, file: "vector", at: v(-0.0180, 0.0450, -0.0500), out: v(-1.000, 0.000, 0.000), size: Vec2::new(0.050, 0.0085) },
    Spot { gun: ItemId::G36, says: "KAL. 5.56 MM x 45", way: Way::Old, file: "g36", at: v(-0.01450, 0.0225, -0.1192), out: v(-1.000, -0.000, 0.000), size: Vec2::new(0.062, 0.0100) },
    Spot { gun: ItemId::Ax, says: "7.62x51", way: Way::West, file: "ax", at: v(-0.0170, 0.0250, -0.1200), out: v(-1.000, 0.000, 0.000), size: Vec2::new(0.050, 0.0085) },
];

/// Where on its model a gun's name and number are.
pub fn spot(gun: ItemId) -> Option<Vec3> {
    SPOTS.iter().find(|s| s.gun == gun).map(|s| s.at)
}

/// The number of the gun that's item `uid`.
pub fn serial(gun: ItemId, uid: u32) -> String {
    let way = SPOTS.iter().find(|s| s.gun == gun).map_or(Way::Old, |s| s.way);
    // (Stirred so that two bought together aren't neighbours. Odd multipliers keep them all different.)
    let n = uid.wrapping_mul(2_654_435_761) ^ (gun as u32).wrapping_mul(40_503);
    match way {
        // Only the letters that look the same in both alphabets.
        Way::East => {
            let abc = b"ABEKMHOPCTX";
            let (a, b, n) = (n / 10_000 % 11, n / 110_000 % 11, n % 10_000);
            format!("{}{} {n:04}", abc[a as usize] as char, abc[b as usize] as char)
        }
        Way::West => format!("SER No {}{:06}", (b'A' + (n / 1_000_000 % 26) as u8) as char, n % 1_000_000),
        Way::States => format!("{}", 1_000_000 + n % 8_999_999),
        Way::Old => format!("{} {}", 100 + n % 9_900, (b'a' + (n / 9_900 % 26) as u8) as char),
    }
}

/// The letters on one gun, and whose number they give.
#[derive(Component)]
struct Mark(u32);

#[derive(Resource)]
struct Letters {
    /// Worn through to grey on a dark gun, and black on a bright one.
    grey: Handle<StandardMaterial>,
    black: Handle<StandardMaterial>,
}

pub struct MarkingPlugin;

impl Plugin for MarkingPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, cut).add_systems(Update, stamp);
    }
}

fn cut(mut commands: Commands, mut images: ResMut<Assets<Image>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let png = include_bytes!("../assets/guns/letters.png");
    let sheet = match image::load_from_memory(png) {
        Ok(p) => {
            let p = p.to_rgba8();
            images.add(crate::procgen::image_with_mips(p.width(), p.pixels().map(|p| p.0).collect(), true))
        }
        Err(e) => return warn!("the letters for guns: {e}"),
    };
    let mut made = |c: Color| {
        materials.add(StandardMaterial {
            base_color: c,
            base_color_texture: Some(sheet.clone()),
            alpha_mode: AlphaMode::Blend,
            perceptual_roughness: 0.6,
            metallic: 0.2,
            depth_bias: 4.0,
            ..default()
        })
    };
    commands.insert_resource(Letters { grey: made(Color::srgba(0.62, 0.61, 0.58, 0.9)), black: made(Color::srgba(0.07, 0.07, 0.07, 0.92)) });
}

/// One square a letter: along the gun is across the words, which read from the muzzle back.
fn letters(spot: &Spot, number: &str) -> Mesh {
    // On a thin flat there's room for the number only.
    let lines: &[&str] = if spot.size.y < 0.0075 { &[number] } else { &[spot.says, number] };
    let tall = (spot.size.y * 0.92 / lines.len() as f32).min(0.0056);
    let (mut at, mut uvs, mut idx) = (Vec::new(), Vec::new(), Vec::new());
    for (row, line) in lines.iter().enumerate() {
        let n = line.chars().count() as f32;
        let wide = (tall * 0.5).min(spot.size.x * 0.96 / n);
        let y = ((lines.len() - 1) as f32 * 0.5 - row as f32) * tall;
        for (i, c) in line.chars().enumerate().filter(|(_, c)| *c != ' ') {
            let x = (i as f32 - (n - 1.0) * 0.5) * wide;
            let k = (c as u32).clamp(32, 127) - 32;
            let (u, w) = ((k % 16) as f32 / 16.0, (k / 16) as f32 / 8.0);
            let first = at.len() as u32;
            for (dx, dy) in [(-0.5, 0.5), (0.5, 0.5), (0.5, -0.5), (-0.5, -0.5)] {
                at.push([x + dx * wide, y + dy * tall, 0.0]);
                uvs.push([u + (dx + 0.5) / 16.0, w + (0.5 - dy) / 8.0]);
            }
            idx.extend([0, 2, 1, 0, 3, 2].map(|i| first + i));
        }
    }
    let normals = vec![[0.0, 0.0, 1.0]; at.len()];
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, at)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
        .with_inserted_indices(Indices::U32(idx))
}

/// Your own guns carry the number of the one in your hands.
fn stamp(
    mut commands: Commands,
    inv: Res<Inventory>,
    letters_of: Option<Res<Letters>>,
    kits: Query<(Entity, &GunKit, Option<&Children>), With<PlayerGun>>,
    mut marks: Query<(&mut Mark, &mut Mesh3d)>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let (Some(of), Some(it)) = (letters_of, inv.hand_item()) else { return };
    let Some(spot) = SPOTS.iter().find(|s| s.gun == it.id) else { return };
    for (e, _, children) in kits.iter().filter(|(_, k, _)| k.gun == it.id) {
        let old = children.into_iter().flatten().find(|c| marks.contains(**c));
        if let Some(Ok((mut mark, mut mesh))) = old.map(|c| marks.get_mut(*c)) {
            if mark.0 != it.uid {
                mark.0 = it.uid;
                mesh.0 = meshes.add(letters(spot, &serial(it.id, it.uid)));
            }
            continue;
        }
        let out = spot.out.normalize();
        let along = (Vec3::Z - out * out.z).normalize();
        let turn = Quat::from_mat3(&Mat3::from_cols(along, out.cross(along), out));
        let bright = it.id == ItemId::Deagle;
        commands.entity(e).with_child((
            Mark(it.uid),
            Mesh3d(meshes.add(letters(spot, &serial(it.id, it.uid)))),
            MeshMaterial3d(if bright { of.black.clone() } else { of.grey.clone() }),
            Transform::from_translation(spot.at + out * 0.00015).with_rotation(turn),
            NotShadowCaster,
            NotShadowReceiver,
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_gun_has_words_that_read_the_right_way_up() {
        for g in crate::items::GUNS.into_iter().filter(|g| *g != ItemId::Pistol) {
            let s = SPOTS.iter().find(|s| s.gun == g).unwrap_or_else(|| panic!("{g:?} has nothing on it"));
            assert!(s.says.is_ascii(), "{g:?}");
            let out = s.out.normalize();
            let along = (Vec3::Z - out * out.z).normalize();
            assert!(out.cross(along).y > 0.8, "{g:?} is upside down");
            assert!((serial(g, 1).len() as f32) < s.size.x / 0.0015, "{g:?}: too small to read");
        }
    }

    #[test]
    fn no_two_have_the_same_number() {
        for g in crate::items::GUNS {
            let mut all: Vec<String> = (1..400).map(|u| serial(g, u)).collect();
            all.sort();
            all.dedup();
            assert!(all.len() > 390, "{g:?}: {}", all.len());
        }
    }
}
