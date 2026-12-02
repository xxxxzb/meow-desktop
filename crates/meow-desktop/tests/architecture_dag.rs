//! Static architecture DAG verification (`cargo metadata`), enforcing §7.1 crate boundaries.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::process::Command;

use serde_json::Value;

const FORBIDDEN_MEOW_RS_CRATES: &[&str] = &[
    "meow-common",
    "meow-trie",
    "meow-proxy",
    "meow-rules",
    "meow-dns",
    "meow-tunnel",
    "meow-listener",
    "meow-config",
    "meow-api",
    "meow-app",
    "meow-transport",
];

#[test]
fn workspace_obeys_strict_dependency_rules() {
    let manifest = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("Cargo.toml");

    let output = Command::new("cargo")
        .args([
            "metadata",
            "--format-version",
            "1",
            "--no-deps",
            "--manifest-path",
        ])
        .arg(&manifest)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "cargo metadata failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let meta: Value = serde_json::from_slice(&output.stdout).unwrap();
    let packages = meta["packages"].as_array().unwrap();
    assert_eq!(packages.len(), 8, "expected all 8 workspace crates");

    for pkg in packages {
        let name = pkg["name"].as_str().unwrap();
        let deps: Vec<&str> = pkg["dependencies"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|d| d["name"].as_str())
            .collect();

        // Rule 1: Only `meow-desktop-ui` may depend directly on `rune`.
        if name != "meow-desktop-ui" {
            assert!(
                !deps.iter().any(|d| d.starts_with("rune")),
                "crate '{name}' must not depend on Rune directly (found deps: {deps:?})"
            );
        } else {
            assert!(
                deps.contains(&"rune"),
                "meow-desktop-ui must depend on rune"
            );
        }

        // Rule 2: No crate may depend on any meow-rs crate.
        for forbidden in FORBIDDEN_MEOW_RS_CRATES {
            assert!(
                !deps.contains(forbidden),
                "crate '{name}' must never depend on meow-rs crate '{forbidden}'"
            );
        }

        // Rule 3: `meow-desktop-model` has zero network, IO, async, or UI dependencies.
        if name == "meow-desktop-model" {
            assert_eq!(
                deps,
                vec!["serde"],
                "meow-desktop-model must depend only on serde (found {deps:?})"
            );
        }
    }
}
