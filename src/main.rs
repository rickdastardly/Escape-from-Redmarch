//! ESCAPE FROM REDMARCH (crate name `holdout`): a single-player, first-person survival
//! base-builder. 2063, thirty years after the war: scavenge Redmarch, find the survivors worth
//! trusting, and find a way out to the Respite.
//!
//! Gather, craft and build in a northern forest; loot crates and scavs; survive the night raids.
//! Built on Bevy. Every system is a plugin, and the simulation state (inventory, structures,
//! AI) lives in ECS data, so a networking layer can be added later without a rewrite.

// Release builds for Windows open as a game window only, with no console window beside it.
// The log goes to `logs/redmarch.log` next to the exe instead (see `log_file`).
#![cfg_attr(all(target_os = "windows", not(debug_assertions)), windows_subsystem = "windows")]

mod ai;
mod audio;
mod building;
mod cinema;
mod fonts;
mod grass;
mod arsenal;
mod guns;
mod hud;
mod icons;
mod inventory_ui;
mod items;
mod journal;
mod menu;
mod minimap;
mod physics;
mod player;
mod procgen;
mod rtx;
mod save;
mod settings;
mod shelter;
mod showcase;
mod sky;
mod story;
mod street;
mod terrain;
mod terrain_mat;
mod models;
mod textures;
mod trailer;
mod trees;
mod village;
mod voice;
mod weapons;
mod world;

use bevy::{prelude::*, window::PresentMode};
use rand::{SeedableRng, rngs::StdRng};

/// Which screen has the player's input.
#[derive(Resource, Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum UiMode {
    #[default]
    Play,
    Inventory,
    Dead,
    /// Intro, main menu, loading, pause or settings (see menu.rs).
    Menu,
    /// Talking to someone who's offering a task (story.rs).
    Talk,
    /// Task log (J) and world map (M), see journal.rs.
    Journal,
}

pub fn in_play(mode: Res<UiMode>) -> bool {
    *mode == UiMode::Play
}

/// The container the player is currently searching, if any.
#[derive(Resource, Default)]
pub struct Looting(pub Option<Entity>);

/// A line of text for the notification feed.
#[derive(Message, Clone)]
pub struct Notify(pub String);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Interact {
    Loot,
    Fiber,
    Door,
    Workbench,
    SleepingBag,
    /// Talk to a person (story.rs).
    Talk,
}

/// Anything you can press E on.
#[derive(Component)]
pub struct Interactable {
    pub kind: Interact,
    pub label: String,
    pub radius: f32,
}

#[derive(Resource)]
pub struct WorldRng(pub StdRng);

#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub enum StartupSet {
    World,
    Player,
    Late,
}

/// `logs/` next to the exe: where the log and any crash report go, since release builds on
/// Windows have no console to print to.
fn log_dir() -> Option<std::path::PathBuf> {
    let dir = std::env::current_exe().ok()?.parent()?.join("logs");
    std::fs::create_dir_all(&dir).ok()?;
    Some(dir)
}

/// Everything the game logs also goes to `logs/redmarch.log` (started afresh each run).
fn log_file(_app: &mut App) -> Option<bevy::log::BoxedLayer> {
    let file = std::fs::File::create(log_dir()?.join("redmarch.log")).ok()?;
    let layer: bevy::log::BoxedLayer = Box::new(bevy::log::tracing_subscriber::fmt::layer().with_writer(std::sync::Mutex::new(file)).with_ansi(false));
    Some(layer)
}

fn main() {
    // A crash writes its message and where it happened to `logs/crash.txt`, so it can be sent in.
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if let Some(dir) = log_dir() {
            let _ = std::fs::write(dir.join("crash.txt"), format!("{info}\n\n{}", std::backtrace::Backtrace::force_capture()));
        }
        default_hook(info);
    }));
    let showcase = std::env::var("HOLDOUT_SHOWCASE").is_ok();
    App::new()
        .add_plugins(
            DefaultPlugins
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        title: "Escape from Redmarch".into(),
                        resolution: if showcase { (1600u32, 900u32).into() } else { (1600u32, 900u32).into() },
                        present_mode: PresentMode::AutoVsync,
                        ..default()
                    }),
                    ..default()
                })
                .set(bevy::log::LogPlugin { custom_layer: log_file, ..default() }),
        )
        .init_resource::<UiMode>()
        .init_resource::<Looting>()
        .init_resource::<physics::Colliders>()
        .insert_resource(items::Inventory::starter_for_run())
        .insert_resource(WorldRng(StdRng::seed_from_u64(1234)))
        .add_message::<Notify>()
        .configure_sets(Startup, (StartupSet::World, StartupSet::Player, StartupSet::Late).chain())
        .add_plugins((
            terrain::TerrainPlugin,
            sky::SkyPlugin,
            world::WorldPlugin,
            grass::GrassPlugin,
            player::PlayerPlugin,
            weapons::WeaponsPlugin,
            guns::GunsPlugin,
            building::BuildingPlugin,
            ai::AiPlugin,
            hud::HudPlugin,
            inventory_ui::InventoryUiPlugin,
            showcase::ShowcasePlugin,
            rtx::RtxPlugin,
            audio::AudioPlugin,
            save::SavePlugin,
        ))
        .add_plugins((fonts::FontsPlugin, settings::SettingsPlugin, menu::MenuPlugin, voice::VoicePlugin, cinema::CinemaPlugin, story::StoryPlugin, journal::JournalPlugin, shelter::ShelterPlugin, trailer::TrailerPlugin))
        .run();
}
