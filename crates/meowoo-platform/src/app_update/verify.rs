//! Offline Ed25519 signature verification, SHA-256 archive checking, safe `ditto` unpacking,
//! `Info.plist` metadata validation, and `codesign --verify` policy hook.

use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{self, Read as _};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use ed25519_dalek::{Signature, Signer as _, SigningKey, VerifyingKey};
use meowoo_model::AppVersion;
use sha2::{Digest as _, Sha256};
use thiserror::Error;

use super::manifest::expected_asset_name;
use super::{EXPECTED_BUNDLE_EXECUTABLE, EXPECTED_BUNDLE_IDENTIFIER};

static UNPACK_COUNTER: AtomicU64 = AtomicU64::new(1);

const ED25519_SPKI_PREFIX: [u8; 12] = [
    0x30, 0x2a, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x70, 0x03, 0x21, 0x00,
];
const PEM_PUBLIC_KEY_BEGIN: &str = "-----BEGIN PUBLIC KEY-----";
const PEM_PUBLIC_KEY_END: &str = "-----END PUBLIC KEY-----";

#[derive(Debug, Error)]
pub enum VerifyError {
    #[error("文件读写失败: {0}")]
    Io(#[from] io::Error),
    #[error("目标版本号无效: {0}")]
    InvalidVersion(String),
    #[error("拒绝降级或重放安装包（当前 v{current}，目标 v{target}）")]
    NotNewerVersion { current: String, target: String },
    #[error("安装包名称不合法: 预期 {expected}，实际 {actual}")]
    AssetNameMismatch { expected: String, actual: String },
    #[error("安装包大小校验失败: 预期 {expected} 字节，实际 {actual} 字节")]
    SizeMismatch { expected: u64, actual: u64 },
    #[error("安装包 SHA-256 校验失败")]
    Sha256Mismatch,
    #[error("内置签名公钥格式无效")]
    InvalidPublicKey,
    #[error("签名格式无效")]
    InvalidSignatureEncoding,
    #[error("Ed25519 离线签名校验失败")]
    SignatureVerificationFailed,
    #[error("解压安装包失败: {0}")]
    UnpackFailed(String),
    #[error("解压产物结构无效: {0}")]
    InvalidBundleStructure(String),
    #[error("解析 Info.plist 失败: {0}")]
    InvalidInfoPlist(String),
    #[error("代码签名校验失败: {0}")]
    CodeSignFailed(String),
}

/// Parameters required to verify a downloaded macOS update archive offline.
#[derive(Clone, Copy, Debug)]
pub struct ArchiveExpectation<'a> {
    pub current_version: &'a AppVersion,
    pub expected_version: &'a str,
    pub expected_arch: &'a str,
    pub expected_asset_name: &'a str,
    pub expected_size: u64,
    pub expected_sha256: &'a str,
    pub signature_b64: &'a str,
    pub public_key_b64: &'a str,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VerifiedArchiveDigest {
    pub version: AppVersion,
    pub size_bytes: u64,
    pub sha256_hex: String,
}

/// Optional macOS `codesign --verify` verification policy for unpacked `.app` bundles.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BundleCodeSignPolicy {
    /// Skips `codesign` verification (for unsigned synthetic test bundles).
    Skip,
    /// Runs `/usr/bin/codesign --verify --deep --strict <bundle>`.
    StrictBundle,
    /// Runs `/usr/bin/codesign --verify --deep --strict -R <req> <bundle>`.
    Requirement(String),
}

/// Constructs the domain-separated canonical signing statement bound to version, arch, asset, size, and SHA-256.
#[must_use]
pub fn canonical_signing_payload(
    version: &str,
    arch: &str,
    asset_name: &str,
    size: u64,
    sha256_hex: &str,
) -> String {
    let sha = sha256_hex.to_ascii_lowercase();
    format!(
        "meowoo-app-update-v1\nversion={version}\narch={arch}\nasset={asset_name}\nsize={size}\nsha256={sha}"
    )
}

