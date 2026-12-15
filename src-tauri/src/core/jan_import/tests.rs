use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::json;

use super::*;

struct Dirs {
    _tmp: tempfile::TempDir,
    root: PathBuf,
    jan: PathBuf,
    july: PathBuf,
}

fn dirs() -> Dirs {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().canonicalize().unwrap();
    let jan = root.join("Jan").join("data");
    let july = root.join("July").join("data");
    fs::create_dir_all(&jan).unwrap();
    fs::create_dir_all(&july).unwrap();
    Dirs {
        _tmp: tmp,
        root,
        jan,
        july,
    }
}

fn write(path: &Path, contents: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, contents).unwrap();
}

fn thread(data: &Path, id: &str, title: &str) {
    write(
        &data.join("threads").join(id).join("thread.json"),
        &json!({ "id": id, "title": title }).to_string(),
    );
    write(
        &data.join("threads").join(id).join("messages.jsonl"),
        "{}\n",
    );
}

fn llamacpp_model(data: &Path, id: &str, weights: &str) -> PathBuf {
    let dir = data.join("llamacpp/models").join(id);
    write(&dir.join("model.gguf"), weights);
    write(
        &dir.join("model.yml"),
        &format!("model_path: llamacpp/models/{id}/model.gguf\nname: {id}\nsize_bytes: 7\n"),
    );
    dir
}

#[derive(Default)]
struct FakeSecrets {
    jan_index: Option<BTreeSet<String>>,
    jan_keys: BTreeMap<String, Vec<String>>,
    july: RefCell<BTreeMap<String, Vec<String>>>,
    asked: RefCell<Vec<String>>,
}

impl SecretStore for FakeSecrets {
    fn jan_names(&self, _: &Path) -> Option<BTreeSet<String>> {
        self.jan_index.clone()
    }
    fn load_jan(&self, _: &Path, name: &str) -> Vec<String> {
        self.asked.borrow_mut().push(name.to_string());
        self.jan_keys.get(name).cloned().unwrap_or_default()
    }
    fn july_has(&self, name: &str) -> bool {
        self.july.borrow().contains_key(name)
    }
    fn store_july(&self, name: &str, keys: &[String]) -> Result<(), String> {
        self.july.borrow_mut().insert(name.into(), keys.to_vec());
        Ok(())
    }
}

#[derive(Default)]
struct FakeSink(RefCell<BTreeMap<String, String>>);

impl SettingsSink for FakeSink {
    fn set(&self, key: &str, value: &str) -> Result<(), String> {
        self.0.borrow_mut().insert(key.into(), value.into());
        Ok(())
    }
    fn flush(&self) -> Result<(), String> {
        Ok(())
    }
}

fn run_with(d: &Dirs, options: ImportOptions) -> ImportReport {
    run(
        &d.jan,
        &d.july,
        &options,
        &FakeSecrets::default(),
        &FakeSink::default(),
        &Progress::silent(),
    )
    .unwrap()
}

// --- finding Jan -------------------------------------------------------------

#[test]
fn jan_is_found_where_its_configuration_says() {
    let d = dirs();
    let custom = d.root.join("elsewhere");
    thread(&custom, "t1", "x");
    write(
        &d.root.join("Jan/settings.json"),
        &json!({ "data_folder": custom }).to_string(),
    );
    thread(&d.jan, "t2", "y");
    let found = locate_jan_data(&jan_config_dirs(&d.root, None), &d.july);
    assert_eq!(found, Some(custom));
}

#[test]
fn jan_is_found_in_its_default_folder_without_a_configuration() {
    let d = dirs();
    thread(&d.jan, "t1", "x");
    let found = locate_jan_data(&jan_config_dirs(&d.root, None), &d.july);
    assert_eq!(found, Some(d.jan.clone()));
}

