//! Recorded sounds, and how one is played.
//!
//! `Bank` holds every .ogg under assets/audio, by folder. It reads whatever it finds there, so
//! adding a sound to the game is dropping a file in a folder (tools/audio_normalize.py turns .wav
//! files into the right kind of .ogg). Files are picked at random, never the same one twice
//! running, and by the start of their name where a folder holds more than one sort of sound
//! (`mag_in.ogg`, `mag_out.ogg`).
//!
//! `Voice` is one clip being played: Bevy's own audio asks it for samples. It can be pitched, start
//! late (sound takes a while to cross a valley), ring in a room, and be turned down or muffled
//! while it plays through its `Knobs`.

use bevy::{
    asset::io::file::FileAssetReader,
    audio::{AudioSource, ChannelCount, Decodable, Sample, SampleRate, Source},
    platform::collections::HashMap,
    prelude::*,
    tasks::{AsyncComputeTaskPool, Task, futures::check_ready},
};
use rand::{Rng, rngs::StdRng};
use std::{
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering::Relaxed},
    },
};

/// Above this nothing's taken off the top of a sound, Hz.
pub const OPEN: f32 = 19_000.0;

/// A sound, decoded.
#[derive(Clone)]
pub struct Clip {
    pcm: Arc<[i16]>,
    channels: u16,
    rate: u32,
}

impl Clip {
    pub fn new(pcm: Vec<i16>, channels: u16, rate: u32) -> Self {
        Self { pcm: pcm.into(), channels, rate }
    }

    /// From the bytes of an .ogg file. None if it isn't one.
    fn read(bytes: Vec<u8>) -> Option<Self> {
        if !bytes.starts_with(b"OggS") {
            return None;
        }
        // (A damaged file panics in the decoder; it shouldn't take the game with it.)
        std::panic::catch_unwind(|| {
            let d = AudioSource { bytes: bytes.into() }.decoder();
            let (channels, rate) = (d.channels().get(), d.sample_rate().get());
            let pcm: Vec<i16> = d.map(|s| (s.clamp(-1.0, 1.0) * 32_767.0) as i16).collect();
            (!pcm.is_empty()).then(|| Self::new(pcm, channels, rate))
        })
        .ok()?
    }

    fn frames(&self) -> usize {
        self.pcm.len() / self.channels as usize
    }

    #[cfg(test)]
    pub fn secs(&self) -> f32 {
        self.frames() as f32 / self.rate as f32
    }
}

type Folders = HashMap<String, Vec<(String, Clip)>>;

/// Every recorded sound, by folder ("footsteps/metal").
#[derive(Resource, Default)]
pub struct Bank {
    folders: Folders,
    last: HashMap<String, usize>,
    loading: Vec<Task<Vec<(String, String, Clip)>>>,
}

impl Bank {
    /// Start reading everything under `root`, on other threads.
    pub fn open(root: &Path) -> Self {
        let mut files = Vec::new();
        find(root, root, &mut files);
        if files.is_empty() {
            warn!("no sounds in {}", root.display());
        }
        const THREADS: usize = 4;
        let loading = (0..THREADS)
            .map(|n| {
                let mine: Vec<_> = files.iter().skip(n).step_by(THREADS).cloned().collect();
                AsyncComputeTaskPool::get().spawn(async move {
                    mine.into_iter()
                        .filter_map(|(folder, name, path)| {
                            let clip = std::fs::read(&path).ok().and_then(Clip::read);
                            if clip.is_none() {
                                warn!("can't read the sound {}", path.display());
                            }
                            Some((folder, name, clip?))
                        })
                        .collect()
                })
            })
            .collect();
        Self { loading, ..default() }
    }

    pub fn ready(&self) -> bool {
        self.loading.is_empty()
    }

    pub fn has(&self, folder: &str) -> bool {
        self.folders.contains_key(folder)
    }

    pub fn len(&self) -> usize {
        self.folders.values().map(Vec::len).sum()
    }

    fn put(&mut self, folder: String, name: String, clip: Clip) {
        let f = self.folders.entry(folder).or_default();
        // In order of name, whichever thread was quickest.
        let i = f.partition_point(|(n, _)| *n < name);
        f.insert(i, (name, clip));
    }

    /// One of the sounds in a folder whose name starts with `take` ("" for any).
    pub fn pick(&mut self, folder: &str, take: &str, rng: &mut StdRng) -> Option<Clip> {
        let all = self.folders.get(folder)?;
        let fit: Vec<usize> = (0..all.len()).filter(|i| all[*i].0.starts_with(take)).collect();
        let key = format!("{folder}:{take}");
        let last = self.last.get(&key).copied();
        let i = match fit.len() {
            0 => return None,
            1 => fit[0],
            n => {
                let i = fit[rng.random_range(0..n)];
                // Not the same one twice running: take its neighbour.
                if Some(i) == last { fit[(fit.iter().position(|f| *f == i)? + 1) % n] } else { i }
            }
        };
        self.last.insert(key, i);
        Some(all[i].1.clone())
    }
}

