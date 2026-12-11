use base64::Engine;
use image::ImageReader;
use photosort_core::{
    execute_sort, plan_sort, undo_run, validate_paths, DryRunPlan, HistoryStore, RunController,
    RunItemRecord, RunSummary, SortConfig, SortPreset, SortProgressEvent, UndoProgressEvent,
    UndoResult, DEFAULT_EXCLUDED_DIRS, DEFAULT_EXTENSIONS,
};
use serde::Serialize;
use std::io::Cursor;
use std::path::Path;
use std::sync::{Arc, Mutex};
use tauri::ipc::Channel;
use tauri::State;

struct AppState {
    history: HistoryStore,
    active_controller: Mutex<Option<RunController>>,
}

#[derive(Serialize)]
struct DefaultsPayload {
    extensions: Vec<String>,
    excluded_dirs: Vec<String>,
    history_db_path: String,
}

#[derive(Serialize)]
struct ThumbnailPayload {
    data_url: Option<String>,
    width: Option<u32>,
    height: Option<u32>,
    file_size: u64,
    ext: String,
    preview_note: Option<String>,
}

#[tauri::command]
fn get_defaults(state: State<'_, AppState>) -> DefaultsPayload {
    DefaultsPayload {
        extensions: DEFAULT_EXTENSIONS
            .iter()
            .map(|s| (*s).to_string())
            .collect(),
        excluded_dirs: DEFAULT_EXCLUDED_DIRS
            .iter()
            .map(|s| (*s).to_string())
            .collect(),
        history_db_path: state.history.db_path().to_string_lossy().to_string(),
    }
}

