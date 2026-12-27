//! Seeing further than your eyes do. Night goggles hang off a strap on your forehead: a key swings
//! them down and up. They make a lot out of a little light, so they're for the dark; by day
//! they're a white wall. Field glasses are held up for as long as you hold their key, eight
//! times nearer, and say how far off whatever you're looking at is.

use crate::{
    Notify, UiMode,
    audio::{Sfx, SfxKind},
    hud::font,
    items::{Inventory, ItemId, Slot},
    physics::Colliders,
    player::{Player, PlayerCamera},
    settings::{Action, Binds},
    terrain::Terrain,
    weapons::Hands,
};
use bevy::{
    asset::embedded_asset,
    core_pipeline::{
        Core3dSystems,
        fullscreen_material::{FullscreenMaterial, FullscreenMaterialPlugin},
        tonemapping::tonemapping,
    },
    ecs::{schedule::ScheduleConfigs, system::BoxedSystem},
    prelude::*,
    render::{RenderApp, extract_component::ExtractComponent, render_resource::ShaderType},
    shader::ShaderRef,
};

/// How many times nearer the glasses bring things.
const NEARER: f32 = 8.0;

#[derive(Component, ExtractComponent, Clone, Copy, ShaderType, Default)]
#[extract_app(RenderApp)]
struct Tube {
    gain: f32,
    down: f32,
    apart: f32,
    size: f32,
}

impl FullscreenMaterial for Tube {
    fn fragment_shader() -> ShaderRef {
        "embedded://holdout/shaders/tube.wesl".into()
    }
    // Last of all, over the finished picture. Anywhere among the vignette, the glow and the rest
    // there's no saying which goes first, and one of them draws over it.
    fn schedule_configs(system: ScheduleConfigs<BoxedSystem>) -> ScheduleConfigs<BoxedSystem> {
        system.in_set(Core3dSystems::PostProcess).after(tonemapping)
    }
}

#[derive(Resource, Default)]
pub struct Sight {
    /// The goggles are down, and how far down they've got.
    pub goggles: bool,
    swing: f32,
    /// The glasses are up, and how far up.
    pub glasses: bool,
    lift: f32,
    /// Seconds until a hand has hold of the goggles.
    wait: f32,
}

impl Sight {
    /// The view through the glasses, once they're at your eyes: degrees, top to bottom.
    pub fn fov(&self) -> Option<f32> {
        (self.lift > 0.74).then(|| crate::optics::scope_fov(NEARER))
    }

    /// How far up the glasses are, while they're something you see in your hands and not through.
    pub fn in_hand(&self) -> Option<f32> {
        (0.001..0.74).contains(&self.lift).then_some(self.lift / 0.74)
    }

    /// How much slower the mouse turns you.
    pub fn steadier(&self) -> f32 {
        if self.lift > 0.74 { 1.0 / NEARER } else { 1.0 }
    }

    /// Whether you've something at your eyes, and so no hands or no sights.
    pub fn busy(&self) -> bool {
        self.glasses || self.lift > 0.05
    }
}

#[derive(Component)]
struct Range;

pub struct NightPlugin;

impl Plugin for NightPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "shaders/tube.wesl");
        app.add_plugins(FullscreenMaterialPlugin::<Tube>::default())
            .init_resource::<Sight>()
            .add_systems(Startup, |mut commands: Commands| {
                commands.spawn((
                    Range,
                    Text::new(""),
                    font(18.0),
                    TextColor(Color::srgb(0.95, 0.35, 0.22)),
                    TextShadow::default(),
                    Visibility::Hidden,
                    GlobalZIndex(-4),
                    Pickable::IGNORE,
                    Node { position_type: PositionType::Absolute, left: percent(50), top: percent(62), margin: UiRect::left(px(-34)), ..default() },
                ));
            })
            .add_systems(Update, (reach_for, show, range).chain());
    }
}

