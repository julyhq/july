//! Terminal sign-in: the plain-stdout counterpart to the TUI's `/login`
//! overlay. The user picks a provider from [`super::auth::provider_catalog`];
//! none is the default. Tokamak keeps its browser-approval flow
//! ([`super::tokamak`]); the others take an API key.
//!
//! `july login` runs this directly. The TUI no longer forces this flow on a
//! fresh install -- it launches with an empty model and shows a one-line
//! notice, letting the user run `/login` (or `july login`) when they are ready
//! instead of being dropped into a masked key prompt immediately.

use std::io::IsTerminal;

use super::{secret_input, tokamak};

/// Max key prompts before giving up, so a wrong paste is retryable but a script
/// piping garbage at us can't loop forever.
const MAX_ATTEMPTS: usize = 3;

const KEY_PROMPT: &str = "Paste your Tokamak API key: ";

/// Reject a non-interactive run with nothing configured: there is no terminal
/// to show the sign-in notice in and nobody to act on it. No-op otherwise --
/// an interactive run with no provider proceeds and the TUI shows its own
/// notice instead of forcing a login flow here.
pub fn reject_headless_without_provider(
    project_root: Option<&std::path::Path>,
) -> Result<(), String> {
    if super::providers::has_usable_provider(project_root) {
        return Ok(());
    }
    if !std::io::stdin().is_terminal() {
        return Err(headless_message());
    }
    Ok(())
}

/// Sign in to a cloud provider from a plain terminal.
///
/// `provider` names one from the catalog; without it an interactive run asks,
/// and a piped run refuses, since nothing says where the key should go.
/// `--paste-token` alone means Tokamak's paste flow, as it always has.
///
/// Tokamak's flow is browser-approval: the CLI creates a sign-in session, opens
/// the authorize page (any device can approve), and polls for the minted key.
/// When the server predates the `/auth/cli/sessions` endpoints (404/405 on
/// create), it falls back to the paste-a-key flow automatically; a piped stdin
/// (`echo $KEY | july login --provider tokamak`) and `--paste-token` force it.
pub async fn run_login(paste_token: bool, provider: Option<&str>) -> Result<(), String> {
    let provider = match provider {
        Some(id) => Some(resolve_provider(id)?),
        None if paste_token => Some(tokamak::PROVIDER.to_string()),
        None => None,
    };
    let interactive = std::io::stdin().is_terminal();
    let provider = match provider {
        Some(id) => id,
        None if interactive => match choose_provider().await? {
            Some(id) => id,
            None => return Err(cancelled_message()),
        },
        None => return Err(piped_without_provider_message()),
    };
    if provider != tokamak::PROVIDER {
        return login_with_key(&provider, interactive).await;
    }
    if !interactive {
        return login_from_stdin().await;
    }
    if paste_token {
        return login_by_paste().await;
    }
    match device_login_interactive().await {
        // A deployment that predates the flow is not an error, but say which
        // flow you ended up in -- otherwise a paste prompt looks like the
        // browser sign-in silently failing.
        Err(DeviceLogin::Unsupported) => {
            println!();
            println!("This Tokamak deployment does not support browser sign-in yet.");
            login_by_paste().await
        }
        Err(DeviceLogin::Failed(e)) => Err(e),
        Ok(()) => Ok(()),
    }
}

/// Why the browser flow did not complete, split so `run_login` can fall back on
/// "this server is too old" without inspecting prose.
enum DeviceLogin {
    Unsupported,
    Failed(String),
}

/// The device (browser-approval) login, interactive.
async fn device_login_interactive() -> Result<(), DeviceLogin> {
    use super::device_auth::{self, BeginError};

    let base = tokamak::base_url();
    let pending = match device_auth::begin(&base).await {
        Ok(pending) => pending,
        Err(BeginError::Unsupported) => return Err(DeviceLogin::Unsupported),
        Err(e) => return Err(DeviceLogin::Failed(e.message(&base))),
    };

    println!();
    println!("Sign in to Tokamak in your browser.");
    let session = pending.session();
    println!("  confirm this code matches: {}", session.user_code);
    println!("  {}", session.authorize_url);
    match super::browser::open(&session.authorize_url) {
        Ok(()) => println!("  (opening that page in your browser)"),
        Err(e) => println!("  (open that URL yourself: {e})"),
    }
    println!("  waiting for approval... (approve from any device, Ctrl-C to cancel)");

    let login = tokamak::device_login(pending)
        .await
        .map_err(DeviceLogin::Failed)?;
    report(&login);
    Ok(())
}

