//! The work itself: fetch the launcher or the game, unpack it, and put it in place of whatever
//! version is there. The setup fetches the launcher, and the launcher fetches the game.
//! Nothing in here is about windows and buttons, so it can be tested on any computer.

use ureq::ResponseExt;

use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::{
        Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

pub const GAME: &str = "Escape from Redmarch";
pub const EXE: &str = "EscapeFromRedmarch.exe";
/// Starts the game, and is what the shortcuts open.
pub const LAUNCHER: &str = "Launcher.exe";
const SOURCE: &str = "https://github.com/rickdastardly/Escape-from-Redmarch/releases/latest/download";

/// Something to fetch from the newest release. Both sit in the one folder, and each keeps its own
/// account of what it put there.
pub struct Goods {
    /// Its name on the release.
    file: &'static str,
    /// The program it's all for: without that in it, the zip isn't what it should be.
    main: &'static str,
    /// Where the list of what was put in the folder is kept, for taking it out again.
    list: &'static str,
    /// Which build is in the folder: "29".
    build: &'static str,
    part: &'static str,
}

pub const THE_GAME: Goods = Goods { file: "EscapeFromRedmarch-Windows.zip", main: EXE, list: "installed.txt", build: "build.txt", part: "download.part" };
pub const THE_LAUNCHER: Goods = Goods { file: "EscapeFromRedmarch-Launcher.zip", main: LAUNCHER, list: "launcher-files.txt", build: "launcher-build.txt", part: "launcher.part" };

impl Goods {
    /// Is it in this folder?
    pub fn here(&self, dir: &Path) -> bool {
        dir.join(self.main).is_file()
    }

    /// Which build of it is, if it was put there by something that wrote it down.
    pub fn build_here(&self, dir: &Path) -> Option<String> {
        self.here(dir).then(|| fs::read_to_string(dir.join(self.build)).ok()).flatten().map(|b| b.trim().to_string()).filter(|b| !b.is_empty())
    }

    fn url(&self) -> String {
        #[cfg(feature = "elsewhere")]
        if let Ok(s) = std::env::var("REDMARCH_SOURCE") {
            return format!("{s}/{}", self.file);
        }
        format!("{SOURCE}/{}", self.file)
    }
}

/// What the game itself writes next to its exe: kept through updates, and offered to be kept when
/// it's removed.
const YOURS: [&str; 3] = ["saves", "screenshots", "logs"];
/// How much is asked for at once. A dropped line costs no more than what was on its way.
const PIECE: u64 = 32 << 20;

#[derive(Clone, Debug, PartialEq)]
pub enum Stage {
    Asking,
    Fetching { done: u64, total: u64, a_second: f64 },
    Unpacking { done: u64, total: u64 },
    Placing,
    Done,
    /// What went wrong, in plain words.
    Failed(String),
    Stopped,
}

pub struct Job {
    pub stage: Mutex<Stage>,
    pub stop: AtomicBool,
}

impl Default for Job {
    fn default() -> Self {
        Self { stage: Mutex::new(Stage::Asking), stop: AtomicBool::new(false) }
    }
}

type Res<T> = Result<T, String>;

impl Job {
    pub fn now(&self) -> Stage {
        self.stage.lock().unwrap().clone()
    }

    fn at(&self, s: Stage) {
        *self.stage.lock().unwrap() = s;
    }

    /// Stopping is only ever noticed between things, never halfway through moving files.
    fn go_on(&self) -> Res<()> {
        if self.stop.load(Ordering::Relaxed) { Err(String::new()) } else { Ok(()) }
    }

    /// All of it, start to finish. `free` says how much room there is on the disk.
    pub fn install(&self, what: &Goods, dir: &Path, free: impl Fn(&Path) -> Option<u64>) -> bool {
        let done = self.try_install(what, &what.url(), dir, free);
        self.at(match &done {
            Ok(()) => Stage::Done,
            Err(e) if e.is_empty() => Stage::Stopped,
            Err(e) => Stage::Failed(e.clone()),
        });
        done.is_ok()
    }

    fn try_install(&self, what: &Goods, url: &str, dir: &Path, free: impl Fn(&Path) -> Option<u64>) -> Res<()> {
        self.at(Stage::Asking);
        let build = newest_at(url);
        fs::create_dir_all(dir).map_err(|e| format!("Couldn't make the folder {}: {e}", dir.display()))?;
        let zip = dir.join(what.part);
        self.fetch(url, &zip, |total, have| {
            // Room for what's still to come, and for all of it unpacked beside it.
            let need = total - have + total + total / 8;
            match free(dir) {
                Some(f) if f < need => Err(format!("There isn't enough room on that disk. It needs {} free while it's being installed, and there's {}.", size(need), size(f))),
                _ => Ok(()),
            }
        })?;
        let fresh = dir.join("new");
        _ = fs::remove_dir_all(&fresh);
        self.unpack(what.main, &zip, &fresh)?;
        self.at(Stage::Placing);
        place(&fresh, dir, what.list)?;
        _ = fs::remove_file(&zip);
        _ = fs::remove_file(tag_of(&zip));
        // (Not knowing which it is spoils nothing: next time it just offers the newest.)
        _ = match build {
            Some(b) => fs::write(dir.join(what.build), b),
            None => fs::remove_file(dir.join(what.build)),
        };
        Ok(())
    }

    /// Wait, but not in one long sleep, or Cancel would seem dead.
    fn pause(&self, long: Duration) -> Res<()> {
        let until = Instant::now() + long;
        while Instant::now() < until {
            self.go_on()?;
            std::thread::sleep(Duration::from_millis(100));
        }
        Ok(())
    }

    /// Download `url` to `to`, carrying on from whatever part of it is already there.
    fn fetch(&self, url: &str, to: &Path, room: impl Fn(u64, u64) -> Res<()>) -> Res<()> {
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .timeout_connect(Some(Duration::from_secs(20)))
            .timeout_global(Some(Duration::from_secs(600)))
            .user_agent("game-setup/1.0")
            .http_status_as_error(false)
            .build()
            .into();
        let mut misses = 0;
        // GitHub sends you on to where the file really is. Later pieces are asked for there: it turns
        // away anyone who comes to the front door for every one of them.
        let mut at = url.to_string();
        let mut asked_for_room = false;
        // Speed over the last few seconds.
        let mut marks: std::collections::VecDeque<(Instant, u64)> = Default::default();
        loop {
            self.go_on()?;
            let have = fs::metadata(to).map_or(0, |m| m.len());
            let known = fs::read_to_string(tag_of(to)).unwrap_or_default();
            let answer = agent.get(&at).header("Range", format!("bytes={have}-{}", have + PIECE - 1)).call();
            let missed = |why: String, misses: &mut u32| -> Res<()> {
                *misses += 1;
                if *misses > 6 {
                    return Err(format!("The download keeps stopping: {why}. Check your internet connection and try again; it carries on from where it got to."));
                }
                self.pause(Duration::from_secs(*misses as u64))
            };
            let answer = match answer {
                Ok(a) => a,
                Err(e) => {
                    at = url.into();
                    missed(e.to_string(), &mut misses)?;
                    continue;
                }
            };
            let head = |n: &str| answer.headers().get(n).and_then(|v| v.to_str().ok()).unwrap_or_default().to_string();
            match answer.status().as_u16() {
                200 | 206 => at = answer.get_uri().to_string(),
                // The place it was sent to is only good for a while. Ask at the front again.
                401 | 403 | 404 | 410 if at != url => {
                    at = url.into();
                    continue;
                }
                404 => return Err("It isn't there to download just now. Try again later.".into()),
                // More is there than there should be: some other version's.
                416 => {
                    fs::remove_file(to).map_err(|e| e.to_string())?;
                    missed("the server and this file don't agree".into(), &mut misses)?;
                    continue;
                }
                // Too busy, or too many asking from here: it often says how long to leave it.
                429 | 503 if misses < 6 => {
                    misses += 1;
                    let wait = head("retry-after").parse().unwrap_or(5 * misses as u64);
                    self.pause(Duration::from_secs(wait.clamp(1, 90)))?;
                    continue;
                }
                code => {
                    at = url.into();
                    missed(format!("the server answered {code}"), &mut misses)?;
                    continue;
                }
            }
            let tag = head("etag");
            let part = answer.status().as_u16() == 206;
            let total: Option<u64> = if part { head("content-range").rsplit('/').next().and_then(|t| t.parse().ok()) } else { head("content-length").parse().ok() };
            let Some(total) = total else { return Err("The server didn't say how big it is.".into()) };
            // A new version came out while this one was on its way: start again.
            if have > 0 && (!part || tag != known) {
                fs::remove_file(to).map_err(|e| e.to_string())?;
                continue;
            }
            _ = fs::write(tag_of(to), &tag);
            if !asked_for_room {
                room(total, have)?;
                asked_for_room = true;
            }
            let mut file = OpenOptions::new().create(true).append(true).open(to).map_err(|e| format!("Couldn't write to {}: {e}", to.display()))?;
            let mut body = answer.into_body().into_reader();
            let mut buf = vec![0; 256 << 10];
            let mut done = have;
            let mut broke = None;
            loop {
                self.go_on()?;
                match body.read(&mut buf) {
                    Ok(0) => break,
                    Ok(n) => {
                        file.write_all(&buf[..n]).map_err(|e| format!("Couldn't write the download to the disk: {e}"))?;
                        done += n as u64;
                    }
                    Err(e) => {
                        broke = Some(e.to_string());
                        break;
                    }
                }
                let now = Instant::now();
                marks.push_back((now, done));
                while marks.len() > 2 && now - marks[0].0 > Duration::from_secs(6) {
                    marks.pop_front();
                }
                let (t, n) = marks[0];
                self.at(Stage::Fetching { done, total, a_second: (done - n.min(done)) as f64 / (now - t).as_secs_f64().max(0.2) });
            }
            file.flush().map_err(|e| e.to_string())?;
            if done > have {
                misses = 0;
            }
            if done >= total {
                return Ok(());
            }
            if done == have || broke.is_some() {
                missed(broke.unwrap_or("nothing came".into()), &mut misses)?;
            }
        }
    }

    fn unpack(&self, main: &str, zip: &Path, to: &Path) -> Res<()> {
        let bad = |e: &dyn std::fmt::Display| format!("What was downloaded is damaged ({e}). Try again: it'll be fetched afresh.");
        let ruin = |m: String| {
            // (Or the next try would find the same bad file and stop at the same place.)
            _ = fs::remove_file(zip);
            m
        };
        let file = File::open(zip).map_err(|e| e.to_string())?;
        let mut z = zip::ZipArchive::new(file).map_err(|e| ruin(bad(&e)))?;
        let names: Vec<PathBuf> = (0..z.len()).filter_map(|i| z.by_index_raw(i).ok()?.enclosed_name()).collect();
        // The game may sit in a folder of its own in there.
        let exe = names.iter().find(|n| n.file_name().is_some_and(|f| f == main)).ok_or_else(|| ruin(bad(&"what it's for isn't in it")))?;
        let root = exe.parent().unwrap_or(Path::new("")).to_path_buf();
        let total: u64 = (0..z.len()).filter_map(|i| z.by_index_raw(i).ok().map(|f| f.size())).sum();
        let mut done = 0;
        let mut buf = vec![0; 1 << 20];
        for i in 0..z.len() {
            let mut f = z.by_index(i).map_err(|e| ruin(bad(&e)))?;
            let Some(name) = f.enclosed_name() else { continue };
            let Ok(name) = name.strip_prefix(&root) else { continue };
            let out = to.join(name);
            if f.is_dir() {
                fs::create_dir_all(&out).map_err(|e| e.to_string())?;
                continue;
            }
            let full = |e: std::io::Error| format!("Couldn't write {}: {e}", out.display());
            if let Some(p) = out.parent() {
                fs::create_dir_all(p).map_err(full)?;
            }
            let mut w = File::create(&out).map_err(full)?;
            loop {
                self.go_on()?;
                // (Reading to the end checks each file against its sum.)
                let n = f.read(&mut buf).map_err(|e| ruin(bad(&e)))?;
                if n == 0 {
                    break;
                }
                w.write_all(&buf[..n]).map_err(full)?;
                done += n as u64;
                self.at(Stage::Unpacking { done, total });
            }
        }
        Ok(())
    }
}

/// The newest build there is to download, if GitHub will say.
pub fn newest() -> Option<String> {
    let at = sent_to(&THE_GAME.url())?;
    // (A release can be up for a while before its files are.)
    asking().head(&at).call().ok().filter(|a| a.status().is_success() || a.status().is_redirection())?;
    build_in(&at)
}

/// Which launcher is on the newest release: a plain number in a file of its own, so that a new one can
/// go out without anybody having to fetch the whole game again.
#[allow(dead_code)]
pub fn newest_launcher() -> Option<u32> {
    let slip = Goods { file: "launcher.txt", ..THE_LAUNCHER };
    launcher_at(&slip.url())
}

fn launcher_at(url: &str) -> Option<u32> {
    let agent: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(12))).user_agent("game-setup/1.0").http_status_as_error(false).build().into();
    let a = agent.get(url).call().ok().filter(|a| a.status().as_u16() == 200)?;
    let mut t = String::new();
    a.into_body().into_reader().take(12).read_to_string(&mut t).ok()?;
    t.trim().parse().ok()
}

