//! Cross-process E2E verification for the pure-Rust macOS application self-update pipeline:
//! 1. Full normal upgrade via loopback HTTP manifest/zip -> Ed25519+SHA256+Info.plist -> real `meow-desktop --apply-app-update` helper -> ready handshake -> cleanup.
//! 2. Negative security rejections (tampered zip, wrong public key, valid signed older replay/downgrade).
//! 3. Non-replaceable environment degradation (AppTranslocation, read-only dir, bare dev binary).
//! 4. Destructive rollback (early crashing new `.app` and hanging/non-ready new `.app` both restore old `.app`, write rollback notice, and relaunch old `.app`).
//! 5. Launch Services args, `codesign --verify -R` args, and Python manifest generator <-> Rust verifier compatibility.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::time::{Duration, Instant};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use ed25519_dalek::SigningKey;
use meow_desktop_model::{AppVersion, ManualUpdateReason};
use meow_platform::app_update::{
    AppUpdateClient, ArchiveExpectation, BundleCodeSignPolicy, ENV_UPDATE_READY_FILE,
    ENV_UPDATE_READY_TOKEN, ENV_UPDATE_ROLLED_BACK, InstallEnvEvaluation, LaunchModeArg,
    PlatformAsset, ProxyRoute, ROLLBACK_NOTICE_FILENAME, UpdateManifest, UrlPolicy, VerifyError,
    build_codesign_verify_args, build_launch_services_args, consume_rollback_notice,
    evaluate_install_capability, prepare_same_volume_handoff, sign_canonical_payload,
    unpack_and_verify_app_bundle, validate_manifest_for_arch, verify_archive_file,
};
use sha2::{Digest as _, Sha256};
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::TcpListener;

const MEOW_DESKTOP_BIN: &str = env!("CARGO_BIN_EXE_meow-desktop");

enum FakeBundleBehavior {
    /// Writes `$MEOW_UPDATE_READY_TOKEN` to `$MEOW_UPDATE_READY_FILE` (and optional version marker).
    Healthy { marker_file: PathBuf },
    /// Crashes immediately with exit code 1 without writing ready file.
    CrashImmediately,
    /// Hangs without writing ready file until killed by helper timeout.
    HangWithoutReady,
}

fn build_fake_app_bundle(
    parent_dir: &Path,
    version: &str,
    behavior: &FakeBundleBehavior,
) -> PathBuf {
    let app_dir = parent_dir.join("Meow.app");
    let macos_dir = app_dir.join("Contents/MacOS");
    fs::create_dir_all(&macos_dir).expect("create fake bundle dirs");

    let plist = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleExecutable</key>
  <string>meow-desktop</string>
  <key>CFBundleIdentifier</key>
  <string>app.meow.desktop</string>
  <key>CFBundleName</key>
  <string>Meow</string>
  <key>CFBundlePackageType</key>
  <string>APPL</string>
  <key>CFBundleShortVersionString</key>
  <string>{version}</string>
</dict>
</plist>
"#
    );
    fs::write(app_dir.join("Contents/Info.plist"), plist).expect("write Info.plist");

    let script = match behavior {
        FakeBundleBehavior::Healthy { marker_file } => {
            let marker = marker_file.to_string_lossy();
            format!(
                "#!/bin/sh\nset -eu\nif [ -n \"${{MEOW_UPDATE_READY_FILE:-}}\" ]; then\n  printf '%s' \"${{MEOW_UPDATE_READY_TOKEN:-ready}}\" > \"${{MEOW_UPDATE_READY_FILE}}\"\nfi\nprintf '%s|%s\\n' \"{version}\" \"${{MEOW_UPDATE_ROLLED_BACK:-}}\" >> \"{marker}\"\n"
            )
        }
        FakeBundleBehavior::CrashImmediately => "#!/bin/sh\nexit 42\n".to_string(),
        FakeBundleBehavior::HangWithoutReady => "#!/bin/sh\nsleep 30\n".to_string(),
    };

    let exe_path = macos_dir.join("meow-desktop");
    fs::write(&exe_path, script).expect("write fake executable");
    fs::set_permissions(&exe_path, fs::Permissions::from_mode(0o755)).expect("chmod +x");
    app_dir
}

