//! Streams to a live platform: captures a window or a screen, mixes the sounds
//! the streamer added, encodes both and sends them.

pub mod bitrate;
pub mod board;
#[cfg(windows)]
mod engine;
#[cfg(not(windows))]
#[path = "unsupported.rs"]
mod engine;
pub mod flv;
pub mod mixing;
pub mod outlet;
pub mod rtmp;

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use serde::{Deserialize, Serialize};
use tauri::State;
use tauri::ipc::{Channel, InvokeResponseBody};
use tokio::sync::broadcast::error::RecvError;

use crate::events::EventBus;
use crate::logs;
use crate::widgets::Widgets;
use board::{Board, BoardLayout};
pub use engine::{Session, sources};
use outlet::OutletStatus;
use rtmp::Target;

/// Takes one preview picture (RGBA) and says whether anybody still wants them.
pub type PreviewSink = Box<dyn Fn(Vec<u8>) -> bool + Send>;

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Format {
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub video_kbps: u32,
}

impl Format {
    fn is_usable(&self) -> bool {
        (320..=3840).contains(&self.width)
            && (180..=2160).contains(&self.height)
            && self.width.is_multiple_of(2)
            && self.height.is_multiple_of(2)
            && (15..=60).contains(&self.fps)
            && (500..=20_000).contains(&self.video_kbps)
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum PictureChoice {
    Window {
        /// Known while the window that was picked is still open.
        handle: Option<i64>,
        program: String,
        title: String,
    },
    Screen {
        name: String,
    },
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum SoundInput {
    /// Every running copy of a program, also after a restart.
    Program { program: String },
    /// A microphone, a virtual sound card, or what an output plays.
    Device { device_id: String },
    /// This program itself, which is its read-aloud.
    Danmate,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SoundChoice {
    pub id: String,
    pub input: SoundInput,
    /// Position of the slider: 1 leaves the sound as it is, 2 is the most.
    pub volume: f32,
    pub is_muted: bool,
}

#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Sources {
    pub windows: Vec<WindowItem>,
    pub screens: Vec<ScreenItem>,
    pub programs: Vec<SoundProgram>,
    pub devices: Vec<SoundDevice>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WindowItem {
    pub handle: i64,
    pub title: String,
    pub program: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScreenItem {
    pub name: String,
    pub width: i32,
    pub height: i32,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SoundProgram {
    pub program: String,
    pub label: String,
    pub has_sound: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SoundDevice {
    pub id: String,
    pub name: String,
    pub is_output: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum PictureState {
    /// Nothing chosen.
    #[default]
    None,
    Showing,
    /// The window sends no new pictures while it is minimized.
    Minimized,
    /// Closed or unplugged; comes back by itself.
    Gone,
    Failed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum SoundState {
    Open,
    /// The program is not running or the device is not plugged in.
    Waiting,
    /// Windows' privacy settings keep apps away from the microphone.
    Denied,
    Failed,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SoundStatus {
    pub id: String,
    pub state: SoundState,
    /// Loudest sample since the last question, 0 to about 1.
    pub peak: f32,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EncoderStatus {
    pub name: String,
    pub is_hardware: bool,
    pub encoded: u64,
    pub dropped: u64,
    /// From the screen to the finished picture.
    pub delay_ms: u32,
    /// Memory of the graphics card in use, when the card tells.
    pub card_memory_mb: Option<u32>,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BroadcastStatus {
    pub picture: PictureState,
    pub sounds: Vec<SoundStatus>,
    pub mix_peak: f32,
    pub sound_breaks: u64,
    pub encoder: Option<EncoderStatus>,
    pub outlet: Option<OutletStatus>,
    pub seconds: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error, Serialize)]
#[serde(tag = "code", rename_all = "camelCase")]
pub enum BroadcastError {
    #[error("this system is not supported")]
    #[serde(rename = "broadcastUnsupported")]
    Unsupported,
    #[error("the graphics card cannot be used")]
    NoGraphics,
    #[error("no video encoder works with these settings")]
    NoEncoder,
    #[error("unusable address or settings")]
    BadTarget,
    #[error("the encoder was not started")]
    NotPrepared,
}

pub struct BroadcastSession {
    /// Exists while the go-live page is open or a broadcast runs.
    session: Mutex<Option<Session>>,
    board: Arc<Mutex<Board>>,
}

impl BroadcastSession {
    /// Keeps the widgets in the picture in step with the room and the settings.
    pub fn new(bus: &EventBus, widgets: &Widgets) -> Self {
        let board = Arc::new(Mutex::new(Board::default()));
        let (mut events, mut config) = (bus.subscribe(), widgets.watch_config());
        lock(&board).set_config(config.borrow_and_update().clone());
        tauri::async_runtime::spawn({
            let board = board.clone();
            async move {
                loop {
                    tokio::select! {
                        event = events.recv() => match event {
                            Ok(event) => lock(&board).handle(&event.event),
                            Err(RecvError::Lagged(_)) => {}
                            Err(RecvError::Closed) => return,
                        },
                        Ok(()) = config.changed() => {
                            let config = config.borrow_and_update().clone();
                            lock(&board).set_config(config);
                        }
                    }
                }
            }
        });
        Self { session: Mutex::new(None), board }
    }

    fn lock(&self) -> MutexGuard<'_, Option<Session>> {
        lock(&self.session)
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

type Result<T> = std::result::Result<T, BroadcastError>;

#[tauri::command]
pub fn broadcast_supported() -> bool {
    engine::IS_SUPPORTED
}

#[tauri::command(async)]
pub fn broadcast_sources() -> Sources {
    sources()
}

/// Starts capturing for the preview and the level meters, or shows a running broadcast again.
#[tauri::command(async)]
pub fn broadcast_open(session: State<'_, BroadcastSession>, preview: Channel<InvokeResponseBody>) -> Result<()> {
    if !engine::IS_SUPPORTED {
        return Err(BroadcastError::Unsupported);
    }
    let sink: PreviewSink = Box::new(move |pixels| preview.send(InvokeResponseBody::Raw(pixels)).is_ok());
    session.lock().get_or_insert_with(|| Session::start(session.board.clone())).set_preview(Some(sink));
    Ok(())
}

/// Ends the preview. A broadcast goes on.
#[tauri::command(async)]
pub fn broadcast_close(session: State<'_, BroadcastSession>) {
    let mut session = session.lock();
    match session.as_ref() {
        Some(running) if running.is_live() => running.set_preview(None),
        _ => *session = None,
    }
}

#[tauri::command(async)]
pub fn broadcast_set_picture(session: State<'_, BroadcastSession>, choice: Option<PictureChoice>) {
    if let Some(session) = session.lock().as_ref() {
        session.set_picture(choice);
    }
}

#[tauri::command(async)]
pub fn broadcast_set_sounds(session: State<'_, BroadcastSession>, choices: Vec<SoundChoice>) {
    if let Some(session) = session.lock().as_ref() {
        session.set_sounds(choices);
    }
}

/// Where the widgets stand in the picture.
#[tauri::command(async)]
pub fn broadcast_set_layout(session: State<'_, BroadcastSession>, layout: BoardLayout) {
    lock(&session.board).set_layout(layout);
}

#[tauri::command(async)]
pub fn broadcast_status(session: State<'_, BroadcastSession>) -> Option<BroadcastStatus> {
    session.lock().as_ref().map(Session::status)
}

/// Starts the encoders without sending anything yet.
#[tauri::command(async)]
pub fn broadcast_prepare(session: State<'_, BroadcastSession>, format: Format) -> Result<()> {
    if !format.is_usable() {
        return Err(BroadcastError::BadTarget);
    }
    session.lock().as_mut().ok_or(BroadcastError::NotPrepared)?.prepare(format)
}

#[tauri::command(async)]
pub fn broadcast_connect(session: State<'_, BroadcastSession>, server: String, key: String) -> Result<()> {
    let (server, key) = (server.trim(), key.trim());
    logs::register_secret(key);
    let target = Target::new(server, key).map_err(|_| BroadcastError::BadTarget)?;
    session.lock().as_mut().ok_or(BroadcastError::NotPrepared)?.connect(target)
}

#[tauri::command(async)]
pub fn broadcast_stop(session: State<'_, BroadcastSession>) {
    if let Some(session) = session.lock().as_mut() {
        session.stop();
    }
}
