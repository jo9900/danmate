//! The picture side: follows the chosen window or screen, draws it at a steady pace,
//! feeds the encoder and the preview.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
use windows::Win32::System::Power::{ES_CONTINUOUS, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED, SetThreadExecutionState};
use windows::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_HIGHEST};
use windows::core::Result;

use super::board_painter::BoardPainter;
use super::capture::{Capture, Target};
use super::graphics::{Graphics, Painter, Preview, Source};
use super::system::{Processes, app_windows, exists, is_minimized, screens};
use super::video_encoder::{EncodedPicture, VideoEncoder};
use super::{Clock, Exit};
use crate::broadcast::board::Board;
use crate::broadcast::flv::video_body;
use crate::broadcast::outlet::Packet;
use crate::broadcast::rtmp::MediaKind;
use crate::broadcast::{BroadcastError, EncoderStatus, Format, PictureChoice, PictureState, PreviewSink};
use crate::logs;

const LOG_SCOPE: &str = "broadcast";
const PREVIEW_FPS: u32 = 15;
/// While live the preview is a check only, and the computer has better things to do.
const PREVIEW_FPS_LIVE: u32 = 5;
/// Size the widgets are drawn at while there is no broadcast.
const DEFAULT_SIZE: (u32, u32) = (1920, 1080);
const LOOK_AGAIN: Duration = Duration::from_secs(1);
/// Pictures that may be late before the rest of them is given up.
const MAX_CATCH_UP: u64 = 5;
/// After an error, for example a graphics driver update, everything is set up again.
const RESTART_PAUSE: Duration = Duration::from_millis(500);

enum Order {
    Picture(Option<PictureChoice>),
    Encode(Format, Sender<std::result::Result<(), BroadcastError>>),
    StopEncoding,
    Preview(Option<PreviewSink>),
}

#[derive(Clone, Default)]
pub struct PicturesStatus {
    pub picture: PictureState,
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
    pub fn start(clock: Clock, exit: Exit, board: Arc<Mutex<Board>>) -> Self {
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
            choice: None,
            format: None,
            answer: None,
            preview: None,
            encoder_before: EncoderStatus::default(),
        };
        let thread = Some(std::thread::spawn(move || worker.run()));
        Self { orders, status, is_stopping, thread }
    }

    pub fn choose(&self, choice: Option<PictureChoice>) {
        let _ = self.orders.send(Order::Picture(choice));
    }

    pub fn show_preview(&self, preview: Option<PreviewSink>) {
        let _ = self.orders.send(Order::Preview(preview));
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
    choice: Option<PictureChoice>,
    format: Option<Format>,
    /// Who waits to hear whether encoding started.
    answer: Option<Sender<std::result::Result<(), BroadcastError>>>,
    preview: Option<PreviewSink>,
    /// Counted by encoders that ended during this broadcast, and pictures that were never drawn in time.
    encoder_before: EncoderStatus,
}

