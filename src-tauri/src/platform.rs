//! Wiring for the broadcast, the local widget server and the overlay window.

use std::fmt::Display;
use std::sync::Arc;

use serde::Serialize;
use tauri::{AppHandle, Manager};

use crate::events::EventBus;
use crate::{broadcast, overlay, widgets};

pub const CODE_UNEXPECTED: &str = "unexpected";

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct CommandError {
    pub code: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

impl CommandError {
    pub fn new(code: &'static str) -> Self {
        Self { code, detail: None }
    }

    pub fn with_detail(code: &'static str, detail: impl Display) -> Self {
        Self { code, detail: Some(detail.to_string()) }
    }

    pub fn unexpected(detail: impl Display) -> Self {
        Self::with_detail(CODE_UNEXPECTED, detail)
    }
}

/// Call once from the Tauri `setup` hook, before any platform command can run.
pub fn platform_setup(app: &AppHandle, bus: Arc<EventBus>) {
    let widgets = widgets::start(bus.clone(), widgets::DEFAULT_PORT);
    let data = app.path().app_data_dir().unwrap_or_default();
    app.manage(broadcast::BroadcastSession::new(&bus, &widgets, data.join("scene-pictures")));
    app.manage(widgets);
    overlay::close_with_main_window(app);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn error_serializes_without_an_empty_detail() {
        let plain = serde_json::to_value(CommandError::new("notLoggedIn")).unwrap();
        assert_eq!(plain, serde_json::json!({ "code": "notLoggedIn" }));
        let detailed = serde_json::to_value(CommandError::unexpected("boom")).unwrap();
        assert_eq!(detailed, serde_json::json!({ "code": "unexpected", "detail": "boom" }));
    }
}