fn zip_app_bundle_with_ditto(app_bundle: &Path, zip_path: &Path) -> Vec<u8> {
    let status = Command::new("/usr/bin/ditto")
        .args(["-c", "-k", "--sequesterRsrc", "--keepParent"])
        .arg(app_bundle)
        .arg(zip_path)
        .status()
        .expect("run ditto -c -k");
    assert!(status.success(), "ditto zip failed: {status}");
    fs::read(zip_path).expect("read created zip")
}

fn read_bundle_short_version(app_bundle: &Path) -> String {
    let out = Command::new("/usr/bin/plutil")
        .args(["-convert", "json", "-o", "-"])
        .arg(app_bundle.join("Contents/Info.plist"))
        .output()
        .expect("run plutil");
    assert!(out.status.success(), "plutil failed");
    let json: serde_json::Value = serde_json::from_slice(&out.stdout).expect("parse plist json");
    json["CFBundleShortVersionString"]
        .as_str()
        .expect("CFBundleShortVersionString")
        .to_string()
}

fn spawn_loopback_file_server(
    listener: TcpListener,
    routes: BTreeMap<String, Vec<u8>>,
) -> tokio::task::JoinHandle<()> {
    let routes = Arc::new(routes);
    tokio::spawn(async move {
        loop {
            let Ok((mut stream, _)) = listener.accept().await else {
                break;
            };
            let routes = Arc::clone(&routes);
            tokio::spawn(async move {
                let mut req_buf = [0u8; 4096];
                let Ok(n) = stream.read(&mut req_buf).await else {
                    return;
                };
                if n == 0 {
                    return;
                }
                let req = String::from_utf8_lossy(&req_buf[..n]);
                let path = req
                    .lines()
                    .next()
                    .and_then(|line| line.split_whitespace().nth(1))
                    .unwrap_or("/");
                if let Some(body) = routes.get(path) {
                    let content_type = if path.ends_with(".json") {
                        "application/json"
                    } else {
                        "application/zip"
                    };
                    let header = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        body.len()
                    );
                    let _ = stream.write_all(header.as_bytes()).await;
                    let _ = stream.write_all(body).await;
                } else {
                    let _ = stream
                        .write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
                        .await;
                }
                let _ = stream.shutdown().await;
            });
        }
    })
}

fn build_signed_manifest_json(
    port: u16,
    version: &str,
    arch: &str,
    zip_bytes: &[u8],
    signing_seed: &[u8; 32],
) -> Vec<u8> {
    let asset_name = format!("Meow-{version}-macos-{arch}.zip");
    let sha = hex::encode(Sha256::digest(zip_bytes));
    let signature = sign_canonical_payload(
        signing_seed,
        version,
        arch,
        &asset_name,
        zip_bytes.len() as u64,
        &sha,
    );
    let mut platforms = BTreeMap::new();
    platforms.insert(
        format!("macos-{arch}"),
        PlatformAsset {
            asset_name: asset_name.clone(),
            url: format!("http://127.0.0.1:{port}/{asset_name}"),
            size: zip_bytes.len() as u64,
            sha256: sha,
            signature,
        },
    );
    let manifest = UpdateManifest {
        schema_version: 1,
        version: version.into(),
        published_at: "2026-12-03T00:00:00Z".into(),
        release_url: format!("http://127.0.0.1:{port}/releases/tag/v{version}"),
        notes: Some("E2E test release".into()),
        platforms,
    };
    serde_json::to_vec(&manifest).expect("serialize manifest")
}

fn wait_until(timeout: Duration, mut pred: impl FnMut() -> bool) -> bool {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        if pred() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    pred()
}

