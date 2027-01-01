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
mod aid;
mod audio;
mod ballistics;
mod bench;
mod cab;
mod body_hud;
mod building;
mod carpentry;
mod calm_shaders;
mod camp;
mod campworks;
mod carto;
mod cinema;
mod computers;
mod coop;
mod cities;
mod chiefs;
mod clips;
mod clouds;
mod deeds;
mod desk;
mod devview;
mod daze;
mod dress;
mod drive;
mod drops;
mod errands;
mod factions;
mod fabric;
mod faults;
mod felling;
mod figure;
mod finds;
mod finish;
mod flag;
mod fire;
mod folk;
mod fonts;
mod gear;
mod goods;
mod gym;
mod grass;
mod grenade;
mod ground;
mod gun_anim;
mod gun_hud;
mod gunfeel;
mod armoury;
mod asides;
mod attire;
mod arsenal;
mod guns;
mod haven;
mod health;
mod health_page;
mod hearing;
mod holes;
mod homes;
mod homestead;
mod household;
mod hud;
mod icons;
mod inventory_ui;
mod items;
mod kit;
mod journal;
mod menu;
mod minimap;
mod mods;
mod nav;
mod optics;
mod outposts;
mod own_body;
mod pens;
mod physics;
mod player;
mod power;
mod airdrop;
mod quick;
mod quiet;
mod raid;
// The server's half of it, which isn't kept here.
#[cfg(feature = "referee")]
#[path = "../server/referee/mod.rs"]
mod referee;
mod rack;
mod reach;
mod land;
mod landmarks;
mod works;
mod mason;
mod region;
mod rest;
mod rig;
mod procgen;
mod memreport;
mod rtx;
mod scans;
mod safety;
mod salvage;
mod sparks;
mod same_maths;
mod save;
mod settle;
mod settings;
mod share;
mod shelter;
mod shoppers;
mod showcase;
mod jobs;
mod ledger;
mod level;
mod limbs;

mod line;
mod loading;
mod locks;
mod mag_pick;
mod mags;
mod makings;
mod marking;
mod ragdoll;
mod weather;
mod market;
mod dry_run;
mod monkey;
mod night;
mod trips;
mod board;
mod forays;
mod skills;
mod skin;
mod sky;
mod smooth;
mod spring;
mod steady;
mod pitches;
mod stores;
mod story;
mod street;
mod surface;
mod sway;
mod terrain;
mod throw_hand;
mod trade;
mod terrain_mat;
mod models;
mod textures;
mod town;
mod trailer;
mod trees;
mod uses;
mod village;
mod voice;
mod washing;
mod weapons;
mod world;
mod yourself;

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
    /// Working on the gun in your hands (bench.rs).
    Bench,
    /// Buying and selling (trade.rs).
    Trade,
    /// In your sleeping bag, with the clock running fast (rest.rs).
    Asleep,
    /// At the weights, the punch bag or the pull-up bar (gym.rs).
    Workout,
}

pub fn in_play(mode: Res<UiMode>) -> bool {
    *mode == UiMode::Play
}

/// The container the player is currently searching, if any.
#[derive(Resource, Default)]
pub struct Looting(pub Option<Entity>);

/// The light copy of a mesh that takes over further off. The ray tracer only wants the real one.
#[derive(Component, Clone, Copy, Default)]
pub struct FarCopy;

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
    /// Somebody else's bed, for the night (rest.rs).
    Bunk,
    /// Light it or put it out.
    Lantern,
    /// Fill a bottle, or drink.
    RainBarrel,
    /// Fill it, start it or stop it (power.rs).
    Generator,
    /// Switch them on or off.
    Floodlight,
    /// Says what it has heard.
    Radio,
    /// Plant it, feed it or pick it (homestead.rs).
    Farm,
    /// Lift it, hit it or hang from it (gym.rs).
    Train,
    /// Talk to a person (story.rs).
    Talk,
    /// Something a task wants seen to (errands.rs).
    Errand,
    /// A truck's door, fuel cap and bonnet (drive.rs).
    Drive,
    Refuel,
    Mend,
    /// One thing lying there, and a pack put down (drops.rs).
    Take,
    Wear,
    /// Part of your hideout, between raids (raid/lair.rs).
    Station,
    /// A friend who's down, for as long as you hold the key (coop.rs).
    Help,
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

