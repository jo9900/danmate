pub mod broadcast;
pub mod events;
pub mod logs;
pub mod melotts;
pub mod overlay;
pub mod platform;
pub mod secrets;
pub mod tts;
#[cfg(feature = "unofficial")]
pub mod unofficial;
pub mod widgets;

use std::sync::Arc;

use tauri::Manager;

use events::{EventBus, LiveEvent};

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

fn focus_main_window(app: &tauri::AppHandle) {
    let Some(window) = app.get_webview_window("main") else {
        return;
    };
    let _ = window.unminimize();
    let _ = window.show();
    let _ = window.set_focus();
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let bus = Arc::new(EventBus::default());

    let builder = tauri::Builder::default()
        // Must be the first plugin. A second copy would open a second chat
        // connection, read every line twice and move the widget server to another port.
        .plugin(tauri_plugin_single_instance::init(|app, _arguments, _directory| focus_main_window(app)))
        // Remembers where each window was and how big, and puts it back when the
        // window is created again, unless no connected display shows that spot any more.
        .plugin(tauri_plugin_window_state::Builder::default().with_state_flags(overlay::REMEMBERED_WINDOW_STATE).build())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_store::Builder::default().build())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .manage(bus.clone())
        .setup(move |app| {
            bus.attach(app.handle().clone());
            platform::platform_setup(app.handle(), bus.clone());
            melotts::setup(app.handle())?;
            logs::info("app", "started");
            Ok(())
        });

    #[cfg(feature = "unofficial")]
    let builder = builder.manage(unofficial::danmaku::new_state());

    #[cfg(feature = "unofficial")]
    let builder = builder.invoke_handler(tauri::generate_handler![
        app_features,
        debug_emit_event,
        logs::log_write,
        logs::logs_export,
        secrets::secret_set,
        secrets::secret_has,
        secrets::secret_delete,
        broadcast::broadcast_supported,
        broadcast::broadcast_sources,
        broadcast::broadcast_open,
        broadcast::broadcast_close,
        broadcast::broadcast_show_scene,
        broadcast::broadcast_add_image,
        broadcast::broadcast_clean_images,
        broadcast::broadcast_set_preview_size,
        broadcast::broadcast_set_sounds,
        broadcast::broadcast_status,
        broadcast::broadcast_prepare,
        broadcast::broadcast_connect,
        broadcast::broadcast_stop,
        widgets::widgets_set_config,
        overlay::overlay_show,
        overlay::overlay_hide,
        overlay::overlay_set_locked,
        overlay::overlay_status,
        tts::tts_synthesize,
        melotts::melotts_status,
        melotts::melotts_set_wanted,
        melotts::melotts_download,
        melotts::melotts_cancel_download,
        melotts::melotts_install_from,
        melotts::melotts_remove,
        unofficial::login::login_qr_start,
        unofficial::login::login_qr_poll,
        unofficial::login::login_status,
        unofficial::login::logout,
        unofficial::room::room_info,
        unofficial::room::area_list,
        unofficial::room::live_start,
        unofficial::room::live_face_auth_done,
        unofficial::room::live_stop,
        unofficial::room::live_update_title,
        unofficial::cover::cover_info,
        unofficial::cover::cover_update,
        unofficial::danmaku::danmaku_connect,
        unofficial::danmaku::danmaku_disconnect,
        unofficial::danmaku::danmaku_status,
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
        broadcast::broadcast_supported,
        broadcast::broadcast_sources,
        broadcast::broadcast_open,
        broadcast::broadcast_close,
        broadcast::broadcast_show_scene,
        broadcast::broadcast_add_image,
        broadcast::broadcast_clean_images,
        broadcast::broadcast_set_preview_size,
        broadcast::broadcast_set_sounds,
        broadcast::broadcast_status,
        broadcast::broadcast_prepare,
        broadcast::broadcast_connect,
        broadcast::broadcast_stop,
        widgets::widgets_set_config,
        overlay::overlay_show,
        overlay::overlay_hide,
        overlay::overlay_set_locked,
        overlay::overlay_status,
        tts::tts_synthesize,
        melotts::melotts_status,
        melotts::melotts_set_wanted,
        melotts::melotts_download,
        melotts::melotts_cancel_download,
        melotts::melotts_install_from,
        melotts::melotts_remove,
    ]);

    builder
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
