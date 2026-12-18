//! Local-network sync, transport layer: a persistent, direct TCP connection between two devices on
//! the same LAN, authenticated by a pairing code and encrypted end-to-end (X25519 +
//! ChaCha20-Poly1305). No cloud, no discovery service: the joining device dials the address shown
//! on the host's screen.
//!
//! A port of `src-tauri/src/sync.rs` (git `09448bc`), **byte-for-byte on the wire**, so the
//! protocol is the one that was already proven on phones. Only the plumbing differs: events go to a
//! callback ([`Sink`]) instead of Tauri's `emit`, and the port is a parameter.
//!
//! The pairing code never travels over the wire: it only salts the key derivation, so a typed-wrong
//! code surfaces as a failed AEAD confirmation, and an active man-in-the-middle without the code
//! can't complete the handshake at all.
//!
//! Everything here blocks (connect, handshake) and must run off the UI thread; the app does that
//! in `sync.rs`.

use std::io::{self, Read, Write};
use std::net::{Ipv4Addr, Shutdown, SocketAddr, TcpListener, TcpStream, ToSocketAddrs};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{ChaCha20Poly1305, Key, Nonce};
use hkdf::Hkdf;
use sha2::{Digest, Sha256};
use x25519_dalek::{PublicKey, StaticSecret};

const PROTO: &[u8; 4] = b"HRM1";
const INFO: &[u8] = b"homeroom-sync-v1";
/// The port a host listens on.
pub const PORT: u16 = 8787;
/// A live frame (a whole database) may be this big; a handshake frame never needs more than a few bytes.
const MAX_FRAME: u32 = 32 * 1024 * 1024;
const MAX_HANDSHAKE_FRAME: u32 = 4 * 1024;
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(15);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(8);
const CONFIRM_CLIENT: &[u8] = b"client-confirm-v1";
const CONFIRM_SERVER: &[u8] = b"server-confirm-v1";
/// No 0/O/1/I/L so a spoken code stays unambiguous. 31 characters.
const CODE_CHARS: &[u8] = b"ABCDEFGHJKMNPQRSTUVWXYZ23456789";

pub type Key32 = [u8; 32];

/// What the network threads report back to the app.
#[derive(Debug, PartialEq, Eq)]
pub enum Event {
    /// A sealed frame from the peer, opened (this device may be host or guest).
    Message(String),
    /// Host side: a guest completed pairing; remember its key.
    Paired { id: String, key: Key32 },
    /// Host side: a guest is now live.
    Joined,
    /// A connection ended. `epoch` is the guest connection's generation (0 for the host side).
    Disconnected { host: bool, epoch: u64 },
    Error(String),
}

pub type Sink = Arc<dyn Fn(Event) + Send + Sync>;

// --------------------------------------------------------------- helpers

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn parse_hex<const N: usize>(s: &str) -> Option<[u8; N]> {
    if s.len() != N * 2 {
        return None;
    }
    let mut out = [0u8; N];
    for (i, byte) in out.iter_mut().enumerate() {
        *byte = u8::from_str_radix(s.get(i * 2..i * 2 + 2)?, 16).ok()?;
    }
    Some(out)
}

fn random<const N: usize>() -> [u8; N] {
    let mut b = [0u8; N];
    getrandom::fill(&mut b).expect("the OS has a random source");
    b
}

/// Uppercase letters and digits only, so "abcd efgh" and "ABCD-EFGH" are the same code.
pub fn norm_code(code: &str) -> String {
    code.chars().filter(|c| c.is_ascii_alphanumeric()).map(|c| c.to_ascii_uppercase()).collect()
}

/// A fresh `XXXX-XXXX` code (8 of 31 characters, unbiased).
pub fn gen_code() -> String {
    let mut s = String::with_capacity(9);
    while s.len() < 9 {
        for b in random::<16>() {
            // 248 = 31 * 8: anything above would favour the first characters.
            if b < 248 && s.len() < 9 {
                if s.len() == 4 {
                    s.push('-');
                }
                s.push(CODE_CHARS[b as usize % CODE_CHARS.len()] as char);
            }
        }
    }
    s
}