/// Decodes an Ed25519 public verifying key from 32-byte raw base64, 44-byte Ed25519 SPKI DER
/// base64 (ignoring ASCII whitespace), or standard `-----BEGIN PUBLIC KEY-----` PEM.
///
/// # Errors
/// Returns [`VerifyError::InvalidPublicKey`] if decoding fails or the key is not a valid Ed25519 key.
pub fn parse_verifying_key_base64(input: &str) -> Result<VerifyingKey, VerifyError> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err(VerifyError::InvalidPublicKey);
    }

    let key_bytes: [u8; 32] = if trimmed.contains("-----BEGIN") {
        let lines: Vec<&str> = trimmed
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .collect();
        if lines.len() < 3
            || lines.first() != Some(&PEM_PUBLIC_KEY_BEGIN)
            || lines.last() != Some(&PEM_PUBLIC_KEY_END)
        {
            return Err(VerifyError::InvalidPublicKey);
        }
        let body: String = lines[1..lines.len() - 1]
            .iter()
            .flat_map(|line| line.chars())
            .filter(|c| !c.is_ascii_whitespace())
            .collect();
        let der = BASE64
            .decode(body)
            .map_err(|_| VerifyError::InvalidPublicKey)?;
        if der.len() != 44 || !der.starts_with(&ED25519_SPKI_PREFIX) {
            return Err(VerifyError::InvalidPublicKey);
        }
        der[12..44]
            .try_into()
            .map_err(|_| VerifyError::InvalidPublicKey)?
    } else {
        let compact: String = trimmed
            .chars()
            .filter(|c| !c.is_ascii_whitespace())
            .collect();
        let decoded = BASE64
            .decode(compact)
            .map_err(|_| VerifyError::InvalidPublicKey)?;
        if decoded.len() == 32 {
            decoded
                .try_into()
                .map_err(|_| VerifyError::InvalidPublicKey)?
        } else if decoded.len() == 44 && decoded.starts_with(&ED25519_SPKI_PREFIX) {
            decoded[12..44]
                .try_into()
                .map_err(|_| VerifyError::InvalidPublicKey)?
        } else {
            return Err(VerifyError::InvalidPublicKey);
        }
    };

    VerifyingKey::from_bytes(&key_bytes).map_err(|_| VerifyError::InvalidPublicKey)
}

/// Signs the canonical statement with a 32-byte Ed25519 secret seed and returns standard base64.
#[must_use]
pub fn sign_canonical_payload(
    signing_key_bytes: &[u8; 32],
    version: &str,
    arch: &str,
    asset_name: &str,
    size: u64,
    sha256_hex: &str,
) -> String {
    let signing_key = SigningKey::from_bytes(signing_key_bytes);
    let payload = canonical_signing_payload(version, arch, asset_name, size, sha256_hex);
    let signature = signing_key.sign(payload.as_bytes());
    BASE64.encode(signature.to_bytes())
}

fn verify_computed_digest(
    actual_size: u64,
    actual_sha256: String,
    expectation: &ArchiveExpectation<'_>,
) -> Result<VerifiedArchiveDigest, VerifyError> {
    let target_version: AppVersion = expectation
        .expected_version
        .parse()
        .map_err(|_| VerifyError::InvalidVersion(expectation.expected_version.to_string()))?;
    if target_version <= *expectation.current_version {
        return Err(VerifyError::NotNewerVersion {
            current: expectation.current_version.to_string(),
            target: target_version.to_string(),
        });
    }

    let required_asset =
        expected_asset_name(expectation.expected_version, expectation.expected_arch);
    if expectation.expected_asset_name != required_asset {
        return Err(VerifyError::AssetNameMismatch {
            expected: required_asset,
            actual: expectation.expected_asset_name.to_string(),
        });
    }

    if actual_size != expectation.expected_size {
        return Err(VerifyError::SizeMismatch {
            expected: expectation.expected_size,
            actual: actual_size,
        });
    }

    let expected_sha = expectation.expected_sha256.to_ascii_lowercase();
    if actual_sha256 != expected_sha {
        return Err(VerifyError::Sha256Mismatch);
    }

    let verifying_key = parse_verifying_key_base64(expectation.public_key_b64)?;
    let sig_raw = BASE64
        .decode(expectation.signature_b64.trim())
        .map_err(|_| VerifyError::InvalidSignatureEncoding)?;
    let sig_bytes: [u8; 64] = sig_raw
        .try_into()
        .map_err(|_| VerifyError::InvalidSignatureEncoding)?;
    let signature = Signature::from_bytes(&sig_bytes);

    let payload = canonical_signing_payload(
        expectation.expected_version,
        expectation.expected_arch,
        expectation.expected_asset_name,
        actual_size,
        &actual_sha256,
    );
    verifying_key
        .verify_strict(payload.as_bytes(), &signature)
        .map_err(|_| VerifyError::SignatureVerificationFailed)?;

    Ok(VerifiedArchiveDigest {
        version: target_version,
        size_bytes: actual_size,
        sha256_hex: actual_sha256,
    })
}

