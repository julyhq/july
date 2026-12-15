//! File operations for the import: copying with progress and cancellation,
//! hard links, and moves that never leave a half-written file behind.

use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use serde::Serialize;

/// One progress update, sent to the web app as `jan-import-progress`.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ProgressEvent {
    pub step: String,
    pub item: String,
    pub bytes_done: u64,
    pub bytes_total: u64,
}

type Emit = Box<dyn Fn(ProgressEvent) + Send + Sync>;

/// Progress reporting and cancellation shared by every step.
pub struct Progress {
    cancel: AtomicBool,
    bytes_done: AtomicU64,
    bytes_total: AtomicU64,
    step: std::sync::Mutex<(String, String)>,
    emit: Emit,
}

/// Bytes copied between two progress updates.
const EMIT_EVERY: u64 = 64 * 1024 * 1024;
const BUFFER: usize = 8 * 1024 * 1024;

impl Progress {
    pub fn new(emit: impl Fn(ProgressEvent) + Send + Sync + 'static) -> Self {
        Self {
            cancel: AtomicBool::new(false),
            bytes_done: AtomicU64::new(0),
            bytes_total: AtomicU64::new(0),
            step: std::sync::Mutex::new((String::new(), String::new())),
            emit: Box::new(emit),
        }
    }

    pub fn silent() -> Self {
        Self::new(|_| {})
    }

    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }

    pub fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }

    pub fn set_total(&self, bytes: u64) {
        self.bytes_total.store(bytes, Ordering::Relaxed);
    }

    pub fn bytes_done(&self) -> u64 {
        self.bytes_done.load(Ordering::Relaxed)
    }

    pub fn step(&self, step: &str, item: &str) {
        if let Ok(mut current) = self.step.lock() {
            *current = (step.to_string(), item.to_string());
        }
        self.send();
    }

    fn add(&self, bytes: u64) {
        let before = self.bytes_done.fetch_add(bytes, Ordering::Relaxed);
        if (before + bytes) / EMIT_EVERY != before / EMIT_EVERY {
            self.send();
        }
    }

    fn send(&self) {
        let (step, item) = self.step.lock().map(|s| s.clone()).unwrap_or_default();
        (self.emit)(ProgressEvent {
            step,
            item,
            bytes_done: self.bytes_done.load(Ordering::Relaxed),
            bytes_total: self.bytes_total.load(Ordering::Relaxed),
        });
    }
}

pub(crate) fn same_path(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => a == b,
    }
}

/// The nearest existing ancestor, for asking about a folder not created yet.
fn existing(path: &Path) -> Option<&Path> {
    path.ancestors().find(|p| p.exists())
}

#[cfg(unix)]
pub(crate) fn same_volume(a: &Path, b: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    let dev = |p: &Path| {
        existing(p)
            .and_then(|p| fs::metadata(p).ok())
            .map(|m| m.dev())
    };
    matches!((dev(a), dev(b)), (Some(x), Some(y)) if x == y)
}

/// Windows: same drive. A folder mounted into another volume is missed, and
/// then the hard link fails and the import says so.
#[cfg(not(unix))]
pub(crate) fn same_volume(a: &Path, b: &Path) -> bool {
    let root = |p: &Path| {
        existing(p)
            .and_then(|p| p.canonicalize().ok())
            .and_then(|p| {
                p.components()
                    .next()
                    .map(|c| c.as_os_str().to_ascii_lowercase())
            })
    };
    matches!((root(a), root(b)), (Some(x), Some(y)) if x == y)
}

pub(crate) fn free_space(path: &Path) -> Option<u64> {
    existing(path).and_then(|p| fs4::available_space(p).ok())
}

/// Every file under `dir`, recursively, with its size. Symlinks are not
/// followed: a link inside Jan's folder could point anywhere.
pub(crate) fn walk_files(dir: &Path) -> Vec<(PathBuf, u64)> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(current) = stack.pop() {
        let Ok(entries) = fs::read_dir(&current) else {
            continue;
        };
        for entry in entries.filter_map(Result::ok) {
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_dir() {
                stack.push(entry.path());
            } else if kind.is_file() {
                let size = entry.metadata().map(|m| m.len()).unwrap_or(0);
                out.push((entry.path(), size));
            }
        }
    }
    out.sort();
    out
}

