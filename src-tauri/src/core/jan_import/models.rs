//! Local models from Jan.
//!
//! Jan and July lay models out the same way: `<data>/<engine>/models/<id>/`
//! holds a `model.yml` and, usually, the weights. The `*_path` fields of
//! `model.yml` (`model_path`, `mmproj_path`, ...) are relative to the data
//! folder, or absolute for a model imported from elsewhere. Absolute paths
//! outside Jan's folder are the user's own files and are left where they are:
//! July's `model.yml` points at them too.
//!
//! The user picks one of three modes, each with a trade-off the dialog spells
//! out:
//!
//! - [`ModelMode::Link`]: hard links. No extra space and nothing of Jan's
//!   changes; deleting the model in either app leaves the other's copy. Needs
//!   both data folders on one volume.
//! - [`ModelMode::Copy`]: plain copies. Works across volumes, uses the space
//!   twice.
//! - [`ModelMode::Shared`]: the weights move to a folder the user names
//!   (`<folder>/<engine>/<id>/`), and both apps' `model.yml` point at them
//!   there. No extra space and works across volumes, but it rewrites Jan's
//!   `model.yml` (backed up beside it as `model.yml.before-july-import`), and
//!   both apps lose the model if that folder is moved or deleted. Deleting the
//!   model in either app leaves the weights for the other: both apps treat a
//!   model with an absolute path as imported and delete only its `model.yml`.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_yaml::{Mapping, Value};

use super::files::{self, copy_file, link_file, walk_files, write_atomic, Progress};
use super::ImportReport;

const ENGINES: &[&str] = &["llamacpp", "mlx"];
const BACKUP_NAME: &str = "model.yml.before-july-import";

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct JanModel {
    pub engine: String,
    pub id: String,
    /// Bytes inside Jan's folder that the import would link, copy or move.
    pub size_bytes: u64,
    pub in_july: bool,
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(tag = "mode", rename_all = "camelCase")]
pub enum ModelMode {
    Link,
    Copy,
    Shared { folder: String },
}

struct Found {
    engine: &'static str,
    id: String,
    /// Model folder relative to the data folder: `<engine>/models/<id>`.
    rel_dir: PathBuf,
}

/// Every model folder (one holding a `model.yml`) under each engine. Ids can
/// contain `/`, so folders nest; a folder with a `model.yml` ends the descent.
fn find(jan_data: &Path) -> Vec<Found> {
    let mut found = Vec::new();
    for engine in ENGINES {
        let root = jan_data.join(engine).join("models");
        let mut stack = vec![root.clone()];
        while let Some(dir) = stack.pop() {
            if dir != root && dir.join("model.yml").is_file() {
                let rel = dir.strip_prefix(&root).unwrap_or(&dir);
                let id = rel
                    .components()
                    .map(|c| c.as_os_str().to_string_lossy())
                    .collect::<Vec<_>>()
                    .join("/");
                found.push(Found {
                    engine,
                    id,
                    rel_dir: dir.strip_prefix(jan_data).unwrap_or(&dir).to_path_buf(),
                });
                continue;
            }
            if let Ok(entries) = fs::read_dir(&dir) {
                for entry in entries.filter_map(Result::ok) {
                    if entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                        stack.push(entry.path());
                    }
                }
            }
        }
    }
    found.sort_by(|a, b| (a.engine, &a.id).cmp(&(b.engine, &b.id)));
    found
}

/// A `*_path` value inside Jan's folder, as a path relative to it. `None` for
/// the user's own files elsewhere, and for anything that climbs out with `..`.
fn inside_jan(jan_data: &Path, value: &str) -> Option<PathBuf> {
    let path = Path::new(value);
    let rel = if path.is_absolute() {
        path.strip_prefix(jan_data).ok()?.to_path_buf()
    } else {
        path.to_path_buf()
    };
    rel.components()
        .all(|c| matches!(c, Component::Normal(_)))
        .then_some(rel)
}

fn path_fields(yml: &Mapping) -> Vec<(String, String)> {
    yml.iter()
        .filter_map(|(k, v)| {
            let key = k.as_str()?;
            let value = v.as_str()?;
            (key.ends_with("_path") && !value.is_empty())
                .then(|| (key.to_string(), value.to_string()))
        })
        .collect()
}

