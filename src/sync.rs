//! LAN sync, app side: pairing, what to send and what to do with what arrives. The wire and the
//! crypto are in `sync_net.rs`, the merge rules in `merge.rs`, the Settings card in `sync_ui.rs`.
//!
//! Two devices pair once (one shows a code, the other types it in); after that the guest keeps a
//! connection open to the host and **both sides push every change as it happens**. Messages are small
//! JSON envelopes, the same ones the old app used:
//!
//! * `push` — union-merge my data into yours; answer with a push of your own only if yours holds
//!   something I'm missing (the fingerprint check is what ends the exchange).
//! * `seed` — replace your data with mine (the first-sync "keep only this device").
//! * `want` / `peek` — "what do you hold?" / "this, for information only" (the first-sync question).
//!
//! The pairing (keys, addresses, switches) lives in `sync.json` beside the data file, never in the
//! data itself, so it can never travel to another device or into a backup.
//!
//! Everything slow runs on worker threads. They hand results back as closures through an inbox that
//! the UI thread drains ([`State::sync_drain`]); the real app wakes it through [`crate::HANDLE`],
//! tests call it themselves.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use rune::TextEdit;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::backup;
use crate::merge::{self, fingerprint};
use crate::model::Data;
use crate::settings::write_atomic;
use crate::sync_net::{self as net, Connected, Event, HostInfo, Join, Net};
use crate::{HANDLE, State, wall_ms};

/// Edits are sent this long after the last one, so typing or a run of toggles is one push.
const PUSH_DEBOUNCE_MS: i64 = 500;
/// Don't redial a host that just failed to answer for this long.
const RECONNECT_COOLDOWN: Duration = Duration::from_secs(10);
/// The first-sync question waits this long, then keeps both.
const CHOICE_TIMEOUT_MS: i64 = 180_000;

type Done = Box<dyn FnOnce(&mut State) + Send>;

/// The device this one is a guest of.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct GuestLink {
    pub addr: String,
    /// Key id and key, hex.
    pub id: String,
    pub key: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct HostKey {
    pub id: String,
    pub key: String,
}

/// What survives a restart.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub(crate) struct Cfg {
    /// Connect and sync when the app opens.
    pub auto_sync: bool,
    /// This device listens for guests (restarted when the app opens).
    pub hosting: bool,
    pub guest: Option<GuestLink>,
    /// Guests that paired with this device while it was hosting.
    pub host_keys: Vec<HostKey>,
    pub last_sync: Option<i64>,
}

impl Default for Cfg {
    fn default() -> Self {
        Cfg { auto_sync: true, hosting: false, guest: None, host_keys: Vec::new(), last_sync: None }
    }
}

/// The first-sync question: both devices may hold data, so which to keep?
#[derive(Clone, Debug)]
pub(crate) struct Prompt {
    /// What the other device holds, once it answered `want`.
    pub remote: Option<Data>,
    pub(crate) until: i64,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Choice {
    Both,
    ThisDevice,
    OtherDevice,
}

/// A message for the sender thread, in order.
struct Out {
    payload: String,
    link: Option<GuestLink>,
    /// The user pressed Sync now (says so when it fails).
    manual: bool,
}

pub(crate) struct Link {
    pub cfg: Cfg,
    cfg_path: Option<PathBuf>,
    net: Arc<Net>,
    inbox: Receiver<Done>,
    inbox_tx: Sender<Done>,
    out: Option<Sender<Out>>,
    /// Listening: what to show the joining device.
    pub host: Option<HostInfo>,
    pub host_starting: bool,
    pub host_conns: usize,
    pub guest_up: bool,
    guest_epoch: u64,
    /// "Connecting…" / "Syncing…" while the user waits.
    pub busy: Option<&'static str>,
    pub error: Option<String>,
    pub prompt: Option<Prompt>,
    /// When the next debounced push goes out.
    pub push_due: Option<i64>,
    pub(crate) opened: bool,
    /// Which of the host's addresses the QR code carries.
    pub qr_idx: usize,
    /// The join form.
    pub addr_in: TextEdit,
    pub code_in: TextEdit,
}

fn wake() {
    if let Some(h) = HANDLE.get() {
        h.update_if(|s: &mut State, _| s.sync_drain());
    }
}

impl Link {
    /// `path`: the data file; the pairing is `sync.json` beside it. `port` 0 = any (tests).
    pub(crate) fn new(path: Option<&std::path::Path>, port: u16) -> Link {
        let cfg_path = path.map(|p| p.with_file_name("sync.json"));
        let cfg = cfg_path
            .as_deref()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default();
        let (inbox_tx, inbox) = channel::<Done>();
        let sink_tx = std::sync::Mutex::new(inbox_tx.clone());
        let sink: net::Sink = Arc::new(move |e: Event| {
            let tx = sink_tx.lock().unwrap_or_else(|p| p.into_inner());
            let _ = tx.send(Box::new(move |s: &mut State| s.sync_event(e)));
            drop(tx);
            wake();
        });
        Link {
            cfg,
            cfg_path,
            net: Net::new(sink, port),
            inbox,
            inbox_tx,
            out: None,
            host: None,
            host_starting: false,
            host_conns: 0,
            guest_up: false,
            guest_epoch: 0,
            busy: None,
            error: None,
            prompt: None,
            push_due: None,
            opened: false,
            qr_idx: 0,
            addr_in: TextEdit::new(""),
            code_in: TextEdit::new(""),
        }
    }