#[allow(clippy::too_many_arguments)]
fn reach_for(
    time: Res<Time>,
    (keys, binds, mode): (Res<ButtonInput<KeyCode>>, Res<Binds>, Res<UiMode>),
    (inv, build, driving): (Res<Inventory>, Res<crate::building::BuildState>, Res<crate::drive::Driving>),
    mut sight: ResMut<Sight>,
    (mut hands, mut reach): (ResMut<Hands>, ResMut<crate::reach::Reach>),
    players: Query<&Player>,
    (mut notify, mut sfx): (MessageWriter<Notify>, MessageWriter<Sfx>),
) {
    let worn = inv.slot(Slot::Eyes).is_some_and(|i| i.id == ItemId::NightGoggles);
    let dt = time.delta_secs();
    let was = sight.glasses;
    let playing = *mode == UiMode::Play;
    if sight.wait > 0.0 {
        sight.wait -= dt;
    }
    if playing && binds.just_pressed(&keys, Action::Goggles) && sight.wait <= 0.0 {
        if worn {
            sight.goggles = !sight.goggles;
            if driving.truck.is_none() && !reach.on() {
                use crate::reach::{GRAB, How};
                hands.leave_off();
                reach.start(if sight.goggles { How::Lower } else { How::Raise }, None, Vec3::ZERO);
                sight.wait = GRAB;
            }
            sfx.write(Sfx { kind: SfxKind::Click, at: None });
        } else if inv.count(ItemId::NightGoggles) > 0 {
            notify.write(Notify("Put the night goggles on first (eyewear)".into()));
        } else {
            notify.write(Notify("No night goggles".into()));
        }
    }
    if playing && binds.just_pressed(&keys, Action::Glasses) && inv.count(ItemId::FieldGlasses) == 0 {
        notify.write(Notify("No field glasses".into()));
    }
    let running = players.single().is_ok_and(|p| p.sprinting);
    sight.glasses = playing && binds.pressed(&keys, Action::Glasses) && inv.count(ItemId::FieldGlasses) > 0 && !running && !build.active && driving.truck.is_none();
    if sight.glasses {
        hands.leave_off();
    }
    if sight.glasses != was {
        sfx.write(Sfx { kind: SfxKind::Rummage, at: None });
    }
    if !worn || matches!(*mode, UiMode::Menu | UiMode::Dead) {
        sight.goggles = false;
    }
    let to = |v: f32, on: bool, secs: f32| (v + if on { dt } else { -dt } / secs).clamp(0.0, 1.0);
    let (swing, lift) = (if sight.wait > 0.0 { sight.swing } else { to(sight.swing, sight.goggles, 0.34) }, to(sight.lift, sight.glasses, 0.46));
    if (sight.swing, sight.lift) != (swing, lift) {
        (sight.swing, sight.lift) = (swing, lift);
    }
}

fn show(mut commands: Commands, sight: Res<Sight>, mode: Res<UiMode>, cam: Query<(Entity, Option<&Tube>), With<PlayerCamera>>) {
    let Ok((e, now)) = cam.single() else { return };
    let ease = |t: f32| t * t * (3.0 - 2.0 * t);
    let play = matches!(*mode, UiMode::Play);
    let up = ((sight.lift - 0.45) / 0.45).clamp(0.0, 1.0);
    let want = if up > 0.0 && play {
        // (Until they're at your eyes you see past them.)
        Some(Tube { gain: if sight.swing > 0.5 { 18.0 } else { 0.0 }, down: ease(up), apart: 0.26, size: 0.46 })
    } else if sight.swing > 0.02 && play {
        Some(Tube { gain: 18.0, down: ease(sight.swing), apart: 0.22, size: 0.54 })
    } else {
        None
    };
    match (want, now) {
        (Some(t), _) => {
            commands.entity(e).insert(t);
        }
        (None, Some(_)) => {
            commands.entity(e).remove::<Tube>();
        }
        _ => {}
    }
}

/// What the scale in the glasses says.
fn range(sight: Res<Sight>, colliders: Res<Colliders>, terrain: Res<Terrain>, cam: Query<&GlobalTransform, With<PlayerCamera>>, scavs: Query<(&crate::ai::Scav, &GlobalTransform)>, mut text: Query<(&mut Text, &mut Visibility), With<Range>>, mut wait: Local<f32>, time: Res<Time>) {
    let (Ok(cam), Ok((mut text, mut vis))) = (cam.single(), text.single_mut()) else { return };
    let up = sight.fov().is_some();
    vis.set_if_neq(if up { Visibility::Inherited } else { Visibility::Hidden });
    *wait -= time.delta_secs();
    if !up || *wait > 0.0 {
        return;
    }
    *wait = 0.2;
    let (o, d) = (cam.translation(), cam.forward().as_vec3());
    const FAR: f32 = 900.0;
    let mut dist = colliders.raycast(o, d, FAR).map_or(FAR, |h| h.dist);
    // The ground, a step at a time.
    let mut t = 2.0;
    while t < dist {
        let p = o + d * t;
        if p.y < terrain.height(p.x, p.z) {
            dist = t;
            break;
        }
        t += 0.6 + t * 0.012;
    }
    for (s, at) in &scavs {
        let to = at.translation() + Vec3::Y - o;
        let along = to.dot(d);
        if !s.dead && along > 1.0 && along < dist && (to - d * along).length() < 0.8 {
            dist = along;
        }
    }
    let says = if dist >= FAR { "- - -".to_string() } else { format!("{dist:.0} m") };
    if text.0 != says {
        text.0 = says;
    }
}