fn newest_at(url: &str) -> Option<String> {
    build_in(&sent_to(url)?)
}

fn asking() -> ureq::Agent {
    ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(12))).user_agent("game-setup/1.0").max_redirects(0).max_redirects_will_error(false).http_status_as_error(false).build().into()
}

/// The front door sends you on to `.../download/demo-build-29/...`, which says which it is.
fn sent_to(url: &str) -> Option<String> {
    Some(asking().head(url).call().ok()?.headers().get("location")?.to_str().ok()?.to_string())
}

fn build_in(address: &str) -> Option<String> {
    let b = address.split('/').find_map(|p| p.strip_prefix("demo-build-"))?;
    (!b.is_empty() && b.len() < 12 && b.chars().all(|c| c.is_ascii_digit() || c == '.')).then(|| b.to_string())
}

fn tag_of(p: &Path) -> PathBuf {
    p.with_extension("tag")
}

/// Swap the new files in for the old. What the player's own (saves, settings) isn't touched, and
/// if anything can't be moved, everything goes back to how it was.
fn place(fresh: &Path, dir: &Path, list: &str) -> Res<()> {
    let old = dir.join("old");
    _ = fs::remove_dir_all(&old);
    fs::create_dir_all(&old).map_err(|e| e.to_string())?;
    let mut names: Vec<String> = fs::read_dir(fresh).map_err(|e| e.to_string())?.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| !YOURS.contains(&n.as_str())).collect();
    names.sort();
    let mut moved: Vec<&String> = Vec::new();
    for n in &names {
        let (from, to, keep) = (fresh.join(n), dir.join(n), old.join(n));
        let step = if to.exists() { fs::rename(&to, &keep) } else { Ok(()) }.and_then(|()| {
            fs::rename(&from, &to).inspect_err(|_| {
                _ = fs::rename(&keep, &to);
            })
        });
        if let Err(e) = step {
            for m in moved {
                _ = fs::rename(dir.join(m), fresh.join(m));
                _ = fs::rename(old.join(m), dir.join(m));
            }
            return Err(format!("Couldn't put {n} in place: {e}. If the game is running, close it and try again."));
        }
        moved.push(n);
    }
    _ = fs::remove_dir_all(&old);
    _ = fs::remove_dir_all(fresh);
    fs::write(dir.join(list), names.join("\n")).map_err(|e| e.to_string())
}

