// Desktop-only Tauri commands (AppHandle<Wry>); `custom_updater` fetches the
// update feed and builds for the headless CLI too.
#[cfg(not(feature = "cli"))]
pub mod commands;
pub mod custom_updater;