/// Where the sounds are, beside the rest of the game's assets.
pub fn folder() -> std::path::PathBuf {
    FileAssetReader::get_base_path().join("assets").join("audio")
}

fn find(root: &Path, dir: &Path, out: &mut Vec<(String, String, std::path::PathBuf)>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for path in entries.flatten().map(|e| e.path()) {
        if path.is_dir() {
            find(root, &path, out);
        } else if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("ogg")) {
            let folder = dir.strip_prefix(root).unwrap_or(dir).to_string_lossy().replace('\\', "/");
            let name = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
            out.push((folder, name, path));
        }
    }
}

/// Put away what the loading threads have finished.
pub fn load(mut bank: ResMut<Bank>) {
    if bank.ready() {
        return;
    }
    let mut tasks = std::mem::take(&mut bank.loading);
    let mut done = Vec::new();
    tasks.retain_mut(|t| match check_ready(t) {
        Some(clips) => {
            done.extend(clips);
            false
        }
        None => true,
    });
    bank.loading = tasks;
    for (folder, name, clip) in done {
        bank.put(folder, name, clip);
    }
    if bank.ready() {
        info!("{} sounds in {} folders", bank.len(), bank.folders.len());
    }
}

/// How loud and how muffled a playing sound is, set from the game while it plays.
pub struct Knobs {
    gain: AtomicU32,
    cutoff: AtomicU32,
    /// How fast it runs, against how fast it started out.
    speed: AtomicU32,
}

impl Knobs {
    pub fn new(gain: f32, cutoff: f32) -> Arc<Self> {
        Arc::new(Self { gain: gain.to_bits().into(), cutoff: cutoff.to_bits().into(), speed: 1.0f32.to_bits().into() })
    }

    pub fn set(&self, gain: f32, cutoff: f32) {
        self.gain.store(gain.to_bits(), Relaxed);
        self.cutoff.store(cutoff.to_bits(), Relaxed);
    }

    /// Faster or slower while it plays, as an engine is.
    pub fn turn(&self, speed: f32) {
        self.speed.store(speed.to_bits(), Relaxed);
    }

    pub fn speed(&self) -> f32 {
        f32::from_bits(self.speed.load(Relaxed))
    }

    pub fn gain(&self) -> f32 {
        f32::from_bits(self.gain.load(Relaxed))
    }

    pub fn cutoff(&self) -> f32 {
        f32::from_bits(self.cutoff.load(Relaxed))
    }
}

/// A clip to be played, and how.
#[derive(Asset, TypePath, Clone)]
pub struct Voice {
    pub clip: Clip,
    pub pitch: f32,
    /// Seconds of silence first.
    pub wait: f32,
    /// How much it rings off the walls of a room.
    pub room: f32,
    /// Over and over (the files in ambience/ and world/ join end to end).
    pub looped: bool,
    pub knobs: Arc<Knobs>,
}

impl Decodable for Voice {
    type Decoder = Playing;
    fn decoder(&self) -> Playing {
        Playing::new(self)
    }
}

/// How often the knobs are read, in frames, and how fast the sound follows them, in seconds.
const EVERY: u32 = 32;
const EASE: f32 = 0.05;

pub struct Playing {
    clip: Clip,
    at: f64,
    /// Frames on for each frame played: as it was asked for, and as the knobs have it.
    base: f64,
    step: f64,
    wait: usize,
    looped: bool,
    knobs: Arc<Knobs>,
    gain: f32,
    /// The cutoff as octaves, so it opens and shuts evenly to the ear.
    octave: f32,
    mix: f32,
    /// Two low-pass sections for each side.
    low: [[f32; 2]; 2],
    room: Option<Room>,
    count: u32,
    frame: [f32; 2],
    side: usize,
    over: bool,
}

impl Playing {
    fn new(v: &Voice) -> Self {
        let rate = v.clip.rate as f32;
        let mut p = Self {
            at: 0.0,
            base: v.pitch.clamp(0.1, 4.0) as f64,
            step: v.pitch.clamp(0.1, 4.0) as f64,
            wait: (v.wait.max(0.0) * rate) as usize,
            looped: v.looped,
            gain: v.knobs.gain(),
            octave: v.knobs.cutoff().max(20.0).log2(),
            mix: 1.0,
            low: [[0.0; 2]; 2],
            room: (v.room > 0.01).then(|| Room::new(v.clip.rate, v.room)),
            count: 0,
            frame: [0.0; 2],
            side: 0,
            over: false,
            knobs: v.knobs.clone(),
            clip: v.clip.clone(),
        };
        p.tune(1.0);
        p
    }

