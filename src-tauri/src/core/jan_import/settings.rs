//! Settings and MCP servers from Jan.
//!
//! Jan and July persist the web app's stores the same way: one JSON object in
//! `<data folder>/settings.json`, mapping a store's name to its serialized
//! state. Importing copies Jan's entries over July's, except:
//!
//! - entries that only make sense for Jan (its own setup, model prompts and
//!   caches) or for one app's downloads, listed in [`SKIPPED`];
//! - extension settings (keys starting with `@`): they name Jan's downloaded
//!   llama.cpp backends, which July does not have;
//! - the update-check setting: July checks for updates only after the user
//!   turns that on in July;
//! - providers that point at Jan's or Menlo's hosted services.
//!
//! MCP servers July does not have are added switched off, so nothing starts
//! or connects until the user turns it on in July.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde_json::Value;

use super::files::write_atomic;

const SKIPPED: &[&str] = &[
    "setup-completed",
    "latest-jan-model",
    "jan-model-prompt-dismissed",
    "jan_model_support_cache",
    "paused-downloads",
    // Cowork sessions point at Jan's agent state.
    "code-sessions",
];

const HOSTED_BY_JAN: &[&str] = &["jan.ai", "menlo.ai"];

fn jan_store(jan_data: &Path) -> BTreeMap<String, String> {
    let Ok(text) = std::fs::read_to_string(jan_data.join("settings.json")) else {
        return BTreeMap::new();
    };
    let Ok(Value::Object(map)) = serde_json::from_str::<Value>(&text) else {
        return BTreeMap::new();
    };
    map.into_iter()
        .filter_map(|(k, v)| match v {
            Value::String(s) => Some((k, s)),
            _ => None,
        })
        .collect()
}

/// Jan's settings entries that would be imported, after the changes the
/// module docs list.
pub(crate) fn importable(jan_data: &Path) -> BTreeMap<String, String> {
    jan_store(jan_data)
        .into_iter()
        .filter(|(key, _)| !key.starts_with('@') && !SKIPPED.contains(&key.as_str()))
        .filter_map(|(key, value)| {
            let value = match key.as_str() {
                "setting-general" => edit_state(&value, |state| {
                    state.remove("autoUpdateCheck");
                })?,
                "model-provider" => edit_state(&value, |state| {
                    if let Some(Value::Array(providers)) = state.get_mut("providers") {
                        providers.retain(|p| !is_hosted_by_jan(p));
                    }
                })?,
                _ => value,
            };
            Some((key, value))
        })
        .collect()
}

/// Change a persisted store's `state` object. `None` when the entry is not a
/// store this code understands, which then is left out rather than guessed.
fn edit_state(
    blob: &str,
    change: impl FnOnce(&mut serde_json::Map<String, Value>),
) -> Option<String> {
    let mut value: Value = serde_json::from_str(blob).ok()?;
    change(value.get_mut("state")?.as_object_mut()?);
    serde_json::to_string(&value).ok()
}

fn is_hosted_by_jan(provider: &Value) -> bool {
    let Some(url) = provider.get("base_url").and_then(Value::as_str) else {
        return false;
    };
    let host = url
        .split("://")
        .nth(1)
        .unwrap_or(url)
        .split(['/', ':', '?'])
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    HOSTED_BY_JAN
        .iter()
        .any(|domain| host == *domain || host.ends_with(&format!(".{domain}")))
}

/// The provider names Jan's settings list, for asking the keyring when Jan
/// keeps no index of its stored keys.
pub(crate) fn jan_provider_names(jan_data: &Path) -> BTreeSet<String> {
    let Some(blob) = importable(jan_data).remove("model-provider") else {
        return BTreeSet::new();
    };
    let value: Value = serde_json::from_str(&blob).unwrap_or(Value::Null);
    value
        .pointer("/state/providers")
        .and_then(Value::as_array)
        .map(|providers| {
            providers
                .iter()
                .filter_map(|p| p.get("provider").and_then(Value::as_str))
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

fn read_json(path: &Path) -> Option<Value> {
    serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok()
}

/// Jan's MCP servers worth importing: not Jan's hosted defaults.
pub(crate) fn jan_mcp_servers(jan_data: &Path) -> serde_json::Map<String, Value> {
    let Some(Value::Object(servers)) =
        read_json(&jan_data.join("mcp_config.json")).and_then(|c| c.get("mcpServers").cloned())
    else {
        return serde_json::Map::new();
    };
    servers
        .into_iter()
        // Both checks describe the entry Jan registers under the name `exa`;
        // on any other name they would match ordinary switched-off servers.
        .filter(|(name, server)| {
            name != "exa"
                || !(crate::core::setup::is_default_exa_server(server)
                    || crate::core::setup::is_hosted_default_exa_server(server))
        })
        .collect()
}

/// Add Jan's MCP servers that July lacks, switched off. Returns (added,
/// skipped because July has a server of that name).
pub(crate) fn import_mcp_servers(
    jan_data: &Path,
    july_data: &Path,
) -> Result<(usize, usize), String> {
    let servers = jan_mcp_servers(jan_data);
    if servers.is_empty() {
        return Ok((0, 0));
    }
    let path = july_data.join("mcp_config.json");
    let mut config = match read_json(&path) {
        Some(config @ Value::Object(_)) => config,
        Some(_) => return Err("July's mcp_config.json is not a JSON object.".into()),
        None if path.exists() => return Err("July's mcp_config.json could not be read.".into()),
        None => serde_json::json!({ "mcpServers": {} }),
    };
    let object = config.as_object_mut().expect("checked above");
    let existing = object
        .entry("mcpServers")
        .or_insert_with(|| Value::Object(Default::default()));
    let Some(existing) = existing.as_object_mut() else {
        return Err("July's mcpServers is not a JSON object.".into());
    };
    let (mut added, mut skipped) = (0, 0);
    for (name, mut server) in servers {
        if existing.contains_key(&name) {
            skipped += 1;
            continue;
        }
        if let Some(server) = server.as_object_mut() {
            server.insert("active".into(), Value::Bool(false));
        }
        existing.insert(name, server);
        added += 1;
    }
    if added > 0 {
        let body = serde_json::to_vec_pretty(&config).map_err(|e| e.to_string())?;
        write_atomic(&path, &body)?;
    }
    Ok((added, skipped))
}