/// Copy one file, reporting progress. A cancelled or failed copy removes what
/// it wrote.
pub(crate) fn copy_file(src: &Path, dst: &Path, progress: &Progress) -> Result<(), String> {
    if let Some(parent) = dst.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let result = (|| -> Result<(), String> {
        let mut input = fs::File::open(src).map_err(|e| format!("{}: {e}", src.display()))?;
        let mut output = fs::File::create(dst).map_err(|e| format!("{}: {e}", dst.display()))?;
        let mut buffer = vec![0u8; BUFFER];
        loop {
            if progress.cancelled() {
                return Err("cancelled".into());
            }
            let read = input.read(&mut buffer).map_err(|e| e.to_string())?;
            if read == 0 {
                break;
            }
            output
                .write_all(&buffer[..read])
                .map_err(|e| e.to_string())?;
            progress.add(read as u64);
        }
        output.sync_all().map_err(|e| e.to_string())
    })();
    if result.is_err() {
        let _ = fs::remove_file(dst);
    }
    result
}

/// Hard-link `src` at `dst`, counting the file as done.
pub(crate) fn link_file(src: &Path, dst: &Path, progress: &Progress) -> Result<(), String> {
    if let Some(parent) = dst.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    fs::hard_link(src, dst).map_err(|e| format!("{}: {e}", dst.display()))?;
    progress.add(fs::metadata(src).map(|m| m.len()).unwrap_or(0));
    Ok(())
}

/// Copy the tree at `src` to `dst`, which must not exist yet. The copy is
/// built beside `dst` and renamed into place, so July never sees half of it.
pub(crate) fn copy_tree(src: &Path, dst: &Path, progress: &Progress) -> Result<(), String> {
    let name = dst
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let staging = dst.with_file_name(format!(".{name}.importing"));
    let _ = fs::remove_dir_all(&staging);
    let result = (|| -> Result<(), String> {
        fs::create_dir_all(&staging).map_err(|e| e.to_string())?;
        for (file, _) in walk_files(src) {
            let relative = file.strip_prefix(src).map_err(|e| e.to_string())?;
            copy_file(&file, &staging.join(relative), progress)?;
        }
        fs::rename(&staging, dst).map_err(|e| e.to_string())
    })();
    if result.is_err() {
        let _ = fs::remove_dir_all(&staging);
    }
    result
}

/// Copy each folder in `src_root` that `dst_root` lacks. Folders July already
/// has are skipped, never merged or overwritten. Returns (imported, skipped).
pub(crate) fn import_entries(
    src_root: &Path,
    dst_root: &Path,
    progress: &Progress,
) -> Result<(usize, usize), String> {
    let Ok(entries) = fs::read_dir(src_root) else {
        return Ok((0, 0));
    };
    let mut dirs: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .filter(|e| e.file_type().map(|t| t.is_dir()).unwrap_or(false))
        .map(|e| e.path())
        .collect();
    dirs.sort();
    fs::create_dir_all(dst_root).map_err(|e| e.to_string())?;
    let (mut imported, mut skipped) = (0, 0);
    for dir in dirs {
        if progress.cancelled() {
            break;
        }
        let Some(name) = dir.file_name() else {
            continue;
        };
        if name.to_string_lossy().starts_with('.') {
            continue;
        }
        let target = dst_root.join(name);
        if target.exists() {
            skipped += 1;
            continue;
        }
        match copy_tree(&dir, &target, progress) {
            Ok(()) => imported += 1,
            Err(_) if progress.cancelled() => break,
            Err(err) => return Err(err),
        }
    }
    Ok((imported, skipped))
}

/// Write `contents` to `path` through a temporary file and a rename.
pub(crate) fn write_atomic(path: &Path, contents: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let tmp = path.with_extension("july-import.tmp");
    fs::write(&tmp, contents).map_err(|e| e.to_string())?;
    fs::rename(&tmp, path).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        e.to_string()
    })
}