fn derive_key(shared: &Key32, code_norm: &str) -> Key32 {
    let hk = Hkdf::<Sha256>::new(Some(code_norm.as_bytes()), shared);
    let mut okm = [0u8; 32];
    hk.expand(INFO, &mut okm).expect("32 bytes is a valid HKDF length");
    okm
}

pub fn key_id(key: &Key32) -> [u8; 8] {
    let digest = Sha256::digest(key);
    let mut id = [0u8; 8];
    id.copy_from_slice(&digest[..8]);
    id
}

fn seal(key: &Key32, msg: &[u8]) -> Vec<u8> {
    let cipher = ChaCha20Poly1305::new(Key::from_slice(key));
    let nonce = random::<12>();
    let ct = cipher.encrypt(Nonce::from_slice(&nonce), Payload { msg, aad: INFO }).expect("encryption cannot fail");
    let mut out = Vec::with_capacity(12 + ct.len());
    out.extend_from_slice(&nonce);
    out.extend_from_slice(&ct);
    out
}

fn open(key: &Key32, blob: &[u8]) -> Option<Vec<u8>> {
    if blob.len() < 12 {
        return None;
    }
    let cipher = ChaCha20Poly1305::new(Key::from_slice(key));
    cipher.decrypt(Nonce::from_slice(&blob[..12]), Payload { msg: &blob[12..], aad: INFO }).ok()
}

fn read_frame(s: &mut TcpStream, max: u32) -> io::Result<Vec<u8>> {
    let mut len = [0u8; 4];
    s.read_exact(&mut len)?;
    let len = u32::from_be_bytes(len);
    if len > max {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "frame too large"));
    }
    let mut buf = vec![0u8; len as usize];
    s.read_exact(&mut buf)?;
    Ok(buf)
}

fn write_frame(s: &mut TcpStream, bytes: &[u8]) -> io::Result<()> {
    // One write, so concurrent users of a cloned socket can't interleave a header with a body.
    let mut out = Vec::with_capacity(4 + bytes.len());
    out.extend_from_slice(&(bytes.len() as u32).to_be_bytes());
    out.extend_from_slice(bytes);
    s.write_all(&out)?;
    s.flush()
}

fn err_plain(msg: &str) -> Vec<u8> {
    let m = &msg.as_bytes()[..msg.len().min(255)];
    let mut out = Vec::with_capacity(6 + m.len());
    out.extend_from_slice(PROTO);
    out.push(1);
    out.push(m.len() as u8);
    out.extend_from_slice(m);
    out
}

/// If `frame` is a plain error frame, its message.
fn as_err(frame: &[u8]) -> Option<String> {
    if frame.len() >= 6 && frame.starts_with(PROTO) && frame[4] == 1 {
        let n = frame[5] as usize;
        if frame.len() >= 6 + n {
            return Some(String::from_utf8_lossy(&frame[6..6 + n]).into_owned());
        }
    }
    None
}

fn tcp_connect(addr: &str) -> Result<TcpStream, String> {
    let addr = addr.trim();
    let first: SocketAddr = addr
        .to_socket_addrs()
        .map_err(|_| format!("“{addr}” isn't an address like 192.168.1.5:{PORT}"))?
        .next()
        .ok_or_else(|| format!("Can't resolve {addr}"))?;
    let stream = TcpStream::connect_timeout(&first, CONNECT_TIMEOUT).map_err(|e| format!("Couldn't reach {addr}: {e}"))?;
    let _ = stream.set_nodelay(true);
    stream.set_read_timeout(Some(HANDSHAKE_TIMEOUT)).and_then(|()| stream.set_write_timeout(Some(HANDSHAKE_TIMEOUT))).map_err(|e| format!("Socket setup failed: {e}"))?;
    Ok(stream)
}

/// How likely an interface is the one the other device can reach: Wi-Fi, hotspot and Ethernet first,
/// then anything unknown, then mobile data, VPNs and container bridges.
fn interface_rank(name: &str) -> u8 {
    let n = name.to_ascii_lowercase();
    let starts = |ps: &[&str]| ps.iter().any(|p| n.starts_with(p));
    if starts(&["wlan", "wl", "swlan", "ap", "en", "eth", "eno", "wifi"]) {
        0
    } else if starts(&["rmnet", "ccmni", "ppp", "tun", "tap", "wg", "docker", "veth", "br-", "virbr", "vmnet", "tailscale", "dummy"]) {
        2
    } else {
        1
    }
}

