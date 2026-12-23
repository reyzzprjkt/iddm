use iddm_core::manager::Manager;
use iddm_core::{Download, Settings, Status};
use std::collections::HashSet;
use std::sync::{Arc, Mutex};
use tauri::{Emitter, Manager as TauriManager, State};
use tauri_plugin_notification::NotificationExt;

struct AppState {
    manager: Arc<Manager>,
}

#[tauri::command]
fn list_downloads(state: State<AppState>) -> Vec<Download> {
    state.manager.list()
}

#[tauri::command]
fn add_download(
    state: State<AppState>,
    url: String,
    filename: Option<String>,
    connections: u32,
    start_now: bool,
) -> Result<Download, String> {
    state.manager.add(&url, filename, connections, start_now)
}

#[tauri::command]
fn pause_download(state: State<AppState>, id: String) {
    state.manager.pause(&id);
}

#[tauri::command]
fn resume_download(state: State<AppState>, id: String) {
    state.manager.resume(&id);
}

#[tauri::command]
fn remove_download(state: State<AppState>, id: String, delete_file: bool) {
    state.manager.remove(&id, delete_file);
}

#[tauri::command]
fn pause_all(state: State<AppState>) {
    state.manager.pause_all();
}

#[tauri::command]
fn resume_all(state: State<AppState>) {
    state.manager.resume_all();
}

#[tauri::command]
fn get_settings(state: State<AppState>) -> Settings {
    state.manager.settings()
}

#[tauri::command]
fn update_settings(state: State<AppState>, settings: Settings) {
    state.manager.update_settings(settings);
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct LogInfo {
    path: String,
    text: String,
}

/// 200 baris log terakhir + path file, untuk tombol Salin log.
#[tauri::command]
fn get_log(state: State<AppState>) -> LogInfo {
    LogInfo {
        path: state.manager.log.path().to_string_lossy().into_owned(),
        text: state.manager.log.tail(200),
    }
}

#[tauri::command]
fn open_download_folder(
    state: State<AppState>,
    app: tauri::AppHandle,
    id: String,
) -> Result<(), String> {
    let dl = state
        .manager
        .list()
        .into_iter()
        .find(|d| d.id == id)
        .ok_or("Unduhan tidak ditemukan")?;
    std::fs::create_dir_all(&dl.dir).ok();
    tauri_plugin_opener::OpenerExt::opener(&app)
        .open_path(dl.dir, None::<&str>)
        .map_err(|e| {
            state.manager.log.error(&format!("buka folder gagal: {e}"));
            e.to_string()
        })
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let data_dir = app.path().app_data_dir().expect("app data dir");
            let handle = app.handle().clone();
            let notified: Arc<Mutex<HashSet<String>>> = Arc::new(Mutex::new(HashSet::new()));
            // The manager pushes the full list on every (throttled) change;
            // we forward it to the UI and fire a notification the first
            // time a download reaches Done.
            let sink = Arc::new(move |downloads: Vec<Download>| {
                let _ = handle.emit("iddm://downloads", &downloads);
                let settings_on = handle
                    .try_state::<AppState>()
                    .map(|s| s.manager.settings().notifications)
                    .unwrap_or(true);
                if !settings_on {
                    return;
                }
                let mut seen = notified.lock().unwrap();
                for d in &downloads {
                    if d.status == Status::Done && seen.insert(d.id.clone()) {
                        let _ = handle
                            .notification()
                            .builder()
                            .title("IDDM — Unduhan selesai")
                            .body(&d.filename)
                            .show();
                    }
                }
            });
            let manager = Manager::load(data_dir, Some(sink));
            app.manage(AppState { manager });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            list_downloads,
            add_download,
            pause_download,
            resume_download,
            remove_download,
            pause_all,
            resume_all,
            get_settings,
            update_settings,
            open_download_folder,
            get_log
        ])
        .run(tauri::generate_context!())
        .expect("error while running IDDM");
}