/// Take the game out of `dir`: what was put there and nothing else, and the player's own files too
/// if they don't want them. Says whether the folder's gone.
pub fn remove(dir: &Path, keep_yours: bool) -> Res<bool> {
    let both = [THE_GAME, THE_LAUNCHER];
    let lists: Vec<String> = both.iter().filter_map(|w| fs::read_to_string(dir.join(w.list)).ok()).collect();
    if lists.is_empty() {
        return Err("This doesn't look like a folder the game was installed in.".into());
    }
    let ours = both.iter().flat_map(|w| [w.part, w.list, w.build].map(String::from));
    let extra = ["Uninstall.exe", "download.tag", "launcher.tag", "new", "old"].map(String::from);
    let yours = YOURS.iter().filter(|_| !keep_yours).map(|s| s.to_string());
    // (Names only: nothing in the list can point outside the folder.)
    for n in lists.iter().flat_map(|l| l.lines()).map(String::from).chain(yours).chain(ours).chain(extra).filter(|n| !n.is_empty() && !n.contains(['/', '\\', ':']) && n != "..") {
        let p = dir.join(&n);
        let gone = if p.is_dir() { fs::remove_dir_all(&p) } else if p.exists() { fs::remove_file(&p) } else { Ok(()) };
        gone.map_err(|e| format!("Couldn't remove {n}: {e}. If the game is running, close it and try again."))?;
    }
    Ok(fs::remove_dir(dir).is_ok())
}