/// Where saves, settings, screenshots and logs go. The zip build keeps them next to the exe,
/// which players can find. A Microsoft Store install can't write there (Windows locks the
/// install folder), so it falls back to `%LOCALAPPDATA%/EscapeFromRedmarch` instead.
fn data_dir() -> Option<&'static std::path::Path> {
    static DIR: std::sync::OnceLock<Option<std::path::PathBuf>> = std::sync::OnceLock::new();
    DIR.get_or_init(|| {
        let exe_dir = std::env::current_exe().ok()?.parent()?.to_path_buf();
        // (On a Mac nothing's kept inside the app: it's replaced whole by the next one.)
        if let Some(home) = std::env::var_os("HOME").filter(|_| resources().is_some()) {
            let dir = std::path::PathBuf::from(home).join("Library/Application Support/Escape from Redmarch");
            std::fs::create_dir_all(&dir).ok()?;
            return Some(dir);
        }
        let probe = exe_dir.join("saves");
        let writable = std::fs::create_dir_all(&probe).is_ok() && {
            let test = probe.join(".write_test");
            let ok = std::fs::write(&test, b"ok").is_ok();
            let _ = std::fs::remove_file(&test);
            ok
        };
        if writable {
            return Some(exe_dir);
        }
        let base = std::env::var_os("LOCALAPPDATA")
            .or_else(|| std::env::var_os("XDG_DATA_HOME"))
            .map(std::path::PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".local/share")))?;
        let dir = base.join("EscapeFromRedmarch");
        std::fs::create_dir_all(&dir).ok()?;
        Some(dir)
    })
    .as_deref()
}

/// On a Mac, the folder in the app that the assets are in.
fn resources() -> Option<std::path::PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let inside = exe.parent().filter(|_| cfg!(target_os = "macos")).filter(|p| p.ends_with("Contents/MacOS"))?;
    Some(inside.parent()?.join("Resources"))
}

/// `logs/` in the data folder: where the log and any crash report go, since release builds on
/// Windows have no console to print to.
pub fn log_dir() -> Option<std::path::PathBuf> {
    let dir = data_dir()?.join("logs");
    std::fs::create_dir_all(&dir).ok()?;
    Some(dir)
}

/// Everything the game logs also goes to `logs/redmarch.log` (started afresh each run).
fn log_file(_app: &mut App) -> Option<bevy::log::BoxedLayer> {
    let file = std::fs::File::create(log_dir()?.join("redmarch.log")).ok()?;
    let layer: bevy::log::BoxedLayer = Box::new(bevy::log::tracing_subscriber::fmt::layer().with_writer(std::sync::Mutex::new(file)).with_ansi(false));
    Some(layer)
}

/// The window to start with: `HOLDOUT_SIZE=800x450` for quick looks without a graphics card.
fn size() -> (u32, u32) {
    let asked = std::env::var("HOLDOUT_SIZE").ok().and_then(|s| s.split_once('x').and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?))));
    asked.unwrap_or((1600, if trailer::wide() { trailer::WIDE_H } else { 900 }))
}