/// One file to bring over: where it is in Jan's folder, and where it goes
/// under the model's folder in a shared folder.
struct Transfer {
    rel: PathBuf,
    shared_rel: PathBuf,
    size: u64,
}

struct Plan {
    yml: Mapping,
    transfers: Vec<Transfer>,
    /// Folders outside the model folder whose files move in shared mode,
    /// removed once empty.
    extra_dirs: Vec<PathBuf>,
}

fn plan(jan_data: &Path, model: &Found) -> Result<Plan, String> {
    let dir = jan_data.join(&model.rel_dir);
    let text = fs::read_to_string(dir.join("model.yml")).map_err(|e| e.to_string())?;
    let yml: Mapping = serde_yaml::from_str(&text).map_err(|e| format!("model.yml: {e}"))?;
    let mut transfers = Vec::new();
    let mut seen = BTreeSet::new();
    let mut push = |rel: PathBuf, shared_rel: PathBuf, size: u64, transfers: &mut Vec<Transfer>| {
        if seen.insert(rel.clone()) {
            transfers.push(Transfer {
                rel,
                shared_rel,
                size,
            });
        }
    };
    for (file, size) in walk_files(&dir) {
        let in_dir = file.strip_prefix(&dir).map_err(|e| e.to_string())?;
        if in_dir == Path::new("model.yml") || in_dir == Path::new(BACKUP_NAME) {
            continue;
        }
        let rel = file.strip_prefix(jan_data).map_err(|e| e.to_string())?;
        push(
            rel.to_path_buf(),
            in_dir.to_path_buf(),
            size,
            &mut transfers,
        );
    }
    let mut extra_dirs = Vec::new();
    for (_, value) in path_fields(&yml) {
        let Some(rel) = inside_jan(jan_data, &value) else {
            continue;
        };
        let abs = jan_data.join(&rel);
        if abs.starts_with(&dir) || !abs.is_file() {
            continue;
        }
        // An MLX model is a folder of files next to the one `model_path` names.
        if model.engine == "mlx" {
            let parent = abs.parent().unwrap_or(jan_data).to_path_buf();
            let name = parent.file_name().map(PathBuf::from).unwrap_or_default();
            for (file, size) in walk_files(&parent) {
                let rel = file.strip_prefix(jan_data).map_err(|e| e.to_string())?;
                let in_parent = file.strip_prefix(&parent).map_err(|e| e.to_string())?;
                push(
                    rel.to_path_buf(),
                    name.join(in_parent),
                    size,
                    &mut transfers,
                );
            }
            extra_dirs.push(parent);
        } else {
            let size = fs::metadata(&abs).map(|m| m.len()).unwrap_or(0);
            let name = abs.file_name().map(PathBuf::from).unwrap_or_default();
            push(rel, name, size, &mut transfers);
        }
    }
    Ok(Plan {
        yml,
        transfers,
        extra_dirs,
    })
}

fn july_model_dir(july_data: &Path, model: &Found) -> PathBuf {
    july_data.join(&model.rel_dir)
}

pub(crate) fn list(jan_data: &Path, july_data: &Path) -> Vec<JanModel> {
    find(jan_data)
        .into_iter()
        .map(|model| {
            let size_bytes = plan(jan_data, &model)
                .map(|p| p.transfers.iter().map(|t| t.size).sum())
                .unwrap_or(0);
            JanModel {
                engine: model.engine.to_string(),
                id: model.id.clone(),
                size_bytes,
                in_july: july_model_dir(july_data, &model).join("model.yml").exists(),
            }
        })
        .collect()
}

fn yaml_bytes(yml: &Mapping) -> Result<Vec<u8>, String> {
    serde_yaml::to_string(yml)
        .map(String::into_bytes)
        .map_err(|e| e.to_string())
}