/// Verifies archive bytes against size, SHA-256, downgrade protection, and strict Ed25519 signature.
///
/// # Errors
/// Returns [`VerifyError`] if any version, digest, or cryptographic check fails.
pub fn verify_archive_bytes(
    archive_bytes: &[u8],
    expectation: &ArchiveExpectation<'_>,
) -> Result<VerifiedArchiveDigest, VerifyError> {
    let actual_size = archive_bytes.len() as u64;
    let actual_sha256 = hex::encode(Sha256::digest(archive_bytes));
    verify_computed_digest(actual_size, actual_sha256, expectation)
}

/// Streams an archive file from disk and verifies size, SHA-256, downgrade check, and strict Ed25519 signature.
///
/// # Errors
/// Returns [`VerifyError`] if reading fails or any integrity/signature check fails.
pub fn verify_archive_file(
    archive_path: &Path,
    expectation: &ArchiveExpectation<'_>,
) -> Result<VerifiedArchiveDigest, VerifyError> {
    let meta = fs::symlink_metadata(archive_path)?;
    if meta.file_type().is_symlink() || !meta.is_file() {
        return Err(VerifyError::InvalidBundleStructure(
            "安装包路径不是普通文件".into(),
        ));
    }

    let mut file = File::open(archive_path)?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    let mut actual_size: u64 = 0;
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
        actual_size = actual_size.saturating_add(n as u64);
    }
    let actual_sha256 = hex::encode(hasher.finalize());
    verify_computed_digest(actual_size, actual_sha256, expectation)
}

/// Builds the exact `/usr/bin/codesign` CLI arguments for `policy`.
#[must_use]
pub fn build_codesign_verify_args(
    app_bundle: &Path,
    policy: &BundleCodeSignPolicy,
) -> Option<Vec<OsString>> {
    match policy {
        BundleCodeSignPolicy::Skip => None,
        BundleCodeSignPolicy::StrictBundle => Some(vec![
            OsString::from("--verify"),
            OsString::from("--deep"),
            OsString::from("--strict"),
            app_bundle.as_os_str().to_os_string(),
        ]),
        BundleCodeSignPolicy::Requirement(req) => {
            let trimmed = req.trim();
            let inline_req = if trimmed.starts_with('=') {
                trimmed.to_string()
            } else {
                format!("={trimmed}")
            };
            Some(vec![
                OsString::from("--verify"),
                OsString::from("--deep"),
                OsString::from("--strict"),
                OsString::from("-R"),
                OsString::from(inline_req),
                app_bundle.as_os_str().to_os_string(),
            ])
        }
    }
}

/// Executes `/usr/bin/codesign` when required by `policy`.
///
/// # Errors
/// Returns [`VerifyError::CodeSignFailed`] if `codesign` rejects the bundle or fails to run.
pub fn verify_bundle_codesign(
    app_bundle: &Path,
    policy: &BundleCodeSignPolicy,
) -> Result<(), VerifyError> {
    let Some(args) = build_codesign_verify_args(app_bundle, policy) else {
        return Ok(());
    };
    let output = Command::new("/usr/bin/codesign").args(&args).output()?;
    if output.status.success() {
        Ok(())
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        Err(VerifyError::CodeSignFailed(if stderr.is_empty() {
            format!("codesign exited with {}", output.status)
        } else {
            stderr
        }))
    }
}