fn list_hidden_update_siblings(parent: &Path) -> Vec<String> {
    fs::read_dir(parent)
        .expect("read apps dir")
        .flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|name| name.contains(".stage-") || name.contains(".old-"))
        .collect()
}

#[tokio::test]
async fn e2e_normal_upgrade_fetches_verifies_swaps_handshakes_and_cleans_up() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let apps_dir = tmp.path().join("Applications");
    let build_v2_dir = tmp.path().join("build-v2");
    let updates_dir = tmp.path().join("updates");
    fs::create_dir_all(&apps_dir).unwrap();
    fs::create_dir_all(&build_v2_dir).unwrap();
    fs::create_dir_all(&updates_dir).unwrap();

    let marker_file = tmp.path().join("launch-marker.txt");
    let target_app = build_fake_app_bundle(
        &apps_dir,
        "0.2.0",
        &FakeBundleBehavior::Healthy {
            marker_file: marker_file.clone(),
        },
    );
    let v2_app = build_fake_app_bundle(
        &build_v2_dir,
        "0.3.0",
        &FakeBundleBehavior::Healthy {
            marker_file: marker_file.clone(),
        },
    );
    let zip_path = tmp.path().join("Meow-0.3.0-macos-arm64.zip");
    let zip_bytes = zip_app_bundle_with_ditto(&v2_app, &zip_path);

    let seed = [42u8; 32];
    let pk_b64 = BASE64.encode(SigningKey::from_bytes(&seed).verifying_key().to_bytes());

    let listener = TcpListener::bind(("127.0.0.1", 0))
        .await
        .expect("bind loopback server");
    let port = listener.local_addr().expect("local addr").port();
    let manifest_bytes = build_signed_manifest_json(port, "0.3.0", "arm64", &zip_bytes, &seed);
    let mut routes = BTreeMap::new();
    routes.insert("/manifest.json".into(), manifest_bytes);
    routes.insert("/Meow-0.3.0-macos-arm64.zip".into(), zip_bytes.clone());
    let server = spawn_loopback_file_server(listener, routes);

    let client = AppUpdateClient::new(ProxyRoute::Direct, UrlPolicy::AllowLoopbackHttpForTesting)
        .expect("client");
    let rel = client
        .fetch_manifest(&format!("http://127.0.0.1:{port}/manifest.json"), "arm64")
        .await
        .expect("fetch manifest");
    assert_eq!(rel.version_str, "0.3.0");

    let downloaded_zip = updates_dir.join("downloaded.zip");
    let mut progress_seen = false;
    let dl = client
        .download_archive_to_file(&rel.asset.url, rel.asset.size, &downloaded_zip, |r, t| {
            assert!(r <= t);
            progress_seen = true;
        })
        .await
        .expect("download archive");
    assert!(progress_seen);
    assert_eq!(dl.size_bytes, rel.asset.size);

    let current = AppVersion::new(0, 2, 0);
    verify_archive_file(
        &downloaded_zip,
        &ArchiveExpectation {
            current_version: &current,
            expected_version: &rel.version_str,
            expected_arch: "arm64",
            expected_asset_name: &rel.asset.asset_name,
            expected_size: rel.asset.size,
            expected_sha256: &rel.asset.sha256,
            signature_b64: &rel.asset.signature,
            public_key_b64: &pk_b64,
        },
    )
    .expect("verify archive signature");

    let unpacked_app = unpack_and_verify_app_bundle(
        &downloaded_zip,
        &updates_dir,
        "0.3.0",
        &BundleCodeSignPolicy::Skip,
    )
    .expect("unpack and verify Info.plist");

    // Spawn a short-lived dummy parent process so the real `meow-desktop --apply-app-update` helper
    // exercises real PID exit waiting before performing the atomic `.app` swap.
    let mut parent_proc = Command::new("/bin/sleep")
        .arg("0.2")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn dummy parent");
    let parent_pid = parent_proc.id();

    let notice_path = tmp.path().join(ROLLBACK_NOTICE_FILENAME);
    let mut handoff = prepare_same_volume_handoff(
        &target_app,
        &unpacked_app,
        Path::new(MEOW_DESKTOP_BIN),
        "0.3.0",
        Some(notice_path.clone()),
        LaunchModeArg::DirectExec,
    )
    .expect("prepare same-volume 0700 handoff");
    handoff.args.wait_pid = parent_pid;
    handoff.args.wait_timeout_ms = 5_000;
    handoff.args.ready_timeout_ms = 5_000;

    // Verify 0700 permissions on private sibling staging dir before handoff runs.
    let stage_mode = fs::symlink_metadata(&handoff.stage_dir)
        .unwrap()
        .permissions()
        .mode()
        & 0o777;
    assert_eq!(stage_mode, 0o700, "stage dir must be 0700");

    // Run real compiled `meow-desktop` binary as detached helper and wait for completion.
    let mut helper = Command::new(&handoff.helper_bin)
        .args(handoff.args.to_cli_args())
        .current_dir(&handoff.stage_dir)
        .spawn()
        .expect("spawn real meow-desktop helper");
    let _ = parent_proc.wait();
    let helper_status = helper.wait().expect("wait helper");
    assert!(
        helper_status.success(),
        "real meow-desktop --apply-app-update helper failed: {helper_status}"
    );

    assert_eq!(read_bundle_short_version(&target_app), "0.3.0");
    let marker = fs::read_to_string(&marker_file).expect("new app wrote launch marker");
    assert!(
        marker.contains("0.3.0|"),
        "expected v0.3.0 launch marker, got: {marker}"
    );
    assert!(
        !notice_path.exists(),
        "successful upgrade must not write rollback notice"
    );
    assert!(
        list_hidden_update_siblings(&apps_dir).is_empty(),
        "all .stage-* and .old-* siblings must be cleaned up after success: {:?}",
        list_hidden_update_siblings(&apps_dir)
    );

    server.abort();
}