#[test]
fn an_empty_jan_folder_and_july_s_own_folder_are_not_jan() {
    let d = dirs();
    assert_eq!(
        locate_jan_data(&jan_config_dirs(&d.root, None), &d.july),
        None
    );
    // Jan's configuration pointing at July's folder must not make it Jan's.
    thread(&d.july, "t1", "x");
    write(
        &d.root.join("Jan/settings.json"),
        &json!({ "data_folder": d.july }).to_string(),
    );
    assert_eq!(
        locate_jan_data(&jan_config_dirs(&d.root, None), &d.july),
        None
    );
}

#[test]
fn the_import_refuses_july_s_own_folder() {
    let d = dirs();
    let err = run(
        &d.july,
        &d.july,
        &ImportOptions::default(),
        &FakeSecrets::default(),
        &FakeSink::default(),
        &Progress::silent(),
    )
    .unwrap_err();
    assert!(err.contains("July's own"), "{err}");
}

// --- conversations -----------------------------------------------------------

#[test]
fn conversations_july_lacks_are_copied_and_july_s_own_are_kept() {
    let d = dirs();
    thread(&d.jan, "t1", "from Jan");
    thread(&d.jan, "t2", "from Jan");
    thread(&d.july, "t2", "July's");
    write(&d.jan.join("assistants/a1/assistant.json"), "{}");
    let report = run_with(
        &d,
        ImportOptions {
            conversations: true,
            ..Default::default()
        },
    );
    assert_eq!(report.conversations_imported, 1);
    assert_eq!(report.conversations_skipped, 1);
    assert_eq!(report.assistants_imported, 1);
    assert!(fs::read_to_string(d.july.join("threads/t1/thread.json"))
        .unwrap()
        .contains("from Jan"));
    assert!(fs::read_to_string(d.july.join("threads/t2/thread.json"))
        .unwrap()
        .contains("July's"));
    // Jan keeps its own.
    assert!(d.jan.join("threads/t1/thread.json").exists());
    // No staging folders are left behind.
    let leftovers: Vec<_> = fs::read_dir(d.july.join("threads"))
        .unwrap()
        .filter_map(Result::ok)
        .filter(|e| e.file_name().to_string_lossy().starts_with('.'))
        .collect();
    assert!(leftovers.is_empty());
}

// --- settings and MCP ----------------------------------------------------------

fn store_blob(state: serde_json::Value) -> String {
    json!({ "state": state, "version": 3 }).to_string()
}

#[test]
fn settings_leave_out_jan_only_entries_update_checks_and_jan_hosted_providers() {
    let d = dirs();
    let store = json!({
        "theme": store_blob(json!({ "activeTheme": "dark" })),
        "setting-general": store_blob(json!({ "autoUpdateCheck": true, "closeToTray": true })),
        "model-provider": store_blob(json!({ "providers": [
            { "provider": "openai", "base_url": "https://api.openai.com/v1" },
            { "provider": "jan", "base_url": "https://api.jan.ai/v1" },
            { "provider": "menlo", "base_url": "https://menlo.ai:443/v1" },
            { "provider": "lookalike", "base_url": "https://notjan.ai/v1" },
        ]})),
        "setup-completed": "true",
        "latest-jan-model": "{}",
        "@janhq/llamacpp-extension": "[]",
        "not-a-string": 3,
    });
    write(&d.jan.join("settings.json"), &store.to_string());
    let sink = FakeSink::default();
    let report = run(
        &d.jan,
        &d.july,
        &ImportOptions {
            settings: true,
            ..Default::default()
        },
        &FakeSecrets::default(),
        &sink,
        &Progress::silent(),
    )
    .unwrap();
    let written = sink.0.borrow();
    assert_eq!(
        written.keys().cloned().collect::<Vec<_>>(),
        vec!["model-provider", "setting-general", "theme"]
    );
    assert_eq!(report.settings_imported.len(), 3);
    let general: serde_json::Value = serde_json::from_str(&written["setting-general"]).unwrap();
    assert_eq!(general["state"], json!({ "closeToTray": true }));
    let providers: serde_json::Value = serde_json::from_str(&written["model-provider"]).unwrap();
    let names: Vec<_> = providers["state"]["providers"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["provider"].as_str().unwrap())
        .collect();
    assert_eq!(names, vec!["openai", "lookalike"]);
}

