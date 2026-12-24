//! Sends the encoded stream on a thread of its own: in time order, never falling
//! behind for long, and connecting again when the line drops.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use serde::Serialize;

use super::bitrate::BitrateControl;
use super::flv::{ParameterSets, audio_header};
use super::rtmp::{MediaKind, Publisher, RtmpError, StreamFacts, Target};
use crate::logs;

const LOG_SCOPE: &str = "broadcast";
/// Unsent stream time from which pictures are skipped up to the next complete one.
const SKIP_FROM: Duration = Duration::from_millis(1500);
/// Longest wait for the other track, so that both leave in time order.
const ORDER_WAIT: Duration = Duration::from_millis(60);
const RETRY_WAITS: [u64; 8] = [1, 2, 3, 5, 8, 10, 15, 15];
/// A connection that held this long starts the count of attempts over.
const STABLE: Duration = Duration::from_secs(30);
const KEPT_DELAYS: usize = 600;
const RATE_WINDOW: Duration = Duration::from_secs(2);

pub struct Packet {
    pub kind: MediaKind,
    pub time_ms: u32,
    pub body: Vec<u8>,
    pub is_key: bool,
    /// When the picture was on the streamer's screen.
    pub captured: Instant,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum OutletState {
    #[default]
    Connecting,
    Live,
    Reconnecting,
    /// Gave up; the detail says why.
    Failed,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum OutletFailure {
    #[default]
    None,
    Refused,
    Network,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OutletStatus {
    pub state: OutletState,
    pub failure: OutletFailure,
    pub sent_kbps: u32,
    pub target_kbps: u32,
    /// From the screen to handing the picture to the network, in ms.
    pub delay_ms: u32,
    pub worst_delay_ms: u32,
    pub skipped: u64,
    pub reconnects: u64,
}

#[derive(Default)]
struct Queue {
    packets: VecDeque<Packet>,
    /// Without a connection nothing is kept.
    is_open: bool,
    needs_key: bool,
    header: Option<ParameterSets>,
    is_header_new: bool,
}

impl Queue {
    /// Stream time between the oldest and the newest picture that wait.
    fn unsent(&self) -> Duration {
        let mut times = self.packets.iter().filter(|packet| packet.kind == MediaKind::Video).map(|p| p.time_ms);
        let Some(first) = times.next() else { return Duration::ZERO };
        Duration::from_millis(times.next_back().unwrap_or(first).saturating_sub(first).into())
    }

    /// Keeps the sound and drops waiting pictures; the next one must be complete.
    fn skip_pictures(&mut self) -> u64 {
        let before = self.packets.len();
        self.packets.retain(|packet| packet.kind == MediaKind::Audio);
        self.needs_key = true;
        (before - self.packets.len()) as u64
    }

    fn insert(&mut self, packet: Packet) {
        let at = self.packets.iter().rposition(|other| other.time_ms <= packet.time_ms).map_or(0, |index| index + 1);
        self.packets.insert(at, packet);
    }

    /// The oldest packet, once nothing older can still arrive.
    fn next(&mut self) -> Option<Packet> {
        let first = self.packets.front()?;
        let has_both = self.packets.iter().any(|packet| packet.kind != first.kind);
        if has_both || first.captured.elapsed() > ORDER_WAIT * 3 || self.unsent() > ORDER_WAIT {
            return self.packets.pop_front();
        }
        None
    }
}

struct Shared {
    queue: Mutex<Queue>,
    arrived: Condvar,
    stopping: AtomicBool,
    wants_key: AtomicBool,
    bits_per_second: AtomicU32,
    skipped: AtomicU64,
    reconnects: AtomicU64,
    status: Mutex<OutletStatus>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// The way out. Stops sending when dropped.
pub struct Outlet {
    shared: Arc<Shared>,
    thread: Option<JoinHandle<()>>,
}

impl Outlet {
    pub fn start(target: Target, facts: StreamFacts) -> Self {
        let wanted = facts.video_kbps * 1000;
        let shared = Arc::new(Shared {
            queue: Mutex::new(Queue::default()),
            arrived: Condvar::new(),
            stopping: AtomicBool::new(false),
            wants_key: AtomicBool::new(true),
            bits_per_second: AtomicU32::new(wanted),
            skipped: AtomicU64::new(0),
            reconnects: AtomicU64::new(0),
            status: Mutex::new(OutletStatus::default()),
        });
        let sender = Sender { shared: shared.clone(), target, facts, control: BitrateControl::new(wanted) };
        let thread = std::thread::spawn(move || sender.run());
        Self { shared, thread: Some(thread) }
    }

    pub fn set_header(&self, header: ParameterSets) {
        let mut queue = lock(&self.shared.queue);
        if queue.header.as_ref() != Some(&header) {
            queue.header = Some(header);
            queue.is_header_new = true;
        }
    }

    pub fn push(&self, packet: Packet) {
        let mut queue = lock(&self.shared.queue);
        if !queue.is_open {
            return;
        }
        if packet.kind == MediaKind::Video {
            if queue.unsent() > SKIP_FROM {
                let skipped = queue.skip_pictures();
                self.shared.skipped.fetch_add(skipped, Ordering::Relaxed);
            }
            if queue.needs_key && !packet.is_key {
                self.shared.skipped.fetch_add(1, Ordering::Relaxed);
                self.shared.wants_key.store(true, Ordering::Relaxed);
                return;
            }
            queue.needs_key = false;
        }
        queue.insert(packet);
        drop(queue);
        self.shared.arrived.notify_one();
    }

    /// True once after a complete picture became necessary.
    pub fn take_key_request(&self) -> bool {
        self.shared.wants_key.swap(false, Ordering::Relaxed)
    }

    /// What the encoder should produce right now.
    pub fn bits_per_second(&self) -> u32 {
        self.shared.bits_per_second.load(Ordering::Relaxed)
    }

    pub fn status(&self) -> OutletStatus {
        let mut status = lock(&self.shared.status).clone();
        status.target_kbps = self.bits_per_second() / 1000;
        status.skipped = self.shared.skipped.load(Ordering::Relaxed);
        status.reconnects = self.shared.reconnects.load(Ordering::Relaxed);
        status
    }
}

impl Drop for Outlet {
    fn drop(&mut self) {
        self.shared.stopping.store(true, Ordering::Relaxed);
        self.shared.arrived.notify_all();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

struct Sender {
    shared: Arc<Shared>,
    target: Target,
    facts: StreamFacts,
    control: BitrateControl,
}

impl Sender {
    fn run(mut self) {
        let mut attempt = 0;
        while !self.is_stopping() {
            let started = Instant::now();
            let result = self.stream();
            {
                let mut queue = lock(&self.shared.queue);
                queue.is_open = false;
                queue.packets.clear();
            }
            let Err(error) = result else { return };
            if started.elapsed() > STABLE {
                attempt = 0;
            }
            let (failure, detail) = match &error {
                RtmpError::Refused(code) => (OutletFailure::Refused, code.clone()),
                RtmpError::BadAddress => (OutletFailure::Refused, "unusable address".to_owned()),
                RtmpError::Io(error) => (OutletFailure::Network, error.kind().to_string()),
            };
            logs::warn(LOG_SCOPE, &format!("connection to {:?} ended: {detail}", self.target));
            // A refusal can be a leftover of the lost connection, so it is asked again, but not for long.
            let limit = if failure == OutletFailure::Refused { 3 } else { RETRY_WAITS.len() };
            if attempt >= limit {
                self.set_state(OutletState::Failed, failure);
                return;
            }
            self.set_state(OutletState::Reconnecting, failure);
            self.shared.reconnects.fetch_add(1, Ordering::Relaxed);
            self.rest(Duration::from_secs(RETRY_WAITS[attempt]));
            attempt += 1;
        }
    }

    fn is_stopping(&self) -> bool {
        self.shared.stopping.load(Ordering::Relaxed)
    }

    fn rest(&self, time: Duration) {
        let end = Instant::now() + time;
        while !self.is_stopping() && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    fn set_state(&self, state: OutletState, failure: OutletFailure) {
        let mut status = lock(&self.shared.status);
        *status = OutletStatus { state, failure, ..OutletStatus::default() };
    }

    /// Sends until told to stop (`Ok`) or until the connection breaks.
    fn stream(&mut self) -> Result<(), RtmpError> {
        // About a quarter of a second: enough for distant servers, too little to hide a jam.
        let send_buffer = (self.facts.video_kbps as usize * 1000 / 8 / 4).clamp(64 << 10, 512 << 10);
        let mut publisher = Publisher::connect(&self.target, send_buffer)?;
        logs::info(LOG_SCOPE, &format!("sending to {:?}", self.target));
        publisher.send_facts(&self.facts)?;
        publisher.send_media(MediaKind::Audio, 0, &audio_header())?;
        {
            let mut queue = lock(&self.shared.queue);
            queue.is_open = true;
            queue.needs_key = true;
            queue.is_header_new = queue.header.is_some();
        }
        self.shared.wants_key.store(true, Ordering::Relaxed);
        self.set_state(OutletState::Live, OutletFailure::None);

        let mut meter = Meter::default();
        // Every connection starts at zero with a complete picture.
        let mut start = None;
        while !self.is_stopping() {
            let (packet, header, unsent) = self.wait();
            if let Some(packet) = packet
                && (start.is_some() || packet.kind == MediaKind::Video)
            {
                let time = packet.time_ms.saturating_sub(*start.get_or_insert(packet.time_ms));
                if let Some(header) = header {
                    publisher.send_media(MediaKind::Video, time, &header.video_header())?;
                }
                publisher.send_media(packet.kind, time, &packet.body)?;
                meter.count(&packet);
            }
            publisher.check_answers()?;
            if let Some(bits) = self.control.update(Instant::now(), unsent) {
                self.shared.bits_per_second.store(bits, Ordering::Relaxed);
                logs::info(LOG_SCOPE, &format!("video bitrate now {} kbit/s", bits / 1000));
            }
            if meter.is_due() {
                meter.report(&mut lock(&self.shared.status));
            }
        }
        publisher.close();
        Ok(())
    }

    fn wait(&self) -> (Option<Packet>, Option<ParameterSets>, Duration) {
        let mut queue = lock(&self.shared.queue);
        let mut packet = queue.next();
        if packet.is_none() {
            let (guard, _) = self
                .shared
                .arrived
                .wait_timeout(queue, Duration::from_millis(20))
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            queue = guard;
            packet = queue.next();
        }
        let is_video = packet.as_ref().is_some_and(|packet| packet.kind == MediaKind::Video);
        let header = if is_video && std::mem::take(&mut queue.is_header_new) { queue.header.clone() } else { None };
        (packet, header, queue.unsent())
    }
}

/// Measures what is really sent and how old it is.
#[derive(Default)]
struct Meter {
    window: Option<Instant>,
    bytes: usize,
    delays: VecDeque<u32>,
}

impl Meter {
    fn count(&mut self, packet: &Packet) {
        self.window.get_or_insert_with(Instant::now);
        self.bytes += packet.body.len();
        if packet.kind == MediaKind::Video {
            if self.delays.len() == KEPT_DELAYS {
                self.delays.pop_front();
            }
            self.delays.push_back(packet.captured.elapsed().as_millis() as u32);
        }
    }

    fn is_due(&self) -> bool {
        self.window.is_some_and(|start| start.elapsed() >= RATE_WINDOW)
    }

    fn report(&mut self, status: &mut OutletStatus) {
        let seconds = self.window.take().map_or(1.0, |start| start.elapsed().as_secs_f64());
        status.sent_kbps = (std::mem::take(&mut self.bytes) as f64 * 8.0 / 1000.0 / seconds) as u32;
        let mut sorted: Vec<u32> = self.delays.iter().copied().collect();
        sorted.sort_unstable();
        let at = |share: f64| sorted.get((sorted.len() as f64 * share) as usize).copied().unwrap_or(0);
        (status.delay_ms, status.worst_delay_ms) = (at(0.5), at(0.95));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn packet(kind: MediaKind, time_ms: u32, is_key: bool) -> Packet {
        Packet { kind, time_ms, body: vec![0; 10], is_key, captured: Instant::now() }
    }

    #[test]
    fn both_tracks_leave_in_time_order() {
        let mut queue = Queue::default();
        queue.insert(packet(MediaKind::Video, 40, true));
        assert!(queue.next().is_none(), "older sound may still arrive");
        queue.insert(packet(MediaKind::Audio, 20, true));
        queue.insert(packet(MediaKind::Audio, 41, true));
        let times: Vec<u32> = std::iter::from_fn(|| queue.next()).map(|packet| packet.time_ms).collect();
        assert_eq!(times, [20, 40]);
    }

    #[test]
    fn a_jam_drops_pictures_but_keeps_sound() {
        let mut queue = Queue::default();
        for time in (0..2000).step_by(20) {
            queue.insert(packet(MediaKind::Video, time, time == 0));
            queue.insert(packet(MediaKind::Audio, time, true));
        }
        assert!(queue.unsent() > SKIP_FROM);
        assert_eq!(queue.skip_pictures(), 100);
        assert_eq!(queue.packets.len(), 100);
        assert!(queue.needs_key);
        assert_eq!(queue.unsent(), Duration::ZERO);
    }

    #[test]
    fn a_dead_address_is_given_up_on() {
        // Nothing listens on the discard port of this machine.
        let target = Target::new("rtmp://127.0.0.1:9/live", "key").unwrap();
        let facts = StreamFacts { width: 16, height: 16, fps: 30, video_kbps: 1000, audio_kbps: 128 };
        let outlet = Outlet::start(target, facts);
        // Windows asks a closed port several times before it reports the refusal.
        let end = Instant::now() + Duration::from_secs(10);
        while outlet.status().state == OutletState::Connecting && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(outlet.status().state, OutletState::Reconnecting);
        assert_eq!(outlet.status().failure, OutletFailure::Network);
    }
}
