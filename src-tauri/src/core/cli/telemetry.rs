//! The `July-Agent/...` user agent the headless `july` CLI sends with its
//! requests (inference, and the update manifest when an update channel is
//! built in). Nothing here identifies the install: Jan's version kept a
//! persistent install id in `~/.jan/cli_telemetry.json` for its analytics
//! proxy, which July removed.

/// "Jan Agent" rather than the desktop's name, so a server can tell the CLI
/// from the desktop app. The format lives with the inference headers, which
/// send the same token.
pub fn user_agent(version: &str) -> String {
    crate::core::agent::request_headers::agent_user_agent(version)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn user_agent_names_the_agent_not_the_desktop() {
        let ua = user_agent("0.8.4-37");
        assert!(ua.starts_with("July-Agent/0.8.4-37 ("), "{ua}");
    }
}
