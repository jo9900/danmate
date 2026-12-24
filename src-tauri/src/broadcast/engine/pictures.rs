//! The picture side: draws the scene on air at a steady pace, feeds the encoder and the preview.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use windows::Win32::Graphics::Direct3D11::ID3D11Texture2D;
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
use windows::Win32::System::Power::{ES_CONTINUOUS, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED, SetThreadExecutionState};
use windows::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_HIGHEST};
use windows::core::Result;

use super::graphics::{Graphics, Painter, Piece, Preview};
use super::parts::Parts;
use super::video_encoder::{EncodedPicture, VideoEncoder};
use super::{Clock, Exit};
use crate::broadcast::board::Board;
use crate::broadcast::flv::video_body;
use crate::broadcast::outlet::Packet;
use crate::broadcast::rtmp::MediaKind;
use crate::broadcast::scene::{Place, Scene};
use crate::broadcast::{BroadcastError, EncoderStatus, Format, PartState, PartStatus, Viewer};
use crate::logs;

const LOG_SCOPE: &str = "broadcast";
const PREVIEW_FPS: u32 = 30;
/// While live the computer has better things to do.
const PREVIEW_FPS_LIVE: u32 = 15;
const FIRST_PREVIEW_SIZE: (u32, u32) = (960, 540);
/// Size the scene is drawn for while there is no broadcast.
const DEFAULT_SIZE: (u32, u32) = (1920, 1080);
const LOOK_AGAIN: Duration = Duration::from_secs(1);
const REPORT_AGAIN: Duration = Duration::from_millis(100);
/// Pictures that may be late before the rest of them is given up.
const MAX_CATCH_UP: u64 = 5;
/// How long the scene before stays when a window sends no picture.
const LONGEST_WAIT: Duration = Duration::from_millis(800);
/// After an error, for example a graphics driver update, everything is set up again.
const RESTART_PAUSE: Duration = Duration::from_millis(500);

enum Order {
    /// The scene to show, and how long the one before fades out.
    Scene(Scene, Duration),
    Encode(Format, Sender<std::result::Result<(), BroadcastError>>),
    StopEncoding,
    Preview(Option<Viewer>),
    PreviewSize((u32, u32)),
}

#[derive(Clone, Default)]
pub struct PicturesStatus {
    pub parts: Vec<PartStatus>,
    pub encoder: Option<EncoderStatus>,
}

/// Runs until dropped.
pub struct Pictures {
    orders: Sender<Order>,
    status: Arc<Mutex<PicturesStatus>>,
    is_stopping: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Pictures {
    pub fn start(clock: Clock, exit: Exit, board: Arc<Mutex<Board>>, images: PathBuf) -> Self {
        let (orders, inbox) = channel();
        let status = Arc::new(Mutex::new(PicturesStatus::default()));
        let is_stopping = Arc::new(AtomicBool::new(false));
        let worker = Worker {
            inbox,
            clock,
            exit,
            board,
            status: status.clone(),
            is_stopping: is_stopping.clone(),
            images,
            scene: Scene::default(),
            format: None,
            answer: None,
            preview: None,
            preview_size: FIRST_PREVIEW_SIZE,
            encoder_before: EncoderStatus::default(),
        };
        let thread = Some(std::thread::spawn(move || worker.run()));
        Self { orders, status, is_stopping, thread }
    }

    pub fn show(&self, scene: Scene, fade: Duration) {
        let _ = self.orders.send(Order::Scene(scene, fade));
    }

    pub fn show_preview(&self, preview: Option<Viewer>) {
        let _ = self.orders.send(Order::Preview(preview));
    }

    pub fn set_preview_size(&self, size: (u32, u32)) {
        let _ = self.orders.send(Order::PreviewSize(size));
    }

    /// Returns once an encoder works, or with the reason why none does.
    pub fn start_encoding(&self, format: Format) -> std::result::Result<(), BroadcastError> {
        let (answer, answered) = channel();
        let _ = self.orders.send(Order::Encode(format, answer));
        answered.recv().unwrap_or(Err(BroadcastError::NoGraphics))
    }

    pub fn stop_encoding(&self) {
        let _ = self.orders.send(Order::StopEncoding);
    }

    pub fn status(&self) -> PicturesStatus {
        self.status.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }
}

impl Drop for Pictures {
    fn drop(&mut self) {
        self.is_stopping.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

struct Worker {
    inbox: Receiver<Order>,
    clock: Clock,
    exit: Exit,
    board: Arc<Mutex<Board>>,
    status: Arc<Mutex<PicturesStatus>>,
    is_stopping: Arc<AtomicBool>,
    /// The folder with the pictures of all scenes.
    images: PathBuf,
    scene: Scene,
    format: Option<Format>,
    /// Who waits to hear whether encoding started.
    answer: Option<Sender<std::result::Result<(), BroadcastError>>>,
    preview: Option<Viewer>,
    preview_size: (u32, u32),
    /// Counted by encoders that ended during this broadcast, and pictures that were never drawn in time.
    encoder_before: EncoderStatus,
}

/// Everything that lives on the graphics card.
struct Setup {
    graphics: Graphics,
    painter: Painter,
    preview: Preview,
    parts: Parts,
    change: Option<Change>,
    encoder: Option<VideoEncoder>,
}

/// From one scene to the next.
struct Change {
    /// The last picture of the scene before.
    before: ID3D11Texture2D,
    size: (u32, u32),
    since: Instant,
    /// Set once the new scene has all its pictures. Until then the one before stays.
    ready: Option<Instant>,
    fade: Duration,
}

impl Change {
    /// How much of the scene before is still there. `None` when the change is over.
    fn opacity(&self) -> Option<f32> {
        let Some(ready) = self.ready else { return Some(1.0) };
        let passed = ready.elapsed();
        (passed < self.fade).then(|| 1.0 - passed.as_secs_f32() / self.fade.as_secs_f32())
    }
}

impl Worker {
    fn run(mut self) {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST);
        }
        while !self.is_stopping.load(Ordering::Relaxed) {
            if let Err(error) = self.work() {
                logs::error(LOG_SCOPE, &format!("picture stopped, starting again: {error}"));
                if let Some(answer) = self.answer.take() {
                    self.format = None;
                    let _ = answer.send(Err(BroadcastError::NoGraphics));
                }
                for part in &mut self.status.lock().unwrap_or_else(PoisonError::into_inner).parts {
                    part.state = PartState::Failed;
                }
                std::thread::sleep(RESTART_PAUSE);
            }
        }
        stay_awake(false);
    }