#[tauri::command]
fn validate_paths_cmd(source: String, destination: String) -> Result<(), String> {
    validate_paths(Path::new(&source), Path::new(&destination))
        .map(|_| ())
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn preview_dry_run(
    state: State<'_, AppState>,
    config: SortConfig,
) -> Result<DryRunPlan, String> {
    let controller = RunController::new();
    {
        let mut guard = state
            .active_controller
            .lock()
            .map_err(|_| "State lock error".to_string())?;
        *guard = Some(controller.clone());
    }

    let handle = tauri::async_runtime::spawn_blocking(move || {
        plan_sort(&config, &controller, |_| {}).map_err(|e| e.to_string())
    });

    let result = handle.await.map_err(|e| e.to_string())?;
    if let Ok(mut guard) = state.active_controller.lock() {
        *guard = None;
    }
    result
}

#[tauri::command]
async fn start_sort(
    state: State<'_, AppState>,
    config: SortConfig,
    on_event: Channel<SortProgressEvent>,
) -> Result<Option<String>, String> {
    let controller = RunController::new();
    {
        let mut guard = state
            .active_controller
            .lock()
            .map_err(|_| "State lock error".to_string())?;
        if guard.is_some() {
            return Err("A sort operation is already running".into());
        }
        *guard = Some(controller.clone());
    }

    let history = state.history.clone();
    let handle = tauri::async_runtime::spawn_blocking(move || {
        let h_ref = if config.dry_run { None } else { Some(&history) };
        execute_sort(&config, h_ref, &controller, |ev| {
            let _ = on_event.send(ev);
        })
        .map_err(|e| e.to_string())
    });

    let result = handle.await.map_err(|e| e.to_string())?;
    if let Ok(mut guard) = state.active_controller.lock() {
        *guard = None;
    }
    result
}

#[tauri::command]
fn pause_sort(state: State<'_, AppState>) -> Result<(), String> {
    let guard = state
        .active_controller
        .lock()
        .map_err(|_| "State lock error".to_string())?;
    if let Some(ctrl) = guard.as_ref() {
        ctrl.pause();
    }
    Ok(())
}

#[tauri::command]
fn resume_sort(state: State<'_, AppState>) -> Result<(), String> {
    let guard = state
        .active_controller
        .lock()
        .map_err(|_| "State lock error".to_string())?;
    if let Some(ctrl) = guard.as_ref() {
        ctrl.resume();
    }
    Ok(())
}

#[tauri::command]
fn cancel_sort(state: State<'_, AppState>) -> Result<(), String> {
    let guard = state
        .active_controller
        .lock()
        .map_err(|_| "State lock error".to_string())?;
    if let Some(ctrl) = guard.as_ref() {
        ctrl.cancel();
    }
    Ok(())
}

#[tauri::command]
fn list_history(
    state: State<'_, AppState>,
    limit: Option<usize>,
) -> Result<Vec<RunSummary>, String> {
    state
        .history
        .list_runs(limit.unwrap_or(50))
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn get_run_items(state: State<'_, AppState>, run_id: String) -> Result<Vec<RunItemRecord>, String> {
    state
        .history
        .get_run_items(&run_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn undo_run_cmd(
    state: State<'_, AppState>,
    run_id: String,
    on_progress: Channel<UndoProgressEvent>,
) -> Result<UndoResult, String> {
    let controller = RunController::new();
    {
        let mut guard = state
            .active_controller
            .lock()
            .map_err(|_| "State lock error".to_string())?;
        if guard.is_some() {
            return Err("Another operation is currently in progress".into());
        }
        *guard = Some(controller.clone());
    }

    let history = state.history.clone();
    let handle = tauri::async_runtime::spawn_blocking(move || {
        undo_run(&history, &run_id, &controller, |ev| {
            let _ = on_progress.send(ev);
        })
        .map_err(|e| e.to_string())
    });

    let result = handle.await.map_err(|e| e.to_string())?;
    if let Ok(mut guard) = state.active_controller.lock() {
        *guard = None;
    }
    result
}

#[tauri::command]
fn delete_run_cmd(state: State<'_, AppState>, run_id: String) -> Result<(), String> {
    state.history.delete_run(&run_id).map_err(|e| e.to_string())
}

#[tauri::command]
fn list_presets(state: State<'_, AppState>) -> Result<Vec<SortPreset>, String> {
    state.history.list_presets().map_err(|e| e.to_string())
}

#[tauri::command]
fn save_preset(
    state: State<'_, AppState>,
    name: String,
    description: String,
    config: SortConfig,
) -> Result<SortPreset, String> {
    state
        .history
        .save_preset(&name, &description, &config)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn delete_preset(state: State<'_, AppState>, id: String) -> Result<(), String> {
    state.history.delete_preset(&id).map_err(|e| e.to_string())
}

#[tauri::command]
async fn get_thumbnail(path: String) -> Result<ThumbnailPayload, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let p = Path::new(&path);
        let meta = std::fs::metadata(p).map_err(|e| e.to_string())?;
        let file_size = meta.len();
        let ext = p
            .extension()
            .and_then(|e| e.to_str())
            .map(|s| s.to_ascii_uppercase())
            .unwrap_or_default();

        let reader = match ImageReader::open(p).and_then(|r| r.with_guessed_format()) {
            Ok(r) => r,
            Err(_) => {
                return Ok(ThumbnailPayload {
                    data_url: None,
                    width: None,
                    height: None,
                    file_size,
                    ext,
                    preview_note: Some("Preview unavailable for this container/RAW format".into()),
                });
            }
        };

        match reader.decode() {
            Ok(img) => {
                let width = img.width();
                let height = img.height();
                let thumb = img.thumbnail(320, 320);
                let mut buf = Cursor::new(Vec::new());
                thumb
                    .write_to(&mut buf, image::ImageFormat::Png)
                    .map_err(|e| e.to_string())?;
                let b64 = base64::engine::general_purpose::STANDARD.encode(buf.into_inner());
                Ok(ThumbnailPayload {
                    data_url: Some(format!("data:image/png;base64,{b64}")),
                    width: Some(width),
                    height: Some(height),
                    file_size,
                    ext,
                    preview_note: None,
                })
            }
            Err(_) => Ok(ThumbnailPayload {
                data_url: None,
                width: None,
                height: None,
                file_size,
                ext,
                preview_note: Some("Preview unavailable for this container/RAW format".into()),
            }),
        }
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let history = HistoryStore::open_default().expect("failed to initialize history SQLite DB");
    let state = AppState {
        history,
        active_controller: Mutex::new(None),
    };

    // Keep Arc unused warning away if needed; state managed by Tauri directly
    let _ = Arc::new(());

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .manage(state)
        .invoke_handler(tauri::generate_handler![
            get_defaults,
            validate_paths_cmd,
            preview_dry_run,
            start_sort,
            pause_sort,
            resume_sort,
            cancel_sort,
            list_history,
            get_run_items,
            undo_run_cmd,
            delete_run_cmd,
            list_presets,
            save_preset,
            delete_preset,
            get_thumbnail,
        ])
        .run(tauri::generate_context!())
        .expect("error while running PhotoSort application");
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{ImageBuffer, Rgba};
    use tempfile::TempDir;

    #[test]
    fn validate_paths_cmd_rejects_same_dir_and_accepts_disjoint() {
        let tmp = TempDir::new().unwrap();
        let src = tmp.path().join("src");
        let dest = tmp.path().join("dest");
        std::fs::create_dir_all(&src).unwrap();

        assert!(validate_paths_cmd(
            src.to_string_lossy().into_owned(),
            src.to_string_lossy().into_owned()
        )
        .is_err());

        assert!(validate_paths_cmd(
            src.to_string_lossy().into_owned(),
            dest.to_string_lossy().into_owned()
        )
        .is_ok());
    }

    #[test]
    fn get_thumbnail_encodes_png_data_url_with_dimensions() {
        let tmp = TempDir::new().unwrap();
        let img_path = tmp.path().join("sample.png");
        let img: ImageBuffer<Rgba<u8>, Vec<u8>> =
            ImageBuffer::from_pixel(64, 32, Rgba([16, 185, 129, 255]));
        img.save(&img_path).unwrap();

        let payload =
            tauri::async_runtime::block_on(get_thumbnail(img_path.to_string_lossy().into_owned()))
                .unwrap();
        assert_eq!(payload.width, Some(64));
        assert_eq!(payload.height, Some(32));
        assert_eq!(payload.ext, "PNG");
        assert!(payload
            .data_url
            .as_deref()
            .unwrap()
            .starts_with("data:image/png;base64,"));
    }
}
