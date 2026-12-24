//! Everything that needs Windows: capture, sound, encoding.

mod audio;
mod capture;
mod devices;
mod graphics;
mod images;
mod parts;
mod pictures;
mod sheets;
mod sound_encoder;
mod sounds;
mod system;
mod video_encoder;

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use super::board::Board;
use super::outlet::{Outlet, Packet};
use super::rtmp::{StreamFacts, Target};
use super::scene::Scene;
use super::{
    BroadcastError, BroadcastStatus, Format, ScreenItem, SoundChoice, SoundDevice, SoundProgram, Sources, Viewer,
    WindowItem,
};
use pictures::Pictures;
use sounds::Sounds;
use system::Processes;

pub const IS_SUPPORTED: bool = true;

/// The common time of picture and sound.
#[derive(Clone, Copy)]
struct Clock(Instant);

impl Clock {
    fn blocks_since(self, length: Duration) -> u64 {
        (self.0.elapsed().as_nanos() / length.as_nanos()) as u64
    }

    fn moment(self, length: Duration, block: u64) -> Instant {
        self.0 + Duration::from_nanos(length.as_nanos() as u64 * block)
    }
}

/// Where finished packets go, as long as there is a broadcast.
#[derive(Clone, Default)]
struct Exit(Arc<Mutex<Option<Arc<Outlet>>>>);

impl Exit {
    fn current(&self) -> Option<Arc<Outlet>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    fn set(&self, outlet: Option<Arc<Outlet>>) -> Option<Arc<Outlet>> {
        std::mem::replace(&mut *self.0.lock().unwrap_or_else(PoisonError::into_inner), outlet)
    }

    fn push(&self, packet: Packet) {
        if let Some(outlet) = self.current() {
            outlet.push(packet);
        }
    }
}

/// Capture and sound, with or without a broadcast.
pub struct Session {
    pictures: Pictures,
    sounds: Sounds,
    exit: Exit,
    format: Option<Format>,
    connected: Option<Instant>,
}

impl Session {
    /// `images` is the folder with the pictures of all scenes.
    pub fn start(board: Arc<Mutex<Board>>, images: PathBuf) -> Self {
        let (clock, exit) = (Clock(Instant::now()), Exit::default());
        Self {
            pictures: Pictures::start(clock, exit.clone(), board, images),
            sounds: Sounds::start(clock, exit.clone()),
            exit,
            format: None,
            connected: None,
        }
    }

    /// Another scene comes in while the one before fades out.
    pub fn show(&self, scene: Scene, fade: Duration) {
        self.pictures.show(scene, fade);
    }

    pub fn set_sounds(&self, choices: Vec<SoundChoice>) {
        self.sounds.set(choices);
    }

    pub fn set_preview(&self, preview: Option<Viewer>) {
        self.pictures.show_preview(preview);
    }

    pub fn set_preview_size(&self, size: (u32, u32)) {
        self.pictures.set_preview_size(size);
    }

    /// Starts the encoders, so that a problem shows before anybody is live.
    pub fn prepare(&mut self, format: Format) -> Result<(), BroadcastError> {
        self.stop();
        self.pictures.start_encoding(format.clone())?;
        self.sounds.set_encoding(true);
        self.format = Some(format);
        Ok(())
    }

    pub fn connect(&mut self, target: Target) -> Result<(), BroadcastError> {
        let Some(format) = &self.format else { return Err(BroadcastError::NotPrepared) };
        let facts = StreamFacts {
            width: format.width,
            height: format.height,
            fps: format.fps,
            video_kbps: format.video_kbps,
            audio_kbps: sound_encoder::KBPS,
        };
        self.release(Some(Arc::new(Outlet::start(target, facts))));
        self.connected = Some(Instant::now());
        Ok(())
    }

    pub fn stop(&mut self) {
        self.release(None);
        self.sounds.set_encoding(false);
        self.pictures.stop_encoding();
        self.format = None;
        self.connected = None;
    }

    /// Closing a connection can take seconds when the network is gone.
    fn release(&self, next: Option<Arc<Outlet>>) {
        if let Some(old) = self.exit.set(next) {
            std::thread::spawn(move || drop(old));
        }
    }

    pub fn status(&self) -> BroadcastStatus {
        let pictures = self.pictures.status();
        let (sounds, mix_peak) = self.sounds.status();
        BroadcastStatus {
            parts: pictures.parts,
            sounds,
            mix_peak,
            sound_breaks: self.sounds.breaks(),
            encoder: pictures.encoder,
            outlet: self.exit.current().map(|outlet| outlet.status()),
            seconds: self.connected.map_or(0, |since| since.elapsed().as_secs()),
        }
    }

    pub fn is_live(&self) -> bool {
        self.connected.is_some()
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Whether the file is a picture this program can show.
pub fn is_image(path: &Path) -> bool {
    images::read(path).is_ok()
}

pub use system::is_minimized;

/// What the streamer can choose from right now.
pub fn sources() -> Sources {
    let processes = Processes::snapshot();
    let windows = system::app_windows(&processes);
    let sounding: HashSet<u32> = devices::sounding_processes().into_iter().map(|id| processes.root_of(id)).collect();
    let own = processes.root_of(std::process::id());

    let mut programs: Vec<SoundProgram> = Vec::new();
    let with_window = windows.iter().map(|window| processes.root_of(window.process_id));
    for id in sounding.iter().copied().chain(with_window).filter(|&id| id != own) {
        let Some(program) = processes.program(id) else { continue };
        if programs.iter().any(|known| known.program.eq_ignore_ascii_case(program)) {
            continue;
        }
        let label = system::program_label(id).unwrap_or_else(|| program.trim_end_matches(".exe").to_owned());
        programs.push(SoundProgram { program: program.to_owned(), label, has_sound: sounding.contains(&id) });
    }
    programs.sort_by_key(|program| (!program.has_sound, program.label.to_lowercase()));

    Sources {
        windows: windows
            .into_iter()
            .map(|window| WindowItem { handle: window.handle as i64, title: window.title, program: window.program })
            .collect(),
        screens: system::screens()
            .into_iter()
            .map(|screen| ScreenItem { name: screen.name, width: screen.width, height: screen.height })
            .collect(),
        programs,
        devices: devices::audio_devices()
            .into_iter()
            .map(|device| SoundDevice { id: device.id, name: device.name, is_output: device.is_output })
            .collect(),
    }
}
