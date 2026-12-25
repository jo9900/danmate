//! Stands in for the engine on systems it does not run on yet.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use super::board::Board;
use super::rtmp::Target;
use super::scene::Scene;
use super::{BroadcastError, BroadcastStatus, Format, SoundChoice, Sources, Viewer};

pub const IS_SUPPORTED: bool = false;

pub struct Session;

impl Session {
    pub fn start(_: Arc<Mutex<Board>>, _: PathBuf) -> Self {
        Self
    }

    pub fn show(&self, _: Scene, _: Duration) {}

    pub fn set_sounds(&self, _: Vec<SoundChoice>) {}

    pub fn set_preview(&self, _: Option<Viewer>) {}

    pub fn set_preview_size(&self, _: (u32, u32)) {}

    pub fn prepare(&mut self, _: Format) -> Result<(), BroadcastError> {
        Err(BroadcastError::Unsupported)
    }

    pub fn connect(&mut self, _: Target) -> Result<(), BroadcastError> {
        Err(BroadcastError::Unsupported)
    }

    pub fn stop(&mut self) {}

    pub fn status(&self) -> BroadcastStatus {
        BroadcastStatus::default()
    }

    pub fn is_live(&self) -> bool {
        false
    }
}

pub fn sources() -> Sources {
    Sources::default()
}

pub fn is_image(_: &Path) -> bool {
    false
}