/// Rewrite every `*_path` inside Jan's folder: `map` gets the path relative
/// to Jan's folder and returns the new value.
fn rewrite_paths(jan_data: &Path, yml: &Mapping, map: impl Fn(&Path) -> Option<String>) -> Mapping {
    let mut out = yml.clone();
    for (key, value) in path_fields(yml) {
        if let Some(new) = inside_jan(jan_data, &value).and_then(|rel| map(&rel)) {
            out.insert(Value::String(key), Value::String(new));
        }
    }
    out
}

fn forward_slashes(path: &Path) -> String {
    path.components()
        .map(|c| c.as_os_str().to_string_lossy())
        .collect::<Vec<_>>()
        .join("/")
}

/// Link or copy one model into July's folder. July's `model.yml` goes in last,
/// so July never lists a model whose files are still arriving; on failure
/// every file this wrote is removed.
fn import_linked(
    jan_data: &Path,
    july_data: &Path,
    model: &Found,
    plan: &Plan,
    copy: bool,
    progress: &Progress,
) -> Result<u64, String> {
    let mut written: Vec<PathBuf> = Vec::new();
    let mut copied = 0u64;
    let result = (|| -> Result<(), String> {
        for t in &plan.transfers {
            let src = jan_data.join(&t.rel);
            let dst = july_data.join(&t.rel);
            if dst.exists() {
                return Err(format!(
                    "{} already exists in July's folder",
                    t.rel.display()
                ));
            }
            if copy {
                copy_file(&src, &dst, progress)?;
                copied += t.size;
            } else {
                link_file(&src, &dst, progress).map_err(|e| {
                    format!("{e} (hard links need Jan's and July's folders on one disk)")
                })?;
            }
            written.push(dst);
        }
        // Paths that were absolute into Jan's folder become relative, so they
        // name July's file and not Jan's.
        let yml = rewrite_paths(jan_data, &plan.yml, |rel| Some(forward_slashes(rel)));
        write_atomic(
            &july_model_dir(july_data, model).join("model.yml"),
            &yaml_bytes(&yml)?,
        )
    })();
    if let Err(err) = result {
        for file in written {
            let _ = fs::remove_file(file);
        }
        remove_empty_dirs(
            &july_model_dir(july_data, model),
            &july_data.join(model.engine),
        );
        return Err(err);
    }
    Ok(copied)
}

/// Move one model's files to `<folder>/<engine>/<id>/` and point both apps at
/// them. The files are linked (same volume) or copied to the shared folder
/// first; Jan's `model.yml` is rewritten only once they are all there, and
/// Jan's originals are removed only after that, so at every moment Jan's
/// `model.yml` names files that exist.
fn import_shared(
    jan_data: &Path,
    july_data: &Path,
    folder: &Path,
    model: &Found,
    plan: &Plan,
    progress: &Progress,
) -> Result<u64, String> {
    let root = folder.join(model.engine).join(&model.id);
    if root.exists()
        && fs::read_dir(&root)
            .map(|mut d| d.next().is_some())
            .unwrap_or(true)
    {
        return Err(format!("{} already exists", root.display()));
    }
    let mut written: Vec<PathBuf> = Vec::new();
    let mut copied = 0u64;
    let staged = (|| -> Result<(), String> {
        for t in &plan.transfers {
            let src = jan_data.join(&t.rel);
            let dst = root.join(&t.shared_rel);
            if link_file(&src, &dst, progress).is_err() {
                copy_file(&src, &dst, progress)?;
                copied += t.size;
            }
            written.push(dst);
        }
        Ok(())
    })();
    if let Err(err) = staged {
        for file in written {
            let _ = fs::remove_file(file);
        }
        remove_empty_dirs(&root, folder);
        return Err(err);
    }

    let new_path = |rel: &Path| {
        plan.transfers
            .iter()
            .find(|t| t.rel == rel)
            .map(|t| root.join(&t.shared_rel).to_string_lossy().into_owned())
    };
    let yml = rewrite_paths(jan_data, &plan.yml, new_path);
    let bytes = yaml_bytes(&yml)?;

    let jan_dir = jan_data.join(&model.rel_dir);
    let backup = jan_dir.join(BACKUP_NAME);
    if !backup.exists() {
        fs::copy(jan_dir.join("model.yml"), &backup).map_err(|e| e.to_string())?;
    }
    write_atomic(&jan_dir.join("model.yml"), &bytes)?;
    write_atomic(&july_model_dir(july_data, model).join("model.yml"), &bytes)?;

    for t in &plan.transfers {
        if let Err(err) = fs::remove_file(jan_data.join(&t.rel)) {
            log::warn!(
                "Could not remove {} after moving it: {err}",
                t.rel.display()
            );
        }
    }
    for dir in &plan.extra_dirs {
        remove_empty_dirs(dir, jan_data);
    }
    Ok(copied)
}

