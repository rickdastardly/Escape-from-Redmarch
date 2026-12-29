//! The line to the server a shared world is kept on (coop.rs says what goes down it).
//!
//! The launcher says which world and hands over the pass it logged in with, in the environment, so
//! neither is ever on show in a command line or written down here. Everything goes through one
//! thread: the game never waits for it, and if the line drops it's dialled again by itself.

use bevy::prelude::*;
use serde::Deserialize;
use std::{
    io::ErrorKind,
    net::{TcpStream, ToSocketAddrs},
    sync::{
        Mutex,
        mpsc::{Receiver, Sender, TryRecvError, channel},
    },
    time::{Duration, Instant},
};
use tungstenite::{Bytes, Error, Message, WebSocket, client::IntoClientRequest, protocol::WebSocketConfig, stream::MaybeTlsStream};

/// The most that ever comes down it at once: a world, packed.
const MOST: usize = 2 * 1024 * 1024 + 16;

/// Which world to play in, from the launcher.
#[derive(Clone)]
pub struct Call {
    /// `wss://the.address/play?world=7`
    url: String,
    pass: String,
    pub world: String,
}

impl Call {
    /// What the launcher asked for, if it did. The pass is taken out of the environment, so
    /// nothing the game starts is handed it as well.
    pub fn asked() -> Option<Self> {
        let get = |k| std::env::var(k).ok().filter(|v| !v.is_empty());
        let (url, pass, world) = (get("REDMARCH_LINE")?, get("REDMARCH_PASS")?, get("REDMARCH_WORLD")?);
        Self::new(url, pass, world)
    }

    /// Where your own game's kept, if you're logged in, and whose it is.
    pub fn solo() -> Option<(Self, String)> {
        let get = |k| std::env::var(k).ok().filter(|v| !v.is_empty());
        let (url, pass, who) = (get("REDMARCH_SOLO")?, get("REDMARCH_PASS")?, get("REDMARCH_SOLO_NAME")?);
        Some((Self::new(url, pass, "solo".into())?, who))
    }

    /// The way to the raids, if the launcher gave it.
    pub fn raids() -> Option<Self> {
        let get = |k| std::env::var(k).ok().filter(|v| !v.is_empty());
        Self::new(get("REDMARCH_RAIDS")?, get("REDMARCH_PASS")?, "raids".into())
    }

    pub fn new(url: String, pass: String, world: String) -> Option<Self> {
        // In the open only to this very machine, for trying it out.
        let ok = url.starts_with("wss://") || url.starts_with("ws://127.0.0.1:");
        (ok && pass.bytes().all(|c| c.is_ascii_graphic())).then_some(Self { url, pass, world })
    }
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct Person {
    pub n: u8,
    pub name: String,
}

/// Who's in: which is you, and which runs the world.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct Room {
    pub you: u8,
    pub runs: u8,
    pub people: Vec<Person>,
}

/// What comes up the line.
#[derive(Debug, PartialEq)]
pub enum Heard {
    /// Through. The world and your own character as they were last saved, packed, or empty if new.
    In { world: Vec<u8>, own: Vec<u8> },
    Room(Room),
    /// From one of the others.
    From(u8, Bytes),
    /// Whether a save got there, and which: the world, or your character.
    Saved { ok: bool, world: bool },
    /// The server's there. (Whatever was said to it before this was never sent.)
    Up,
    /// Dropped, and being dialled again.
    Lost,
    /// Over for good, and why.
    Shut(String),
    /// From the server that runs the raids (raid.rs).
    Raid(Bytes),
}

/// What goes down it, as the server wants it.
pub enum Say {
    /// To everybody. If the line's busy a loose one may never get there; the next will do as well.
    All { data: Vec<u8>, loose: bool },
    To(u8, Vec<u8>),
    World(Vec<u8>),
    Own(Vec<u8>),
    /// To the server that runs the raids.
    Ask(Vec<u8>),
}

#[derive(Resource)]
pub struct Line {
    #[allow(dead_code)]
    pub world: String,
    down: Sender<Message>,
    up: Mutex<Receiver<Heard>>,
}

impl Line {
    pub fn open(call: Call) -> Self {
        let ((down, out), (heard, up)) = (channel(), channel());
        let world = call.world.clone();
        std::thread::Builder::new().name("line".into()).spawn(move || run(&call, &out, &heard)).expect("a thread");
        Self { world, down, up: Mutex::new(up) }
    }

    pub fn say(&self, s: Say) {
        let word = |head: &[u8], data: Vec<u8>| {
            let mut w = head.to_vec();
            w.extend(data);
            Message::Binary(w.into())
        };
        let _ = self.down.send(match s {
            Say::All { data, loose } => word(&[if loose { 2 } else { 1 }], data),
            Say::To(n, data) => word(&[3, n], data),
            Say::World(data) => word(&[10], data),
            Say::Own(data) => word(&[11], data),
            Say::Ask(data) => word(&[20], data),
        });
    }

    pub fn hear(&self) -> Vec<Heard> {
        let up = self.up.lock().unwrap_or_else(|e| e.into_inner());
        std::iter::from_fn(|| up.try_recv().ok()).collect()
    }
}

type Socket = WebSocket<MaybeTlsStream<TcpStream>>;

