//! Signed update manifest schema v1, strict GitHub release URL validation, and streaming downloader.

use std::collections::BTreeMap;
use std::fs::{self, OpenOptions};
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::time::Duration;

use futures_util::StreamExt as _;
use meow_desktop_model::{AppUpdateOffer, AppVersion};
use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};
use thiserror::Error;
use url::Url;

pub const MANIFEST_SCHEMA_VERSION: u32 = 1;
const GITHUB_HOST: &str = "github.com";
const GITHUB_RELEASES_PREFIX: &str = "/xxxxzb/meow-desktop/releases/";
const ALLOWED_REDIRECT_HOSTS: &[&str] = &[
    "github.com",
    "objects.githubusercontent.com",
    "release-assets.githubusercontent.com",
    "github-releases.githubusercontent.com",
];
const MAX_MANIFEST_BYTES: usize = 256 * 1024;
const MAX_ARCHIVE_BYTES: u64 = 512 * 1024 * 1024;
const PROGRESS_EMIT_STEP_BYTES: u64 = 128 * 1024;

#[derive(Debug, Error)]
pub enum ManifestError {
    #[error("HTTP 请求失败: {0}")]
    Http(#[from] reqwest::Error),
    #[error("解析更新清单失败: {0}")]
    Json(#[from] serde_json::Error),
    #[error("文件读写失败: {0}")]
    Io(#[from] std::io::Error),
    #[error("不支持的清单架构版本: {0}")]
    UnsupportedSchemaVersion(u32),
    #[error("更新链接不符合安全策略: {0}")]
    InvalidUrl(String),
    #[error("清单版本号格式无效: {0}")]
    InvalidVersion(String),
    #[error("清单缺少平台 {0} 的安装包")]
    MissingPlatform(String),
    #[error("安装包名称不匹配: 预期 {expected}，实际 {actual}")]
    InvalidAssetName { expected: String, actual: String },
    #[error("安装包大小非法: {0}")]
    InvalidSize(u64),
    #[error("安装包 SHA-256 格式无效")]
    InvalidSha256,
    #[error("安装包缺少 Ed25519 签名")]
    MissingSignature,
    #[error("下载体积超过声明大小（预期 {expected} 字节，实际已超过）")]
    ArchiveTooLarge { expected: u64 },
    #[error("更新清单体积过大")]
    ManifestTooLarge,
}

/// Explicit outbound proxy routing policy; never reads ambient OS proxy settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProxyRoute {
    LoopbackMixedPort(u16),
    Direct,
}

/// Allowed URL trust policy for manifest and archive downloads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UrlPolicy {
    ProductionGithubOnly,
    AllowLoopbackHttpForTesting,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateManifest {
    pub schema_version: u32,
    pub version: String,
    pub published_at: String,
    pub release_url: String,
    #[serde(default)]
    pub notes: Option<String>,
    pub platforms: BTreeMap<String, PlatformAsset>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlatformAsset {
    pub asset_name: String,
    pub url: String,
    pub size: u64,
    pub sha256: String,
    pub signature: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ValidatedRelease {
    pub version: AppVersion,
    pub version_str: String,
    pub published_at: String,
    pub release_url: String,
    pub notes: Option<String>,
    pub arch: String,
    pub asset: PlatformAsset,
}

impl ValidatedRelease {
    #[must_use]
    pub fn to_offer(&self) -> AppUpdateOffer {
        AppUpdateOffer {
            version: self.version_str.clone(),
            release_url: self.release_url.clone(),
            notes: self.notes.clone(),
            asset_name: self.asset.asset_name.clone(),
            size_bytes: self.asset.size,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DownloadedArchive {
    pub path: PathBuf,
    pub size_bytes: u64,
    pub sha256_hex: String,
}

#[must_use]
pub fn expected_asset_name(version: &str, arch: &str) -> String {
    format!("Meow-{version}-macos-{arch}.zip")
}

fn is_loopback_http(url: &Url) -> bool {
    url.scheme() == "http"
        && matches!(url.host_str(), Some("127.0.0.1" | "[::1]" | "::1"))
        && url.port().is_some()
        && url.username().is_empty()
        && url.password().is_none()
}

fn has_path_traversal(url: &Url) -> bool {
    url.path_segments()
        .is_some_and(|mut segs| segs.any(|s| s == ".." || s == "."))
}

/// Validates that a manifest, release page, or initial archive URL adheres to `policy`.
///
/// # Errors
/// Returns [`ManifestError::InvalidUrl`] when scheme, host, credentials, or repo path fail validation.
pub fn validate_update_url(raw: &str, policy: UrlPolicy) -> Result<Url, ManifestError> {
    let url = Url::parse(raw.trim()).map_err(|e| ManifestError::InvalidUrl(e.to_string()))?;
    if !url.username().is_empty() || url.password().is_some() {
        return Err(ManifestError::InvalidUrl("URL 不允许包含凭据".into()));
    }
    if has_path_traversal(&url) {
        return Err(ManifestError::InvalidUrl("URL 不允许包含路径遍历".into()));
    }
    if policy == UrlPolicy::AllowLoopbackHttpForTesting && is_loopback_http(&url) {
        return Ok(url);
    }
    if url.scheme() != "https" {
        return Err(ManifestError::InvalidUrl(format!(
            "仅允许 HTTPS 协议，收到 {}",
            url.scheme()
        )));
    }
    if url.host_str() != Some(GITHUB_HOST) {
        return Err(ManifestError::InvalidUrl(format!(
            "不允许的主机名: {:?}",
            url.host_str()
        )));
    }
    if !url.path().starts_with(GITHUB_RELEASES_PREFIX) {
        return Err(ManifestError::InvalidUrl(format!(
            "仅允许 GitHub Releases 路径，收到 {}",
            url.path()
        )));
    }
    Ok(url)
}

fn is_allowed_redirect(url: &Url, policy: UrlPolicy) -> bool {
    if !url.username().is_empty() || url.password().is_some() || has_path_traversal(url) {
        return false;
    }
    if policy == UrlPolicy::AllowLoopbackHttpForTesting && is_loopback_http(url) {
        return true;
    }
    if url.scheme() != "https" {
        return false;
    }
    let Some(host) = url.host_str() else {
        return false;
    };
    if host == GITHUB_HOST {
        return url.path().starts_with(GITHUB_RELEASES_PREFIX);
    }
    ALLOWED_REDIRECT_HOSTS.contains(&host)
}

/// Validates manifest schema, semver, target architecture asset name, URLs, and hash/signature syntax.
///
/// # Errors
/// Returns [`ManifestError`] when any manifest field violates schema or security constraints.
pub fn validate_manifest_for_arch(
    manifest: &UpdateManifest,
    arch: &str,
    policy: UrlPolicy,
) -> Result<ValidatedRelease, ManifestError> {
    if manifest.schema_version != MANIFEST_SCHEMA_VERSION {
        return Err(ManifestError::UnsupportedSchemaVersion(
            manifest.schema_version,
        ));
    }
    let parsed_version: AppVersion = manifest
        .version
        .parse()
        .map_err(|_| ManifestError::InvalidVersion(manifest.version.clone()))?;
    let canonical_version = parsed_version.to_string();
    if manifest.version != canonical_version {
        return Err(ManifestError::InvalidVersion(manifest.version.clone()));
    }
    validate_update_url(&manifest.release_url, policy)?;

    let platform_key = format!("macos-{arch}");
    let asset = manifest
        .platforms
        .get(&platform_key)
        .ok_or_else(|| ManifestError::MissingPlatform(platform_key.clone()))?;

    let expected_name = expected_asset_name(&canonical_version, arch);
    if asset.asset_name != expected_name {
        return Err(ManifestError::InvalidAssetName {
            expected: expected_name,
            actual: asset.asset_name.clone(),
        });
    }
    if asset.size == 0 || asset.size > MAX_ARCHIVE_BYTES {
        return Err(ManifestError::InvalidSize(asset.size));
    }
    if asset.sha256.len() != 64 || !asset.sha256.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(ManifestError::InvalidSha256);
    }
    if asset.signature.trim().is_empty() {
        return Err(ManifestError::MissingSignature);
    }
    validate_update_url(&asset.url, policy)?;

    let mut normalized_asset = asset.clone();
    normalized_asset.sha256 = asset.sha256.to_ascii_lowercase();

    Ok(ValidatedRelease {
        version: parsed_version,
        version_str: canonical_version,
        published_at: manifest.published_at.clone(),
        release_url: manifest.release_url.clone(),
        notes: manifest.notes.clone(),
        arch: arch.to_string(),
        asset: normalized_asset,
    })
}

/// HTTP client for fetching signed update manifests and streaming macOS ZIP archives.
#[derive(Clone, Debug)]
pub struct AppUpdateClient {
    client: reqwest::Client,
    policy: UrlPolicy,
}

impl AppUpdateClient {
    /// Builds an update client routed explicitly via `route` (never ambient system proxy).
    ///
    /// # Errors
    /// Returns [`ManifestError::Http`] if reqwest client or proxy construction fails.
    pub fn new(route: ProxyRoute, policy: UrlPolicy) -> Result<Self, ManifestError> {
        let redirect_policy = reqwest::redirect::Policy::custom(move |attempt| {
            if attempt.previous().len() >= 5 {
                return attempt.error("too many redirects");
            }
            if is_allowed_redirect(attempt.url(), policy) {
                attempt.follow()
            } else {
                attempt.error("redirect target blocked by update URL policy")
            }
        });

        let mut builder = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(15))
            .timeout(Duration::from_secs(300))
            .redirect(redirect_policy)
            .user_agent(format!("meow-desktop/{}", env!("CARGO_PKG_VERSION")));

        builder = match route {
            ProxyRoute::LoopbackMixedPort(port) => {
                builder.proxy(reqwest::Proxy::all(format!("http://127.0.0.1:{port}"))?)
            }
            ProxyRoute::Direct => builder.no_proxy(),
        };

        Ok(Self {
            client: builder.build()?,
            policy,
        })
    }

    /// Fetches and validates the release manifest for `arch` (`"arm64"` or `"x86_64"`).
    ///
    /// # Errors
    /// Returns [`ManifestError`] on URL rejection, HTTP error, oversized body, or invalid manifest.
    pub async fn fetch_manifest(
        &self,
        manifest_url: &str,
        arch: &str,
    ) -> Result<ValidatedRelease, ManifestError> {
        let url = validate_update_url(manifest_url, self.policy)?;
        let resp = self
            .client
            .get(url)
            .timeout(Duration::from_secs(30))
            .header("Accept", "application/json")
            .send()
            .await?
            .error_for_status()?;

        let mut body = Vec::new();
        let mut stream = resp.bytes_stream();
        while let Some(chunk) = stream.next().await {
            let chunk = chunk?;
            if body.len().saturating_add(chunk.len()) > MAX_MANIFEST_BYTES {
                return Err(ManifestError::ManifestTooLarge);
            }
            body.extend_from_slice(&chunk);
        }

        let manifest: UpdateManifest = serde_json::from_slice(&body)?;
        validate_manifest_for_arch(&manifest, arch, self.policy)
    }

    /// Streams the release archive to `dest` (`0600` non-symlink file), computing SHA-256 incrementally.
    ///
    /// # Errors
    /// Returns [`ManifestError`] on URL rejection, HTTP failure, disk error, or oversized stream.
    pub async fn download_archive_to_file<F>(
        &self,
        archive_url: &str,
        expected_size: u64,
        dest: &Path,
        mut on_progress: F,
    ) -> Result<DownloadedArchive, ManifestError>
    where
        F: FnMut(u64, u64),
    {
        let url = validate_update_url(archive_url, self.policy)?;
        if expected_size == 0 || expected_size > MAX_ARCHIVE_BYTES {
            return Err(ManifestError::InvalidSize(expected_size));
        }

        if let Some(parent) = dest.parent() {
            fs::create_dir_all(parent)?;
        }
        if let Ok(meta) = fs::symlink_metadata(dest) {
            if meta.file_type().is_symlink() {
                return Err(ManifestError::Io(std::io::Error::new(
                    std::io::ErrorKind::InvalidInput,
                    "refusing to overwrite symlink archive path",
                )));
            }
            fs::remove_file(dest)?;
        }

        let resp = self.client.get(url).send().await?.error_for_status()?;

        let mut open = OpenOptions::new();
        open.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt as _;
            open.mode(0o600);
        }
        let mut file = open.open(dest)?;

        let mut hasher = Sha256::new();
        let mut received: u64 = 0;
        let mut last_reported: u64 = 0;
        let mut stream = resp.bytes_stream();

        while let Some(chunk_res) = stream.next().await {
            let chunk = match chunk_res {
                Ok(c) => c,
                Err(err) => {
                    drop(file);
                    let _ = fs::remove_file(dest);
                    return Err(ManifestError::Http(err));
                }
            };
            let next_received = received.saturating_add(chunk.len() as u64);
            if next_received > expected_size {
                drop(file);
                let _ = fs::remove_file(dest);
                return Err(ManifestError::ArchiveTooLarge {
                    expected: expected_size,
                });
            }
            if let Err(err) = file.write_all(&chunk) {
                drop(file);
                let _ = fs::remove_file(dest);
                return Err(ManifestError::Io(err));
            }
            hasher.update(&chunk);
            received = next_received;
            if received.saturating_sub(last_reported) >= PROGRESS_EMIT_STEP_BYTES
                || received == expected_size
            {
                last_reported = received;
                on_progress(received, expected_size);
            }
        }

        file.sync_all()?;
        if received != last_reported {
            on_progress(received, expected_size);
        }

        Ok(DownloadedArchive {
            path: dest.to_path_buf(),
            size_bytes: received,
            sha256_hex: hex::encode(hasher.finalize()),
        })
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used)]

    use super::*;

    fn sample_manifest() -> UpdateManifest {
        let mut platforms = BTreeMap::new();
        platforms.insert(
            "macos-arm64".into(),
            PlatformAsset {
                asset_name: "Meow-0.3.0-macos-arm64.zip".into(),
                url: "https://github.com/xxxxzb/meow-desktop/releases/download/v0.3.0/Meow-0.3.0-macos-arm64.zip".into(),
                size: 1024,
                sha256: "a".repeat(64),
                signature: "AAAA".into(),
            },
        );
        UpdateManifest {
            schema_version: 1,
            version: "0.3.0".into(),
            published_at: "2026-12-01T00:00:00Z".into(),
            release_url: "https://github.com/xxxxzb/meow-desktop/releases/tag/v0.3.0".into(),
            notes: Some("notes".into()),
            platforms,
        }
    }

    #[test]
    fn url_policy_enforces_github_https_in_production_and_allows_loopback_in_tests() {
        assert!(
            validate_update_url(
                "https://github.com/xxxxzb/meow-desktop/releases/latest/download/meow-desktop-update-manifest.json",
                UrlPolicy::ProductionGithubOnly
            )
            .is_ok()
        );
        assert!(
            validate_update_url(
                "http://127.0.0.1:8080/manifest.json",
                UrlPolicy::ProductionGithubOnly
            )
            .is_err()
        );
        assert!(
            validate_update_url(
                "https://evil.example.com/xxxxzb/meow-desktop/releases/download/v0.3.0/a.zip",
                UrlPolicy::ProductionGithubOnly
            )
            .is_err()
        );
        assert!(
            validate_update_url(
                "https://github.com/other/repo/releases/download/v0.3.0/a.zip",
                UrlPolicy::ProductionGithubOnly
            )
            .is_err()
        );
        assert!(
            validate_update_url(
                "http://127.0.0.1:8080/manifest.json",
                UrlPolicy::AllowLoopbackHttpForTesting
            )
            .is_ok()
        );
    }

    #[test]
    fn manifest_validation_rejects_wrong_asset_name_and_bad_schema() {
        let m = sample_manifest();
        let ok = validate_manifest_for_arch(&m, "arm64", UrlPolicy::ProductionGithubOnly)
            .expect("valid manifest");
        assert_eq!(ok.version_str, "0.3.0");

        let mut bad_name = m.clone();
        bad_name
            .platforms
            .get_mut("macos-arm64")
            .unwrap()
            .asset_name = "Meow-0.3.0-macos-x86_64.zip".into();
        assert!(matches!(
            validate_manifest_for_arch(&bad_name, "arm64", UrlPolicy::ProductionGithubOnly),
            Err(ManifestError::InvalidAssetName { .. })
        ));

        let mut bad_schema = m;
        bad_schema.schema_version = 2;
        assert!(matches!(
            validate_manifest_for_arch(&bad_schema, "arm64", UrlPolicy::ProductionGithubOnly),
            Err(ManifestError::UnsupportedSchemaVersion(2))
        ));
    }
}