/// Remove `dir` and its empty ancestors up to, not including, `stop`.
fn remove_empty_dirs(dir: &Path, stop: &Path) {
    let mut current = Some(dir);
    while let Some(d) = current {
        if d == stop || !d.starts_with(stop) || fs::remove_dir(d).is_err() {
            break;
        }
        current = d.parent();
    }
}

/// Check a shared folder before anything moves into it. Inside either app's
/// data folder, deleting that app's data would delete the models for both.
fn check_shared_folder(folder: &Path, jan_data: &Path, july_data: &Path) -> Result<(), String> {
    if !folder.is_absolute() {
        return Err("Choose a full path for the shared models folder.".into());
    }
    let resolved = |p: &Path| p.canonicalize().unwrap_or_else(|_| p.to_path_buf());
    let folder_r = resolved(folder);
    for (data, name) in [(jan_data, "Jan's"), (july_data, "July's")] {
        let data_r = resolved(data);
        if folder_r.starts_with(&data_r) || data_r.starts_with(&folder_r) {
            return Err(format!(
                "The shared models folder can't be inside {name} data folder, or contain it."
            ));
        }
    }
    Ok(())
}

pub(crate) fn import_all(
    jan_data: &Path,
    july_data: &Path,
    mode: &ModelMode,
    progress: &Progress,
    report: &mut ImportReport,
) -> Result<(), String> {
    let folder = match mode {
        ModelMode::Shared { folder } => {
            let folder = PathBuf::from(folder);
            check_shared_folder(&folder, jan_data, july_data)?;
            fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
            Some(folder)
        }
        _ => None,
    };

    let mut work = Vec::new();
    for model in find(jan_data) {
        if july_model_dir(july_data, &model).join("model.yml").exists() {
            report.models_skipped += 1;
            continue;
        }
        match plan(jan_data, &model) {
            Ok(plan) => work.push((model, plan)),
            Err(err) => {
                report.models_skipped += 1;
                report.warnings.push(format!("{}: {err}", model.id));
            }
        }
    }

    let total: u64 = work
        .iter()
        .flat_map(|(_, p)| &p.transfers)
        .map(|t| t.size)
        .sum();
    progress.set_total(progress.bytes_done() + total);
    let needs_space = match mode {
        ModelMode::Copy => Some((july_data, total)),
        ModelMode::Shared { .. }
            if !files::same_volume(jan_data, folder.as_deref().unwrap_or(jan_data)) =>
        {
            Some((folder.as_deref().unwrap_or(july_data), total))
        }
        _ => None,
    };
    if let Some((target, needed)) = needs_space {
        if let Some(free) = files::free_space(target) {
            if free < needed {
                return Err(format!(
                    "Not enough free space: the models need {needed} bytes and {} has {free}.",
                    target.display()
                ));
            }
        }
    }

    for (model, plan) in work {
        if progress.cancelled() {
            break;
        }
        progress.step("models", &model.id);
        let result = match (mode, &folder) {
            (ModelMode::Shared { .. }, Some(folder)) => {
                import_shared(jan_data, july_data, folder, &model, &plan, progress)
            }
            _ => import_linked(
                jan_data,
                july_data,
                &model,
                &plan,
                matches!(mode, ModelMode::Copy),
                progress,
            ),
        };
        match result {
            Ok(copied) => {
                report.models_imported += 1;
                report.bytes_copied += copied;
            }
            Err(_) if progress.cancelled() => break,
            Err(err) => {
                report.models_skipped += 1;
                report.warnings.push(format!("{}: {err}", model.id));
            }
        }
    }
    Ok(())
}