/// Unpacks a verified macOS ZIP archive via `/usr/bin/ditto -x -k` into a private `0700` directory,
/// validates `Meowoo.app` structure, `Info.plist` metadata, executable file, and optional `codesign`.
///
/// # Errors
/// Returns [`VerifyError`] if extraction, structure/symlink validation, plist validation, or codesign fails.
pub fn unpack_and_verify_app_bundle(
    zip_path: &Path,
    unpack_parent: &Path,
    expected_version: &str,
    codesign_policy: &BundleCodeSignPolicy,
) -> Result<PathBuf, VerifyError> {
    fs::create_dir_all(unpack_parent)?;
    let nonce = UNPACK_COUNTER.fetch_add(1, Ordering::Relaxed);
    let extract_dir = unpack_parent.join(format!("unpacked-{}-{nonce}", std::process::id()));

    let mut dir_builder = fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt as _;
        dir_builder.mode(0o700);
    }
    dir_builder.create(&extract_dir)?;

    let ditto_output = Command::new("/usr/bin/ditto")
        .args(["-x", "-k"])
        .arg(zip_path)
        .arg(&extract_dir)
        .output();

    let ditto_output = match ditto_output {
        Ok(out) => out,
        Err(err) => {
            let _ = fs::remove_dir_all(&extract_dir);
            return Err(VerifyError::UnpackFailed(err.to_string()));
        }
    };
    if !ditto_output.status.success() {
        let stderr = String::from_utf8_lossy(&ditto_output.stderr)
            .trim()
            .to_string();
        let _ = fs::remove_dir_all(&extract_dir);
        return Err(VerifyError::UnpackFailed(if stderr.is_empty() {
            format!("ditto exited with {}", ditto_output.status)
        } else {
            stderr
        }));
    }

    let app_path = extract_dir.join("Meowoo.app");
    if let Err(err) = validate_unpacked_bundle(&app_path, expected_version, codesign_policy) {
        let _ = fs::remove_dir_all(&extract_dir);
        return Err(err);
    }
    Ok(app_path)
}

fn validate_unpacked_bundle(
    app_path: &Path,
    expected_version: &str,
    codesign_policy: &BundleCodeSignPolicy,
) -> Result<(), VerifyError> {
    let app_meta = fs::symlink_metadata(app_path).map_err(|_| {
        VerifyError::InvalidBundleStructure("压缩包中缺少 Meowoo.app 根目录".into())
    })?;
    if app_meta.file_type().is_symlink() || !app_meta.is_dir() {
        return Err(VerifyError::InvalidBundleStructure(
            "Meowoo.app 必须是普通目录且不能为符号链接".into(),
        ));
    }

    let contents = app_path.join("Contents");
    let contents_meta = fs::symlink_metadata(&contents)
        .map_err(|_| VerifyError::InvalidBundleStructure("Meowoo.app 缺少 Contents 目录".into()))?;
    if contents_meta.file_type().is_symlink() || !contents_meta.is_dir() {
        return Err(VerifyError::InvalidBundleStructure(
            "Contents 必须是普通目录".into(),
        ));
    }

    let plist_path = contents.join("Info.plist");
    let plist_meta = fs::symlink_metadata(&plist_path).map_err(|_| {
        VerifyError::InvalidBundleStructure("Meowoo.app 缺少 Contents/Info.plist".into())
    })?;
    if plist_meta.file_type().is_symlink() || !plist_meta.is_file() {
        return Err(VerifyError::InvalidBundleStructure(
            "Info.plist 必须是普通文件".into(),
        ));
    }

    let plist_json = read_plist_as_json(&plist_path)?;
    let bundle_id = plist_json
        .get("CFBundleIdentifier")
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default();
    if bundle_id != EXPECTED_BUNDLE_IDENTIFIER {
        return Err(VerifyError::InvalidInfoPlist(format!(
            "CFBundleIdentifier 不匹配: 预期 {EXPECTED_BUNDLE_IDENTIFIER}，实际 {bundle_id}"
        )));
    }

    let short_ver = plist_json
        .get("CFBundleShortVersionString")
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default();
    if short_ver != expected_version {
        return Err(VerifyError::InvalidInfoPlist(format!(
            "CFBundleShortVersionString 不匹配: 预期 {expected_version}，实际 {short_ver}"
        )));
    }

    let bundle_exe = plist_json
        .get("CFBundleExecutable")
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default();
    if bundle_exe != EXPECTED_BUNDLE_EXECUTABLE {
        return Err(VerifyError::InvalidInfoPlist(format!(
            "CFBundleExecutable 不匹配: 预期 {EXPECTED_BUNDLE_EXECUTABLE}，实际 {bundle_exe}"
        )));
    }

    let macos_dir = contents.join("MacOS");
    let macos_meta = fs::symlink_metadata(&macos_dir).map_err(|_| {
        VerifyError::InvalidBundleStructure("Meowoo.app 缺少 Contents/MacOS 目录".into())
    })?;
    if macos_meta.file_type().is_symlink() || !macos_meta.is_dir() {
        return Err(VerifyError::InvalidBundleStructure(
            "Contents/MacOS 必须是普通目录".into(),
        ));
    }

    let exe_path = macos_dir.join(bundle_exe);
    let exe_meta = fs::symlink_metadata(&exe_path).map_err(|_| {
        VerifyError::InvalidBundleStructure(format!("缺少主可执行文件 {bundle_exe}"))
    })?;
    if exe_meta.file_type().is_symlink() || !exe_meta.is_file() {
        return Err(VerifyError::InvalidBundleStructure(
            "主可执行文件必须为普通文件".into(),
        ));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        if exe_meta.permissions().mode() & 0o111 == 0 {
            return Err(VerifyError::InvalidBundleStructure(
                "主可执行文件缺少执行权限".into(),
            ));
        }
    }

    verify_bundle_codesign(app_path, codesign_policy)?;
    Ok(())
}