    /// Follow the knobs, a `share` of the way.
    fn tune(&mut self, share: f32) {
        self.gain += (self.knobs.gain() - self.gain) * share;
        self.octave += (self.knobs.cutoff().max(20.0).log2() - self.octave) * share;
        self.step += (self.base * self.knobs.speed().clamp(0.1, 4.0) as f64 - self.step) * share as f64;
        let hz = self.octave.exp2();
        self.mix = if hz >= OPEN { 1.0 } else { 1.0 - (-std::f32::consts::TAU * hz / self.clip.rate as f32).exp() };
    }

    /// The clip at `at`, between two samples.
    fn sample(&self, side: usize) -> f32 {
        let n = self.clip.frames();
        let ch = self.clip.channels as usize;
        let i = self.at as usize;
        let f = (self.at - i as f64) as f32;
        let get = |i: usize| {
            let i = if self.looped { i % n } else { i };
            self.clip.pcm.get(i * ch + side.min(ch - 1)).map_or(0.0, |s| *s as f32 / 32_767.0)
        };
        get(i) * (1.0 - f) + get(i + 1) * f
    }

    fn advance(&mut self) {
        let sides = self.clip.channels.min(2) as usize;
        if self.count % EVERY == 0 {
            self.tune(1.0 - (-(EVERY as f32) / (EASE * self.clip.rate as f32)).exp());
        }
        self.count = self.count.wrapping_add(1);
        if self.wait > 0 {
            self.wait -= 1;
            self.frame = [0.0; 2];
            return;
        }
        let ended = !self.looped && self.at as usize >= self.clip.frames();
        for side in 0..sides {
            let mut x = if ended { 0.0 } else { self.sample(side) } * self.gain;
            for y in &mut self.low[side] {
                *y += self.mix * (x - *y);
                x = *y;
            }
            self.frame[side] = x;
        }
        self.at += self.step;
        if self.looped && self.at >= self.clip.frames() as f64 {
            self.at -= self.clip.frames() as f64;
        }
        if let Some(room) = &mut self.room {
            let dry = self.frame[..sides].iter().sum::<f32>() / sides as f32;
            let wet = room.ring(dry);
            self.frame[..sides].iter_mut().for_each(|s| *s += wet);
            self.over = ended && room.left == 0;
            if ended {
                room.left = room.left.saturating_sub(1);
            }
        } else {
            self.over = ended;
        }
    }
}

impl Iterator for Playing {
    type Item = Sample;
    fn next(&mut self) -> Option<Sample> {
        if self.side == 0 {
            self.advance();
            if self.over {
                return None;
            }
        }
        let s = self.frame[self.side.min(1)];
        self.side = (self.side + 1) % self.clip.channels as usize;
        Some(s.clamp(-1.0, 1.0))
    }
}

impl Source for Playing {
    fn current_span_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> ChannelCount {
        ChannelCount::new(self.clip.channels).unwrap()
    }
    fn sample_rate(&self) -> SampleRate {
        SampleRate::new(self.clip.rate).unwrap()
    }
    fn total_duration(&self) -> Option<std::time::Duration> {
        None
    }
}

/// The ring of a hard, bare room: four echoes chasing their own tails.
struct Room {
    lines: [(Vec<f32>, usize, f32); 4],
    amount: f32,
    left: usize,
}

impl Room {
    fn new(rate: u32, amount: f32) -> Self {
        // Lengths with no common factor, so it hisses rather than rings on a note.
        let line = |ms: f32| (vec![0.0; (ms * rate as f32 / 1000.0) as usize], 0, 0.0);
        Self { lines: [line(11.3), line(16.7), line(23.9), line(31.1)], amount, left: (rate as f32 * 0.7) as usize }
    }