    fn work(&mut self) -> Result<()> {
        let graphics = Graphics::open()?;
        logs::info(LOG_SCOPE, &format!("drawing with {}", graphics.adapter));
        let mut setup = Setup {
            painter: Painter::new(&graphics)?,
            preview: Preview::new(&graphics, self.preview_size)?,
            parts: Parts::new(&graphics, self.images.clone())?,
            graphics,
            change: None,
            encoder: None,
        };
        setup.parts.set_scene(&self.scene)?;
        let mut last_look: Option<Instant> = None;
        let mut last_report: Option<Instant> = None;
        let mut index = 0;
        let mut last_fps = 0;
        while !self.is_stopping.load(Ordering::Relaxed) {
            if self.take_orders(&mut setup)? {
                last_look = None;
                last_report = None;
            }
            if self.format.is_some() && setup.encoder.is_none() {
                self.open_encoder(&mut setup)?;
            }

            let fps = self.format.as_ref().map_or(PREVIEW_FPS, |format| format.fps);
            let pace = Duration::from_secs(1) / fps;
            let now = self.clock.blocks_since(pace);
            if fps == last_fps && now > index + MAX_CATCH_UP && setup.encoder.is_some() {
                self.encoder_before.dropped += now - index;
            }
            if fps != last_fps || now > index + MAX_CATCH_UP {
                index = now + 1;
                last_fps = fps;
            }
            std::thread::sleep(self.clock.moment(pace, index).saturating_duration_since(Instant::now()));

            if last_look.is_none_or(|look| look.elapsed() >= LOOK_AGAIN) {
                last_look = Some(Instant::now());
                setup.parts.follow(&setup.graphics);
            }
            if last_report.is_none_or(|report| report.elapsed() >= REPORT_AGAIN) {
                last_report = Some(Instant::now());
                self.report(&setup)?;
            }
            self.draw(&mut setup, index)?;
            index += 1;
        }
        Ok(())
    }

    /// True when windows and screens have to be looked for right away.
    fn take_orders(&mut self, setup: &mut Setup) -> Result<bool> {
        let mut is_new = false;
        while let Ok(order) = self.inbox.try_recv() {
            match order {
                Order::Scene(scene, fade) => {
                    if scene.id != self.scene.id && !self.scene.items.is_empty() {
                        setup.change = Some(self.leave_scene(setup, fade)?);
                    }
                    is_new |= !scene.choices().eq(self.scene.choices());
                    setup.parts.set_scene(&scene)?;
                    self.scene = scene;
                }
                Order::Encode(format, answer) => {
                    setup.encoder = None;
                    self.encoder_before = EncoderStatus::default();
                    self.format = Some(format);
                    self.answer = Some(answer);
                }
                Order::StopEncoding => {
                    setup.encoder = None;
                    self.format = None;
                    stay_awake(false);
                    is_new = true;
                }
                Order::Preview(preview) => self.preview = preview,
                Order::PreviewSize(size) => self.preview_size = size,
            }
        }
        Ok(is_new)
    }

    fn size(&self) -> (u32, u32) {
        self.format.as_ref().map_or(DEFAULT_SIZE, |format| (format.width, format.height))
    }

