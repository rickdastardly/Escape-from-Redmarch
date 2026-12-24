//! `HOLDOUT_MEMREPORT=1` writes what's on the graphics card to the log: the total every few
//! seconds, the largest allocations, and the size of every texture and mesh as it arrives.

use bevy::{
    prelude::*,
    render::{renderer::RenderDevice, Render, RenderApp, RenderSystems},
};
use std::collections::HashMap;

pub struct MemReportPlugin;

impl Plugin for MemReportPlugin {
    fn build(&self, app: &mut App) {
        if std::env::var("HOLDOUT_TIMES").is_ok() {
            app.add_plugins(bevy::render::diagnostic::RenderDiagnosticsPlugin).add_systems(Last, times);
        }
        if std::env::var("HOLDOUT_FPS").is_ok() {
            app.add_systems(Last, pace);
        }
        if std::env::var("HOLDOUT_MEMREPORT").is_err() {
            return;
        }
        app.add_systems(Last, arrivals);
        if let Some(r) = app.get_sub_app_mut(RenderApp) {
            r.add_systems(Render, report.in_set(RenderSystems::Cleanup));
        }
    }
}

/// `HOLDOUT_TIMES=1` logs how long each part of drawing a frame takes, slowest first: on the
/// graphics card, then what it cost the processor to ask for it.
fn times(store: Res<bevy::diagnostic::DiagnosticsStore>, time: Res<Time<Real>>, counts: Query<(&ViewVisibility, Has<Mesh3d>)>) {
    for what in ["elapsed_gpu", "elapsed_cpu"] {
        let mut all: Vec<_> = store.iter().filter(|d| d.path().as_str().ends_with(what)).filter_map(|d| Some((d.value()?, d.path().as_str()))).collect();
        all.sort_by(|a, b| b.0.total_cmp(&a.0));
        let sum: f64 = all.iter().map(|x| x.0).sum();
        let list: Vec<_> = all.iter().take(18).map(|(ms, p)| format!("{} {ms:.1}", p.trim_start_matches("render/").trim_end_matches(what).trim_end_matches('/'))).collect();
        info!("{what} {sum:.0} ms: {}", list.join(", "));
    }
    let (seen, all) = counts.iter().filter(|c| c.1).fold((0, 0), |n, c| (n.0 + c.0.get() as u32, n.1 + 1));
    info!("frame {:.0} ms, {seen} of {all} meshes in sight", time.delta_secs() * 1000.0);
}

/// `HOLDOUT_FPS=1` logs the frame rate every two seconds: the average, and what the slowest frame in
/// a hundred would come to. Turn vertical sync off in the settings first, or it says what the screen does.
fn pace(time: Res<Time<Real>>, rate: Res<crate::smooth::Rate>, rtx: Res<crate::rtx::RtxState>, mut frames: Local<Vec<f32>>) {
    frames.push(time.delta_secs());
    let sum: f32 = frames.iter().sum();
    if sum < 2.0 {
        return;
    }
    frames.sort_by(|a, b| b.total_cmp(a));
    let slow = frames[frames.len() / 100];
    info!("FPS {:.0} a second, slowest hundredth {:.0}, longest frame {:.0} ms, step {}, ray tracing {}", frames.len() as f32 / sum, 1.0 / slow, frames[0] * 1000.0, rate.0, if rtx.enabled { "on" } else { "off" });
    frames.clear();
}

fn arrivals(
    mut images: MessageReader<AssetEvent<Image>>,
    mut meshes: MessageReader<AssetEvent<Mesh>>,
    all_images: Res<Assets<Image>>,
    all_meshes: Res<Assets<Mesh>>,
    server: Res<AssetServer>,
) {
    for e in images.read() {
        let AssetEvent::Added { id } = e else { continue };
        let Some(i) = all_images.get(*id) else { continue };
        let d = &i.texture_descriptor;
        let path = server.get_path(*id).map(|p| p.to_string()).unwrap_or_else(|| "(made in code)".into());
        info!("MEM image {} {}x{}x{} mips={} {:?} {:?}", i.data.as_ref().map_or(0, Vec::len), d.size.width, d.size.height, d.size.depth_or_array_layers, d.mip_level_count, d.format, path);
    }
    for e in meshes.read() {
        let AssetEvent::Added { id } = e else { continue };
        let Some(m) = all_meshes.get(*id) else { continue };
        let path = server.get_path(*id).map(|p| p.to_string()).unwrap_or_else(|| "(made in code)".into());
        let indices = m.indices().map_or(0, |i| i.len() * 4);
        info!("MEM mesh {} {path}", m.count_vertices() as u64 * m.get_vertex_size() + indices as u64);
    }
}

fn report(device: Res<RenderDevice>, mut frame: Local<u32>) {
    *frame += 1;
    if *frame % 5 != 0 && *frame > 3 {
        return;
    }
    let Some(r) = device.wgpu_device().generate_allocator_report() else {
        info!("MEM no report on this backend");
        return;
    };
    let mut by_name: HashMap<&str, (u64, u32)> = HashMap::new();
    for a in &r.allocations {
        let e = by_name.entry(a.name.as_str()).or_default();
        e.0 += a.size;
        e.1 += 1;
    }
    let mut names: Vec<_> = by_name.into_iter().collect();
    names.sort_by(|a, b| b.1.0.cmp(&a.1.0));
    info!("MEM frame {} allocated {} MB, reserved {} MB", *frame, r.total_allocated_bytes >> 20, r.total_reserved_bytes >> 20);
    let empty: u64 = r.blocks.iter().map(|b| b.size.saturating_sub(r.allocations[b.allocations.clone()].iter().map(|a| a.size).sum())).sum();
    info!("MEM   {} blocks, {} MB of them empty", r.blocks.len(), empty >> 20);
    for (name, (size, count)) in names.into_iter().take(30) {
        info!("MEM   {:6} MB  x{count:<5} {name}", size >> 20);
    }
}