#[test]
fn mcp_servers_are_added_switched_off_without_jan_s_hosted_default() {
    let d = dirs();
    write(
        &d.jan.join("mcp_config.json"),
        &json!({ "mcpServers": {
            "fetch": { "command": "uvx", "args": ["mcp-server-fetch"], "active": true },
            "mine": { "command": "node", "args": ["x.js"], "active": false },
            "shared": { "command": "jan-version" },
            "exa": { "type": "http", "url": "https://mcp.exa.ai/mcp", "command": "", "args": [], "env": {}, "active": false },
        }})
        .to_string(),
    );
    write(
        &d.july.join("mcp_config.json"),
        &json!({ "mcpServers": { "shared": { "command": "july-version" } }, "mcpSettings": { "x": 1 } })
            .to_string(),
    );
    let report = run_with(
        &d,
        ImportOptions {
            settings: true,
            ..Default::default()
        },
    );
    assert_eq!(
        (report.mcp_servers_imported, report.mcp_servers_skipped),
        (2, 1)
    );
    let config: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(d.july.join("mcp_config.json")).unwrap()).unwrap();
    assert_eq!(config["mcpServers"]["fetch"]["active"], json!(false));
    assert_eq!(config["mcpServers"]["mine"]["command"], json!("node"));
    assert_eq!(
        config["mcpServers"]["shared"]["command"],
        json!("july-version")
    );
    assert!(config["mcpServers"].get("exa").is_none());
    assert_eq!(config["mcpSettings"], json!({ "x": 1 }));
}

// --- API keys --------------------------------------------------------------------

#[test]
fn keys_come_from_jan_s_index_without_sign_ins_or_overwriting_july_s() {
    let d = dirs();
    let secrets = FakeSecrets {
        jan_index: Some(
            ["openai", "anthropic", "auth:jan", "huggingface"]
                .map(String::from)
                .into(),
        ),
        jan_keys: [
            ("openai".to_string(), vec!["sk-jan".to_string()]),
            ("anthropic".to_string(), vec!["sk-ant".to_string()]),
            ("auth:jan".to_string(), vec!["bundle".to_string()]),
        ]
        .into(),
        ..Default::default()
    };
    secrets
        .july
        .borrow_mut()
        .insert("anthropic".into(), vec!["sk-july".into()]);
    let report = run(
        &d.jan,
        &d.july,
        &ImportOptions {
            api_keys: true,
            ..Default::default()
        },
        &secrets,
        &FakeSink::default(),
        &Progress::silent(),
    )
    .unwrap();
    assert_eq!((report.api_keys_imported, report.api_keys_skipped), (1, 1));
    let july = secrets.july.borrow();
    assert_eq!(july["openai"], vec!["sk-jan"]);
    assert_eq!(july["anthropic"], vec!["sk-july"]);
    assert!(!secrets.asked.borrow().contains(&"auth:jan".to_string()));
}

#[test]
fn without_an_index_keys_are_asked_for_the_providers_jan_lists() {
    let d = dirs();
    write(
        &d.jan.join("settings.json"),
        &json!({ "model-provider": store_blob(json!({ "providers": [
            { "provider": "groq", "base_url": "https://api.groq.com/openai/v1" }
        ]})) })
        .to_string(),
    );
    let secrets = FakeSecrets::default();
    run(
        &d.jan,
        &d.july,
        &ImportOptions {
            api_keys: true,
            ..Default::default()
        },
        &secrets,
        &FakeSink::default(),
        &Progress::silent(),
    )
    .unwrap();
    assert_eq!(*secrets.asked.borrow(), vec!["groq", "huggingface"]);
}

// --- models ------------------------------------------------------------------------

fn models(mode: ModelMode) -> ImportOptions {
    ImportOptions {
        models: Some(mode),
        ..Default::default()
    }
}

#[cfg(unix)]
fn inode(path: &Path) -> u64 {
    use std::os::unix::fs::MetadataExt;
    fs::metadata(path).unwrap().ino()
}