/// `ip:port` for each usable address, best candidates first.
fn rank_addrs(found: Vec<(String, Ipv4Addr)>, port: u16) -> Vec<String> {
    let mut v: Vec<(u8, Ipv4Addr)> = found
        .into_iter()
        .filter(|(_, ip)| !ip.is_loopback() && !ip.is_link_local() && !ip.is_unspecified())
        .map(|(name, ip)| (interface_rank(&name), ip))
        .collect();
    v.sort();
    v.dedup();
    v.into_iter().map(|(_, ip)| format!("{ip}:{port}")).collect()
}

/// Best-effort LAN addresses of this device as `ip:port`.
fn local_addrs(port: u16) -> Vec<String> {
    let found = if_addrs::get_if_addrs()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|i| match i.addr {
            if_addrs::IfAddr::V4(v4) => Some((i.name, v4.ip)),
            _ => None,
        })
        .collect();
    rank_addrs(found, port)
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}

// ---------------------------------------------------------------- state

#[derive(Default)]
struct HostInner {
    stop: Option<Arc<AtomicBool>>,
    port: u16,
    code: Option<String>,
    /// Session keys of guests that paired with this host (key id, hex → key).
    keys: Vec<(String, Key32)>,
    /// Live guest connections (write handle, that guest's session key).
    conns: Vec<(Arc<Mutex<TcpStream>>, Key32)>,
    running: bool,
}

struct ClientConn {
    stream: TcpStream,
    key: Key32,
    epoch: u64,
}

/// One device's sync endpoint: it can host guests and be a guest of one host, both at once.
pub struct Net {
    sink: Sink,
    host: Mutex<HostInner>,
    client: Mutex<Option<ClientConn>>,
    /// Distinguishes guest connections so a stale reader can't clear a newer one.
    epoch: AtomicU64,
    /// The port hosts listen on (0 = any, for tests).
    port: u16,
}

/// What a host shows the joining device.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HostInfo {
    pub code: String,
    pub addrs: Vec<String>,
}

/// How a guest introduces itself.
pub enum Join {
    /// First time: the code shown on the host's screen.
    Pair { code: String },
    /// Already paired.
    Known { id: [u8; 8], key: Key32 },
}

/// A successful guest connection.
#[derive(Debug, PartialEq, Eq)]
pub struct Connected {
    pub epoch: u64,
    /// The new key's id and key, after pairing.
    pub paired: Option<(String, Key32)>,
}

impl Net {
    pub fn new(sink: Sink, port: u16) -> Arc<Net> {
        Arc::new(Net { sink, host: Mutex::default(), client: Mutex::default(), epoch: AtomicU64::new(0), port })
    }

    fn emit(&self, e: Event) {
        (self.sink)(e);
    }

    // ------------------------------------------------------------- host