fn main() {
    if let Some(dir) = resources().filter(|_| std::env::var_os("BEVY_ASSET_ROOT").is_none()) {
        // SAFETY: nothing else has started yet.
        unsafe { std::env::set_var("BEVY_ASSET_ROOT", dir) };
    }
    // A crash writes its message and where it happened to `logs/crash.txt`, so it can be sent in.
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if let Some(dir) = log_dir() {
            let _ = std::fs::write(dir.join("crash.txt"), format!("{info}\n\n{}", std::backtrace::Backtrace::force_capture()));
        }
        default_hook(info);
        safety::say("Something went wrong and the game has to close. Sorry about that.\n\nWhat happened is written in logs\\crash.txt, next to the game. Your last autosave is safe.");
    }));
    // Saves, settings and screenshots use paths relative to the working folder. When the game's
    // own folder is read-only (a Store install), work from the per-user data folder instead.
    // (However it was started: from a pinned icon the working folder can be anywhere.)
    // Assets still load from beside the exe: Bevy finds them from the exe's path, not this.
    if let (Some(dir), Ok(exe)) = (data_dir(), std::env::current_exe())
        && (exe.parent() != Some(dir) || cfg!(not(debug_assertions)))
    {
        let _ = std::env::set_current_dir(dir);
    }
    let mut app = App::new();
    app.add_plugins(monkey::quiet(
            DefaultPlugins
                .set(WindowPlugin {
                    // (It's saved first: see save.rs.)
                    close_when_requested: false,
                    primary_window: Some(Window {
                        title: "Escape from Redmarch".into(),
                        resolution: size().into(),
                        present_mode: PresentMode::AutoVsync,
                        ..default()
                    }),
                    ..default()
                })
                // Models' textures stay sharp seen edge-on, like the ground's.
                .set(bevy::gltf::GltfPlugin { default_sampler: bevy::image::ImageSamplerDescriptor { anisotropy_clamp: textures::anisotropy(), ..bevy::image::ImageSamplerDescriptor::linear() }, ..default() })
                .set(bevy::log::LogPlugin { custom_layer: log_file, ..default() })
                // Filming waits for each shader, so nothing is ever missing from a frame.
                .set(bevy::render::RenderPlugin {
                    synchronous_pipeline_compilation: trailer::active(),
                    // Small memory blocks: less of the graphics card is set aside and left empty.
                    render_creation: bevy::render::settings::WgpuSettings { memory_hints: bevy::render::settings::MemoryHints::MemoryUsage, ..default() }.into(),
                    ..default()
                }),
        ))
        .init_resource::<UiMode>()
        .init_resource::<Looting>()
        .init_resource::<physics::Colliders>()
        .insert_resource(items::Inventory::starter_for_run())
        .insert_resource(WorldRng(StdRng::seed_from_u64(1234)))
        .add_message::<Notify>()
        .configure_sets(Startup, (StartupSet::World, StartupSet::Player, StartupSet::Late).chain())
        .add_plugins((
            terrain::TerrainPlugin,
            (sky::SkyPlugin, clouds::CloudsPlugin),
            (world::WorldPlugin, land::LandPlugin, town::TownPlugin, homes::HomesPlugin),
            grass::GrassPlugin,
            player::PlayerPlugin,
            weapons::WeaponsPlugin,
            guns::GunsPlugin,
            building::BuildingPlugin,
            (ai::AiPlugin, factions::FactionsPlugin, folk::FolkPlugin, limbs::LimbsPlugin, own_body::OwnBodyPlugin, figure::FigurePlugin),
            hud::HudPlugin,
            inventory_ui::InventoryUiPlugin,
            showcase::ShowcasePlugin,
            rtx::RtxPlugin,
            audio::AudioPlugin,
            save::SavePlugin,
        ))
        .add_plugins((bench::BenchPlugin, (optics::OpticsPlugin, daze::DazePlugin), trade::TradePlugin, fire::FirePlugin, (skills::SkillsPlugin, deeds::DeedsPlugin, level::LevelPlugin, (mags::MagsPlugin, mag_pick::MagPickPlugin), (market::MarketPlugin, shoppers::ShoppersPlugin)), ((grenade::GrenadePlugin, throw_hand::ThrowHandPlugin), felling::FellingPlugin, ((salvage::SalvagePlugin, sparks::SparksPlugin), ledger::LedgerPlugin, jobs::JobsPlugin, chiefs::ChiefsPlugin, night::NightPlugin, trips::TripsPlugin, forays::ForaysPlugin, board::BoardPlugin)), gunfeel::GunfeelPlugin, ((drops::DropsPlugin, pitches::PitchesPlugin), reach::ReachPlugin, (gun_anim::GunAnimPlugin, asides::AsidesPlugin, attire::AttirePlugin, yourself::YourselfPlugin), gun_hud::GunHudPlugin, loading::LoadingPlugin), aid::AidPlugin, locks::LocksPlugin, power::PowerPlugin))
        .add_plugins((dress::DressPlugin, drive::DrivePlugin, cab::CabPlugin, quick::QuickPlugin, rest::RestPlugin, gym::GymPlugin, homestead::HomesteadPlugin, settle::SettlePlugin, airdrop::AirdropPlugin, uses::UsesPlugin, rack::RackPlugin))
        .add_plugins((health::HealthPlugin, ballistics::BallisticsPlugin))
        .add_plugins((calm_shaders::CalmShadersPlugin, surface::SurfacePlugin, skin::SkinPlugin, (finish::FinishPlugin, marking::MarkingPlugin, sway::SwayPlugin, weather::WeatherPlugin), fabric::FabricPlugin, scans::ScansPlugin, devview::DevViewPlugin))
        .add_plugins((fonts::FontsPlugin, settings::SettingsPlugin, menu::MenuPlugin, voice::VoicePlugin, cinema::CinemaPlugin, (story::StoryPlugin, errands::ErrandsPlugin), journal::JournalPlugin, shelter::ShelterPlugin, trailer::TrailerPlugin))
        .add_plugins((memreport::MemReportPlugin, safety::SafetyPlugin, smooth::SmoothPlugin, steady::SteadyPlugin, monkey::MonkeyPlugin, coop::CoopPlugin, share::SharePlugin, raid::RaidPlugin));
    #[cfg(feature = "referee")]
    if monkey::serving() {
        app.add_plugins(referee::RefereePlugin);
    }
    smooth::fewer_handovers(&mut app);
    let end = app.run();
    if end.is_success() {
        safety::closed_well();
    }
}