#[test]
fn linked_models_share_jan_s_bytes_and_leave_jan_untouched() {
    let d = dirs();
    let jan_dir = llamacpp_model(&d.jan, "org/qwen", "weights");
    let yml_before = fs::read_to_string(jan_dir.join("model.yml")).unwrap();
    let report = run_with(&d, models(ModelMode::Link));
    assert_eq!((report.models_imported, report.bytes_copied), (1, 0));
    let july_dir = d.july.join("llamacpp/models/org/qwen");
    assert_eq!(
        fs::read_to_string(july_dir.join("model.gguf")).unwrap(),
        "weights"
    );
    #[cfg(unix)]
    assert_eq!(
        inode(&july_dir.join("model.gguf")),
        inode(&jan_dir.join("model.gguf"))
    );
    assert!(fs::read_to_string(july_dir.join("model.yml"))
        .unwrap()
        .contains("model_path: llamacpp/models/org/qwen/model.gguf"));
    assert_eq!(
        fs::read_to_string(jan_dir.join("model.yml")).unwrap(),
        yml_before
    );

    // Removing Jan's copy leaves July's working.
    fs::remove_dir_all(d.jan.join("llamacpp")).unwrap();
    assert_eq!(
        fs::read_to_string(july_dir.join("model.gguf")).unwrap(),
        "weights"
    );
}

#[test]
fn copied_models_are_independent_files() {
    let d = dirs();
    let jan_dir = llamacpp_model(&d.jan, "qwen", "weights");
    let report = run_with(&d, models(ModelMode::Copy));
    assert_eq!((report.models_imported, report.bytes_copied), (1, 7));
    let july_file = d.july.join("llamacpp/models/qwen/model.gguf");
    assert_eq!(fs::read_to_string(&july_file).unwrap(), "weights");
    #[cfg(unix)]
    assert_ne!(inode(&july_file), inode(&jan_dir.join("model.gguf")));
}

#[test]
fn models_july_has_are_skipped() {
    let d = dirs();
    llamacpp_model(&d.jan, "qwen", "jan weights");
    llamacpp_model(&d.july, "qwen", "july weights");
    let report = run_with(&d, models(ModelMode::Copy));
    assert_eq!((report.models_imported, report.models_skipped), (0, 1));
    assert_eq!(
        fs::read_to_string(d.july.join("llamacpp/models/qwen/model.gguf")).unwrap(),
        "july weights"
    );
}

#[test]
fn files_outside_jan_s_folder_are_pointed_at_not_copied() {
    let d = dirs();
    let own = d.root.join("my-models/big.gguf");
    write(&own, "mine");
    let dir = d.jan.join("llamacpp/models/big");
    write(
        &dir.join("model.yml"),
        &format!(
            "model_path: {}\nmmproj_path: ../../../../escape.gguf\n",
            own.display()
        ),
    );
    write(&d.root.join("escape.gguf"), "outside");
    let report = run_with(&d, models(ModelMode::Copy));
    assert_eq!((report.models_imported, report.bytes_copied), (1, 0));
    let yml = fs::read_to_string(d.july.join("llamacpp/models/big/model.yml")).unwrap();
    assert!(yml.contains(&own.display().to_string()), "{yml}");
    assert!(yml.contains("../../../../escape.gguf"), "{yml}");
}

#[test]
fn shared_models_move_to_the_folder_and_both_apps_point_there() {
    let d = dirs();
    let jan_dir = llamacpp_model(&d.jan, "org/qwen", "weights");
    write(&jan_dir.join("mmproj.gguf"), "vision");
    let shared = d.root.join("Models");
    let report = run_with(
        &d,
        models(ModelMode::Shared {
            folder: shared.to_string_lossy().into(),
        }),
    );
    assert_eq!(report.models_imported, 1, "{:?}", report.warnings);
    let moved = shared.join("llamacpp/org/qwen/model.gguf");
    assert_eq!(fs::read_to_string(&moved).unwrap(), "weights");
    assert!(shared.join("llamacpp/org/qwen/mmproj.gguf").exists());
    // Jan's originals are gone, its model.yml points at the shared file, and
    // the original model.yml is kept beside it.
    assert!(!jan_dir.join("model.gguf").exists());
    let jan_yml = fs::read_to_string(jan_dir.join("model.yml")).unwrap();
    assert!(jan_yml.contains(&moved.display().to_string()), "{jan_yml}");
    assert!(
        fs::read_to_string(jan_dir.join("model.yml.before-july-import"))
            .unwrap()
            .contains("model_path: llamacpp/models/org/qwen/model.gguf")
    );
    assert_eq!(
        fs::read_to_string(d.july.join("llamacpp/models/org/qwen/model.yml")).unwrap(),
        jan_yml
    );
    // July's folder holds no copy of the weights.
    assert!(!d.july.join("llamacpp/models/org/qwen/model.gguf").exists());
}