    /// Whether anything is paired or listening, so edits should be pushed.
    pub(crate) fn active(&self) -> bool {
        self.cfg.guest.is_some() || self.host.is_some() || self.cfg.hosting
    }

    #[cfg(test)]
    pub(crate) fn host_port(&self) -> u16 {
        self.net.host_port()
    }

    pub(crate) fn paired(&self) -> bool {
        self.cfg.guest.is_some() || !self.cfg.host_keys.is_empty()
    }

    fn save(&self) {
        if let (Some(path), Ok(json)) = (&self.cfg_path, serde_json::to_string_pretty(&self.cfg)) {
            write_atomic(path, &json);
        }
    }

    fn start_sender(&mut self) -> &Sender<Out> {
        self.out.get_or_insert_with(|| {
            let (tx, rx) = channel::<Out>();
            let (net, done) = (self.net.clone(), self.inbox_tx.clone());
            std::thread::spawn(move || sender(&net, rx, &done));
            tx
        })
    }
}

/// Delivers queued messages in order: to the guests this device hosts, and to its own host,
/// quietly redialling that one if the link dropped.
fn sender(net: &Arc<Net>, rx: Receiver<Out>, done: &Sender<Done>) {
    let mut last_fail: Option<Instant> = None;
    for Out { payload, link, manual } in rx {
        let mut sent = net.host_send(&payload) > 0;
        let mut epoch = None;
        let mut error = None;
        if let Some(l) = link {
            if manual {
                // "Sync now" must prove the link: after a Wi-Fi change an old connection can look
                // fine while writes vanish, so dial afresh (no cooldown) and send over that.
                net.close();
                match connect_known(net, &l) {
                    Ok(c) => {
                        last_fail = None;
                        epoch = Some(c.epoch);
                        sent |= net.send(&payload).is_ok();
                    }
                    Err(e) => {
                        last_fail = Some(Instant::now());
                        error = Some(e);
                    }
                }
            } else if net.send(&payload).is_ok() {
                sent = true;
            } else if last_fail.is_none_or(|t| t.elapsed() > RECONNECT_COOLDOWN) {
                match connect_known(net, &l) {
                    Ok(c) => {
                        last_fail = None;
                        epoch = Some(c.epoch);
                        sent |= net.send(&payload).is_ok();
                    }
                    Err(_) => last_fail = Some(Instant::now()),
                }
            }
        }
        let _ = done.send(Box::new(move |s: &mut State| s.sync_delivered(manual, sent, epoch, error)));
        wake();
    }
}

fn connect_known(net: &Arc<Net>, l: &GuestLink) -> Result<Connected, String> {
    let id = net::parse_hex::<8>(&l.id).ok_or("The stored pairing is damaged — pair again")?;
    let key = net::parse_hex::<32>(&l.key).ok_or("The stored pairing is damaged — pair again")?;
    net.connect(&l.addr, Join::Known { id, key })
}

/// `192.168.1.5` → `192.168.1.5:8787`; anything with a port is left alone.
pub(crate) fn normalize_addr(s: &str) -> String {
    let s = s.trim();
    if s.is_empty() || s.contains(':') { s.to_string() } else { format!("{s}:{}", net::PORT) }
}

/// What the host's QR code holds, and what a phone's camera app opens Homeroom with.
pub(crate) fn pairing_link(addr: &str, code: &str) -> String {
    format!("homeroom-sync://pair?addr={addr}&code={code}")
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let hex = |c: u8| (c as char).to_digit(16);
        match (b[i], b.get(i + 1).copied().and_then(hex), b.get(i + 2).copied().and_then(hex)) {
            (b'%', Some(h), Some(l)) => {
                out.push((h * 16 + l) as u8);
                i += 3;
            }
            (c, ..) => {
                out.push(c);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The address and code in a pairing link, if it is one and both look right (an IP address, so a
/// stray link can't send the app to a host name; eight characters of code).
pub(crate) fn parse_pairing_link(text: &str) -> Option<(String, String)> {
    let text = text.trim();
    let head = "homeroom-sync://pair?";
    let query = text.get(..head.len()).filter(|h| h.eq_ignore_ascii_case(head)).map(|_| &text[head.len()..])?;
    let (mut addr, mut code) = (None, None);
    for pair in query.split('&') {
        match pair.split_once('=') {
            Some(("addr", v)) => addr = Some(percent_decode(v)),
            Some(("code", v)) => code = Some(percent_decode(v)),
            _ => {}
        }
    }
    let addr = normalize_addr(&addr?);
    addr.parse::<std::net::SocketAddr>().ok()?;
    let code = code?;
    (net::norm_code(&code).len() == 8).then_some((addr, code))
}

fn envelope(t: &str, data: Option<&Data>) -> String {
    match data {
        Some(d) => json!({ "t": t, "data": d }),
        None => json!({ "t": t }),
    }
    .to_string()
}

impl State {
    // -------------------------------------------------------------- plumbing

    /// Runs what the worker threads handed over (on the UI thread).
    pub(crate) fn sync_drain(&mut self) -> bool {
        let mut ran = false;
        while let Ok(job) = self.sync.inbox.try_recv() {
            job(self);
            ran = true;
        }
        ran
    }

    /// Runs `work` on a thread, then `done` with its result on the UI thread.
    fn sync_spawn<T: Send + 'static>(
        &self,
        work: impl FnOnce(Arc<Net>) -> T + Send + 'static,
        done: impl FnOnce(&mut State, T) + Send + 'static,
    ) {
        let (net, tx) = (self.sync.net.clone(), self.sync.inbox_tx.clone());
        std::thread::spawn(move || {
            let result = work(net);
            let _ = tx.send(Box::new(move |s: &mut State| done(s, result)));
            wake();
        });
    }

    fn sync_enqueue(&mut self, payload: String, manual: bool) {
        let link = self.sync.cfg.guest.clone();
        // The sender thread only ever stops when the app does.
        let _ = self.sync.start_sender().send(Out { payload, link, manual });
    }

    fn sync_deliver_data(&mut self, t: &str, manual: bool) {
        let payload = envelope(t, Some(&self.data));
        self.sync_enqueue(payload, manual);
    }

    /// Called by `persist()`: a local edit is waiting to go out.
    pub(crate) fn sync_changed(&mut self) {
        if self.sync.active() && self.sync.prompt.is_none() {
            self.sync.push_due = Some(wall_ms() + PUSH_DEBOUNCE_MS);
        }
    }

    /// Once per timer tick: the debounced push, the first-sync deadline and the work of opening
    /// the app. Returns when to look again.
    pub(crate) fn sync_poll(&mut self, now: i64) -> Option<i64> {
        if !self.sync.opened {
            self.sync.opened = true;
            self.sync_on_open();
        }
        if self.sync.prompt.as_ref().is_some_and(|p| now >= p.until) {
            self.sync_choose(Choice::Both);
        }
        match self.sync.push_due {
            Some(due) if now >= due => {
                self.sync.push_due = None;
                self.sync_push();
                None
            }
            due => due,
        }
    }

    /// Hosting resumes, and a paired guest quietly connects and pushes (changes made elsewhere while
    /// this device was closed arrive; an open link keeps later edits flowing).
    fn sync_on_open(&mut self) {
        if self.sync.cfg.hosting {
            self.sync_host_start();
        }
        if let (true, Some(link)) = (self.sync.cfg.auto_sync, self.sync.cfg.guest.clone()) {
            self.sync_spawn(
                move |net| connect_known(&net, &link),
                |s, res| {
                    if let Ok(c) = res {
                        s.sync.guest_up = true;
                        s.sync.guest_epoch = c.epoch;
                        s.sync_push();
                    }
                },
            );
        }
    }

    /// Sends my data to whoever is connected (a guest dials its host again if needed).
    pub(crate) fn sync_push(&mut self) {
        if self.sync.prompt.is_some() || !self.sync.active() {
            return;
        }
        self.sync_deliver_data("push", false);
    }

    pub(crate) fn sync_delivered(&mut self, manual: bool, sent: bool, epoch: Option<u64>, error: Option<String>) {
        if let Some(e) = epoch {
            self.sync.guest_up = true;
            self.sync.guest_epoch = e;
        }
        if manual {
            self.sync.busy = None;
            if sent {
                self.toast = Some("Synced".into());
            } else {
                self.sync.error = Some(error.unwrap_or_else(|| "Couldn't reach the other device".into()));
            }
        }
        if sent {
            self.sync.cfg.last_sync = Some(wall_ms());
            self.sync.save();
        }
    }

    // ---------------------------------------------------------------- events

    pub(crate) fn sync_event(&mut self, e: Event) {
        match e {
            Event::Message(payload) => self.sync_message(&payload),
            Event::Paired { id, key } => {
                if !self.sync.cfg.host_keys.iter().any(|k| k.id == id) {
                    self.sync.cfg.host_keys.push(HostKey { id, key: net::hex(&key) });
                    self.sync.save();
                }
            }
            Event::Joined => {
                self.sync.host_conns += 1;
                self.sync_push(); // catch the guest up at once
            }
            Event::Disconnected { host: true, .. } => self.sync.host_conns = self.sync.host_conns.saturating_sub(1),
            Event::Disconnected { host: false, epoch } => {
                if epoch == self.sync.guest_epoch {
                    self.sync.guest_up = false;
                }
            }
            Event::Error(m) => self.sync.error = Some(m),
        }
    }

    fn sync_message(&mut self, payload: &str) {
        let Ok(Value::Object(mut msg)) = serde_json::from_str::<Value>(payload) else { return };
        let data = msg.remove("data").and_then(merge::parse_data);
        // While the first-sync question is open this device's data stays as it is, so the answer
        // means what it says.
        let asking = self.sync.prompt.is_some();
        match msg.get("t").and_then(Value::as_str) {
            Some("push") if !asking => {
                if let Some(remote) = data {
                    self.sync_handle_push(&remote);
                }
            }
            Some("seed") if !asking => {
                if let Some(remote) = data {
                    self.sync_replace_with(remote, "Replaced by the other device's data");
                }
            }
            Some("want") => {
                // The pairing device asks what we hold (its first-sync question).
                if self.sync.host.is_some() {
                    self.sync_deliver_data("peek", false);
                }
            }
            Some("peek") => {
                if let (Some(p), Some(remote)) = (self.sync.prompt.as_mut(), data) {
                    p.remote = Some(remote);
                }
            }
            _ => {}
        }
    }

    /// Merges a push; answers only if the sender is missing something.
    fn sync_handle_push(&mut self, remote: &Data) {
        let merged = merge::merge(&self.data, remote, wall_ms());
        let fp = fingerprint(&merged);
        let changed_here = fp != fingerprint(&self.data);
        let peer_lacks = fp != fingerprint(remote);
        if changed_here {
            self.sync_adopt(merged);
            self.sync.cfg.last_sync = Some(wall_ms());
            self.sync.save();
        }
        if peer_lacks {
            self.sync_deliver_data("push", false);
        }
    }

    /// Takes data that came from a peer. Unlike an edit it doesn't bump `rev` (this device didn't
    /// author it, and a newer `rev` would win the next settings conflict) and isn't pushed back.
    fn sync_adopt(&mut self, merged: Data) {
        self.data = merged;
        self.sync_reconcile_views();
        self.recheck = true;
        self.write_data();
    }

    /// Closes sheets and filters that point at things a sync just removed.
    fn sync_reconcile_views(&mut self) {
        let d = &self.data;
        let no_subject = |id: &str| d.subject(id).is_none();
        let hw_stale = self.form.as_ref().is_some_and(|f| f.target.as_deref().is_some_and(|id| d.find(id).is_none()) || no_subject(&f.subject_id));
        let ex_stale = self.eform.as_ref().is_some_and(|f| f.target.as_deref().is_some_and(|id| d.find_exam(id).is_none()) || no_subject(&f.subject_id));
        let pe_stale = self.pform.as_ref().is_some_and(|f| f.target.as_deref().is_some_and(|id| d.find_period(id).is_none()) || no_subject(&f.subject_id));
        let su_stale = self.sform.as_ref().is_some_and(|f| f.target.as_deref().is_some_and(no_subject));
        let filter_stale = self.subject_filter.as_deref().is_some_and(no_subject);
        let exam_filter_stale = self.exam_subject.as_deref().is_some_and(no_subject);
        let att_stale = self.att_subject.as_deref().is_some_and(no_subject);
        if hw_stale {
            self.sheet_open = false;
            self.form = None;
        }
        if ex_stale {
            self.exam_sheet = false;
            self.eform = None;
        }
        if pe_stale {
            self.period_sheet = false;
            self.pform = None;
        }
        if su_stale {
            self.subject_sheet = false;
            self.sform = None;
        }
        if filter_stale {
            self.subject_filter = None;
        }
        if exam_filter_stale {
            self.exam_subject = None;
        }
        if att_stale {
            self.att_subject = None;
        }
    }

    /// Replaces this device's data with `incoming` the way a backup import does (what it lacks is
    /// tombstoned), keeping the old data as `homework.before-sync.json`.
    fn sync_replace_with(&mut self, incoming: Data, toast: &str) {
        if let Some(path) = &self.path {
            write_atomic(&path.with_file_name("homework.before-sync.json"), &self.data.to_json());
        }
        self.data = backup::apply(&self.data, incoming, wall_ms());
        self.forget_open_views();
        self.recheck = true;
        self.persist();
        self.toast = Some(toast.into());
    }

    // ------------------------------------------------------------- host side

    pub(crate) fn sync_host_start(&mut self) {
        if self.sync.host_starting {
            return;
        }
        self.sync.host_starting = true;
        self.sync.error = None;
        let keys: Vec<(String, net::Key32)> =
            self.sync.cfg.host_keys.iter().filter_map(|k| Some((k.id.clone(), net::parse_hex(&k.key)?))).collect();
        self.sync_spawn(
            move |net| net.host_start(keys),
            |s, res| {
                s.sync.host_starting = false;
                match res {
                    Ok(info) => {
                        s.sync.host = Some(info);
                        s.sync.cfg.hosting = true;
                    }
                    Err(e) => {
                        s.sync.error = Some(e);
                        s.sync.cfg.hosting = false;
                    }
                }
                s.sync.save();
            },
        );
    }

    pub(crate) fn sync_host_stop(&mut self) {
        self.sync.net.host_stop();
        self.sync.host = None;
        self.sync.host_conns = 0;
        self.sync.cfg.hosting = false;
        self.sync.error = None;
        self.sync.save();
    }

    // ------------------------------------------------------------ guest side

    /// "Pair & sync": dial the address, prove the code, then sync (asking first if both sides hold data).
    pub(crate) fn sync_pair(&mut self) {
        if self.sync.busy.is_some() {
            return;
        }
        let addr = normalize_addr(&self.sync.addr_in.text);
        let code = self.sync.code_in.text.trim().to_string();
        if addr.is_empty() || code.is_empty() {
            self.sync.error = Some("Enter the address and the code shown on the other device".into());
            return;
        }
        let was_paired = self.sync.cfg.guest.is_some();
        self.sync.error = None;
        self.sync.busy = Some("Connecting…");
        let dial = addr.clone();
        self.sync_spawn(
            move |net| net.connect(&dial, Join::Pair { code }),
            move |s, res| s.sync_paired(addr, was_paired, res),
        );
    }

    fn sync_paired(&mut self, addr: String, was_paired: bool, res: Result<Connected, String>) {
        self.sync.busy = None;
        let c = match res {
            Ok(c) => c,
            Err(e) => {
                self.sync.error = Some(e);
                return;
            }
        };
        let Some((id, key)) = c.paired else {
            self.sync.error = Some("Pairing failed".into());
            return;
        };
        self.sync.cfg.guest = Some(GuestLink { addr, id, key: net::hex(&key) });
        self.sync.guest_up = true;
        self.sync.guest_epoch = c.epoch;
        self.sync.addr_in = TextEdit::new("");
        self.sync.code_in = TextEdit::new("");
        self.sync.save();
        if !was_paired && merge::has_content(&self.data) {
            // The first time, and both devices may hold data: ask what to keep.
            self.sync.prompt = Some(Prompt { remote: None, until: wall_ms() + CHOICE_TIMEOUT_MS });
            self.sync_enqueue(envelope("want", None), false);
        } else {
            self.sync_deliver_data("push", false);
            self.toast = Some("Paired and synced".into());
        }
    }

    /// The answer to the first-sync question.
    pub(crate) fn sync_choose(&mut self, choice: Choice) {
        let Some(prompt) = self.sync.prompt.take() else { return };
        match (choice, prompt.remote) {
            (Choice::ThisDevice, _) => {
                self.sync_deliver_data("seed", false);
                self.toast = Some("Paired — kept only this device".into());
            }
            (Choice::OtherDevice, Some(remote)) => {
                self.sync_replace_with(remote, "Paired — kept only the other device");
            }
            // "Only the other device" before its data arrived can't be done: keep both.
            (Choice::Both | Choice::OtherDevice, _) => {
                self.sync_deliver_data("push", false);
                self.toast = Some("Paired — kept both".into());
            }
        }
    }

    /// A pairing link arrived (the phone's camera opened the app from the host's QR code): fill in
    /// the join form and let the person confirm. It doesn't pair by itself: a QR code from someone
    /// else's screen would otherwise send this device's data to their host.
    pub(crate) fn open_sync_link(&mut self, text: &str) {
        let Some((addr, code)) = parse_pairing_link(text) else {
            self.toast = Some("That isn't a Homeroom pairing code".into());
            return;
        };
        if self.tab != crate::Tab::Settings {
            self.prev_tab = self.tab;
            self.tab = crate::Tab::Settings;
        }
        if self.sync.cfg.guest.is_some() {
            self.toast = Some("This device is already paired: unpair it in Settings → Sync first".into());
            return;
        }
        if self.sync.host.is_some() {
            self.sync_host_stop();
        }
        self.sync.addr_in = TextEdit::new(addr);
        self.sync.code_in = TextEdit::new(code);
        self.sync.error = None;
        self.toast = Some("Pairing details filled in: check them and tap Pair & sync".into());
    }

    /// A link Kotlin left in `sync-link.txt`.
    pub(crate) fn check_sync_link(&mut self) {
        let Some(file) = self.path.as_ref().map(|p| p.with_file_name("sync-link.txt")) else { return };
        let Ok(text) = std::fs::read_to_string(&file) else { return };
        let _ = std::fs::remove_file(&file);
        self.open_sync_link(&text);
    }

    pub(crate) fn sync_now(&mut self) {
        if self.sync.busy.is_some() || self.sync.prompt.is_some() {
            return;
        }
        if self.sync.cfg.guest.is_none() {
            self.sync.error = Some("Pair with the other device first".into());
            return;
        }
        self.sync.error = None;
        self.sync.busy = Some("Syncing…");
        self.sync_deliver_data("push", true);
    }

    pub(crate) fn sync_set_auto(&mut self, on: bool) {
        self.sync.cfg.auto_sync = on;
        self.sync.save();
    }

    /// Forgets the pairing on both roles: this device's host, and the guests it trusted.
    pub(crate) fn sync_unpair(&mut self) {
        self.sync.net.close();
        self.sync.net.host_forget_guests();
        self.sync.cfg.guest = None;
        self.sync.cfg.host_keys.clear();
        self.sync.cfg.last_sync = None;
        self.sync.guest_up = false;
        self.sync.host_conns = 0;
        self.sync.prompt = None;
        self.sync.error = None;
        self.sync.save();
        self.toast = Some("Pairing cleared".into());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::date::Date;
    use crate::model::{Draft, Priority, Stamp, sample};

    fn today() -> Date {
        Date::parse("2026-12-17").unwrap()
    }

    /// A device with its own sync endpoint on a free port.
    fn device(data: Data) -> State {
        let mut s = State::new(data, today(), None);
        s.sync = Link::new(None, 0);
        s
    }

    fn two_devices() -> (State, State) {
        let mut a = device(sample(today()));
        let mut b = device(sample(today()));
        // Same starting point; each then changes something of its own.
        b.data.rev = a.data.rev;
        b.seq = 1000; // ids come from the clock and this counter: keep the two devices' apart
        a.sync_host_start();
        pump(&mut a, &mut b, |a, _| a.sync.host.is_some());
        (a, b)
    }

    /// Runs both devices' inboxes and timers until `done`, like the app's loop would.
    fn pump(a: &mut State, b: &mut State, done: impl Fn(&State, &State) -> bool) {
        let start = Instant::now();
        loop {
            a.sync_drain();
            b.sync_drain();
            let now = wall_ms();
            a.sync_poll(now);
            b.sync_poll(now);
            if done(a, b) {
                return;
            }
            assert!(start.elapsed() < Duration::from_secs(10), "timed out waiting\nA: {:?}\nB: {:?}", a.sync.error, b.sync.error);
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    fn join(a: &mut State, b: &mut State) {
        let info = a.sync.host.clone().unwrap();
        b.sync.addr_in = TextEdit::new(format!("127.0.0.1:{}", a.sync.net.host_port()));
        b.sync.code_in = TextEdit::new(info.code);
        b.sync_pair();
        pump(a, b, |_, b| b.sync.busy.is_none());
    }

    /// Pairs, answers the first-sync question with "keep both" and waits until the devices agree.
    fn join_keeping_both(a: &mut State, b: &mut State) {
        join(a, b);
        pump(a, b, |_, b| b.sync.prompt.as_ref().is_some_and(|p| p.remote.is_some()));
        b.sync_choose(Choice::Both);
        pump(a, b, |a, b| same(a, b) && a.sync.host_conns == 1 && b.sync.guest_up);
    }

    fn same(a: &State, b: &State) -> bool {
        fingerprint(&a.data) == fingerprint(&b.data)
    }

    fn add_homework(s: &mut State, title: &str) -> String {
        let subject = s.data.subjects[0].id.clone();
        let now = s.stamp();
        let id = s.data.add(
            Draft {
                subject_id: subject,
                title: title.into(),
                notes: String::new(),
                due_date: Date::parse("2026-12-20").unwrap(),
                priority: Priority::Medium,
                reminder_days_before: None,
            },
            now,
        );
        s.persist();
        id
    }

    #[test]
    fn first_pairing_asks_then_keeps_both() {
        let (mut a, mut b) = two_devices();
        add_homework(&mut a, "only on the host");
        add_homework(&mut b, "only on the guest");
        join(&mut a, &mut b);
        assert!(b.sync.cfg.guest.is_some(), "{:?}", b.sync.error);
        assert!(b.sync.prompt.is_some(), "both hold data, so it asks");
        pump(&mut a, &mut b, |_, b| b.sync.prompt.as_ref().is_some_and(|p| p.remote.is_some()));
        let seen = b.sync.prompt.as_ref().unwrap().remote.as_ref().unwrap().homework.len();
        assert_eq!(seen, a.data.homework.len());
        // While it asks, nothing from the other side is applied.
        let before = b.data.clone();
        b.sync_message(&envelope("push", Some(&a.data)));
        assert_eq!(b.data, before);

        b.sync_choose(Choice::Both);
        pump(&mut a, &mut b, |a, b| same(a, b) && a.data.homework.len() == sample(today()).homework.len() + 2);
        assert!(a.sync.host_conns == 1 && b.sync.guest_up);
        a.sync_host_stop();
    }

    #[test]
    fn an_empty_guest_just_receives() {
        let (mut a, mut b) = two_devices();
        b.data = Data::default();
        b.data.normalize();
        join(&mut a, &mut b);
        assert!(b.sync.prompt.is_none(), "nothing to lose, so no question");
        pump(&mut a, &mut b, same);
        assert!(!b.data.subjects.is_empty());
        a.sync_host_stop();
    }

    #[test]
    fn keeping_only_this_device_replaces_the_other() {
        let (mut a, mut b) = two_devices();
        add_homework(&mut a, "host extra");
        add_homework(&mut b, "guest extra");
        join(&mut a, &mut b);
        pump(&mut a, &mut b, |_, b| b.sync.prompt.as_ref().is_some_and(|p| p.remote.is_some()));
        b.sync_choose(Choice::ThisDevice);
        pump(&mut a, &mut b, same);
        assert!(a.data.homework.iter().all(|h| h.title != "host extra"));
        assert!(a.data.homework.iter().any(|h| h.title == "guest extra"));
        a.sync_host_stop();
    }

    #[test]
    fn keeping_only_the_other_device_replaces_this_one() {
        let (mut a, mut b) = two_devices();
        add_homework(&mut a, "host extra");
        add_homework(&mut b, "guest extra");
        join(&mut a, &mut b);
        pump(&mut a, &mut b, |_, b| b.sync.prompt.as_ref().is_some_and(|p| p.remote.is_some()));
        b.sync_choose(Choice::OtherDevice);
        pump(&mut a, &mut b, same);
        assert!(b.data.homework.iter().any(|h| h.title == "host extra"));
        assert!(b.data.homework.iter().all(|h| h.title != "guest extra"));
        a.sync_host_stop();
    }

    #[test]
    fn edits_and_deletions_flow_both_ways_without_echoing() {
        let (mut a, mut b) = two_devices();
        join_keeping_both(&mut a, &mut b);

        let id = add_homework(&mut b, "typed on the guest");
        pump(&mut a, &mut b, |a, b| same(a, b) && a.data.find(&id).is_some());
        assert_eq!(a.data.rev, b.data.rev, "applying a peer's data keeps its rev, so it can't win later conflicts");

        let now = a.stamp();
        a.data.delete(&id, now);
        a.persist();
        pump(&mut a, &mut b, |a, b| same(a, b) && b.data.find(&id).is_none());
        assert!(b.data.tombstones.iter().any(|t| t.id == id));

        // Quiet again: nothing keeps bouncing.
        std::thread::sleep(Duration::from_millis(300));
        pump(&mut a, &mut b, |a, b| a.sync.push_due.is_none() && b.sync.push_due.is_none());
        assert!(same(&a, &b));
        a.sync_host_stop();
    }

    #[test]
    fn sync_now_dials_afresh_and_only_then_says_synced() {
        let (mut a, mut b) = two_devices();
        join_keeping_both(&mut a, &mut b);
        let epoch = b.sync.guest_epoch;
        b.toast = None;
        b.sync_now();
        pump(&mut a, &mut b, |_, b| b.sync.busy.is_none());
        assert_eq!(b.toast.as_deref(), Some("Synced"));
        assert!(b.sync.guest_epoch > epoch, "a new connection, not the old one");
        assert!(b.sync.error.is_none());
        a.sync_host_stop();
    }

    #[test]
    fn a_dropped_link_is_redialled_for_the_next_edit() {
        let (mut a, mut b) = two_devices();
        join_keeping_both(&mut a, &mut b);
        b.sync.net.close();
        pump(&mut a, &mut b, |a, b| a.sync.host_conns == 0 && !b.sync.guest_up);
        let id = add_homework(&mut b, "after the drop");
        pump(&mut a, &mut b, |a, b| a.data.find(&id).is_some() && b.sync.guest_up);
        a.sync_host_stop();
    }

    #[test]
    fn a_wrong_code_shows_the_reason_and_pairs_nothing() {
        let (mut a, mut b) = two_devices();
        b.sync.addr_in = TextEdit::new(format!("127.0.0.1:{}", a.sync.net.host_port()));
        b.sync.code_in = TextEdit::new("AAAA-AAAA");
        b.sync_pair();
        pump(&mut a, &mut b, |_, b| b.sync.busy.is_none());
        assert_eq!(b.sync.error.as_deref(), Some("Wrong pairing code"));
        assert!(b.sync.cfg.guest.is_none() && a.sync.cfg.host_keys.is_empty());
        a.sync_host_stop();
    }

    #[test]
    fn unpairing_forgets_both_roles() {
        let (mut a, mut b) = two_devices();
        join_keeping_both(&mut a, &mut b);
        assert!(!a.sync.cfg.host_keys.is_empty());
        a.sync_unpair();
        assert!(a.sync.cfg.host_keys.is_empty());
        pump(&mut a, &mut b, |_, b| !b.sync.guest_up);
        b.sync_now();
        pump(&mut a, &mut b, |_, b| b.sync.busy.is_none());
        assert_eq!(b.sync.error.as_deref(), Some("That device isn't paired with this one"), "the real reason is shown");
        b.sync_unpair();
        assert!(b.sync.cfg.guest.is_none());
        a.sync_host_stop();
    }

    #[test]
    fn open_views_that_lose_their_record_close_but_others_stay() {
        let mut s = device(sample(today()));
        let hw = s.data.homework[0].id.clone();
        let other = s.data.homework[1].id.clone();
        s.open_sheet(Some(hw.clone()));
        let mut remote = s.data.clone();
        remote.homework.retain(|h| h.id != other);
        remote.tombstones.push(crate::model::Tombstone { id: other, at: wall_ms() });
        s.sync_handle_push(&remote);
        assert!(s.form.is_some(), "an unrelated removal leaves the open sheet alone");
        let mut gone = s.data.clone();
        gone.homework.retain(|h| h.id != hw);
        gone.tombstones.push(crate::model::Tombstone { id: hw, at: wall_ms() });
        s.sync_handle_push(&gone);
        assert!(s.form.is_none() && !s.sheet_open);
    }

    #[test]
    fn the_pairing_is_remembered_in_its_own_file() {
        let dir = std::env::temp_dir().join(format!("homeroom-sync-test-{}", std::process::id()));
        let path = dir.join("homework.json");
        let mut l = Link::new(Some(&path), 0);
        assert!(l.cfg.auto_sync && l.cfg.guest.is_none());
        l.cfg.guest = Some(GuestLink { addr: "10.0.0.2:8787".into(), id: "aa".into(), key: "bb".into() });
        l.cfg.hosting = true;
        l.save();
        let back = Link::new(Some(&path), 0);
        assert_eq!(back.cfg, l.cfg);
        assert!(dir.join("sync.json").exists());
        let _ = std::fs::remove_dir_all(&dir);
        // Nothing of it is in what gets exported or synced.
        let exported = backup::export(&sample(today()), 0);
        assert!(!exported.contains("hostKeys") && !exported.contains("autoSync"));
    }

    #[test]
    fn pairing_links_round_trip_and_refuse_nonsense() {
        let link = pairing_link("192.168.1.24:8787", "K7QM-3WTE");
        assert_eq!(link, "homeroom-sync://pair?addr=192.168.1.24:8787&code=K7QM-3WTE");
        assert_eq!(parse_pairing_link(&link), Some(("192.168.1.24:8787".into(), "K7QM-3WTE".into())));
        // The old app percent-encoded; a bare IP gets the default port; case and spaces don't matter.
        assert_eq!(
            parse_pairing_link(" HOMEROOM-SYNC://pair?addr=10.0.0.2%3A9000&code=k7qm%2D3wte\n"),
            Some(("10.0.0.2:9000".into(), "k7qm-3wte".into()))
        );
        assert_eq!(parse_pairing_link("homeroom-sync://pair?addr=10.0.0.2&code=K7QM3WTE").unwrap().0, "10.0.0.2:8787");
        for bad in [
            "",
            "https://example.com/?addr=10.0.0.2&code=K7QM-3WTE",
            "homeroom-sync://pair?addr=10.0.0.2",
            "homeroom-sync://pair?code=K7QM-3WTE",
            "homeroom-sync://pair?addr=evil.example.com:8787&code=K7QM-3WTE",
            "homeroom-sync://pair?addr=10.0.0.2&code=SHORT",
        ] {
            assert_eq!(parse_pairing_link(bad), None, "{bad}");
        }
    }

    #[test]
    fn a_pairing_link_fills_the_form_but_never_pairs_by_itself() {
        let mut s = device(sample(today()));
        s.tab = crate::Tab::Today;
        s.open_sync_link("homeroom-sync://pair?addr=192.168.1.24:8787&code=K7QM-3WTE");
        assert!(s.tab == crate::Tab::Settings);
        assert_eq!(s.sync.addr_in.text, "192.168.1.24:8787");
        assert_eq!(s.sync.code_in.text, "K7QM-3WTE");
        assert!(s.sync.busy.is_none() && s.sync.cfg.guest.is_none());
        s.open_sync_link("homeroom-sync://pair?addr=nope");
        assert_eq!(s.toast.as_deref(), Some("That isn't a Homeroom pairing code"));
        assert_eq!(s.sync.addr_in.text, "192.168.1.24:8787", "a bad link changes nothing");
        // Already paired: say so rather than replace the pairing.
        s.sync.cfg.guest = Some(GuestLink { addr: "10.0.0.9:8787".into(), id: "00".repeat(8), key: "00".repeat(32) });
        s.sync.addr_in = TextEdit::new("");
        s.open_sync_link("homeroom-sync://pair?addr=192.168.1.24:8787&code=K7QM-3WTE");
        assert!(s.sync.addr_in.text.is_empty() && s.toast.as_deref().is_some_and(|t| t.contains("already paired")));
    }

    #[test]
    fn a_link_left_by_android_is_read_once() {
        let dir = std::env::temp_dir().join(format!("homeroom-link-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut s = State::new(sample(today()), today(), Some(dir.join("homework.json")));
        s.sync = Link::new(None, 0);
        std::fs::write(dir.join("sync-link.txt"), "homeroom-sync://pair?addr=192.168.1.24:8787&code=K7QM-3WTE").unwrap();
        s.check_sync_link();
        assert_eq!(s.sync.code_in.text, "K7QM-3WTE");
        assert!(!dir.join("sync-link.txt").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn addresses_get_the_default_port() {
        assert_eq!(normalize_addr(" 192.168.1.5 "), "192.168.1.5:8787");
        assert_eq!(normalize_addr("192.168.1.5:9000"), "192.168.1.5:9000");
        assert_eq!(normalize_addr(""), "");
    }

    #[test]
    fn an_edit_schedules_one_debounced_push_only_when_paired() {
        let mut s = device(sample(today()));
        s.persist();
        assert!(s.sync.push_due.is_none(), "nothing paired, nothing to push");
        s.sync.cfg.guest = Some(GuestLink { addr: "127.0.0.1:1".into(), id: "00".repeat(8), key: "00".repeat(32) });
        s.persist();
        assert!(s.sync.push_due.is_some());
        let _ = Stamp::now(0);
    }
}