    fn ring(&mut self, x: f32) -> f32 {
        let mut out = 0.0;
        for (buf, i, dull) in &mut self.lines {
            let y = buf[*i];
            out += y;
            // Plaster soaks up the top end first.
            *dull += 0.45 * (y - *dull);
            buf[*i] = x + *dull * 0.74;
            *i = (*i + 1) % buf.len();
        }
        out * 0.25 * self.amount
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::SeedableRng;

    fn hiss(secs: f32) -> Clip {
        let mut rng = StdRng::seed_from_u64(1);
        Clip::new((0..(secs * 48_000.0) as usize).map(|_| rng.random_range(-9_000..9_000)).collect(), 1, 48_000)
    }

    fn voice(clip: Clip, cutoff: f32) -> Voice {
        Voice { clip, pitch: 1.0, wait: 0.0, room: 0.0, looped: false, knobs: Knobs::new(1.0, cutoff) }
    }

    /// Energy above and below about 2 kHz.
    fn split(x: &[f32]) -> (f32, f32) {
        let a = 1.0 - (-std::f32::consts::TAU * 2_000.0 / 48_000.0f32).exp();
        let (mut l1, mut l2, mut low, mut high) = (0.0, 0.0, 0.0, 0.0);
        for s in x {
            l1 += a * (s - l1);
            l2 += a * (l1 - l2);
            low += l2 * l2;
            high += (s - l1) * (s - l1);
        }
        (low / x.len() as f32, high / x.len() as f32)
    }

    #[test]
    fn muffling_takes_the_top_off_and_leaves_the_bottom() {
        let open: Vec<f32> = voice(hiss(0.5), OPEN).decoder().collect();
        let shut: Vec<f32> = voice(hiss(0.5), 700.0).decoder().collect();
        assert_eq!(open.len(), shut.len());
        let ((lo, ho), (ls, hs)) = (split(&open), split(&shut));
        assert!(hs < ho * 0.02, "highs {ho} -> {hs}");
        assert!(ls > lo * 0.15, "lows {lo} -> {ls}");
    }

    #[test]
    fn the_knobs_work_while_it_plays_and_without_a_click() {
        let n = 48_000;
        let tone = Clip::new((0..n).map(|i| ((i as f32 * 0.02).sin() * 16_000.0) as i16).collect(), 1, 48_000);
        let v = voice(tone, OPEN);
        let mut d = v.decoder();
        let a: Vec<f32> = d.by_ref().take(n / 4).collect();
        v.knobs.set(0.1, OPEN);
        let b: Vec<f32> = d.take(n / 2).collect();
        let jump = |x: &[f32]| x.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max);
        assert!((b[0] - a[a.len() - 1]).abs() < jump(&a) * 1.5);
        assert!(jump(&b) < jump(&a) * 1.2);
        assert!(b[b.len() - 5_000..].iter().fold(0.0f32, |m, s| m.max(s.abs())) < 0.06);
    }

    #[test]
    fn pitch_delay_and_a_room_change_how_long_it_lasts() {
        let len = |v: Voice| v.decoder().count() as f32 / 48_000.0;
        assert!((len(voice(hiss(0.5), OPEN)) - 0.5).abs() < 0.001);
        assert!((len(Voice { pitch: 2.0, ..voice(hiss(0.5), OPEN) }) - 0.25).abs() < 0.001);
        assert!((len(Voice { wait: 0.3, ..voice(hiss(0.5), OPEN) }) - 0.8).abs() < 0.001);
        assert!((len(Voice { room: 0.5, ..voice(hiss(0.5), OPEN) }) - 1.2).abs() < 0.01);
        // And one that goes on for ever does.
        assert_eq!(Voice { looped: true, ..voice(hiss(0.1), OPEN) }.decoder().take(100_000).count(), 100_000);
    }

    #[test]
    fn never_the_same_one_twice_running() {
        let mut b = Bank::default();
        for n in ["a_1", "a_2", "a_3", "b_1"] {
            b.put("x".into(), n.into(), Clip::new(vec![n.as_bytes()[0] as i16 * 100 + n.as_bytes()[2] as i16; 4], 1, 48_000));
        }
        let mut rng = StdRng::seed_from_u64(2);
        let picks: Vec<i16> = (0..60).map(|_| b.pick("x", "a", &mut rng).unwrap().pcm[0]).collect();
        assert!(picks.windows(2).all(|w| w[0] != w[1]));
        assert!(picks.iter().all(|p| *p < b'b' as i16 * 100));
        assert!(b.pick("x", "c", &mut rng).is_none() && b.pick("y", "", &mut rng).is_none());
        // On its own, it has to do.
        assert_eq!(b.pick("x", "b", &mut rng).unwrap().pcm[0], b.pick("x", "b", &mut rng).unwrap().pcm[0]);
    }

    /// The files that ship: all there, all readable, none silent or clipped.
    #[test]
    fn the_sounds_on_disk_are_sane() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/audio");
        let mut files = Vec::new();
        find(&root, &root, &mut files);
        assert!(files.len() > 150, "only {} sounds", files.len());
        for (folder, name, path) in &files {
            let c = Clip::read(std::fs::read(path).unwrap()).unwrap_or_else(|| panic!("{folder}/{name} isn't an .ogg"));
            let peak = c.pcm.iter().map(|s| s.unsigned_abs()).max().unwrap();
            assert!(peak > 1_000, "{folder}/{name} is nearly silent");
            assert!(c.secs() > 0.02 && c.secs() < 60.0, "{folder}/{name} runs {} s", c.secs());
        }
        for need in ["footsteps/concrete", "footsteps/dirt", "footsteps/metal", "footsteps/grass", "footsteps/litter", "footsteps/gravel", "footsteps/mud", "footsteps/wood", "footsteps/water", "gear/cloth", "gear/rattle", "ambience"] {
            assert!(files.iter().any(|(f, ..)| f == need), "nothing in {need}");
        }
    }
}