#[test]
fn e2e_security_rejections_preserve_original_bundle_untouched() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let apps_dir = tmp.path().join("Applications");
    let build_dir = tmp.path().join("build");
    fs::create_dir_all(&apps_dir).unwrap();
    fs::create_dir_all(&build_dir).unwrap();

    let marker = tmp.path().join("m.txt");
    let orig_app = build_fake_app_bundle(
        &apps_dir,
        "0.2.0",
        &FakeBundleBehavior::Healthy {
            marker_file: marker.clone(),
        },
    );
    let candidate_app = build_fake_app_bundle(
        &build_dir,
        "0.3.0",
        &FakeBundleBehavior::Healthy {
            marker_file: marker,
        },
    );
    let zip_path = tmp.path().join("Meow-0.3.0-macos-arm64.zip");
    let zip_bytes = zip_app_bundle_with_ditto(&candidate_app, &zip_path);
    let sha = hex::encode(Sha256::digest(&zip_bytes));

    let good_seed = [11u8; 32];
    let good_pk = BASE64.encode(
        SigningKey::from_bytes(&good_seed)
            .verifying_key()
            .to_bytes(),
    );
    let wrong_pk = BASE64.encode(
        SigningKey::from_bytes(&[22u8; 32])
            .verifying_key()
            .to_bytes(),
    );

    let sig_v3 = sign_canonical_payload(
        &good_seed,
        "0.3.0",
        "arm64",
        "Meow-0.3.0-macos-arm64.zip",
        zip_bytes.len() as u64,
        &sha,
    );

    // 1. Tampered zip bytes on disk -> Sha256Mismatch
    let tampered_path = tmp.path().join("tampered.zip");
    let mut tampered = zip_bytes.clone();
    tampered[0] ^= 0x55;
    fs::write(&tampered_path, &tampered).unwrap();
    let cur = AppVersion::new(0, 2, 0);
    assert!(matches!(
        verify_archive_file(
            &tampered_path,
            &ArchiveExpectation {
                current_version: &cur,
                expected_version: "0.3.0",
                expected_arch: "arm64",
                expected_asset_name: "Meow-0.3.0-macos-arm64.zip",
                expected_size: zip_bytes.len() as u64,
                expected_sha256: &sha,
                signature_b64: &sig_v3,
                public_key_b64: &good_pk,
            },
        ),
        Err(VerifyError::Sha256Mismatch)
    ));

    // 2. Wrong public key -> SignatureVerificationFailed
    assert!(matches!(
        verify_archive_file(
            &zip_path,
            &ArchiveExpectation {
                current_version: &cur,
                expected_version: "0.3.0",
                expected_arch: "arm64",
                expected_asset_name: "Meow-0.3.0-macos-arm64.zip",
                expected_size: zip_bytes.len() as u64,
                expected_sha256: &sha,
                signature_b64: &sig_v3,
                public_key_b64: &wrong_pk,
            },
        ),
        Err(VerifyError::SignatureVerificationFailed)
    ));

    // 3. Valid signed older version replayed as downgrade -> NotNewerVersion
    let sig_v1 = sign_canonical_payload(
        &good_seed,
        "0.1.9",
        "arm64",
        "Meow-0.1.9-macos-arm64.zip",
        zip_bytes.len() as u64,
        &sha,
    );
    assert!(matches!(
        verify_archive_file(
            &zip_path,
            &ArchiveExpectation {
                current_version: &cur,
                expected_version: "0.1.9",
                expected_arch: "arm64",
                expected_asset_name: "Meow-0.1.9-macos-arm64.zip",
                expected_size: zip_bytes.len() as u64,
                expected_sha256: &sha,
                signature_b64: &sig_v1,
                public_key_b64: &good_pk,
            },
        ),
        Err(VerifyError::NotNewerVersion { .. })
    ));

    // Original bundle must remain completely untouched at 0.2.0.
    assert_eq!(read_bundle_short_version(&orig_app), "0.2.0");
}

