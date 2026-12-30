//! Keeping the game up. When something goes wrong it carries on where it can; where it can't, it
//! saves, says what happened in plain words, and starts gently the next time.
//!
//! * A command or system that fails is written to the log instead of ending the game.
//! * The graphics card's memory is watched. Near full, the 4K textures load smaller; running
//!   out no longer quits the game.
//! * `logs/running.txt` is there while the game runs. If it's still there at the next start, that
//!   run ended badly: while loading, or over a graphics error, the settings go down a step.

use crate::{UiMode, save::SaveRequest, settings::{Binds, PRESETS, Settings}};
use bevy::{
    ecs::error::{BevyError, ErrorContext},
    prelude::*,
    render::{
        RenderApp,
        error_handler::{ErrorType, RenderError, RenderErrorHandler, RenderErrorPolicy},
        renderer::RenderAdapter,
    },
};
use std::{collections::HashMap, path::PathBuf, sync::Mutex};

pub struct SafetyPlugin;

impl Plugin for SafetyPlugin {
    fn build(&self, app: &mut App) {
        app.set_error_handler(log_it).insert_resource(RenderErrorHandler(graphics_error)).init_resource::<Trouble>().init_resource::<Card>().add_systems(Last, (watch_memory, note_stage, leave));
        if !testing() {
            app.add_systems(PreStartup, gentle_start);
        }
    }

    fn finish(&self, app: &mut App) {
        let Some(adapter) = app.get_sub_app(RenderApp).and_then(|r| r.world().get_resource::<RenderAdapter>()).cloned() else { return };
        let mut card = Card { adapter: Some(adapter), ..default() };
        card.look();
        if let Some(m) = card.memory {
            info!("Graphics memory: {} MB, {} MB of it free for the game, {} MB used so far", m.total >> 20, m.budget >> 20, m.used >> 20);
        }
        app.insert_resource(card);
    }
}

/// Test runs are stopped and started all day long, which says nothing about how they went.
fn testing() -> bool {
    std::env::vars_os().any(|(k, _)| k.to_string_lossy().starts_with("HOLDOUT_"))
}

/// Something in the game failed (a command for a thing that's just been removed, say). That's
/// worth a line in the log, not the player's evening. The same line isn't written for ever.
fn log_it(e: BevyError, at: ErrorContext) {
    static SEEN: Mutex<Option<HashMap<String, u32>>> = Mutex::new(None);
    let line = format!("{} {}: {e}", at.kind(), at.name());
    let Ok(mut seen) = SEEN.lock() else { return };
    let n = seen.get_or_insert_default().entry(line.clone()).or_default();
    *n += 1;
    if *n <= 3 {
        error!("Carried on after an error in the {line}");
    }
}

/// What the graphics card has, in bytes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Memory {
    pub total: u64,
    /// How much of it the driver will let this game have, with everything else that's running.
    pub budget: u64,
    pub used: u64,
}

#[derive(Resource, Default)]
pub struct Card {
    adapter: Option<RenderAdapter>,
    pub memory: Option<Memory>,
    /// The size the 4K textures may load at whatever the settings say: 0 is 1K, 2 is 4K.
    cap: Option<u8>,
}

const GB: u64 = 1 << 30;

/// The texture size a card has room for. With 4K the whole game takes about 3.5 GB, and a third of
/// that again while it loads.
fn fits(m: Memory) -> u8 {
    match m.budget {
        b if b >= 5 * GB + GB / 2 => 2,
        b if b >= 3 * GB + GB / 2 => 1,
        _ => 0,
    }
}

impl Card {
    /// The texture setting, as far as there's room for it.
    pub fn textures(&self, asked: u8) -> u8 {
        asked.min(self.cap.unwrap_or(2))
    }

    fn look(&mut self) {
        self.memory = self.adapter.as_ref().and_then(|a| memory(a));
        if let (Some(m), None) = (self.memory, self.cap) {
            self.cap = Some(fits(m));
        }
    }

    /// Everything that loads from now on loads a size smaller.
    fn shrink(&mut self) -> bool {
        let now = self.cap.unwrap_or(2);
        self.cap = Some(now.saturating_sub(1));
        now > 0
    }
}

