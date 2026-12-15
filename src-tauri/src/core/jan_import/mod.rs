//! Import from Jan, started by the user from setup or from Settings.
//!
//! July keeps its own data folder and never reads Jan's on its own. This
//! module is the one exception, and it only runs when the user asks: it finds
//! Jan's data folder, says what is in it, and copies the parts the user picks
//! into July's folder. Each part is optional:
//!
//! - conversations: `threads/` and `assistants/` entries July does not have;
//! - settings: Jan's settings store (minus Jan-only and privacy-relevant
//!   values, see [`settings`]) and its MCP servers, added switched off;
//! - API keys: the provider keys Jan stores in the OS keyring (or in its
//!   encrypted fallback file), for providers July has no key for;
//! - local models, in one of three ways the user chooses (see [`ModelMode`]).
//!
//! Nothing of Jan's is changed or deleted, except by the shared-folder model
//! mode, which moves Jan's model files to a folder the user names and points
//! Jan's `model.yml` at them, keeping a backup of each file it rewrites.

pub mod commands;
mod files;
mod models;
mod settings;

#[cfg(test)]
mod tests;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

pub use files::Progress;
pub use models::{JanModel, ModelMode};

/// What July found in Jan's data folder, for the import dialog.
#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct JanInstall {
    pub data_folder: String,
    pub conversations: usize,
    pub assistants: usize,
    /// Settings namespaces that would be imported.
    pub settings: usize,
    pub mcp_servers: usize,
    /// Stored secrets Jan's index names. `None` when Jan keeps no index, in
    /// which case the import asks the keyring for each provider Jan lists.
    pub api_keys: Option<usize>,
    pub models: Vec<JanModel>,
    pub models_bytes: u64,
    /// Whether Jan's and July's data folders are on the same volume, which
    /// hard links need.
    pub same_volume: bool,
    /// Free space on the volume of July's data folder.
    pub free_bytes: Option<u64>,
    /// Whether a process that looks like Jan is running. The shared-folder
    /// mode rewrites Jan's model files, which a running Jan may overwrite.
    pub jan_running: bool,
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ImportOptions {
    #[serde(default)]
    pub conversations: bool,
    #[serde(default)]
    pub settings: bool,
    #[serde(default)]
    pub api_keys: bool,
    /// `None` leaves models out.
    #[serde(default)]
    pub models: Option<ModelMode>,
}

#[derive(Debug, Clone, Serialize, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ImportReport {
    pub conversations_imported: usize,
    pub conversations_skipped: usize,
    pub assistants_imported: usize,
    pub assistants_skipped: usize,
    pub settings_imported: Vec<String>,
    pub mcp_servers_imported: usize,
    pub mcp_servers_skipped: usize,
    pub api_keys_imported: usize,
    pub api_keys_skipped: usize,
    pub models_imported: usize,
    pub models_skipped: usize,
    pub bytes_copied: u64,
    pub warnings: Vec<String>,
    pub cancelled: bool,
}

/// Folders where Jan keeps its app configuration (`settings.json`, whose
/// `data_folder` says where Jan's data lives), most current first.
pub(crate) fn jan_config_dirs(data_dir: &Path, config_dir: Option<&Path>) -> Vec<PathBuf> {
    let mut dirs = vec![data_dir.join("Jan"), data_dir.join("jan.ai.app")];
    if let Some(config_dir) = config_dir {
        let legacy = config_dir.join("Jan");
        if !dirs.contains(&legacy) {
            dirs.push(legacy);
        }
    }
    dirs
}

/// Find Jan's data folder: the `data_folder` Jan's configuration names, else
/// Jan's default. A folder that is July's own is never Jan's.
pub(crate) fn locate_jan_data(config_dirs: &[PathBuf], july_data: &Path) -> Option<PathBuf> {
    let mut candidates: Vec<PathBuf> = config_dirs
        .iter()
        .filter_map(|dir| configured_data_folder(&dir.join("settings.json")))
        .collect();
    if let Some(first) = config_dirs.first() {
        candidates.push(first.join("data"));
    }
    candidates
        .into_iter()
        .find(|c| looks_like_jan_data(c) && !files::same_path(c, july_data))
}