    /// Starts listening (replacing a previous run), with these guests already trusted.
    pub fn host_start(self: &Arc<Self>, keys: Vec<(String, Key32)>) -> Result<HostInfo, String> {
        self.host_stop();
        // The previous listener lets go of the port as it wakes; retry briefly so an immediate
        // restart doesn't fail with "address in use".
        let mut last = String::new();
        let mut bound = None;
        for _ in 0..30 {
            match TcpListener::bind((Ipv4Addr::UNSPECIFIED, self.port)) {
                Ok(l) => {
                    bound = Some(l);
                    break;
                }
                Err(e) if e.kind() == io::ErrorKind::AddrInUse => {
                    last = e.to_string();
                    std::thread::sleep(Duration::from_millis(100));
                }
                Err(e) => {
                    last = e.to_string();
                    break;
                }
            }
        }
        let listener = bound.ok_or_else(|| format!("Can't listen on port {}: {last}", self.port))?;
        let port = listener.local_addr().map_err(|e| format!("Listener setup failed: {e}"))?.port();
        let code = gen_code();
        let stop = Arc::new(AtomicBool::new(false));
        {
            let mut h = lock(&self.host);
            h.keys = keys;
            h.code = Some(code.clone());
            h.stop = Some(stop.clone());
            h.port = port;
            h.running = true;
        }
        let net = self.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                if stop.load(Ordering::Relaxed) {
                    break; // `host_stop` woke us with a throwaway connection.
                }
                match stream {
                    Ok(stream) => {
                        let net = net.clone();
                        std::thread::spawn(move || {
                            if let Err(e) = net.host_conn(stream) {
                                net.emit(Event::Error(e));
                            }
                        });
                    }
                    Err(_) => std::thread::sleep(Duration::from_millis(300)),
                }
            }
        });
        Ok(HostInfo { code, addrs: local_addrs(port) })
    }

    /// The port this host listens on (0 when it isn't).
    #[cfg(test)]
    pub fn host_port(&self) -> u16 {
        lock(&self.host).port
    }

    /// Stops listening and drops every guest.
    pub fn host_stop(&self) {
        let (stop, port, conns) = {
            let mut h = lock(&self.host);
            h.code = None;
            h.running = false;
            (h.stop.take(), h.port, std::mem::take(&mut h.conns))
        };
        if let Some(stop) = stop {
            stop.store(true, Ordering::Relaxed);
            // Wake the blocked `accept` so the thread sees the flag and frees the port.
            let _ = TcpStream::connect_timeout(&SocketAddr::from((Ipv4Addr::LOCALHOST, port)), Duration::from_secs(1));
        }
        for (conn, _) in conns {
            let _ = lock(&conn).shutdown(Shutdown::Both);
        }
    }

    /// Forgets every paired guest and drops them (Unpair on the host).
    pub fn host_forget_guests(&self) {
        let conns = {
            let mut h = lock(&self.host);
            h.keys.clear();
            std::mem::take(&mut h.conns)
        };
        for (conn, _) in conns {
            let _ = lock(&conn).shutdown(Shutdown::Both);
        }
    }

    /// Sends to every connected guest; returns how many received it.
    pub fn host_send(&self, payload: &str) -> usize {
        let conns: Vec<_> = lock(&self.host).conns.clone();
        let mut sent = 0;
        for (conn, key) in conns {
            let mut s = lock(&conn);
            if write_frame(&mut s, &seal(&key, payload.as_bytes())).is_ok() {
                sent += 1;
            } else {
                // A dead link: tear it down; its reader announces the disconnect.
                let _ = s.shutdown(Shutdown::Both);
            }
        }
        sent
    }

    /// One guest, from the handshake to the end of the connection.
    fn host_conn(self: &Arc<Self>, mut stream: TcpStream) -> Result<(), String> {
        let _ = stream.set_nodelay(true);
        let _ = stream.set_read_timeout(Some(HANDSHAKE_TIMEOUT));
        let _ = stream.set_write_timeout(Some(HANDSHAKE_TIMEOUT));
        fn fail(stream: &mut TcpStream, msg: &str) -> Result<(), String> {
            let _ = write_frame(stream, &err_plain(msg));
            Err(msg.to_string())
        }
        let frame = read_frame(&mut stream, MAX_HANDSHAKE_FRAME).map_err(|e| format!("handshake: {e}"))?;
        if !frame.starts_with(PROTO) || frame.len() < 5 {
            return fail(&mut stream, "Not a Homeroom sync connection");
        }
        let mode = frame[4];

        let key: Key32 = match mode {
            0 => {
                // Pairing: swap ephemeral public keys; the code only lives in the KDF.
                if frame.len() < 37 {
                    return fail(&mut stream, "Bad pairing handshake");
                }
                let mut cpub = [0u8; 32];
                cpub.copy_from_slice(&frame[5..37]);
                let Some(code) = lock(&self.host).code.clone() else {
                    return fail(&mut stream, "Hosting was stopped");
                };
                let sec = StaticSecret::from(random::<32>());
                let mut resp = PROTO.to_vec();
                resp.push(0);
                resp.extend_from_slice(PublicKey::from(&sec).as_bytes());
                write_frame(&mut stream, &resp).map_err(|e| format!("handshake: {e}"))?;
                let shared = sec.diffie_hellman(&PublicKey::from(cpub)).to_bytes();
                derive_key(&shared, &norm_code(&code))
            }
            1 => {
                // A known guest coming back: find its key by id.
                if frame.len() < 13 {
                    return fail(&mut stream, "Bad sync handshake");
                }
                let kid = hex(&frame[5..13]);
                let found = lock(&self.host).keys.iter().find(|(id, _)| *id == kid).map(|(_, k)| *k);
                let Some(key) = found else {
                    return fail(&mut stream, "That device isn't paired with this one");
                };
                let mut resp = PROTO.to_vec();
                resp.push(0);
                write_frame(&mut stream, &resp).map_err(|e| format!("handshake: {e}"))?;
                key
            }
            _ => return fail(&mut stream, "Unknown sync protocol"),
        };

        // The joining device proves first that it holds the key (the pairing code).
        let cf = read_frame(&mut stream, MAX_HANDSHAKE_FRAME).map_err(|e| format!("confirm: {e}"))?;
        if open(&key, &cf).is_none_or(|pt| pt != CONFIRM_CLIENT) {
            let msg = if mode == 0 { "Wrong pairing code" } else { "Couldn't verify the connection — try pairing again" };
            return fail(&mut stream, msg);
        }
        write_frame(&mut stream, &seal(&key, CONFIRM_SERVER)).map_err(|e| format!("confirm: {e}"))?;

        if mode == 0 {
            let id = hex(&key_id(&key));
            {
                let mut h = lock(&self.host);
                if !h.keys.iter().any(|(k, _)| *k == id) {
                    h.keys.push((id.clone(), key));
                }
            }
            self.emit(Event::Paired { id, key });
        }

        // Live phase: this thread only reads; writes go through the registry handle (`host_send`).
        let mut reader = stream.try_clone().map_err(|e| format!("socket: {e}"))?;
        let writer = Arc::new(Mutex::new(stream));
        {
            let mut h = lock(&self.host);
            if !h.running {
                return Err("Hosting was stopped".to_string());
            }
            h.conns.push((writer.clone(), key));
        }
        self.emit(Event::Joined);
        let _ = reader.set_read_timeout(None);
        self.read_loop(&mut reader, &key);

        lock(&self.host).conns.retain(|(w, _)| !Arc::ptr_eq(w, &writer));
        let _ = lock(&writer).shutdown(Shutdown::Both);
        self.emit(Event::Disconnected { host: true, epoch: 0 });
        Ok(())
    }

    /// Reads sealed frames until the socket closes or something is wrong, reporting each.
    fn read_loop(&self, reader: &mut TcpStream, key: &Key32) {
        while let Ok(frame) = read_frame(reader, MAX_FRAME) {
            if let Some(msg) = as_err(&frame) {
                self.emit(Event::Error(msg));
                break;
            }
            // A frame that doesn't open or isn't text ends the connection.
            let Some(payload) = open(key, &frame).and_then(|pt| String::from_utf8(pt).ok()) else { break };
            self.emit(Event::Message(payload));
        }
    }

    // ------------------------------------------------------------ guest

    /// Dials a host, replacing any earlier connection of this device as a guest.
    pub fn connect(self: &Arc<Self>, addr: &str, join: Join) -> Result<Connected, String> {
        self.close();
        let mut stream = tcp_connect(addr)?;
        let (key, paired) = match &join {
            Join::Pair { code } => {
                let sec = StaticSecret::from(random::<32>());
                let mut frame = PROTO.to_vec();
                frame.push(0);
                frame.extend_from_slice(PublicKey::from(&sec).as_bytes());
                write_frame(&mut stream, &frame).map_err(|e| format!("handshake: {e}"))?;
                let resp = read_frame(&mut stream, MAX_HANDSHAKE_FRAME).map_err(|e| format!("handshake: {e}"))?;
                if let Some(m) = as_err(&resp) {
                    return Err(m);
                }
                if !resp.starts_with(PROTO) || resp.len() < 37 || resp[4] != 0 {
                    return Err("The host sent a bad handshake".to_string());
                }
                let mut spub = [0u8; 32];
                spub.copy_from_slice(&resp[5..37]);
                let shared = sec.diffie_hellman(&PublicKey::from(spub)).to_bytes();
                let key = derive_key(&shared, &norm_code(code));
                (key, Some((hex(&key_id(&key)), key)))
            }
            Join::Known { id, key } => {
                let mut frame = PROTO.to_vec();
                frame.push(1);
                frame.extend_from_slice(id);
                write_frame(&mut stream, &frame).map_err(|e| format!("handshake: {e}"))?;
                let resp = read_frame(&mut stream, MAX_HANDSHAKE_FRAME).map_err(|e| format!("handshake: {e}"))?;
                if let Some(m) = as_err(&resp) {
                    return Err(m);
                }
                if !resp.starts_with(PROTO) || resp.len() < 5 || resp[4] != 0 {
                    return Err("The host sent a bad handshake".to_string());
                }
                (*key, None)
            }
        };
        write_frame(&mut stream, &seal(&key, CONFIRM_CLIENT)).map_err(|e| format!("confirm: {e}"))?;
        let sconf = read_frame(&mut stream, MAX_HANDSHAKE_FRAME).map_err(|e| format!("confirm: {e}"))?;
        if let Some(m) = as_err(&sconf) {
            return Err(m);
        }
        if open(&key, &sconf).is_none_or(|pt| pt != CONFIRM_SERVER) {
            let why = if paired.is_some() { "check the pairing code" } else { "try pairing again" };
            return Err(format!("Couldn't verify the host — {why}"));
        }

        let mut reader = stream.try_clone().map_err(|e| format!("socket: {e}"))?;
        let epoch = self.epoch.fetch_add(1, Ordering::Relaxed) + 1;
        *lock(&self.client) = Some(ClientConn { stream, key, epoch });
        let net = self.clone();
        std::thread::spawn(move || {
            let _ = reader.set_read_timeout(None);
            net.read_loop(&mut reader, &key);
            // Only clear the slot if it is still this connection.
            {
                let mut c = lock(&net.client);
                if c.as_ref().is_some_and(|c| c.epoch == epoch) {
                    *c = None;
                }
            }
            net.emit(Event::Disconnected { host: false, epoch });
        });
        Ok(Connected { epoch, paired })
    }

    /// Sends to the host this device is a guest of. The lock is held across the write so concurrent
    /// pushes become whole frames.
    pub fn send(&self, payload: &str) -> Result<(), String> {
        let mut c = lock(&self.client);
        let conn = c.as_mut().ok_or_else(|| "Not connected".to_string())?;
        write_frame(&mut conn.stream, &seal(&conn.key, payload.as_bytes())).map_err(|e| {
            let _ = conn.stream.shutdown(Shutdown::Both);
            format!("send failed: {e}")
        })
    }

    /// Drops this device's connection as a guest.
    pub fn close(&self) {
        let conn = lock(&self.client).take();
        if let Some(c) = conn {
            let _ = c.stream.shutdown(Shutdown::Both);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::{Receiver, channel};

    fn endpoint() -> (Arc<Net>, Receiver<Event>) {
        let (tx, rx) = channel();
        let tx = Mutex::new(tx);
        let net = Net::new(Arc::new(move |e| drop(lock(&tx).send(e))), 0);
        (net, rx)
    }

    fn wait(rx: &Receiver<Event>, mut want: impl FnMut(&Event) -> bool) -> Event {
        loop {
            let e = rx.recv_timeout(Duration::from_secs(10)).expect("an event");
            if want(&e) {
                return e;
            }
        }
    }

    /// The host's loopback address (the listener's port is whatever the OS gave).
    fn host_addr(net: &Arc<Net>) -> String {
        format!("127.0.0.1:{}", net.host_port())
    }

    fn pair(host: &Arc<Net>, guest: &Arc<Net>, code: &str) -> Result<Connected, String> {
        guest.connect(&host_addr(host), Join::Pair { code: code.into() })
    }

    #[test]
    fn codes_look_right_and_normalise() {
        let c = gen_code();
        assert_eq!(c.len(), 9);
        assert_eq!(c.as_bytes()[4], b'-');
        assert!(c.chars().filter(|c| *c != '-').all(|c| CODE_CHARS.contains(&(c as u8))));
        assert_eq!(norm_code("abcd-ef gh"), "ABCDEFGH");
        assert_ne!(gen_code(), gen_code());
    }

    #[test]
    fn wifi_addresses_come_before_mobile_data_and_containers() {
        let ip = |s: &str| s.parse::<Ipv4Addr>().unwrap();
        let found = vec![
            ("rmnet_data1".to_string(), ip("10.44.3.9")),
            ("docker0".to_string(), ip("172.17.0.1")),
            ("lo".to_string(), ip("127.0.0.1")),
            ("wlan0".to_string(), ip("192.168.1.24")),
            ("eth0".to_string(), ip("192.168.1.30")),
            ("wlan0".to_string(), ip("169.254.3.3")),
        ];
        assert_eq!(rank_addrs(found, 8787), ["192.168.1.24:8787", "192.168.1.30:8787", "10.44.3.9:8787", "172.17.0.1:8787"]);
    }

    #[test]
    fn hex_round_trips() {
        let k = random::<32>();
        assert_eq!(parse_hex::<32>(&hex(&k)), Some(k));
        assert_eq!(parse_hex::<32>("zz"), None);
        assert_eq!(parse_hex::<4>("0g00ff00"), None);
    }

    #[test]
    fn sealed_frames_open_only_with_the_key() {
        let (k, other) = (random::<32>(), random::<32>());
        let sealed = seal(&k, b"hello");
        assert_eq!(open(&k, &sealed).as_deref(), Some(&b"hello"[..]));
        assert_eq!(open(&other, &sealed), None);
        let mut tampered = sealed.clone();
        *tampered.last_mut().unwrap() ^= 1;
        assert_eq!(open(&k, &tampered), None);
    }

    #[test]
    fn pairing_then_frames_flow_both_ways() {
        let (host, host_rx) = endpoint();
        let (guest, guest_rx) = endpoint();
        let info = host.host_start(vec![]).unwrap();
        let joined = pair(&host, &guest, &info.code.to_lowercase().replace('-', " ")).expect("the code is case and dash tolerant");
        let (id, key) = joined.paired.clone().expect("a key came out of pairing");
        assert_eq!(id, hex(&key_id(&key)));
        let Event::Paired { id: host_id, key: host_key } = wait(&host_rx, |e| matches!(e, Event::Paired { .. })) else { unreachable!() };
        assert_eq!((host_id, host_key), (id, key));
        wait(&host_rx, |e| *e == Event::Joined);

        guest.send("from the guest").unwrap();
        assert_eq!(wait(&host_rx, |e| matches!(e, Event::Message(_))), Event::Message("from the guest".into()));
        assert_eq!(host.host_send("from the host"), 1);
        assert_eq!(wait(&guest_rx, |e| matches!(e, Event::Message(_))), Event::Message("from the host".into()));
        host.host_stop();
    }

    #[test]
    fn a_big_frame_gets_through() {
        let (host, host_rx) = endpoint();
        let (guest, _guest_rx) = endpoint();
        let info = host.host_start(vec![]).unwrap();
        pair(&host, &guest, &info.code).unwrap();
        let big = "x".repeat(3 * 1024 * 1024);
        guest.send(&big).unwrap();
        assert_eq!(wait(&host_rx, |e| matches!(e, Event::Message(_))), Event::Message(big));
        host.host_stop();
    }

    #[test]
    fn a_wrong_code_is_refused_and_nothing_is_remembered() {
        let (host, host_rx) = endpoint();
        let (guest, _g) = endpoint();
        host.host_start(vec![]).unwrap();
        let err = pair(&host, &guest, "AAAA-AAAA").unwrap_err();
        assert_eq!(err, "Wrong pairing code");
        assert_eq!(wait(&host_rx, |e| matches!(e, Event::Error(_))), Event::Error("Wrong pairing code".into()));
        assert!(lock(&host.host).keys.is_empty());
        assert_eq!(host.host_send("anyone?"), 0);
        host.host_stop();
    }

    #[test]
    fn a_paired_guest_can_come_back_and_a_stranger_cannot() {
        let (host, host_rx) = endpoint();
        let (guest, guest_rx) = endpoint();
        let info = host.host_start(vec![]).unwrap();
        let (id, key) = pair(&host, &guest, &info.code).unwrap().paired.unwrap();
        wait(&host_rx, |e| *e == Event::Joined);
        guest.close();
        wait(&host_rx, |e| matches!(e, Event::Disconnected { host: true, .. }));
        wait(&guest_rx, |e| matches!(e, Event::Disconnected { host: false, .. }));

        let known = Join::Known { id: parse_hex(&id).unwrap(), key };
        guest.connect(&host_addr(&host), known).expect("a known guest reconnects without the code");
        wait(&host_rx, |e| *e == Event::Joined);
        assert_eq!(host.host_send("welcome back"), 1);
        assert_eq!(wait(&guest_rx, |e| matches!(e, Event::Message(_))), Event::Message("welcome back".into()));

        // The same id with the wrong key, and an id the host never saw.
        let wrong = Join::Known { id: parse_hex(&id).unwrap(), key: random::<32>() };
        assert!(guest.connect(&host_addr(&host), wrong).unwrap_err().contains("try pairing again"));
        let unknown = Join::Known { id: random::<8>(), key };
        assert_eq!(guest.connect(&host_addr(&host), unknown).unwrap_err(), "That device isn't paired with this one");

        // A host that restarts keeps the guests it is told about and forgets the rest.
        host.host_start(vec![(id.clone(), key)]).unwrap();
        guest.connect(&host_addr(&host), Join::Known { id: parse_hex(&id).unwrap(), key }).unwrap();
        host.host_forget_guests();
        assert_eq!(
            guest.connect(&host_addr(&host), Join::Known { id: parse_hex(&id).unwrap(), key }).unwrap_err(),
            "That device isn't paired with this one"
        );
        host.host_stop();
    }

    #[test]
    fn stopping_frees_the_port_and_drops_guests() {
        let (host, _h) = endpoint();
        let (guest, guest_rx) = endpoint();
        let info = host.host_start(vec![]).unwrap();
        pair(&host, &guest, &info.code).unwrap();
        let addr = host_addr(&host);
        host.host_stop();
        wait(&guest_rx, |e| matches!(e, Event::Disconnected { host: false, .. }));
        // Nothing listens any more, and a new run gets a fresh code.
        assert!(guest.connect(&addr, Join::Pair { code: info.code.clone() }).is_err());
        let again = host.host_start(vec![]).unwrap();
        assert_ne!(again.code, info.code);
        host.host_stop();
    }

    #[test]
    fn junk_and_oversized_handshakes_are_refused() {
        let (host, host_rx) = endpoint();
        host.host_start(vec![]).unwrap();
        let mut s = TcpStream::connect(host_addr(&host)).unwrap();
        write_frame(&mut s, b"GET / HTTP/1.1").unwrap();
        let reply = read_frame(&mut s, MAX_HANDSHAKE_FRAME).unwrap();
        assert_eq!(as_err(&reply).as_deref(), Some("Not a Homeroom sync connection"));
        wait(&host_rx, |e| matches!(e, Event::Error(_)));
        // A length prefix far past the handshake limit is dropped without reading the body.
        let mut s = TcpStream::connect(host_addr(&host)).unwrap();
        s.write_all(&(1_000_000u32).to_be_bytes()).unwrap();
        assert!(matches!(wait(&host_rx, |e| matches!(e, Event::Error(_))), Event::Error(m) if m.contains("handshake")));
        host.host_stop();
    }

    #[test]
    fn a_bad_address_says_so() {
        let (guest, _g) = endpoint();
        let err = guest.connect("not an address", Join::Pair { code: "AAAA-AAAA".into() }).unwrap_err();
        assert!(err.contains("isn't an address"), "{err}");
        assert_eq!(guest.send("x").unwrap_err(), "Not connected");
    }
}
