pub mod agent;
pub mod app;
#[cfg(feature = "cli")]
pub mod cli;
// Download manager, native file dialogs/IO commands, and the system/tray
// command surface are desktop-only; the CLI uses std::fs and its own tools.
#[cfg(not(feature = "cli"))]
pub mod downloads;
#[cfg(not(feature = "cli"))]
pub mod filesystem;
// The user-started import from Jan: desktop-only, it writes through the
// desktop's settings store.
#[cfg(not(feature = "cli"))]
pub mod jan_import;
pub mod mcp;
// Desktop-only: the webview navigation guard.
#[cfg(not(feature = "cli"))]
pub mod navigation;
pub mod openai_schema;
pub mod server;
// Desktop-only app setup (tray, theme, window wiring); pulls in Tauri GUI types
// (Wry/AppHandle) the headless `july` CLI build does not link.
#[cfg(not(feature = "cli"))]
pub mod setup;
pub mod state;
#[cfg(not(feature = "cli"))]
pub mod system;
pub mod threads;

// Only `updater::commands` is Tauri-specific and desktop-only; see `updater::mod`.
#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub mod updater;