fn configured_data_folder(config: &Path) -> Option<PathBuf> {
    let text = std::fs::read_to_string(config).ok()?;
    let value: serde_json::Value = serde_json::from_str(&text).ok()?;
    let folder = value.get("data_folder")?.as_str()?;
    (!folder.is_empty()).then(|| PathBuf::from(folder))
}

fn looks_like_jan_data(dir: &Path) -> bool {
    dir.is_dir()
        && ["threads", "assistants", "llamacpp", "mlx"]
            .iter()
            .any(|sub| dir.join(sub).is_dir())
}

fn count_entries(dir: &Path) -> usize {
    std::fs::read_dir(dir)
        .map(|entries| {
            entries
                .filter_map(Result::ok)
                .filter(|e| e.path().is_dir())
                .count()
        })
        .unwrap_or(0)
}

/// Describe Jan's data folder for the dialog. Reads only: no keyring access,
/// so it never triggers a system prompt.
pub(crate) fn describe(jan_data: &Path, july_data: &Path) -> JanInstall {
    let models = models::list(jan_data, july_data);
    let models_bytes = models.iter().map(|m| m.size_bytes).sum();
    let settings_store = settings::importable(jan_data);
    JanInstall {
        data_folder: jan_data.to_string_lossy().into_owned(),
        conversations: count_entries(&jan_data.join("threads")),
        assistants: count_entries(&jan_data.join("assistants")),
        settings: settings_store.len(),
        mcp_servers: settings::jan_mcp_servers(jan_data).len(),
        api_keys: crate::core::server::provider_secrets::jan_secret_names(jan_data)
            .map(|names| importable_secret_names(names).len()),
        models,
        models_bytes,
        same_volume: files::same_volume(jan_data, july_data),
        free_bytes: files::free_space(july_data),
        jan_running: false,
    }
}

/// Secrets worth importing: provider keys and generic secrets such as the
/// Hugging Face token. `auth:` records are sign-in bundles for Jan's own
/// accounts, which are not July's to hold.
fn importable_secret_names(names: BTreeSet<String>) -> BTreeSet<String> {
    names
        .into_iter()
        .filter(|name| !name.starts_with("auth:"))
        .collect()
}

/// The secret store, behind a trait so the import is tested without the
/// developer's keychain.
pub(crate) trait SecretStore {
    fn jan_names(&self, jan_data: &Path) -> Option<BTreeSet<String>>;
    fn load_jan(&self, jan_data: &Path, name: &str) -> Vec<String>;
    fn july_has(&self, name: &str) -> bool;
    fn store_july(&self, name: &str, keys: &[String]) -> Result<(), String>;
}

pub(crate) struct OsSecrets;

impl SecretStore for OsSecrets {
    fn jan_names(&self, jan_data: &Path) -> Option<BTreeSet<String>> {
        crate::core::server::provider_secrets::jan_secret_names(jan_data)
    }
    fn load_jan(&self, jan_data: &Path, name: &str) -> Vec<String> {
        crate::core::server::provider_secrets::load_jan_provider_keys(jan_data, name)
    }
    fn july_has(&self, name: &str) -> bool {
        crate::core::server::provider_secrets::has_stored_key(name)
    }
    fn store_july(&self, name: &str, keys: &[String]) -> Result<(), String> {
        crate::core::server::provider_secrets::store_provider_keys(name, keys)
    }
}

/// Name of the generic secret the web app stores the Hugging Face token under
/// (`HUGGINGFACE_TOKEN_SECRET_KEY` in `@janhq/core`).
const HUGGINGFACE_SECRET: &str = "huggingface";

