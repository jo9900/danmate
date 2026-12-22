pub mod events;
pub mod logs;
pub mod obs;
pub mod overlay;
pub mod platform;
pub mod secrets;
pub mod tts;
#[cfg(feature = "unofficial")]
pub mod unofficial;
pub mod widgets;

use std::sync::Arc;

use events::{EventBus, LiveEvent};
use tauri::Manager;

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct AppFeatures {
    unofficial: bool,
}

#[tauri::command]
fn app_features() -> AppFeatures {
    AppFeatures { unofficial: cfg!(feature = "unofficial") }
}

/// Publishes a made-up event so the user can check overlay, alerts and read-aloud
/// without being live.
#[tauri::command]
fn debug_emit_event(bus: tauri::State<'_, Arc<EventBus>>, event: LiveEvent) {
    bus.publish(event);
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let bus = Arc::new(EventBus::default());

    let builder = tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_store::Builder::default().build())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .manage(bus.clone())
        .setup(move |app| {
            bus.attach(app.handle().clone());
            logs::info("app", "started");
            let _ = app.get_webview_window("main");
            Ok(())
        });

    #[cfg(feature = "unofficial")]
    let builder = builder.invoke_handler(tauri::generate_handler![
        app_features,
        debug_emit_event,
        logs::log_write,
        logs::logs_export,
        secrets::secret_set,
        secrets::secret_has,
        secrets::secret_delete,
        unofficial::login::login_qr_start,
        unofficial::login::login_qr_poll,
        unofficial::login::login_status,
        unofficial::login::logout,
    ]);
    #[cfg(not(feature = "unofficial"))]
    let builder = builder.invoke_handler(tauri::generate_handler![
        app_features,
        debug_emit_event,
        logs::log_write,
        logs::logs_export,
        secrets::secret_set,
        secrets::secret_has,
        secrets::secret_delete,
    ]);

    builder
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
