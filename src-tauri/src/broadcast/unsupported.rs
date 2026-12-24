//! Stands in for the engine on systems it does not run on yet.

use std::sync::{Arc, Mutex};

use super::board::Board;
use super::rtmp::Target;
use super::{BroadcastError, BroadcastStatus, Format, PictureChoice, PreviewSink, SoundChoice, Sources};

pub const IS_SUPPORTED: bool = false;

pub struct Session;

impl Session {
    pub fn start(_: Arc<Mutex<Board>>) -> Self {
        Self
    }

    pub fn set_picture(&self, _: Option<PictureChoice>) {}

    pub fn set_sounds(&self, _: Vec<SoundChoice>) {}

    pub fn set_preview(&self, _: Option<PreviewSink>) {}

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