/// "1.6 GB".
pub fn size(b: u64) -> String {
    let b = b as f64;
    if b >= 1e9 { format!("{:.2} GB", b / 1e9) } else { format!("{:.0} MB", (b / 1e6).ceil()) }
}

/// "about 4 minutes".
pub fn wait(secs: f64) -> String {
    match secs {
        s if !s.is_finite() || s > 6.0 * 3600.0 => "a while".into(),
        s if s < 50.0 => "less than a minute".into(),
        s if s < 90.0 => "about a minute".into(),
        s if s < 5400.0 => format!("about {:.0} minutes", s / 60.0),
        s => format!("about {:.1} hours", s / 3600.0),
    }
}


/// What the shortcuts open: the launcher, or the game itself if that's all there is.
pub fn front(dir: &Path) -> PathBuf {
    let l = dir.join(LAUNCHER);
    if l.is_file() { l } else { dir.join(EXE) }
}

/// How much a folder holds, in bytes.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn weight(dir: &Path) -> u64 {
    fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.metadata().map_or(0, |m| if m.is_dir() { weight(&e.path()) } else { m.len() })).sum()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::{BufRead, BufReader},
        net::TcpListener,
        sync::{
            Arc,
            atomic::{AtomicU32, Ordering::SeqCst},
        },
    };

    fn a_game(version: &str, big: usize) -> Vec<u8> {
        let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        let o = zip::write::SimpleFileOptions::default();
        // (Something that doesn't pack down to nothing.)
        let noise: Vec<u8> = (0..big as u32).map(|i| (i.wrapping_mul(2654435761) >> 13) as u8).collect();
        for (n, d) in [(EXE, version.as_bytes()), ("assets/a/big.bin", &noise[..]), ("assets/b.txt", version.as_bytes()), ("README.txt", b"read me")] {
            z.start_file(format!("EscapeFromRedmarch/{n}"), o).unwrap();
            z.write_all(d).unwrap();
        }
        z.finish().unwrap().into_inner()
    }

    /// A server like GitHub's: it moves you on to another address, and gives out pieces. Every
    /// `drops`th answer breaks off half way.
    fn serve(file: Arc<Mutex<(Vec<u8>, String)>>, drops: u32) -> (String, Arc<AtomicU32>) {
        let (at, _, asked) = serve_like(file, drops, 0, 0);
        (at, asked)
    }

    /// The same, but the front door is too busy the first `busy` times, and the address it gives out
    /// stops working at the `stale`th thing asked of it. Also counts who came to the front door.
    fn serve_like(file: Arc<Mutex<(Vec<u8>, String)>>, drops: u32, busy: u32, stale: u32) -> (String, Arc<AtomicU32>, Arc<AtomicU32>) {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let at = format!("http://{}", l.local_addr().unwrap());
        let (door, asked) = (Arc::new(AtomicU32::new(0)), Arc::new(AtomicU32::new(0)));
        let (knocks, count, base) = (door.clone(), asked.clone(), at.clone());
        std::thread::spawn(move || {
            for c in l.incoming().flatten() {
                let (file, knocks, count, base) = (file.clone(), knocks.clone(), count.clone(), base.clone());
                std::thread::spawn(move || {
                    let mut r = BufReader::new(c.try_clone().unwrap());
                    let mut w = c;
                    let (mut first, mut range) = (String::new(), None);
                    r.read_line(&mut first).unwrap();
                    loop {
                        let mut h = String::new();
                        if r.read_line(&mut h).unwrap() < 3 {
                            break;
                        }
                        if let Some(v) = h.to_lowercase().strip_prefix("range: bytes=") {
                            let (a, b) = v.trim().split_once('-').unwrap();
                            range = Some((a.parse::<usize>().unwrap(), b.parse::<usize>().unwrap()));
                        }
                    }
                    if first.contains("/latest") {
                        if knocks.fetch_add(1, SeqCst) < busy {
                            _ = write!(w, "HTTP/1.1 429 Too Many Requests\r\nRetry-After: 1\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
                            return;
                        }
                        _ = write!(w, "HTTP/1.1 302 Found\r\nLocation: {base}/download/demo-build-29/file\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
                        return;
                    }
                    let n = count.fetch_add(1, SeqCst) + 1;
                    if n == stale {
                        _ = write!(w, "HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
                        return;
                    }
                    let (all, tag) = file.lock().unwrap().clone();
                    let (a, b) = range.unwrap();
                    if a >= all.len() {
                        _ = write!(w, "HTTP/1.1 416 No\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
                        return;
                    }
                    let b = b.min(all.len() - 1);
                    _ = write!(w, "HTTP/1.1 206 Partial Content\r\nContent-Range: bytes {a}-{b}/{}\r\nETag: \"{tag}\"\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", all.len(), b + 1 - a);
                    let end = if drops > 0 && n % drops == 0 { a + (b - a) / 2 } else { b + 1 };
                    _ = w.write_all(&all[a..end]);
                });
            }
        });
        (format!("{at}/latest"), door, asked)
    }

    fn folder(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("setup-test-{}-{name}", std::process::id()));
        _ = fs::remove_dir_all(&d);
        d
    }

    fn read(p: PathBuf) -> String {
        fs::read_to_string(p).unwrap()
    }

    #[test]
    fn it_installs_updates_and_removes_and_never_touches_your_saves() {
        let file = Arc::new(Mutex::new((a_game("one", 3 << 20), "v1".to_string())));
        // (Every other answer breaks off.)
        let (url, asked) = serve(file.clone(), 2);
        let d = folder("whole");
        Job::default().try_install(&THE_GAME, &url, &d, |_| None).unwrap();
        assert!(THE_GAME.here(&d) && read(d.join("assets/b.txt")) == "one" && asked.load(SeqCst) >= 1);
        assert_eq!(fs::metadata(d.join("assets/a/big.bin")).unwrap().len(), 3 << 20);
        for left in ["download.part", "download.tag", "new", "old"] {
            assert!(!d.join(left).exists(), "{left} was left behind");
        }
        assert_eq!(THE_GAME.build_here(&d).as_deref(), Some("29"));
        assert_eq!(front(&d), d.join(EXE));
        fs::write(d.join(LAUNCHER), "").unwrap();
        assert_eq!(front(&d), d.join(LAUNCHER));
        // Playing it, then updating it.
        fs::create_dir_all(d.join("saves")).unwrap();
        fs::write(d.join("saves/holdout.ron"), "day 9").unwrap();
        fs::write(d.join("assets/stale.txt"), "from the old version").unwrap();
        *file.lock().unwrap() = (a_game("two", 1 << 20), "v2".into());
        Job::default().try_install(&THE_GAME, &url, &d, |_| None).unwrap();
        assert!(read(d.join(EXE)) == "two" && read(d.join("saves/holdout.ron")) == "day 9" && !d.join("assets/stale.txt").exists());
        // Taking it off, but not what isn't the game's.
        fs::write(d.join("mine.txt"), "x").unwrap();
        assert_eq!(remove(&d, true), Ok(false));
        assert!(!THE_GAME.here(&d) && !d.join("assets").exists() && read(d.join("saves/holdout.ron")) == "day 9" && d.join("mine.txt").exists());
        assert!(remove(&d, false).is_err(), "it isn't there any more");
        fs::remove_dir_all(&d).unwrap();
    }

    /// The launcher comes first, then fetches the game, and later a newer launcher. Neither gets in
    /// the other's way, and they go together.
    #[test]
    fn the_launcher_and_the_game_share_a_folder() {
        let zip = |v: &str| {
            let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
            for n in [LAUNCHER, "launcher/trailer.ivf"] {
                z.start_file(n, zip::write::SimpleFileOptions::default()).unwrap();
                z.write_all(v.as_bytes()).unwrap();
            }
            z.finish().unwrap().into_inner()
        };
        let front_files = Arc::new(Mutex::new((zip("first"), "a".to_string())));
        let (launcher, _) = serve(front_files.clone(), 0);
        let (game, _) = serve(Arc::new(Mutex::new((a_game("one", 1 << 20), "b".to_string()))), 0);
        let d = folder("both");
        Job::default().try_install(&THE_LAUNCHER, &launcher, &d, |_| None).unwrap();
        assert!(THE_LAUNCHER.here(&d) && !THE_GAME.here(&d) && front(&d) == d.join(LAUNCHER));
        assert!(Job::default().try_install(&THE_GAME, &launcher, &d, |_| None).is_err(), "that isn't the game");
        Job::default().try_install(&THE_GAME, &game, &d, |_| None).unwrap();
        fs::create_dir_all(d.join("saves")).unwrap();
        *front_files.lock().unwrap() = (zip("second"), "c".into());
        Job::default().try_install(&THE_LAUNCHER, &launcher, &d, |_| None).unwrap();
        assert!(read(d.join(LAUNCHER)) == "second" && read(d.join("launcher/trailer.ivf")) == "second" && read(d.join(EXE)) == "one" && d.join("saves").is_dir());
        assert_eq!((THE_GAME.build_here(&d).as_deref(), THE_LAUNCHER.build_here(&d).as_deref()), (Some("29"), Some("29")));
        assert_eq!(remove(&d, false), Ok(true));
        assert!(!d.exists());
    }

    /// GitHub turns you away if you come to its front door too often: the first try at the whole game
    /// from the real release stopped three quarters of the way through.
    #[test]
    fn it_asks_the_way_once_and_waits_when_told_to() {
        let game: Vec<u8> = (0..3 * PIECE as u32 + 5).map(|i| (i.wrapping_mul(2654435761) >> 13) as u8).collect();
        let file = Arc::new(Mutex::new((game.clone(), "v1".to_string())));
        let d = folder("door");
        fs::create_dir_all(&d).unwrap();
        for (busy, stale, knocks) in [(0, 0, 1), (2, 0, 3), (0, 3, 2)] {
            let (url, door, asked) = serve_like(file.clone(), 0, busy, stale);
            Job::default().fetch(&url, &d.join("download.part"), |_, _| Ok(())).unwrap();
            assert!(fs::read(d.join("download.part")).unwrap() == game);
            assert_eq!(door.load(SeqCst), knocks);
            assert!(asked.load(SeqCst) >= 4, "it came in fewer pieces than it should");
            fs::remove_file(d.join("download.part")).unwrap();
        }
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn a_download_carries_on_but_not_with_another_version() {
        let file = Arc::new(Mutex::new((a_game("one", 5 << 20), "v1".to_string())));
        let (url, _) = serve(file.clone(), 0);
        let d = folder("half");
        fs::create_dir_all(&d).unwrap();
        // Half of it from last time.
        let half = file.lock().unwrap().0.clone();
        fs::write(d.join("download.part"), &half[..half.len() / 2]).unwrap();
        fs::write(d.join("download.tag"), "\"v1\"").unwrap();
        let job = Job::default();
        let asked = Mutex::new(Vec::new());
        job.fetch(&url, &d.join("download.part"), |total, have| {
            asked.lock().unwrap().push((total, have));
            Ok(())
        })
        .unwrap();
        assert_eq!(*asked.lock().unwrap(), [(half.len() as u64, half.len() as u64 / 2)]);
        assert!(fs::read(d.join("download.part")).unwrap() == half);
        // Half of an older one.
        fs::write(d.join("download.part"), vec![7; half.len() / 2]).unwrap();
        fs::write(d.join("download.tag"), "\"v0\"").unwrap();
        job.try_install(&THE_GAME, &url, &d, |_| None).unwrap();
        assert_eq!(read(d.join(EXE)), "one");
        fs::remove_dir_all(&d).unwrap();
    }

    /// The finished zip itself: `REDMARCH_SOURCE=http://...
    /// REDMARCH_TO=folder cargo test --release --features elsewhere real -- --ignored`
    #[test]
    #[ignore]
    #[cfg(feature = "elsewhere")]
    fn the_real_thing() {
        let to = PathBuf::from(std::env::var("REDMARCH_TO").unwrap());
        let work = Job::default();
        assert!(work.install(&THE_GAME, &to, |_| Some(u64::MAX)), "{:?}", work.now());
        assert!(THE_GAME.here(&to));
        println!("{}", size(weight(&to)));
    }

    #[test]
    fn it_reads_which_build_it_is() {
        assert_eq!(build_in("https://github.com/x/y/releases/download/demo-build-28.2/a.zip").as_deref(), Some("28.2"));
        for no in ["https://github.com/x/y/releases/download/other/a.zip", "https://a.b/demo-build-/a.zip", "https://a.b/demo-build-<b>/a.zip", ""] {
            assert_eq!(build_in(no), None, "{no}");
        }
        assert_eq!(THE_GAME.build_here(Path::new("/nowhere/at/all")), None);
    }

    #[test]
    fn trouble_is_put_in_words() {
        let good = a_game("one", 1 << 20);
        let mut bad = good.clone();
        // One byte wrong in the middle.
        let n = bad.len() / 2;
        bad[n] ^= 0x55;
        let file = Arc::new(Mutex::new((bad, "v1".to_string())));
        let (url, _) = serve(file.clone(), 0);
        let d = folder("bad");
        let e = Job::default().try_install(&THE_GAME, &url, &d, |_| None).unwrap_err();
        assert!(e.contains("damaged") && !THE_GAME.here(&d) && !d.join("download.part").exists(), "{e}");
        // And the next try is fine.
        *file.lock().unwrap() = (good, "v2".into());
        let e = Job::default().try_install(&THE_GAME, &url, &d, |_| Some(1000)).unwrap_err();
        assert!(e.contains("enough room"), "{e}");
        Job::default().try_install(&THE_GAME, &url, &d, |_| Some(1 << 40)).unwrap();
        assert!(THE_GAME.here(&d));
        let job = Job::default();
        job.stop.store(true, SeqCst);
        assert!(!job.install(&THE_GAME, &d, |_| None) && job.now() == Stage::Stopped && THE_GAME.here(&d));
        fs::remove_dir_all(&d).unwrap();
    }
}
