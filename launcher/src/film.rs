//! Plays the trailer: AV1 in an IVF file for the picture, Ogg Vorbis for the sound. Both are free
//! to use, and nothing has to be installed on the computer to play them.

use eframe::egui::{Color32, ColorImage};
use rav1d::include::dav1d::{data::Dav1dData, dav1d::Dav1dSettings, headers::DAV1D_PIXEL_LAYOUT_I420, picture::Dav1dPicture};
use rav1d::src::lib as d;
use std::{
    fs::File,
    io::{BufReader, Read},
    mem::MaybeUninit,
    path::Path,
    ptr::NonNull,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{Receiver, SyncSender, sync_channel},
    },
    time::{Duration, Instant},
};

/// A picture, and when it's due.
struct Frame {
    at: f64,
    image: ColorImage,
}

pub struct Film {
    frames: Receiver<Frame>,
    next: Option<Frame>,
    stop: Arc<AtomicBool>,
    /// Kept so the sound goes on. There may be nothing to play it on.
    sound: Option<(rodio::OutputStream, rodio::Sink)>,
    began: Instant,
    held: Option<Instant>,
    pub long: f64,
    pub at: f64,
    pub over: bool,
}

impl Film {
    pub fn open(picture: &Path, sound: &Path, volume: f32) -> Option<Self> {
        let mut file = BufReader::new(File::open(picture).ok()?);
        let mut head = [0u8; 32];
        file.read_exact(&mut head).ok()?;
        let n = |at: usize| u32::from_le_bytes(head[at..at + 4].try_into().unwrap());
        if &head[..4] != b"DKIF" || &head[8..12] != b"AV01" || n(16) == 0 || n(20) == 0 {
            return None;
        }
        let (tick, count) = (n(20) as f64 / n(16) as f64, n(24));
        let (tx, frames) = sync_channel(5);
        let stop = Arc::new(AtomicBool::new(false));
        let halt = stop.clone();
        std::thread::spawn(move || decode(file, tick, tx, &halt));
        let sound = rodio::OutputStream::try_default().ok().and_then(|(s, h)| {
            let sink = rodio::Sink::try_new(&h).ok()?;
            sink.set_volume(volume);
            sink.append(rodio::Decoder::new_vorbis(BufReader::new(File::open(sound).ok()?)).ok()?);
            Some((s, sink))
        });
        Some(Self { frames, next: None, stop, sound, began: Instant::now(), held: None, long: count as f64 * tick, at: 0.0, over: false })
    }

    /// The newest picture that's due, if there's one since last time.
    pub fn due(&mut self) -> Option<ColorImage> {
        if self.held.is_some() {
            return None;
        }
        // It keeps time by the sound, as long as there is some.
        self.at = match &self.sound {
            Some((_, s)) if !s.empty() => s.get_pos().as_secs_f64(),
            _ => self.began.elapsed().as_secs_f64(),
        };
        let mut show = None;
        loop {
            if self.next.is_none() {
                match self.frames.try_recv() {
                    Ok(f) => self.next = Some(f),
                    Err(std::sync::mpsc::TryRecvError::Empty) => break,
                    Err(_) => {
                        self.over = show.is_none();
                        break;
                    }
                }
            }
            if self.next.as_ref().is_some_and(|f| f.at > self.at) {
                break;
            }
            show = self.next.take();
        }
        show.map(|f| f.image)
    }

    pub fn playing(&self) -> bool {
        self.held.is_none()
    }

    pub fn hold(&mut self) {
        match self.held.take() {
            Some(t) => {
                self.began += t.elapsed();
                self.sound.iter().for_each(|s| s.1.play());
            }
            None => {
                self.held = Some(Instant::now());
                self.sound.iter().for_each(|s| s.1.pause());
            }
        }
    }

    pub fn volume(&self, v: f32) {
        self.sound.iter().for_each(|s| s.1.set_volume(v));
    }
}