fn dial(call: &Call) -> Result<Socket, Error> {
    let mut ask = call.url.as_str().into_client_request()?;
    let host = ask.uri().host().unwrap_or_default().to_string();
    let port = ask.uri().port_u16().unwrap_or(443);
    let pass = format!("Bearer {}", call.pass).parse().map_err(|_| Error::Utf8("pass".into()))?;
    ask.headers_mut().insert("authorization", pass);
    let mut last = Error::Io(ErrorKind::NotFound.into());
    for at in (host.as_str(), port).to_socket_addrs()? {
        let tcp = match TcpStream::connect_timeout(&at, Duration::from_secs(8)) {
            Ok(t) => t,
            Err(e) => {
                last = e.into();
                continue;
            }
        };
        // Small things often, and at once: don't save them up.
        tcp.set_nodelay(true)?;
        tcp.set_read_timeout(Some(Duration::from_secs(12)))?;
        tcp.set_write_timeout(Some(Duration::from_secs(12)))?;
        let tune = WebSocketConfig::default().max_message_size(Some(MOST)).max_frame_size(Some(MOST)).max_write_buffer_size(16 << 20);
        return match tungstenite::client_tls_with_config(ask, tcp, Some(tune), None) {
            Ok((s, _)) => Ok(s),
            Err(tungstenite::HandshakeError::Failure(e)) => Err(e),
            Err(tungstenite::HandshakeError::Interrupted(_)) => Err(Error::Io(ErrorKind::TimedOut.into())),
        };
    }
    Err(last)
}

fn tcp(s: &Socket) -> Option<&TcpStream> {
    match s.get_ref() {
        MaybeTlsStream::Plain(t) => Some(t),
        MaybeTlsStream::Rustls(t) => Some(&t.sock),
        _ => None,
    }
}

/// Keeps the line up until the game's done with it or the server says it's over.
fn run(call: &Call, out: &Receiver<Message>, heard: &Sender<Heard>) {
    let mut tries = 0u32;
    loop {
        match dial(call) {
            Ok(mut s) => {
                // What was waiting to go was about a moment that's gone.
                while out.try_recv().is_ok() {}
                let _ = heard.send(Heard::Up);
                let since = Instant::now();
                match talk(&mut s, out, heard) {
                    End::Done => {
                        let _ = s.close(None);
                        let _ = s.flush();
                        return;
                    }
                    End::Shut(why) => {
                        let _ = heard.send(Heard::Shut(why));
                        return;
                    }
                    End::Lost => {}
                }
                if since.elapsed() > Duration::from_secs(60) {
                    tries = 0;
                }
            }
            Err(Error::Http(r)) if matches!(r.status().as_u16(), 401 | 403 | 404) => {
                let why = if r.status() == 401 { "Log in again in the launcher." } else { if call.world == "raids" { "You can't go on raids just now." } else { "That world isn't yours to play in any more." } };
                let _ = heard.send(Heard::Shut(why.into()));
                return;
            }
            Err(e) => debug!("the line: {e}"),
        }
        if heard.send(Heard::Lost).is_err() {
            return;
        }
        std::thread::sleep(Duration::from_secs([1, 2, 4, 8, 15][tries.min(4) as usize]));
        tries += 1;
    }
}

enum End {
    Done,
    Lost,
    Shut(String),
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Word {
    Shut { shut: String },
    Saved { saved: bool, what: u8 },
    Room(Room),
}

fn talk(s: &mut Socket, out: &Receiver<Message>, heard: &Sender<Heard>) -> End {
    if tcp(s).is_none_or(|t| t.set_nonblocking(true).is_err()) {
        return End::Lost;
    }
    let mut world: Option<Vec<u8>> = None;
    let mut last = Instant::now();
    loop {
        let mut idle = true;
        // Up.
        loop {
            let up = match s.read() {
                Ok(Message::Binary(b)) => match b.first() {
                    Some(1) if b.len() > 2 => Heard::From(b[1], b.slice(2..)),
                    Some(20) => Heard::Raid(b.slice(1..)),
                    Some(10) => {
                        world = Some(b[1..].to_vec());
                        continue;
                    }
                    Some(11) => Heard::In { world: world.take().unwrap_or_default(), own: b[1..].to_vec() },
                    _ => continue,
                },
                Ok(Message::Text(t)) => match serde_json::from_str(&t) {
                    Ok(Word::Shut { shut }) => return End::Shut(shut),
                    Ok(Word::Saved { saved, what }) => Heard::Saved { ok: saved, world: what == 10 },
                    Ok(Word::Room(r)) => Heard::Room(r),
                    Err(_) => continue,
                },
                Ok(Message::Close(_)) => return End::Lost,
                Ok(_) => {
                    last = Instant::now();
                    continue;
                }
                Err(Error::Io(e)) if e.kind() == ErrorKind::WouldBlock => break,
                Err(_) => return End::Lost,
            };
            (last, idle) = (Instant::now(), false);
            if heard.send(up).is_err() {
                return End::Done;
            }
        }
        // Down.
        loop {
            let m = match out.try_recv() {
                Ok(m) => m,
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => return End::Done,
            };
            idle = false;
            match s.write(m) {
                Ok(()) => {}
                Err(Error::Io(e)) if e.kind() == ErrorKind::WouldBlock => {}
                Err(_) => return End::Lost,
            }
        }
        match s.flush() {
            Ok(()) => {}
            Err(Error::Io(e)) if e.kind() == ErrorKind::WouldBlock => {}
            Err(_) => return End::Lost,
        }
        // (The server asks after us every fifteen seconds.)
        if last.elapsed() > Duration::from_secs(40) {
            return End::Lost;
        }
        if idle {
            std::thread::sleep(Duration::from_millis(3));
        }
    }
}
