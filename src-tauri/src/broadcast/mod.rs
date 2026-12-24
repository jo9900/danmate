//! Streams to a live platform: puts windows, screens, pictures and texts together into one picture,
//! mixes the sounds the streamer added, encodes both and sends them.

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
mod pictures_folder;
pub mod rtmp;
pub mod scene;

use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tauri::ipc::{Channel, InvokeResponseBody};
use tauri::{State, WebviewWindow};
use tokio::sync::broadcast::error::RecvError;

use crate::events::EventBus;
use crate::logs;
use crate::widgets::Widgets;
use board::Board;
pub use engine::{Session, sources};
use outlet::OutletStatus;
pub use scene::PictureChoice;
use rtmp::Target;
use scene::Scene;

/// Longest change from one scene to the next.
const MAX_FADE: Duration = Duration::from_secs(2);

/// Looks at the preview.
pub struct Viewer {
    /// Takes one picture (width and height as four bytes each, then NV12) and says whether more are wanted.
    pub show: Box<dyn Fn(Vec<u8>) -> bool + Send>,
    /// True while nobody can see the preview.
    pub is_hidden: Box<dyn Fn() -> bool + Send>,
}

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

/// A window, screen, picture or text of the scene on air.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PartStatus {
    pub id: String,
    pub state: PartState,
    /// Its own size, 0 while that is not known. Texts are measured at `REFERENCE_FONT_SIZE`.
    pub width: u32,
    pub height: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum PartState {
    Loading,
    Showing,
    /// The window sends no new pictures while it is minimized.
    Minimized,
    /// Closed or unplugged, which comes back by itself, or a missing file.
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
    pub parts: Vec<PartStatus>,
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
    #[error("this file is not a usable picture")]
    BadImage,
}

pub struct BroadcastSession {
    /// Exists while the go-live page is open or a broadcast runs.
    session: Mutex<Option<Session>>,
    board: Arc<Mutex<Board>>,
    /// The program's own copies of the pictures in all scenes.
    images: PathBuf,
}

impl BroadcastSession {
    /// Keeps the widgets in the picture in step with the room and the settings.
    pub fn new(bus: &EventBus, widgets: &Widgets, images: PathBuf) -> Self {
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
        Self { session: Mutex::new(None), board, images }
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
pub fn broadcast_open(
    window: WebviewWindow,
    session: State<'_, BroadcastSession>,
    preview: Channel<InvokeResponseBody>,
) -> Result<()> {
    if !engine::IS_SUPPORTED {
        return Err(BroadcastError::Unsupported);
    }
    let viewer = Viewer {
        show: Box::new(move |picture| preview.send(InvokeResponseBody::Raw(picture)).is_ok()),
        is_hidden: hidden_check(&window),
    };
    let start = || Session::start(session.board.clone(), session.images.clone());
    session.lock().get_or_insert_with(start).set_preview(Some(viewer));
    Ok(())
}

#[cfg(windows)]
fn hidden_check(window: &WebviewWindow) -> Box<dyn Fn() -> bool + Send> {
    let handle = window.hwnd().map(|handle| handle.0 as isize);
    Box::new(move || handle.as_ref().is_ok_and(|&handle| engine::is_minimized(handle)))
}

#[cfg(not(windows))]
fn hidden_check(_: &WebviewWindow) -> Box<dyn Fn() -> bool + Send> {
    Box::new(|| false)
}

/// The size the preview is shown at, in pixels of the screen.
#[tauri::command(async)]
pub fn broadcast_set_preview_size(session: State<'_, BroadcastSession>, width: u32, height: u32) {
    let even = |length: u32, longest: u32| length.clamp(160, longest) & !1;
    if let Some(session) = session.lock().as_ref() {
        session.set_preview_size((even(width, 1600), even(height, 900)));
    }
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

/// Puts a scene on air, or changes the one that is.
#[tauri::command(async)]
pub fn broadcast_show_scene(session: State<'_, BroadcastSession>, scene: Scene, fade_ms: u64) {
    lock(&session.board).set_shows_alerts(scene.has_alerts());
    if let Some(session) = session.lock().as_ref() {
        session.show(scene, Duration::from_millis(fade_ms).min(MAX_FADE));
    }
}

/// Keeps a copy of a picture, so that the original can be moved or deleted. Returns the name of the copy.
#[tauri::command(async)]
pub fn broadcast_add_image(session: State<'_, BroadcastSession>, path: PathBuf) -> Result<String> {
    if !engine::is_image(&path) {
        return Err(BroadcastError::BadImage);
    }
    pictures_folder::keep(&session.images, &path).map_err(|error| {
        logs::error("broadcast", &format!("cannot copy a picture: {error}"));
        BroadcastError::BadImage
    })
}

/// Deletes the copies that no scene uses any more.
#[tauri::command(async)]
pub fn broadcast_clean_images(session: State<'_, BroadcastSession>, used: Vec<String>) {
    pictures_folder::clean(&session.images, &used);
}

#[tauri::command(async)]
pub fn broadcast_set_sounds(session: State<'_, BroadcastSession>, choices: Vec<SoundChoice>) {
    if let Some(session) = session.lock().as_ref() {
        session.set_sounds(choices);
    }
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