#[test]
fn e2e_non_replaceable_environments_degrade_safely_without_mutating_target() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let marker = tmp.path().join("noop.txt");

    // 1. AppTranslocation path
    let trans_root = tmp.path().join("AppTranslocation/F00B4R/d");
    let trans_app = build_fake_app_bundle(
        &trans_root,
        "0.2.0",
        &FakeBundleBehavior::Healthy {
            marker_file: marker.clone(),
        },
    );
    let trans_exe = trans_app.join("Contents/MacOS/meow-desktop");
    assert_eq!(
        evaluate_install_capability(&trans_exe, false, false, true),
        InstallEnvEvaluation::ManualOnly(ManualUpdateReason::AppTranslocation)
    );
    assert_eq!(read_bundle_short_version(&trans_app), "0.2.0");

    // 2. Read-only directory (0555)
    let ro_dir = tmp.path().join("ReadOnlyApps");
    let ro_app = build_fake_app_bundle(
        &ro_dir,
        "0.2.0",
        &FakeBundleBehavior::Healthy {
            marker_file: marker,
        },
    );
    let ro_exe = ro_app.join("Contents/MacOS/meow-desktop");
    fs::set_permissions(&ro_dir, fs::Permissions::from_mode(0o555)).unwrap();
    let ro_eval = evaluate_install_capability(&ro_exe, false, false, true);
    fs::set_permissions(&ro_dir, fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(
        ro_eval,
        InstallEnvEvaluation::ManualOnly(ManualUpdateReason::ReadOnlyDirectory)
    );
    assert_eq!(read_bundle_short_version(&ro_app), "0.2.0");

    // 3. Bare development binary outside .app
    let dev_bin = tmp.path().join("target/debug/meow-desktop");
    fs::create_dir_all(dev_bin.parent().unwrap()).unwrap();
    fs::write(&dev_bin, b"dev-binary").unwrap();
    assert_eq!(
        evaluate_install_capability(&dev_bin, false, false, true),
        InstallEnvEvaluation::ManualOnly(ManualUpdateReason::DevelopmentBuild)
    );
}