fn import_api_keys(jan_data: &Path, secrets: &dyn SecretStore, report: &mut ImportReport) {
    // Without Jan's index, ask for the providers Jan's settings list. On
    // macOS each request for an item Jan created can show a system prompt.
    let names = secrets
        .jan_names(jan_data)
        .map(importable_secret_names)
        .unwrap_or_else(|| {
            let mut names = settings::jan_provider_names(jan_data);
            names.insert(HUGGINGFACE_SECRET.to_string());
            names
        });
    for name in names {
        if secrets.july_has(&name) {
            report.api_keys_skipped += 1;
            continue;
        }
        let keys = secrets.load_jan(jan_data, &name);
        if keys.is_empty() {
            continue;
        }
        match secrets.store_july(&name, &keys) {
            Ok(()) => report.api_keys_imported += 1,
            Err(err) => report
                .warnings
                .push(format!("Could not store the key for {name}: {err}")),
        }
    }
}

/// Where imported settings go. The desktop writes them through the settings
/// store, so the running app's in-memory copy stays in step.
pub(crate) trait SettingsSink {
    fn set(&self, key: &str, value: &str) -> Result<(), String>;
    fn flush(&self) -> Result<(), String>;
}

pub(crate) struct AppSettings;

impl SettingsSink for AppSettings {
    fn set(&self, key: &str, value: &str) -> Result<(), String> {
        crate::core::app::settings_store::settings_set(key.to_string(), value.to_string())
    }
    fn flush(&self) -> Result<(), String> {
        crate::core::app::settings_store::flush_settings()
    }
}

/// Run the parts of the import `options` asks for, in a fixed order: the
/// small, quick parts first, models last, so cancelling a long model copy
/// keeps everything already done.
pub(crate) fn run(
    jan_data: &Path,
    july_data: &Path,
    options: &ImportOptions,
    secrets: &dyn SecretStore,
    sink: &dyn SettingsSink,
    progress: &Progress,
) -> Result<ImportReport, String> {
    if files::same_path(jan_data, july_data) {
        return Err("Jan's data folder is July's own data folder.".into());
    }
    if !jan_data.is_dir() {
        return Err(format!("{} is not a folder.", jan_data.display()));
    }
    std::fs::create_dir_all(july_data).map_err(|e| e.to_string())?;
    let mut report = ImportReport::default();

    if options.conversations {
        progress.step("conversations", "");
        let (imported, skipped) = files::import_entries(
            &jan_data.join("threads"),
            &july_data.join("threads"),
            progress,
        )?;
        report.conversations_imported = imported;
        report.conversations_skipped = skipped;
        let (imported, skipped) = files::import_entries(
            &jan_data.join("assistants"),
            &july_data.join("assistants"),
            progress,
        )?;
        report.assistants_imported = imported;
        report.assistants_skipped = skipped;
    }
    if progress.cancelled() {
        report.cancelled = true;
        return Ok(report);
    }

    if options.settings {
        progress.step("settings", "");
        for (key, value) in settings::importable(jan_data) {
            match sink.set(&key, &value) {
                Ok(()) => report.settings_imported.push(key),
                Err(err) => report
                    .warnings
                    .push(format!("Could not import the {key} settings: {err}")),
            }
        }
        if let Err(err) = sink.flush() {
            report
                .warnings
                .push(format!("Could not save the imported settings: {err}"));
        }
        let (added, skipped) = settings::import_mcp_servers(jan_data, july_data)?;
        report.mcp_servers_imported = added;
        report.mcp_servers_skipped = skipped;
    }

    if options.api_keys {
        progress.step("apiKeys", "");
        import_api_keys(jan_data, secrets, &mut report);
    }
    if progress.cancelled() {
        report.cancelled = true;
        return Ok(report);
    }

    if let Some(mode) = &options.models {
        models::import_all(jan_data, july_data, mode, progress, &mut report)?;
    }
    report.cancelled = progress.cancelled();
    Ok(report)
}