pub(crate) fn read_plist_as_json(plist_path: &Path) -> Result<serde_json::Value, VerifyError> {
    let output = Command::new("/usr/bin/plutil")
        .args(["-convert", "json", "-o", "-"])
        .arg(plist_path)
        .output()?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(VerifyError::InvalidInfoPlist(stderr));
    }
    serde_json::from_slice(&output.stdout).map_err(|e| VerifyError::InvalidInfoPlist(e.to_string()))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used)]

    use super::*;

    fn test_keypair() -> ([u8; 32], String) {
        let seed = [7u8; 32];
        let sk = SigningKey::from_bytes(&seed);
        let pk_b64 = BASE64.encode(sk.verifying_key().to_bytes());
        (seed, pk_b64)
    }

    #[test]
    fn ed25519_verification_accepts_valid_and_rejects_tamper_wrong_key_and_downgrade() {
        let (seed, pk_b64) = test_keypair();
        let data = b"fake-zip-archive-payload";
        let sha = hex::encode(Sha256::digest(data));
        let sig = sign_canonical_payload(
            &seed,
            "0.3.0",
            "arm64",
            "Meowoo-0.3.0-macos-arm64.zip",
            data.len() as u64,
            &sha,
        );

        let cur = AppVersion::new(0, 2, 0);
        let ok = verify_archive_bytes(
            data,
            &ArchiveExpectation {
                current_version: &cur,
                expected_version: "0.3.0",
                expected_arch: "arm64",
                expected_asset_name: "Meowoo-0.3.0-macos-arm64.zip",
                expected_size: data.len() as u64,
                expected_sha256: &sha,
                signature_b64: &sig,
                public_key_b64: &pk_b64,
            },
        )
        .expect("valid archive should pass");
        assert_eq!(ok.version, AppVersion::new(0, 3, 0));

        // Tampered bytes rejected
        let mut tampered = data.to_vec();
        tampered[0] ^= 0xff;
        assert!(matches!(
            verify_archive_bytes(
                &tampered,
                &ArchiveExpectation {
                    current_version: &cur,
                    expected_version: "0.3.0",
                    expected_arch: "arm64",
                    expected_asset_name: "Meowoo-0.3.0-macos-arm64.zip",
                    expected_size: data.len() as u64,
                    expected_sha256: &sha,
                    signature_b64: &sig,
                    public_key_b64: &pk_b64,
                },
            ),
            Err(VerifyError::Sha256Mismatch)
        ));

        // Wrong public key rejected
        let other_pk = BASE64.encode(
            SigningKey::from_bytes(&[9u8; 32])
                .verifying_key()
                .to_bytes(),
        );
        assert!(matches!(
            verify_archive_bytes(
                data,
                &ArchiveExpectation {
                    current_version: &cur,
                    expected_version: "0.3.0",
                    expected_arch: "arm64",
                    expected_asset_name: "Meowoo-0.3.0-macos-arm64.zip",
                    expected_size: data.len() as u64,
                    expected_sha256: &sha,
                    signature_b64: &sig,
                    public_key_b64: &other_pk,
                },
            ),
            Err(VerifyError::SignatureVerificationFailed)
        ));

        // Downgrade / same-version replay rejected
        let newer_cur = AppVersion::new(0, 3, 0);
        assert!(matches!(
            verify_archive_bytes(
                data,
                &ArchiveExpectation {
                    current_version: &newer_cur,
                    expected_version: "0.3.0",
                    expected_arch: "arm64",
                    expected_asset_name: "Meowoo-0.3.0-macos-arm64.zip",
                    expected_size: data.len() as u64,
                    expected_sha256: &sha,
                    signature_b64: &sig,
                    public_key_b64: &pk_b64,
                },
            ),
            Err(VerifyError::NotNewerVersion { .. })
        ));
    }

    #[test]
    fn public_key_parser_accepts_raw_spki_and_pem_and_rejects_malformed() {
        let (seed, raw_b64) = test_keypair();
        let expected_vk = SigningKey::from_bytes(&seed).verifying_key();

        let mut spki_der = Vec::with_capacity(44);
        spki_der.extend_from_slice(&ED25519_SPKI_PREFIX);
        spki_der.extend_from_slice(expected_vk.as_bytes());
        let spki_b64 = BASE64.encode(&spki_der);
        let spki_wrapped = format!("  {}\n  {}\n", &spki_b64[..20], &spki_b64[20..]);
        let pem = format!(
            "-----BEGIN PUBLIC KEY-----\n{}\n{}\n-----END PUBLIC KEY-----\n",
            &spki_b64[..32],
            &spki_b64[32..]
        );

        assert_eq!(parse_verifying_key_base64(&raw_b64).unwrap(), expected_vk);
        assert_eq!(
            parse_verifying_key_base64(&format!(" {raw_b64}\n ")).unwrap(),
            expected_vk
        );
        assert_eq!(parse_verifying_key_base64(&spki_b64).unwrap(), expected_vk);
        assert_eq!(
            parse_verifying_key_base64(&spki_wrapped).unwrap(),
            expected_vk
        );
        assert_eq!(parse_verifying_key_base64(&pem).unwrap(), expected_vk);

        assert!(matches!(
            parse_verifying_key_base64(""),
            Err(VerifyError::InvalidPublicKey)
        ));
        assert!(matches!(
            parse_verifying_key_base64("not-a-valid-key!!!"),
            Err(VerifyError::InvalidPublicKey)
        ));
        // Wrong PEM header rejected.
        let bad_pem =
            format!("-----BEGIN PRIVATE KEY-----\n{spki_b64}\n-----END PRIVATE KEY-----\n");
        assert!(matches!(
            parse_verifying_key_base64(&bad_pem),
            Err(VerifyError::InvalidPublicKey)
        ));
        // Wrong SPKI OID prefix rejected.
        let mut bad_spki = spki_der;
        bad_spki[8] ^= 0xff;
        assert!(matches!(
            parse_verifying_key_base64(&BASE64.encode(&bad_spki)),
            Err(VerifyError::InvalidPublicKey)
        ));
    }

    #[test]
    fn codesign_verify_args_cover_skip_strict_and_requirement() {
        let bundle = Path::new("/Applications/Meowoo.app");
        assert!(build_codesign_verify_args(bundle, &BundleCodeSignPolicy::Skip).is_none());
        assert_eq!(
            build_codesign_verify_args(bundle, &BundleCodeSignPolicy::StrictBundle),
            Some(vec![
                OsString::from("--verify"),
                OsString::from("--deep"),
                OsString::from("--strict"),
                OsString::from("/Applications/Meowoo.app"),
            ])
        );
        let req = "anchor apple generic and identifier \"app.meowoo\"";
        let expected_inline = format!("={req}");
        assert_eq!(
            build_codesign_verify_args(bundle, &BundleCodeSignPolicy::Requirement(req.into())),
            Some(vec![
                OsString::from("--verify"),
                OsString::from("--deep"),
                OsString::from("--strict"),
                OsString::from("-R"),
                OsString::from(&expected_inline),
                OsString::from("/Applications/Meowoo.app"),
            ])
        );
        // Existing leading `=` is preserved without doubling `==`.
        assert_eq!(
            build_codesign_verify_args(
                bundle,
                &BundleCodeSignPolicy::Requirement(format!("  {expected_inline}  "))
            ),
            Some(vec![
                OsString::from("--verify"),
                OsString::from("--deep"),
                OsString::from("--strict"),
                OsString::from("-R"),
                OsString::from(&expected_inline),
                OsString::from("/Applications/Meowoo.app"),
            ])
        );
    }
}