    fn leave_scene(&self, setup: &mut Setup, fade: Duration) -> Result<Change> {
        let size = self.size();
        let pieces = self.pieces(setup)?;
        let before = setup.painter.snapshot(&setup.graphics, &pieces, size)?;
        Ok(Change { before, size, since: Instant::now(), ready: None, fade })
    }

    /// Everything in the next picture, the one at the back first.
    fn pieces(&self, setup: &mut Setup) -> Result<Vec<Piece>> {
        let mut board = self.board.lock().unwrap_or_else(PoisonError::into_inner);
        let mut pieces = setup.parts.pieces(&setup.graphics, &self.scene, &mut board, self.size())?;
        if let Some(change) = &mut setup.change {
            if change.ready.is_none() && (change.since.elapsed() >= LONGEST_WAIT || setup.parts.is_ready()?) {
                change.ready = Some(Instant::now());
            }
            match change.opacity() {
                None => setup.change = None,
                Some(opacity) => pieces.push(Piece {
                    texture: change.before.clone(),
                    size: change.size,
                    place: Place::WHOLE,
                    opacity,
                }),
            }
        }
        Ok(pieces)
    }

    fn open_encoder(&mut self, setup: &mut Setup) -> Result<()> {
        let Some(format) = &self.format else { return Ok(()) };
        let exit = self.exit.clone();
        let started = VideoEncoder::start(&setup.graphics, format, Box::new(move |picture| pass_on(&exit, picture)));
        match started {
            Ok(encoder) => {
                logs::info(LOG_SCOPE, &format!("encoding with {}", encoder.name));
                setup.encoder = Some(encoder);
                stay_awake(true);
                if let Some(answer) = self.answer.take() {
                    let _ = answer.send(Ok(()));
                }
                Ok(())
            }
            Err(error) => {
                let Some(answer) = self.answer.take() else { return Err(error) };
                logs::error(LOG_SCOPE, &format!("no usable video encoder: {error}"));
                self.format = None;
                let _ = answer.send(Err(BroadcastError::NoEncoder));
                Ok(())
            }
        }
    }

    fn report(&self, setup: &Setup) -> Result<()> {
        let encoder = setup.encoder.as_ref().map(|encoder| EncoderStatus {
            name: encoder.name.clone(),
            is_hardware: encoder.is_hardware,
            encoded: self.encoder_before.encoded + encoder.encoded(),
            dropped: self.encoder_before.dropped + encoder.dropped(),
            delay_ms: encoder.delay_ms(),
            card_memory_mb: setup.graphics.memory_mb(),
        });
        let parts = setup.parts.status(&self.scene)?;
        *self.status.lock().unwrap_or_else(PoisonError::into_inner) = PicturesStatus { parts, encoder };
        Ok(())
    }

    fn draw(&mut self, setup: &mut Setup, index: u64) -> Result<()> {
        let captured = setup.parts.refresh(&setup.graphics)?;
        let pieces = self.pieces(setup)?;

        if let (Some(encoder), Some(format)) = (&mut setup.encoder, &self.format) {
            if let Some(outlet) = self.exit.current() {
                encoder.set_bitrate(outlet.bits_per_second());
                if outlet.take_key_request() {
                    encoder.request_keyframe();
                }
            }
            let captured = captured.unwrap_or_else(Instant::now);
            let result = encoder.encode(&setup.graphics, &setup.painter, &pieces, format, index, captured);
            if let Err(error) = result {
                self.encoder_before.encoded += encoder.encoded();
                self.encoder_before.dropped += encoder.dropped();
                return Err(error);
            }
        }

        let every = self.format.as_ref().map_or(1, |format| u64::from((format.fps / PREVIEW_FPS_LIVE).max(1)));
        if index.is_multiple_of(every)
            && let Some(viewer) = self.preview.as_ref().filter(|viewer| !(viewer.is_hidden)())
        {
            if setup.preview.size() != self.preview_size {
                setup.preview = Preview::new(&setup.graphics, self.preview_size)?;
            }
            if let Some(picture) = setup.preview.next(&setup.graphics, &setup.painter, &pieces)?
                && !(viewer.show)(picture)
            {
                self.preview = None;
            }
        }
        Ok(())
    }
}

fn pass_on(exit: &Exit, picture: EncodedPicture) {
    let Some(outlet) = exit.current() else { return };
    if let Some(header) = picture.header {
        outlet.set_header(header);
    }
    outlet.push(Packet {
        kind: MediaKind::Video,
        time_ms: picture.time_ms,
        body: video_body(&picture.data, picture.is_key),
        is_key: picture.is_key,
        captured: picture.captured,
    });
}

/// Keeps computer and screen from going to sleep during a broadcast. Belongs to the calling thread.
fn stay_awake(is_live: bool) {
    let needs = if is_live { ES_SYSTEM_REQUIRED | ES_DISPLAY_REQUIRED } else { Default::default() };
    unsafe { SetThreadExecutionState(ES_CONTINUOUS | needs) };
}