/// The legacy paste-a-key login, interactive.
async fn login_by_paste() -> Result<(), String> {
    println!();
    println!("Sign in to Tokamak and create an API key:");
    println!("  {}", tokamak::api_keys_url());
    match tokamak::open_api_keys_page() {
        Ok(()) => println!("  (opening that page in your browser)"),
        Err(e) => println!("  (open that URL yourself: {e})"),
    }
    println!();
    println!("The key is masked as you type or paste. Enter verifies, Esc cancels.");

    let mut last_error = None;
    for attempt in 1..=MAX_ATTEMPTS {
        let entered = match prompt_for_key().await? {
            Some(key) => key,
            // Ctrl-C / Ctrl-D at the prompt: the user chose not to sign in.
            None => return Err(cancelled_message()),
        };
        // Validate before announcing a request, so an empty line (Ctrl-D) or a
        // mis-paste doesn't read as a rejection by Tokamak.
        let result = match tokamak::sanitize_key(&entered) {
            Ok(key) => {
                println!("Verifying...");
                tokamak::login(&key).await
            }
            Err(e) => Err(e),
        };
        match result {
            Ok(login) => {
                report(&login);
                return Ok(());
            }
            Err(e) => {
                if attempt < MAX_ATTEMPTS {
                    eprintln!("{e}");
                    println!();
                }
                last_error = Some(e);
            }
        }
    }
    Err(last_error.unwrap_or_else(|| "sign-in failed".to_string()))
}

/// Verify a key piped in on stdin. Reports to stdout exactly like the
/// interactive path so a script's log shows what changed.
async fn login_from_stdin() -> Result<(), String> {
    let mut piped = String::new();
    std::io::Read::read_to_string(&mut std::io::stdin(), &mut piped)
        .map_err(|e| format!("could not read the API key from stdin: {e}"))?;
    if piped.trim().is_empty() {
        return Err(piped_empty_message());
    }
    let login = tokamak::login(&piped).await?;
    report(&login);
    Ok(())
}

/// The catalog id for `id`, case ignored, or the list of valid ones.
fn resolve_provider(id: &str) -> Result<String, String> {
    let catalog = super::auth::provider_catalog();
    catalog
        .iter()
        .find(|p| p.id.eq_ignore_ascii_case(id.trim()))
        .map(|p| p.id.to_string())
        .ok_or_else(|| {
            let ids: Vec<&str> = sorted_catalog_ids(&catalog);
            format!("unknown provider `{id}`; choose one of: {}", ids.join(", "))
        })
}

/// Catalog ids in the order the picker shows them: by display name, so no
/// provider is placed first.
fn sorted_catalog_ids(catalog: &[super::auth::ProviderDefinition]) -> Vec<&'static str> {
    let mut sorted: Vec<&super::auth::ProviderDefinition> = catalog.iter().collect();
    sorted.sort_by(|a, b| a.name.cmp(b.name));
    sorted.into_iter().map(|p| p.id).collect()
}

/// Ask which provider to sign in to. `None` when the user enters nothing.
async fn choose_provider() -> Result<Option<String>, String> {
    let catalog = super::auth::provider_catalog();
    let ids = sorted_catalog_ids(&catalog);
    println!();
    println!("Sign in to which provider?");
    for (n, id) in ids.iter().enumerate() {
        let name = catalog.iter().find(|p| p.id == *id).map_or(*id, |p| p.name);
        println!("  {}. {name} ({id})", n + 1);
    }
    println!();
    for _ in 0..MAX_ATTEMPTS {
        let line = tokio::task::spawn_blocking(|| {
            use std::io::Write;
            print!("Number or id (Enter to cancel): ");
            let _ = std::io::stdout().flush();
            let mut line = String::new();
            std::io::stdin().read_line(&mut line).map(|_| line)
        })
        .await
        .map_err(|e| format!("provider prompt failed: {e}"))?
        .map_err(|e| format!("could not read the choice: {e}"))?;
        let choice = line.trim();
        if choice.is_empty() {
            return Ok(None);
        }
        if let Some(id) = pick(choice, &ids) {
            return Ok(Some(id.to_string()));
        }
        eprintln!("`{choice}` is not on the list.");
    }
    Err("no provider chosen".to_string())
}

