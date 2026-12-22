mod secrets;
#[cfg(feature = "unofficial")]
mod unofficial;

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct AppFeatures {
    unofficial: bool,
}

#[tauri::command]
fn app_features() -> AppFeatures {
    AppFeatures {
        unofficial: cfg!(feature = "unofficial"),
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default().plugin(tauri_plugin_opener::init());

    #[cfg(feature = "unofficial")]
    let builder = builder.invoke_handler(tauri::generate_handler![
        app_features,
        unofficial::login::login_qr_start,
        unofficial::login::login_qr_poll,
        unofficial::login::login_status,
        unofficial::login::logout,
    ]);
    #[cfg(not(feature = "unofficial"))]
    let builder = builder.invoke_handler(tauri::generate_handler![app_features]);

    builder
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
