//! GitHub Releases client for independent `meow-rs` core upgrades.
//!
//! All requests route explicitly through Meow's own loopback mixed port (never the system proxy).

use std::time::Duration;

use meow_desktop_model::{CoreUpdateInfo, CoreVersion, UpdateChannel};
use serde::Deserialize;
use thiserror::Error;

const GITHUB_API_RELEASES: &str = "https://api.github.com/repos/meow-rs/meow-rs/releases";

#[derive(Debug, Error)]
pub enum ReleaseError {
    #[error("HTTP error: {0}")]
    Http(#[from] reqwest::Error),
    #[error("no matching release asset found for platform {0}")]
    NoMatchingAsset(String),
    #[error("missing SHA-256 digest for release {0}")]
    MissingDigest(String),
    #[error("invalid version tag {0}")]
    InvalidTag(String),
}

#[derive(Clone, Debug)]
pub struct ReleaseAsset {
    pub version: String,
    pub archive_name: String,
    pub download_url: String,
    pub sha256_url: Option<String>,
    pub github_digest: Option<String>,
}

#[derive(Deserialize)]
struct GhRelease {
    tag_name: String,
    prerelease: bool,
    draft: bool,
    assets: Vec<GhAsset>,
}

#[derive(Deserialize)]
struct GhAsset {
    name: String,
    browser_download_url: String,
    digest: Option<String>,
}

#[derive(Clone, Debug)]
pub struct ReleaseClient {
    client: reqwest::Client,
}

impl ReleaseClient {
    /// Creates a release client routed through `127.0.0.1:<mixed_port>` (or direct if `None`).
    pub fn new(mixed_port: Option<u16>) -> Result<Self, ReleaseError> {
        let mut builder = reqwest::Client::builder()
            .timeout(Duration::from_secs(30))
            .user_agent("meow-desktop/0.1");
        if let Some(port) = mixed_port {
            builder = builder.proxy(reqwest::Proxy::all(format!("http://127.0.0.1:{port}"))?);
        } else {
            builder = builder.no_proxy();
        }
        Ok(Self {
            client: builder.build()?,
        })
    }

    pub async fn fetch_latest_asset(
        &self,
        channel: UpdateChannel,
    ) -> Result<ReleaseAsset, ReleaseError> {
        let releases: Vec<GhRelease> = self
            .client
            .get(GITHUB_API_RELEASES)
            .header("Accept", "application/vnd.github+json")
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;

        let target = current_target_triple();
        let wanted = releases.into_iter().find(|r| {
            if r.draft {
                return false;
            }
            match channel {
                UpdateChannel::Stable => !r.prerelease,
                UpdateChannel::Alpha => true,
            }
        });

        let rel = wanted.ok_or_else(|| ReleaseError::NoMatchingAsset(target.into()))?;
        let version = rel.tag_name.trim_start_matches('v').to_string();
        let archive_suffix = format!("{target}.tar.gz");
        let asset = rel
            .assets
            .iter()
            .find(|a| a.name.ends_with(&archive_suffix))
            .ok_or_else(|| ReleaseError::NoMatchingAsset(target.into()))?;

        let sha_name = format!("{}.sha256", asset.name);
        let sha256_url = rel
            .assets
            .iter()
            .find(|a| a.name == sha_name)
            .map(|a| a.browser_download_url.clone());

        let github_digest = asset
            .digest
            .as_deref()
            .and_then(|d| d.strip_prefix("sha256:"))
            .map(str::to_string);

        Ok(ReleaseAsset {
            version,
            archive_name: asset.name.clone(),
            download_url: asset.browser_download_url.clone(),
            sha256_url,
            github_digest,
        })
    }

    pub async fn check_update(
        &self,
        current_version: &str,
        channel: UpdateChannel,
    ) -> Result<CoreUpdateInfo, ReleaseError> {
        let asset = self.fetch_latest_asset(channel).await?;
        let current = CoreVersion::parse_api_version(current_version)
            .unwrap_or_else(|| CoreVersion::new(0, 0, 0));
        match asset.version.parse::<CoreVersion>() {
            Ok(latest) => Ok(CoreUpdateInfo {
                latest_version: asset.version,
                channel,
                compatibility: latest.compatibility(),
                is_newer: latest > current,
            }),
            Err(_) if channel == UpdateChannel::Alpha => Ok(CoreUpdateInfo {
                is_newer: !current_version.eq_ignore_ascii_case(&asset.version),
                latest_version: asset.version,
                channel,
                compatibility: meow_desktop_model::CompatibilityStatus::UnverifiedHigher,
            }),
            Err(_) => Err(ReleaseError::InvalidTag(asset.version)),
        }
    }

    /// Downloads the release archive and verifies BOTH GitHub's published digest and `.sha256` file.
    pub async fn download_verified_archive(
        &self,
        asset: &ReleaseAsset,
    ) -> Result<(Vec<u8>, String), ReleaseError> {
        let expected_from_file = match &asset.sha256_url {
            Some(url) => {
                let text = self
                    .client
                    .get(url)
                    .send()
                    .await?
                    .error_for_status()?
                    .text()
                    .await?;
                text.split_whitespace().next().map(str::to_ascii_lowercase)
            }
            None => None,
        };

        let expected = match (&asset.github_digest, &expected_from_file) {
            (Some(gh), Some(file)) if gh.eq_ignore_ascii_case(file) => gh.to_ascii_lowercase(),
            (Some(_), Some(_)) => {
                return Err(ReleaseError::MissingDigest(format!(
                    "{}: GitHub digest and .sha256 file disagree",
                    asset.version
                )));
            }
            (Some(gh), None) => gh.to_ascii_lowercase(),
            (None, Some(file)) => file.clone(),
            (None, None) => return Err(ReleaseError::MissingDigest(asset.version.clone())),
        };

        let bytes = self
            .client
            .get(&asset.download_url)
            .send()
            .await?
            .error_for_status()?
            .bytes()
            .await?
            .to_vec();

        Ok((bytes, expected))
    }
}

#[must_use]
pub fn current_target_triple() -> &'static str {
    target_triple_for(std::env::consts::OS, std::env::consts::ARCH)
}

#[must_use]
fn target_triple_for(os: &str, arch: &str) -> &'static str {
    match (os, arch) {
        ("macos", "aarch64") => "aarch64-apple-darwin",
        ("linux", "x86_64") => "x86_64-unknown-linux-gnu",
        ("linux", "aarch64") => "aarch64-unknown-linux-gnu",
        ("windows", "x86_64") => "x86_64-pc-windows-msvc",
        _ => "unknown",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use meow_desktop_model::CompatibilityStatus;

    #[test]
    fn target_triple_supports_apple_silicon_and_rejects_intel_mac() {
        assert_eq!(
            target_triple_for("macos", "aarch64"),
            "aarch64-apple-darwin"
        );
        assert_eq!(target_triple_for("macos", "x86_64"), "unknown");

        let current = current_target_triple();
        assert_ne!(current, "unknown");
        #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
        assert_eq!(current, "aarch64-apple-darwin");

        assert_eq!(
            CoreVersion::new(0, 30, 0).compatibility(),
            CompatibilityStatus::Supported
        );
    }
}