/// A picker answer: a 1-based number or an id, case ignored.
fn pick<'a>(choice: &str, ids: &[&'a str]) -> Option<&'a str> {
    if let Ok(n) = choice.parse::<usize>() {
        return n.checked_sub(1).and_then(|i| ids.get(i)).copied();
    }
    ids.iter()
        .copied()
        .find(|id| id.eq_ignore_ascii_case(choice))
}

/// API-key sign-in for any catalog provider but Tokamak: verify the key against
/// the provider's model list, then store it. Interactive runs prompt with a
/// mask; piped runs read the key from stdin.
async fn login_with_key(provider: &str, interactive: bool) -> Result<(), String> {
    let definition = super::auth::provider_by_id(provider)
        .ok_or_else(|| format!("unknown provider `{provider}`"))?;
    let name = definition.name;
    let fail = |e: super::auth::LoginError| format!("{name} sign-in failed: {}", e.user_message());
    if !interactive {
        let mut piped = String::new();
        std::io::Read::read_to_string(&mut std::io::stdin(), &mut piped)
            .map_err(|e| format!("could not read the API key from stdin: {e}"))?;
        if piped.trim().is_empty() {
            return Err(piped_empty_message());
        }
        let result = super::auth::providers::login_with_api_key(&definition, &piped)
            .await
            .map_err(fail)?;
        report_key_login(name, &result);
        return Ok(());
    }
    println!();
    println!("{name}: {}", definition.api_key.hint);
    println!("The key is masked as you type or paste. Enter verifies, Esc cancels.");
    let prompt = format!("Paste your {name} API key: ");
    let mut last_error = None;
    for attempt in 1..=MAX_ATTEMPTS {
        let prompt = prompt.clone();
        let entered = tokio::task::spawn_blocking(move || secret_input::read_masked_line(&prompt))
            .await
            .map_err(|e| format!("key prompt failed: {e}"))??;
        let Some(entered) = entered else {
            return Err(cancelled_message());
        };
        println!("Verifying...");
        match super::auth::providers::login_with_api_key(&definition, &entered).await {
            Ok(result) => {
                report_key_login(name, &result);
                return Ok(());
            }
            Err(e) => {
                let message = fail(e);
                if attempt < MAX_ATTEMPTS {
                    eprintln!("{message}");
                    println!();
                }
                last_error = Some(message);
            }
        }
    }
    Err(last_error.unwrap_or_else(|| "sign-in failed".to_string()))
}

fn report_key_login(name: &str, result: &super::auth::LoginResult) {
    println!();
    match result.models.len() {
        1 => println!("Signed in to {name} - 1 model available."),
        n => println!("Signed in to {name} - {n} models available."),
    }
    println!("  key saved to {}", result.config_path.display());
    if let Some(model) = &result.default_model {
        println!("  default model: {model}");
    }
    println!();
}

/// Read the key, echoing a mask so the user can see a paste land. `None` means
/// the user abandoned the prompt. Runs on a blocking thread: the prompt owns the
/// terminal while it waits, which must not stall the async runtime.
async fn prompt_for_key() -> Result<Option<String>, String> {
    tokio::task::spawn_blocking(|| secret_input::read_masked_line(KEY_PROMPT))
        .await
        .map_err(|e| format!("key prompt failed: {e}"))?
}

/// Why we stopped when there is nobody at the keyboard to paste a key.
fn headless_message() -> String {
    "no AI provider is configured. Run `july login` to sign in to a cloud provider, or set one manually:\n  \
     july config set --provider <id> --api-key <key> --base-url <url>\nA key can also be passed \
     per run with --api-key or $JAN_API_KEY."
        .to_string()
}