#[test]
fn e2e_destructive_rollback_on_early_crash_and_hang_timeout_restores_and_relaunches_old_app() {
    for (case_name, bad_behavior, ready_timeout_ms) in [
        ("early-crash", FakeBundleBehavior::CrashImmediately, 4_000),
        ("hang-timeout", FakeBundleBehavior::HangWithoutReady, 600),
    ] {
        let tmp = tempfile::tempdir().expect("tempdir");
        let apps_dir = tmp.path().join("Applications");
        let build_bad_dir = tmp.path().join("build-bad");
        fs::create_dir_all(&apps_dir).unwrap();
        fs::create_dir_all(&build_bad_dir).unwrap();

        let relaunch_marker = tmp.path().join("relaunch-marker.txt");
        let target_app = build_fake_app_bundle(
            &apps_dir,
            "0.2.0",
            &FakeBundleBehavior::Healthy {
                marker_file: relaunch_marker.clone(),
            },
        );
        let bad_new_app = build_fake_app_bundle(&build_bad_dir, "0.3.0", &bad_behavior);

        let mut dummy_parent = Command::new("/usr/bin/true")
            .spawn()
            .expect("spawn exited parent");
        let parent_pid = dummy_parent.id();
        let _ = dummy_parent.wait();

        let notice_path = tmp.path().join(ROLLBACK_NOTICE_FILENAME);
        let mut handoff = prepare_same_volume_handoff(
            &target_app,
            &bad_new_app,
            Path::new(MEOW_DESKTOP_BIN),
            "0.3.0",
            Some(notice_path.clone()),
            LaunchModeArg::DirectExec,
        )
        .expect("prepare rollback test handoff");
        handoff.args.wait_pid = parent_pid;
        handoff.args.wait_timeout_ms = 3_000;
        handoff.args.ready_timeout_ms = ready_timeout_ms;

        let status = Command::new(&handoff.helper_bin)
            .args(handoff.args.to_cli_args())
            .current_dir(&handoff.stage_dir)
            .status()
            .expect("run real meow-desktop helper");
        assert!(
            !status.success(),
            "{case_name}: helper must exit non-zero when rolling back"
        );

        // 1. Original 0.2.0 app bundle is atomically restored.
        assert_eq!(
            read_bundle_short_version(&target_app),
            "0.2.0",
            "{case_name}: original bundle version must be restored"
        );

        // 2. Rollback notice is written and consumable.
        let notice = consume_rollback_notice(&notice_path)
            .unwrap_or_else(|| panic!("{case_name}: missing rollback notice"));
        assert_eq!(notice.failed_version, "0.3.0");
        assert!(!notice.reason.is_empty());

        // 3. Restored 0.2.0 app was relaunched with MEOW_UPDATE_ROLLED_BACK=0.3.0.
        let saw_relaunch = wait_until(Duration::from_secs(3), || {
            fs::read_to_string(&relaunch_marker)
                .map(|s| s.contains("0.2.0|0.3.0"))
                .unwrap_or(false)
        });
        assert!(
            saw_relaunch,
            "{case_name}: restored 0.2.0 app was not relaunched with MEOW_UPDATE_ROLLED_BACK=0.3.0"
        );

        // 4. No leftover .stage-* or .old-* directories remain.
        assert!(
            list_hidden_update_siblings(&apps_dir).is_empty(),
            "{case_name}: leftover hidden siblings: {:?}",
            list_hidden_update_siblings(&apps_dir)
        );
    }
}