/// Everything that lives on the graphics card.
struct Setup {
    graphics: Graphics,
    painter: Painter,
    preview: Preview,
    capture: Option<Capture>,
    target: Option<Target>,
    encoder: Option<VideoEncoder>,
    widgets: Option<BoardPainter>,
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
                self.set_state(PictureState::Failed);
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
            preview: Preview::new(&graphics)?,
            graphics,
            capture: None,
            target: None,
            encoder: None,
            widgets: None,
        };
        let mut last_look: Option<Instant> = None;
        let mut index = 0;
        let mut last_fps = 0;
        while !self.is_stopping.load(Ordering::Relaxed) {
            if self.take_orders(&mut setup) {
                last_look = None;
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
                self.follow(&mut setup);
                self.report(&setup);
            }
            self.draw(&mut setup, index)?;
            index += 1;
        }
        Ok(())
    }

    /// True when the picture has to be looked for again.
    fn take_orders(&mut self, setup: &mut Setup) -> bool {
        let mut is_new = false;
        while let Ok(order) = self.inbox.try_recv() {
            match order {
                // The page sends its choices again whenever it opens.
                Order::Picture(choice) if choice == self.choice => {}
                Order::Picture(choice) => {
                    self.choice = choice;
                    setup.capture = None;
                    setup.target = None;
                    is_new = true;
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
            }
        }
        is_new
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

    /// Finds the chosen window or screen, and again after it went away.
    fn follow(&self, setup: &mut Setup) {
        let is_gone = matches!(setup.target, Some(Target::Window(window)) if !exists(window));
        if is_gone || setup.capture.as_ref().is_some_and(Capture::is_closed) {
            setup.capture = None;
            setup.target = None;
        }
        let Some(choice) = &self.choice else { return self.set_state(PictureState::None) };
        if setup.capture.is_none() {
            let Some(target) = find(choice) else { return self.set_state(PictureState::Gone) };
            match Capture::start(&setup.graphics, target) {
                Ok(capture) => (setup.capture, setup.target) = (Some(capture), Some(target)),
                Err(error) => {
                    logs::warn(LOG_SCOPE, &format!("cannot capture the chosen picture: {error}"));
                    return self.set_state(PictureState::Failed);
                }
            }
        }
        self.set_state(match setup.target {
            Some(Target::Window(window)) if is_minimized(window) => PictureState::Minimized,
            _ => PictureState::Showing,
        });
    }

    fn set_state(&self, state: PictureState) {
        self.status.lock().unwrap_or_else(PoisonError::into_inner).picture = state;
    }

    fn report(&self, setup: &Setup) {
        let encoder = setup.encoder.as_ref().map(|encoder| EncoderStatus {
            name: encoder.name.clone(),
            is_hardware: encoder.is_hardware,
            encoded: self.encoder_before.encoded + encoder.encoded(),
            dropped: self.encoder_before.dropped + encoder.dropped(),
            delay_ms: encoder.delay_ms(),
            card_memory_mb: setup.graphics.memory_mb(),
        });
        self.status.lock().unwrap_or_else(PoisonError::into_inner).encoder = encoder;
    }

    fn draw(&mut self, setup: &mut Setup, index: u64) -> Result<()> {
        let mut captured = None;
        let mut picture = None;
        if let Some(capture) = setup.capture.as_mut().filter(|capture| !capture.is_closed()) {
            captured = capture.refresh()?;
            picture = capture.picture()?;
        }
        let source = picture.as_ref().map(|(texture, width, height)| Source { texture, width: *width, height: *height });

        let (width, height) = self.format.as_ref().map_or(DEFAULT_SIZE, |format| (format.width, format.height));
        if setup.widgets.as_ref().is_none_or(|widgets| !widgets.has_size(width, height)) {
            setup.widgets = Some(BoardPainter::new(&setup.graphics, width, height)?);
        }
        let mut layer = None;
        if let Some(widgets) = &mut setup.widgets {
            widgets.update(&mut self.board.lock().unwrap_or_else(PoisonError::into_inner))?;
            layer = Some(widgets.picture());
        }

        if let (Some(encoder), Some(format)) = (&mut setup.encoder, &self.format) {
            if let Some(outlet) = self.exit.current() {
                encoder.set_bitrate(outlet.bits_per_second());
                if outlet.take_key_request() {
                    encoder.request_keyframe();
                }
            }
            let captured = captured.unwrap_or_else(Instant::now);
            let result =
                encoder.encode(&setup.graphics, &setup.painter, source.as_ref(), layer, format, index, captured);
            if let Err(error) = result {
                self.encoder_before.encoded += encoder.encoded();
                self.encoder_before.dropped += encoder.dropped();
                return Err(error);
            }
        }

        let every = self.format.as_ref().map_or(1, |format| u64::from(format.fps / PREVIEW_FPS_LIVE));
        if index.is_multiple_of(every)
            && let Some(preview) = &self.preview
            && let Some(pixels) = setup.preview.next(&setup.graphics, &setup.painter, source.as_ref(), layer)?
            && !preview(pixels)
        {
            self.preview = None;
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

/// A window only counts when program and title are the same and there is just one like it.
/// Showing nothing is better than showing the wrong window to an audience.
fn find(choice: &PictureChoice) -> Option<Target> {
    match choice {
        PictureChoice::Screen { name } => {
            screens().into_iter().find(|screen| screen.name == *name).map(|screen| Target::Screen(screen.handle))
        }
        PictureChoice::Window { handle, program, title } => {
            let windows = app_windows(&Processes::snapshot());
            let is_picked = |window: &&super::system::AppWindow| {
                handle.is_some_and(|handle| handle == window.handle as i64) && window.program == *program
            };
            if let Some(window) = windows.iter().find(is_picked) {
                return Some(Target::Window(window.handle));
            }
            let mut same = windows.iter().filter(|window| window.program == *program && window.title == *title);
            let found = same.next()?;
            same.next().is_none().then_some(Target::Window(found.handle))
        }
    }
}

/// Keeps computer and screen from going to sleep during a broadcast. Belongs to the calling thread.
fn stay_awake(is_live: bool) {
    let needs = if is_live { ES_SYSTEM_REQUIRED | ES_DISPLAY_REQUIRED } else { Default::default() };
    unsafe { SetThreadExecutionState(ES_CONTINUOUS | needs) };
}
