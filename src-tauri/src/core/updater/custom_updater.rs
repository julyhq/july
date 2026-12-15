/**
 * Update check for the desktop app.
 *
 * Reads the update feed from the endpoints in tauri.conf.json
 * (plugins.updater.endpoints), in order, until one answers. The request
 * carries only the app version and platform in its User-Agent: no session
 * id and no request signature. (Jan signed requests to its own update server
 * with an HMAC over a persistent per-install id; July's feed is a static file
 * on GitHub Releases, which needs neither.)
 */
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::time::Duration;
use thiserror::Error;

/// Timeout for HTTP requests
const REQUEST_TIMEOUT_SECS: u64 = 30;

#[derive(Debug, Error)]
pub enum UpdateError {
    #[error("HTTP request failed: {0}")]
    RequestFailed(#[from] reqwest::Error),

    #[error("Failed to parse update response: {0}")]
    ParseError(String),

    #[error("All endpoints failed")]
    AllEndpointsFailed,

    #[error("Invalid response from server: {0}")]
    InvalidResponse(String),

    #[error("No endpoints configured")]
    NoEndpointsConfigured,
}

/// Update information returned by the update check endpoint
/// Compatible with Tauri's updater format
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateInfo {
    pub version: String,
    #[serde(default)]
    pub notes: Option<String>,
    #[serde(default)]
    pub pub_date: Option<String>,
    #[serde(default)]
    pub platforms: Option<serde_json::Value>,
    /// URL to download the update
    #[serde(default)]
    pub url: Option<String>,
    /// Signature for verifying the update
    #[serde(default)]
    pub signature: Option<String>,
}

/// Custom updater client
pub struct CustomUpdater {
    client: Client,
}

impl CustomUpdater {
    /// Create a new custom updater
    pub fn new() -> Result<Self, UpdateError> {
        let client = Client::builder()
            .timeout(Duration::from_secs(REQUEST_TIMEOUT_SECS))
            .build()?;

        Ok(Self { client })
    }

    /// Build User-Agent header: July/{version} ({os}; {arch})
    fn build_user_agent(app_version: &str) -> String {
        let os = std::env::consts::OS;
        let arch = std::env::consts::ARCH;
        format!("July/{} ({}; {})", app_version, os, arch)
    }

    /// Check for updates, trying each endpoint in order until one answers.
    pub async fn check_for_updates(
        &self,
        endpoints: Vec<String>,
        current_version: &str,
    ) -> Result<Option<UpdateInfo>, UpdateError> {
        if endpoints.is_empty() {
            return Err(UpdateError::NoEndpointsConfigured);
        }

        log::info!(
            "Checking for updates (current version: {}, {} endpoints configured)",
            current_version,
            endpoints.len()
        );

        let mut last_error: Option<UpdateError> = None;

        for endpoint in &endpoints {
            log::info!("Trying update endpoint: {}", endpoint);
            match self.fetch_feed(endpoint, current_version).await {
                Ok(info) => {
                    log::info!(
                        "Successfully fetched update info from endpoint {}: version {}",
                        endpoint,
                        info.version
                    );
                    return Ok(Some(info));
                }
                Err(e) => {
                    log::warn!("Endpoint {} failed: {}", endpoint, e);
                    last_error = Some(e);
                }
            }
        }

        log::error!("All {} endpoints failed", endpoints.len());
        Err(last_error.unwrap_or(UpdateError::AllEndpointsFailed))
    }

    async fn fetch_feed(
        &self,
        endpoint: &str,
        app_version: &str,
    ) -> Result<UpdateInfo, UpdateError> {
        let response = self
            .client
            .get(endpoint)
            .header("Accept", "application/json")
            .header("User-Agent", Self::build_user_agent(app_version))
            .send()
            .await?;

        if !response.status().is_success() {
            let status = response.status();
            let body = response.text().await.unwrap_or_default();
            return Err(UpdateError::InvalidResponse(format!(
                "Status {}: {}",
                status, body
            )));
        }

        let update_info: UpdateInfo = response
            .json()
            .await
            .map_err(|e| UpdateError::ParseError(e.to_string()))?;

        Ok(update_info)
    }

    /// Compare versions to check if update is available
    pub fn is_update_available(&self, current: &str, latest: &str) -> bool {
        let current = current.trim_start_matches('v');
        let latest = latest.trim_start_matches('v');

        let current_parts: Vec<u32> = current.split('.').filter_map(|s| s.parse().ok()).collect();
        let latest_parts: Vec<u32> = latest.split('.').filter_map(|s| s.parse().ok()).collect();

        for i in 0..std::cmp::max(current_parts.len(), latest_parts.len()) {
            let current_part = current_parts.get(i).unwrap_or(&0);
            let latest_part = latest_parts.get(i).unwrap_or(&0);

            if latest_part > current_part {
                return true;
            } else if latest_part < current_part {
                return false;
            }
        }

        false
    }
}

impl Default for CustomUpdater {
    fn default() -> Self {
        Self::new().expect("Failed to create default CustomUpdater")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_version_comparison() {
        let updater = CustomUpdater::new().unwrap();

        assert!(updater.is_update_available("1.0.0", "1.0.1"));
        assert!(updater.is_update_available("1.0.0", "1.1.0"));
        assert!(updater.is_update_available("1.0.0", "2.0.0"));
        assert!(!updater.is_update_available("1.0.0", "1.0.0"));
        assert!(!updater.is_update_available("1.0.1", "1.0.0"));
        assert!(updater.is_update_available("v1.0.0", "v1.0.1"));
    }
}