/// `july login` with nothing on a piped stdin: say how to feed it one, rather
/// than repeating "run `july login`" at someone who just did.
fn piped_empty_message() -> String {
    format!(
        "no API key on stdin. Either run `july login` from a terminal, pipe the key in:\n  echo \
         $API_KEY | july login --provider <id>\nor set it directly:\n  july config set \
         --provider <id> --api-key <key> --base-url <url>"
    )
}

/// A piped `july login` with no `--provider`: there's nobody to ask which one.
fn piped_without_provider_message() -> String {
    "no provider given. Pipe the key in with one named:\n  echo $API_KEY | july login \
     --provider <id>\nor run `july login` from a terminal to choose, or set it directly:\n  \
     july config set --provider <id> --api-key <key> --base-url <url>"
        .to_string()
}

fn cancelled_message() -> String {
    "sign-in cancelled. Run `july login` when you have a key, or configure a provider manually \
     with `july config set`.\nAlready running a model locally? Point July at the desktop app's API \
     server:\n  july config set --provider july --base-url http://localhost:1337/v1 --model <model>"
        .to_string()
}

fn report(login: &tokamak::Login) {
    println!();
    match login.models.len() {
        0 => println!(
            "Signed in to Tokamak, but the account exposes no models yet. Pick one with /model \
             once it does."
        ),
        1 => println!("Signed in to Tokamak - 1 model available."),
        n => println!("Signed in to Tokamak - {n} models available."),
    }
    if let Some(account) = &login.account {
        println!("  account: {account}");
    }
    println!("  key saved to {}", login.config_path.display());
    if let Some(model) = &login.default_model {
        if login.replaced_default {
            // The previous default survives in no roster, so leaving it in
            // place would 404 every run. Reported rather than applied quietly.
            println!("  default model: {model} (replaced one no longer offered)");
        } else {
            println!("  default model: {model}");
        }
    }
    println!();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_dead_end_points_at_a_way_forward() {
        for message in [
            cancelled_message(),
            headless_message(),
            piped_empty_message(),
            piped_without_provider_message(),
        ] {
            assert!(message.contains("july login"), "{message}");
            assert!(message.contains("july config set"), "{message}");
        }
        // The piped variant must not tell the user to re-run what just failed as
        // if nothing else were possible.
        assert!(piped_empty_message().contains("| july login"));
    }

    #[test]
    fn picker_takes_a_number_or_an_id_and_puts_no_provider_first() {
        let catalog = super::super::auth::provider_catalog();
        let ids = sorted_catalog_ids(&catalog);
        assert_eq!(ids.len(), catalog.len());
        // By display name: Claude, Codex, DeepSeek, OpenCode, Tokamak.
        assert_eq!(
            ids,
            ["anthropic", "openai", "deepseek", "opencode", "tokamak"]
        );
        assert_eq!(pick("1", &ids), Some("anthropic"));
        assert_eq!(pick("TOKAMAK", &ids), Some("tokamak"));
        assert_eq!(pick("0", &ids), None);
        assert_eq!(pick("99", &ids), None);
        assert_eq!(pick("nope", &ids), None);
    }

    #[test]
    fn an_unknown_provider_lists_the_valid_ones() {
        assert_eq!(resolve_provider(" DeepSeek ").unwrap(), "deepseek");
        let err = resolve_provider("nope").unwrap_err();
        assert!(err.contains("deepseek") && err.contains("tokamak"), "{err}");
    }

    #[test]
    fn report_survives_every_model_count() {
        for models in [
            Vec::new(),
            vec!["m".to_string()],
            vec!["a".into(), "b".into()],
        ] {
            for account in [None, Some("a@b.c".to_string())] {
                for replaced_default in [false, true] {
                    report(&tokamak::Login {
                        models: models.clone(),
                        config_path: std::path::PathBuf::from("/tmp/config.toml"),
                        default_model: Some("a".to_string()),
                        replaced_default,
                        account: account.clone(),
                    });
                }
            }
        }
    }
}