#[cfg(any(windows, target_os = "linux"))]
fn memory(adapter: &RenderAdapter) -> Option<Memory> {
    use ash::{ext::memory_budget, vk};
    // SAFETY: only questions about the card, asked through handles that `adapter` keeps alive.
    unsafe {
        let hal = adapter.as_hal::<wgpu::hal::api::Vulkan>()?;
        let (vulkan, card) = (hal.shared_instance().raw_instance(), hal.raw_physical_device());
        let knows = vulkan.enumerate_device_extension_properties(card).ok()?.iter().any(|x| x.extension_name_as_c_str() == Ok(memory_budget::NAME));
        let mut budget = vk::PhysicalDeviceMemoryBudgetPropertiesEXT::default();
        let mut all = vk::PhysicalDeviceMemoryProperties2::default();
        if knows {
            all = all.push_next(&mut budget);
        }
        vulkan.get_physical_device_memory_properties2(card, &mut all);
        let heaps = all.memory_properties;
        let (i, heap) = heaps.memory_heaps_as_slice().iter().enumerate().filter(|(_, h)| h.flags.contains(vk::MemoryHeapFlags::DEVICE_LOCAL)).max_by_key(|(_, h)| h.size)?;
        let total = heap.size;
        Some(if knows { Memory { total, budget: budget.heap_budget[i], used: budget.heap_usage[i] } } else { Memory { total, budget: total / 10 * 8, used: 0 } })
    }
}

#[cfg(not(any(windows, target_os = "linux")))]
fn memory(_: &RenderAdapter) -> Option<Memory> {
    None
}

/// Every second, see how full the card is. What's still to load gets smaller before it's full.
fn watch_memory(time: Res<Time<Real>>, mut card: ResMut<Card>, mut next: Local<f32>) {
    *next -= time.delta_secs();
    if *next > 0.0 || card.adapter.is_none() {
        return;
    }
    *next = 1.0;
    card.look();
    // (A laptop's built-in graphics share the computer's own memory, which says nothing.)
    if let Some(m) = card.memory
        && card.adapter.as_ref().is_some_and(|a| a.get_info().device_type == wgpu::DeviceType::DiscreteGpu)
        && m.used > m.budget / 100 * 88
        && card.shrink()
    {
        warn!("Graphics memory is nearly full ({} of {} MB): the rest of the textures load smaller", m.used >> 20, m.budget >> 20);
    }
}