impl Drop for Film {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

fn decode(mut file: impl Read, tick: f64, out: SyncSender<Frame>, stop: &AtomicBool) {
    let again = -libc_eagain();
    // SAFETY: this is the decoder's C interface, used the way its own documents say to: settings
    // are filled in before they're read, every picture is let go of once it's been copied out, and
    // the context is closed at the end. Pictures are only read inside the sizes they're given with.
    unsafe {
        let mut set = MaybeUninit::<Dav1dSettings>::uninit();
        d::dav1d_default_settings(NonNull::new_unchecked(set.as_mut_ptr()));
        let mut set = set.assume_init();
        set.n_threads = std::thread::available_parallelism().map_or(2, |n| n.get().min(6)) as _;
        set.frame_size_limit = 1920 * 1088;
        let mut ctx = None;
        if d::dav1d_open(Some(NonNull::from(&mut ctx)), Some(NonNull::from(&mut set))).0 < 0 {
            return;
        }
        let mut data = Dav1dData::default();
        let mut ended = false;
        'all: while !stop.load(Ordering::Relaxed) {
            if data.sz == 0 && !ended {
                let mut head = [0u8; 12];
                if file.read_exact(&mut head).is_ok() {
                    let size = u32::from_le_bytes(head[..4].try_into().unwrap()) as usize;
                    if size == 0 || size > 8 << 20 {
                        break;
                    }
                    let to = d::dav1d_data_create(Some(NonNull::from(&mut data)), size);
                    if to.is_null() {
                        break;
                    }
                    std::ptr::write_bytes(to, 0, size);
                    if file.read_exact(std::slice::from_raw_parts_mut(to, size)).is_err() {
                        break;
                    }
                    data.m.timestamp = i64::from_le_bytes(head[4..].try_into().unwrap());
                } else {
                    ended = true;
                }
            }
            if data.sz > 0 {
                let r = d::dav1d_send_data(ctx, Some(NonNull::from(&mut data))).0;
                if r < 0 && r != again {
                    break;
                }
            }
            loop {
                let mut pic = Dav1dPicture::default();
                let r = d::dav1d_get_picture(ctx, Some(NonNull::from(&mut pic))).0;
                if r == again {
                    if ended {
                        break 'all;
                    }
                    break;
                }
                if r < 0 {
                    break 'all;
                }
                let at = pic.m.timestamp as f64 * tick;
                let image = colours(&pic);
                d::dav1d_picture_unref(Some(NonNull::from(&mut pic)));
                // (Waits here while there's enough ready.)
                if let Some(image) = image
                    && out.send(Frame { at, image }).is_err()
                {
                    break 'all;
                }
            }
        }
        d::dav1d_data_unref(Some(NonNull::from(&mut data)));
        d::dav1d_close(Some(NonNull::from(&mut ctx)));
    }
}

/// "Not yet", in this system's numbers.
fn libc_eagain() -> i32 {
    11
}

/// From the brightness and two colour differences video is kept in to red, green and blue.
unsafe fn colours(p: &Dav1dPicture) -> Option<ColorImage> {
    let (w, h) = (p.p.w as usize, p.p.h as usize);
    if p.p.layout != DAV1D_PIXEL_LAYOUT_I420 || p.p.bpc != 8 {
        return None;
    }
    let (y, u, v) = (p.data[0]?.as_ptr() as *const u8, p.data[1]?.as_ptr() as *const u8, p.data[2]?.as_ptr() as *const u8);
    let mut pixels = Vec::with_capacity(w * h);
    for j in 0..h {
        // SAFETY: a row of each plane is at least as long as the picture is wide (half that for
        // the colours), and there are `h` of them (half that, rounded up).
        let (y, u, v) = unsafe {
            (
                std::slice::from_raw_parts(y.offset(j as isize * p.stride[0]), w),
                std::slice::from_raw_parts(u.offset((j / 2) as isize * p.stride[1]), w.div_ceil(2)),
                std::slice::from_raw_parts(v.offset((j / 2) as isize * p.stride[1]), w.div_ceil(2)),
            )
        };
        for i in 0..w {
            // BT.709, studio range, in 1/1024ths.
            let (l, b, r) = ((y[i] as i32 - 16) * 1192, u[i / 2] as i32 - 128, v[i / 2] as i32 - 128);
            let c = |x: i32| (x >> 10).clamp(0, 255) as u8;
            pixels.push(Color32::from_rgb(c(l + 1836 * r), c(l - 218 * b - 546 * r), c(l + 2163 * b)));
        }
    }
    Some(ColorImage { size: [w, h], pixels })
}

/// For how long to wait before looking again.
pub const TICK: Duration = Duration::from_millis(12);

#[cfg(test)]
mod tests {
    use super::*;

    /// The trailer that goes out with it, all the way through.
    #[test]
    fn the_whole_trailer_plays() {
        let at = Path::new(env!("CARGO_MANIFEST_DIR")).join("film");
        let mut f = BufReader::new(File::open(at.join("trailer.ivf")).unwrap());
        let mut head = [0; 32];
        f.read_exact(&mut head).unwrap();
        let (tx, rx) = sync_channel(4);
        std::thread::spawn(move || decode(f, 1.0 / 30.0, tx, &AtomicBool::new(false)));
        let start = Instant::now();
        let (mut n, mut last) = (0, -1.0);
        let mut bright = 0u64;
        for f in rx {
            assert!(f.at > last, "out of order at {n}");
            assert_eq!(f.image.size, [1280, 720]);
            bright += f.image.pixels[640 * 360].g() as u64;
            (n, last) = (n + 1, f.at);
        }
        println!("{n} pictures in {:.1} s", start.elapsed().as_secs_f32());
        assert!((last - 68.0).abs() < 2.0 && n > 1900 && bright > 0, "{n} {last}");
    }

    #[test]
    fn rubbish_is_turned_away() {
        let dir = std::env::temp_dir();
        for (i, b) in [&b""[..], b"DKIF", &[7; 64]].into_iter().enumerate() {
            let p = dir.join(format!("not-a-film-{i}"));
            std::fs::write(&p, b).unwrap();
            assert!(Film::open(&p, &p, 0.0).is_none());
            std::fs::remove_file(p).unwrap();
        }
    }
}
