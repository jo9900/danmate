//! Always-on-top transparent window that shows the widgets over other apps.

use serde::Serialize;
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent};
use tauri_plugin_window_state::{AppHandleExt, StateFlags};

use crate::logs;
use crate::platform::CommandError;
use crate::widgets::Widgets;

pub const OVERLAY_LABEL: &str = "overlay";
const MAIN_LABEL: &str = "main";
/// What is kept between runs for every window: place and size, not whether it was showing.
pub const REMEMBERED_WINDOW_STATE: StateFlags =
    StateFlags::POSITION.union(StateFlags::SIZE).union(StateFlags::MAXIMIZED);
const LOG_SCOPE: &str = "overlay";
const WINDOW_TITLE: &str = "Danmate overlay";
const DEFAULT_WIDTH: f64 = 520.0;
const DEFAULT_HEIGHT: f64 = 720.0;
const MIN_WIDTH: f64 = 240.0;
const MIN_HEIGHT: f64 = 160.0;

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OverlayStatus {
    pub visible: bool,
    pub locked: bool,
}

fn window_error(error: tauri::Error) -> CommandError {
    logs::error(LOG_SCOPE, &error.to_string());
    CommandError::unexpected(error)
}

/// Writes window places to disk now, so a crash or a forced quit later does not lose them.
fn remember_window_places(app: &AppHandle) {
    if let Err(error) = app.save_window_state(REMEMBERED_WINDOW_STATE) {
        logs::warn(LOG_SCOPE, &format!("window places not saved: {error}"));
    }
}

fn overlay_url(widgets: &Widgets) -> Result<WebviewUrl, CommandError> {
    let url = format!("{}?overlay=1", widgets.info()?.urls.all);
    url.parse().map(WebviewUrl::External).map_err(CommandError::unexpected)
}

fn create_window(app: &AppHandle, widgets: &Widgets) -> Result<WebviewWindow, CommandError> {
    let window = WebviewWindowBuilder::new(app, OVERLAY_LABEL, overlay_url(widgets)?)
        .title(WINDOW_TITLE)
        .inner_size(DEFAULT_WIDTH, DEFAULT_HEIGHT)
        .min_inner_size(MIN_WIDTH, MIN_HEIGHT)
        .transparent(true)
        .decorations(false)
        .shadow(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(true)
        // Lets the first click on an unfocused overlay start a drag.
        .accept_first_mouse(true)
        .build()
        .map_err(window_error)?;
    window.set_ignore_cursor_events(widgets.overlay_locked()).map_err(window_error)?;
    Ok(window)
}

/// Without this a hidden overlay would keep the app running after the main window is closed.
pub fn close_with_main_window(app: &AppHandle) {
    let Some(main_window) = app.get_webview_window(MAIN_LABEL) else {
        return;
    };
    let app = app.clone();
    main_window.on_window_event(move |event| {
        if !matches!(event, WindowEvent::Destroyed) {
            return;
        }
        if let Some(overlay) = app.get_webview_window(OVERLAY_LABEL) {
            let _ = overlay.close();
        }
    });
}

// Window commands are async because creating a window from a synchronous
// command deadlocks on Windows.
#[tauri::command]
pub async fn overlay_show(app: AppHandle, widgets: tauri::State<'_, Widgets>) -> Result<(), CommandError> {
    let window = match app.get_webview_window(OVERLAY_LABEL) {
        Some(window) => window,
        None => create_window(&app, &widgets)?,
    };
    window.show().map_err(window_error)
}

#[tauri::command]
pub async fn overlay_hide(app: AppHandle) -> Result<(), CommandError> {
    let Some(window) = app.get_webview_window(OVERLAY_LABEL) else {
        return Ok(());
    };
    remember_window_places(&app);
    window.hide().map_err(window_error)
}

/// Locked: clicks pass through to whatever is underneath. Unlocked: the page
/// shows a border and the window can be dragged and resized.
#[tauri::command]
pub async fn overlay_set_locked(
    app: AppHandle,
    widgets: tauri::State<'_, Widgets>,
    locked: bool,
) -> Result<(), CommandError> {
    widgets.set_overlay_locked(locked);
    let Some(window) = app.get_webview_window(OVERLAY_LABEL) else {
        return Ok(());
    };
    // Locking is what people do right after placing the overlay.
    remember_window_places(&app);
    window.set_ignore_cursor_events(locked).map_err(window_error)
}

#[tauri::command]
pub async fn overlay_status(app: AppHandle, widgets: tauri::State<'_, Widgets>) -> Result<OverlayStatus, CommandError> {
    let visible = app
        .get_webview_window(OVERLAY_LABEL)
        .is_some_and(|window| window.is_visible().unwrap_or(false));
    Ok(OverlayStatus { visible, locked: widgets.overlay_locked() })
}

#[cfg(test)]
mod tests {
    use tauri::utils::acl::capability::Capability;

    use super::*;

    const OVERLAY_CAPABILITY: &str = include_str!("../capabilities/overlay.json");

    #[test]
    fn capability_covers_the_overlay_page_and_nothing_remote() {
        let capability: Capability = serde_json::from_str(OVERLAY_CAPABILITY).unwrap();
        assert_eq!(capability.windows, [OVERLAY_LABEL]);
        assert!(!capability.local);
        let patterns = capability.remote.unwrap().urls;
        let matches = |url: &str| {
            let url: tauri::Url = url.parse().unwrap();
            patterns.iter().any(|pattern| pattern.parse::<tauri::utils::url::UrlPattern>().unwrap().test(&url))
        };
        assert!(matches("http://127.0.0.1:17365/widget/all?overlay=1"));
        assert!(matches("http://127.0.0.1:17372/widget/all?overlay=1"));
        assert!(!matches("https://example.com/widget/all?overlay=1"));
        assert!(!matches("http://127.0.0.1.example.com:17365/widget/all"));
    }
}