/// How the graphics have been behaving.
#[derive(Resource, Default)]
struct Trouble {
    /// When each of the last errors came.
    recent: Vec<f32>,
    out_of_memory: u32,
    /// It's over: what to tell the player, and the frames left to save in.
    leaving: Option<(&'static str, u8)>,
}

const LOST: &str = "The graphics driver stopped responding, so the game had to close.\n\nYour game was saved. Updating the graphics driver usually fixes this.";
const FULL: &str = "The graphics card ran out of memory, so the game had to close.\n\nYour game was saved. The graphics settings will be a step lower next time. Closing other programs that use the graphics card (browsers, video, other games) helps too.";
const BROKEN: &str = "The graphics kept failing, so the game had to close.\n\nYour game was saved. The graphics settings will be a step lower next time.";

/// Bevy's own answer to any graphics error is to quit. One bad frame isn't worth that: only a
/// card that's gone, or one that fails again and again, ends the game.
fn graphics_error(e: &RenderError, world: &mut World, _: &mut World) -> RenderErrorPolicy {
    let now = world.resource::<Time<Real>>().elapsed_secs();
    let full = e.ty == ErrorType::OutOfMemory;
    if full && world.resource_mut::<Card>().shrink() {
        warn!("Out of graphics memory: the rest of the textures load smaller");
    }
    let mut t = world.resource_mut::<Trouble>();
    if t.leaving.is_some() {
        return RenderErrorPolicy::StopRendering;
    }
    t.out_of_memory += full as u32;
    t.recent.push(now);
    t.recent.retain(|at| now - at < 5.0);
    let why = if e.ty == ErrorType::DeviceLost {
        LOST
    } else if t.out_of_memory >= 12 {
        FULL
    } else if t.recent.len() >= 90 {
        if t.out_of_memory > 0 { FULL } else { BROKEN }
    } else {
        return RenderErrorPolicy::Ignore;
    };
    t.leaving = Some((why, 3));
    error!("Giving up on the graphics: {:?}", e.ty);
    mark("graphics");
    if !matches!(world.resource::<UiMode>(), UiMode::Menu | UiMode::Dead) {
        world.write_message(SaveRequest::Save { auto: true });
    }
    RenderErrorPolicy::StopRendering
}

/// Close once the save's on the server, or it's plain that it won't be, and say why.
fn leave(mut t: ResMut<Trouble>, kept: Res<crate::save::Kept>, solo: Option<Res<crate::save::solo::Solo>>, mut since: Local<Option<std::time::Instant>>, mut exit: MessageWriter<AppExit>) {
    let Some((why, left)) = &mut t.leaving else { return };
    if *left > 0 {
        *left -= 1;
        return;
    }
    let owed = kept.owed(solo.as_deref());
    if owed && !why.is_empty() && since.get_or_insert_with(std::time::Instant::now).elapsed().as_secs() < 10 {
        return;
    }
    say(&if owed { why.replace("Your game was saved.", "Your last save didn't reach the server, so you'll go back to the one before.") } else { why.to_string() });
    exit.write(AppExit::error());
    t.leaving = Some(("", u8::MAX));
}

/// A plain window with a message, for when the game itself can't draw one.
pub fn say(what: &str) {
    if what.is_empty() || testing() {
        return;
    }
    #[cfg(windows)]
    {
        #[link(name = "user32")]
        unsafe extern "system" {
            fn MessageBoxW(window: *mut std::ffi::c_void, text: *const u16, title: *const u16, kind: u32) -> i32;
        }
        let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
        // SAFETY: both strings end in a nought and outlive the call. 0x30: a warning sign, "OK".
        unsafe { MessageBoxW(std::ptr::null_mut(), wide(what).as_ptr(), wide("Escape from Redmarch").as_ptr(), 0x30) };
    }
    #[cfg(target_os = "macos")]
    {
        // (What it says goes in as an argument, so nothing in it is taken for script.)
        let show = "on run argv\ndisplay dialog (item 1 of argv) with title \"Escape from Redmarch\" buttons {\"OK\"} default button 1 with icon caution\nend run";
        let _ = std::process::Command::new("/usr/bin/osascript").args(["-e", show, what]).status();
    }
    #[cfg(not(windows))]
    eprintln!("{what}");
}

fn marker() -> Option<PathBuf> {
    Some(crate::log_dir()?.join("running.txt"))
}

/// Write down how far this run has got.
pub fn mark(stage: &str) {
    if let Some(p) = marker().filter(|_| !testing()) {
        let _ = std::fs::write(p, stage);
    }
}

/// It closed the way it should.
pub fn closed_well() {
    if let Some(p) = marker()
        && std::fs::read_to_string(&p).is_ok_and(|s| s != "graphics")
    {
        let _ = std::fs::remove_file(p);
    }
}

/// How the last run ended, read before this one writes its own.
fn last_run() -> Option<String> {
    std::fs::read_to_string(marker()?).ok()
}

/// What the main menu says when the last run ended badly.
#[derive(Resource)]
pub struct Apology(pub String);

/// The settings a step lower, for a start after a bad end. Says what changed, or nothing if they
/// can't go lower.
fn step_down(s: &mut Settings) -> Option<String> {
    let now = s.preset();
    // Something of their own goes to the preset with textures one size smaller.
    let to = match now {
        Some(i) => i.checked_sub(1)?,
        None => (s.textures as usize).min(PRESETS.len() - 1),
    };
    s.use_preset(to);
    Some(format!("The game didn't start properly last time, so the graphics are on {} now. You can change that in the settings.", PRESETS[to]))
}

fn gentle_start(mut commands: Commands, mut settings: ResMut<Settings>, binds: Res<Binds>) {
    let last = last_run();
    mark("loading");
    if last.is_some_and(|l| l == "loading" || l == "graphics")
        && let Some(what) = step_down(&mut settings)
    {
        warn!("{what}");
        settings.save(&binds);
        commands.insert_resource(Apology(what));
    }
}

/// Once the menu has been up for a while, or the world is playing, the start went well.
fn note_stage(time: Res<Time<Real>>, mode: Res<UiMode>, mut good: Local<f32>, mut done: Local<bool>) {
    if *mode == UiMode::Play {
        *good += time.delta_secs().min(0.1);
    }
    if *good > 20.0 && !*done {
        *done = true;
        mark("playing");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn textures_fit_the_card() {
        let of = |budget: u64| fits(Memory { total: 8 * GB, budget, used: 0 });
        assert_eq!(of(7 * GB), 2);
        assert_eq!(of(5 * GB), 1, "a browser has the rest");
        assert_eq!(of(3 * GB), 0);
        let mut c = Card { cap: Some(1), ..default() };
        assert_eq!((c.textures(2), c.textures(0)), (1, 0));
        assert!(c.shrink() && !c.shrink());
        assert_eq!(c.textures(2), 0);
    }

    #[test]
    fn a_bad_end_starts_a_step_lower() {
        let mut s = Settings::default();
        let mut names = Vec::new();
        while step_down(&mut s).is_some() {
            names.push(s.preset().map(|i| PRESETS[i]));
            assert!(names.len() < 5, "it never gets to the bottom");
        }
        assert_eq!(names.last(), Some(&Some("Low")), "{names:?}");
    }
}
