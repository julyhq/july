//! Tauri commands for the import from Jan.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use tauri::{AppHandle, Emitter, Runtime};

use super::{
    describe, jan_config_dirs, locate_jan_data, run, AppSettings, ImportOptions, ImportReport,
    JanInstall, OsSecrets, Progress,
};
use crate::core::app::commands::resolve_jan_data_folder;
use crate::core::app::paths;

/// The import in progress, so it can be cancelled and never runs twice.
static RUNNING: Mutex<Option<Arc<Progress>>> = Mutex::new(None);

fn locate() -> Option<PathBuf> {
    let data_dir = paths::data_dir()?;
    // Jan on Linux once kept its configuration under XDG_CONFIG_HOME. Only
    // look there when the data folder is the real one, so a test or e2e run
    // that redirects the data folder never reaches the user's.
    let config_dir = (Some(&data_dir) == dirs::data_dir().as_ref() && cfg!(target_os = "linux"))
        .then(dirs::config_dir)
        .flatten();
    locate_jan_data(
        &jan_config_dirs(&data_dir, config_dir.as_deref()),
        &resolve_jan_data_folder(),
    )
}

/// Whether a process that looks like Jan's desktop app is running.
fn jan_running() -> bool {
    use sysinfo::{ProcessesToUpdate, System};
    let mut table = System::new();
    table.refresh_processes(ProcessesToUpdate::All, true);
    let own = std::process::id();
    table.processes().values().any(|p| {
        p.pid().as_u32() != own
            && matches!(
                p.name().to_string_lossy().to_ascii_lowercase().as_str(),
                "jan" | "jan.exe" | "jan-desktop" | "jan-desktop.exe"
            )
    })
}

/// What July found of Jan's, or `None` when Jan's data folder isn't there.
/// Reads files only; never the keyring.
#[tauri::command]
pub async fn jan_import_detect() -> Result<Option<JanInstall>, String> {
    tauri::async_runtime::spawn_blocking(|| {
        locate().map(|jan_data| JanInstall {
            jan_running: jan_running(),
            ..describe(&jan_data, &resolve_jan_data_folder())
        })
    })
    .await
    .map_err(|e| e.to_string())
}

/// Run the import the user chose. Progress arrives as `jan-import-progress`
/// events; `jan_import_cancel` stops it between files (a file being copied is
/// removed).
#[tauri::command]
pub async fn jan_import_run<R: Runtime>(
    app: AppHandle<R>,
    options: ImportOptions,
) -> Result<ImportReport, String> {
    let jan_data = locate().ok_or("Jan's data folder was not found.")?;
    let july_data = resolve_jan_data_folder();
    let progress = {
        let mut running = RUNNING.lock().map_err(|e| e.to_string())?;
        if running.is_some() {
            return Err("An import from Jan is already running.".into());
        }
        let app = app.clone();
        let progress = Arc::new(Progress::new(move |event| {
            let _ = app.emit("jan-import-progress", event);
        }));
        *running = Some(progress.clone());
        progress
    };
    let result = tauri::async_runtime::spawn_blocking(move || {
        run(
            &jan_data,
            &july_data,
            &options,
            &OsSecrets,
            &AppSettings,
            &progress,
        )
    })
    .await
    .map_err(|e| e.to_string());
    if let Ok(mut running) = RUNNING.lock() {
        *running = None;
    }
    let report = result??;
    log::info!(
        "Imported from Jan: {} conversations, {} settings, {} API keys, {} models",
        report.conversations_imported,
        report.settings_imported.len(),
        report.api_keys_imported,
        report.models_imported
    );
    Ok(report)
}

#[tauri::command]
pub fn jan_import_cancel() {
    if let Ok(running) = RUNNING.lock() {
        if let Some(progress) = running.as_ref() {
            progress.cancel();
        }
    }
}