#[test]
fn an_mlx_model_moves_with_the_folder_its_model_path_is_in() {
    let d = dirs();
    let dir = d.jan.join("mlx/models/gemma");
    write(&d.jan.join("mlx/weights/gemma/model.safetensors"), "w");
    write(&d.jan.join("mlx/weights/gemma/config.json"), "{}");
    write(
        &dir.join("model.yml"),
        "model_path: mlx/weights/gemma/model.safetensors\n",
    );
    let shared = d.root.join("Models");
    let report = run_with(
        &d,
        models(ModelMode::Shared {
            folder: shared.to_string_lossy().into(),
        }),
    );
    assert_eq!(report.models_imported, 1, "{:?}", report.warnings);
    assert!(shared.join("mlx/gemma/gemma/config.json").exists());
    assert!(!d.jan.join("mlx/weights/gemma").exists());
    let yml = fs::read_to_string(dir.join("model.yml")).unwrap();
    assert!(yml.contains(
        &shared
            .join("mlx/gemma/gemma/model.safetensors")
            .display()
            .to_string()
    ));
}

#[test]
fn a_shared_folder_inside_either_data_folder_is_refused() {
    let d = dirs();
    llamacpp_model(&d.jan, "qwen", "weights");
    for folder in [d.july.join("Models"), d.jan.join("Models"), d.root.clone()] {
        let err = run(
            &d.jan,
            &d.july,
            &models(ModelMode::Shared {
                folder: folder.to_string_lossy().into(),
            }),
            &FakeSecrets::default(),
            &FakeSink::default(),
            &Progress::silent(),
        )
        .unwrap_err();
        assert!(err.contains("data folder"), "{err}");
    }
    assert!(d.jan.join("llamacpp/models/qwen/model.gguf").exists());
}

#[test]
fn a_cancelled_import_stops_before_models() {
    let d = dirs();
    thread(&d.jan, "t1", "x");
    llamacpp_model(&d.jan, "qwen", "weights");
    let progress = Progress::silent();
    progress.cancel();
    let report = run(
        &d.jan,
        &d.july,
        &ImportOptions {
            conversations: true,
            models: Some(ModelMode::Copy),
            ..Default::default()
        },
        &FakeSecrets::default(),
        &FakeSink::default(),
        &progress,
    )
    .unwrap();
    assert!(report.cancelled);
    assert!(!d.july.join("llamacpp").exists());
    assert!(!d.july.join("threads/t1").exists());
}

#[test]
fn the_description_counts_what_is_there() {
    let d = dirs();
    thread(&d.jan, "t1", "x");
    thread(&d.jan, "t2", "x");
    llamacpp_model(&d.jan, "qwen", "weights");
    llamacpp_model(&d.july, "qwen", "weights");
    llamacpp_model(&d.jan, "other", "abc");
    write(
        &d.jan.join("provider_secrets.index.json"),
        &json!(["openai", "auth:jan"]).to_string(),
    );
    let install = describe(&d.jan, &d.july);
    assert_eq!(install.conversations, 2);
    assert_eq!(install.api_keys, Some(1));
    assert_eq!(install.models.len(), 2);
    assert_eq!(install.models_bytes, 10);
    assert!(install.models.iter().any(|m| m.id == "qwen" && m.in_july));
    assert!(install.same_volume);
}