#[test]
fn e2e_launch_services_codesign_args_and_python_manifest_generator_match_rust_verifier() {
    // 1. Launch Services args never include -n or --new.
    let ls_args = build_launch_services_args(
        Path::new("/Applications/Meow.app"),
        &[
            (ENV_UPDATE_READY_FILE, "/Applications/.stage/ready.token"),
            (ENV_UPDATE_READY_TOKEN, "tok123"),
            (ENV_UPDATE_ROLLED_BACK, "0.3.0"),
        ],
    );
    assert!(!ls_args.iter().any(|a| a == "-n" || a == "--new"));
    assert_eq!(
        ls_args.last(),
        Some(&OsString::from("/Applications/Meow.app"))
    );

    // 2. codesign --verify -R args include exact requirement flag.
    let req = "anchor apple generic and identifier \"app.meow.desktop\"";
    let cs_args = build_codesign_verify_args(
        Path::new("/Applications/Meow.app"),
        &BundleCodeSignPolicy::Requirement(req.into()),
    )
    .expect("codesign args");
    assert_eq!(
        cs_args,
        vec![
            OsString::from("--verify"),
            OsString::from("--deep"),
            OsString::from("--strict"),
            OsString::from("-R"),
            OsString::from(req),
            OsString::from("/Applications/Meow.app"),
        ]
    );

    // 3. Cross-verify Python `scripts/generate-app-update-manifest.py` output with Rust `verify_archive_file`.
    let tmp = tempfile::tempdir().expect("tempdir");
    let priv_pem = tmp.path().join("priv.pem");
    assert!(
        Command::new("openssl")
            .args(["genpkey", "-algorithm", "ED25519", "-out"])
            .arg(&priv_pem)
            .status()
            .expect("openssl genpkey")
            .success()
    );
    let pub_der = Command::new("openssl")
        .args(["pkey", "-in"])
        .arg(&priv_pem)
        .args(["-pubout", "-outform", "DER"])
        .output()
        .expect("openssl pkey pubout");
    assert!(pub_der.status.success());
    let pub_b64 = BASE64.encode(&pub_der.stdout[12..]);

    let assets_dir = tmp.path().join("assets");
    fs::create_dir_all(&assets_dir).unwrap();
    let zip_arm64 = assets_dir.join("Meow-0.3.0-macos-arm64.zip");
    fs::write(&zip_arm64, b"release-zip-arm64-bytes").unwrap();

    let manifest_out = tmp.path().join("meow-desktop-update-manifest.json");
    let repo_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf();
    let script = repo_root.join("scripts/generate-app-update-manifest.py");

    let py_status = Command::new("python3")
        .arg(&script)
        .args([
            "--version",
            "v0.3.0",
            "--assets-dir",
            assets_dir.to_str().unwrap(),
            "--output",
            manifest_out.to_str().unwrap(),
            "--private-key-file",
            priv_pem.to_str().unwrap(),
        ])
        .env("MEOW_APP_UPDATE_PUBLIC_KEY", &pub_b64)
        .status()
        .expect("run generate-app-update-manifest.py");
    assert!(py_status.success(), "manifest generator script failed");

    let manifest: UpdateManifest =
        serde_json::from_slice(&fs::read(&manifest_out).unwrap()).expect("parse manifest json");
    let validated = validate_manifest_for_arch(&manifest, "arm64", UrlPolicy::ProductionGithubOnly)
        .expect("Rust manifest validation accepts Python generator output");
    let cur = AppVersion::new(0, 2, 0);
    let digest = verify_archive_file(
        &zip_arm64,
        &ArchiveExpectation {
            current_version: &cur,
            expected_version: &validated.version_str,
            expected_arch: "arm64",
            expected_asset_name: &validated.asset.asset_name,
            expected_size: validated.asset.size,
            expected_sha256: &validated.asset.sha256,
            signature_b64: &validated.asset.signature,
            public_key_b64: &pub_b64,
        },
    )
    .expect("Rust Ed25519 verifier must accept Python OpenSSL signature");
    assert_eq!(digest.version, AppVersion::new(0, 3, 0));
}
