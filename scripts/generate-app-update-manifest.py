#!/usr/bin/env python3
"""Generate and verify signed schema-v1 macOS update manifests for Meow Desktop.

Uses only Python 3 standard library + OpenSSL (`pkeyutl -sign/-verify -rawin`).
Never emits unsigned or placeholder signatures.
"""

from __future__ import annotations

import argparse
import base64
import datetime as dt
import hashlib
import json
import os
import re
import subprocess
import sys
import tempfile
from pathlib import Path

ED25519_PKCS8_PREFIX = bytes.fromhex("302e020100300506032b657004220420")
ED25519_SPKI_PREFIX = bytes.fromhex("302a300506032b6570032100")
SEMVER_RE = re.compile(r"^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)(?:-[0-9A-Za-z.-]+)?$")
SUPPORTED_ARCHES = ("arm64", "x86_64")


def canonical_signing_payload(
    version: str, arch: str, asset_name: str, size: int, sha256_hex: str
) -> bytes:
    text = (
        "meow-desktop-app-update-v1\n"
        f"version={version}\n"
        f"arch={arch}\n"
        f"asset={asset_name}\n"
        f"size={size}\n"
        f"sha256={sha256_hex.lower()}"
    )
    return text.encode("utf-8")


def run_openssl(args: list[str]) -> bytes:
    proc = subprocess.run(
        ["openssl", *args],
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        check=False,
    )
    if proc.returncode != 0:
        err = proc.stderr.decode("utf-8", errors="replace").strip()
        raise RuntimeError(f"openssl {' '.join(args)} failed ({proc.returncode}): {err}")
    return proc.stdout


def normalize_private_key_pem(raw_key: str) -> bytes:
    text = raw_key.strip()
    if not text:
        raise ValueError("Ed25519 private key is empty")
    if "-----BEGIN" in text:
        return (text + "\n").encode("ascii")

    decoded = base64.b64decode(text, validate=True)
    if b"-----BEGIN" in decoded:
        return decoded
    if len(decoded) == 32:
        der = ED25519_PKCS8_PREFIX + decoded
    elif len(decoded) == 48 and decoded.startswith(ED25519_PKCS8_PREFIX):
        der = decoded
    else:
        raise ValueError(
            "Private key must be PKCS#8 PEM, base64 PEM, 48-byte PKCS#8 DER, or 32-byte raw Ed25519 seed"
        )
    b64_der = base64.encodebytes(der).decode("ascii")
    return f"-----BEGIN PRIVATE KEY-----\n{b64_der}-----END PRIVATE KEY-----\n".encode("ascii")


def decode_expected_public_key_raw(raw_pub: str, workdir: Path) -> bytes:
    text = raw_pub.strip()
    if "-----BEGIN" in text:
        pub_pem = workdir / "expected_pub.pem"
        pub_pem.write_text(text + "\n", encoding="ascii")
        der = run_openssl(["pkey", "-pubin", "-in", str(pub_pem), "-outform", "DER"])
        if len(der) != 44 or not der.startswith(ED25519_SPKI_PREFIX):
            raise ValueError("Provided PEM public key is not a valid Ed25519 SPKI key")
        return der[12:]
    decoded = base64.b64decode(text, validate=True)
    if len(decoded) == 32:
        return decoded
    if len(decoded) == 44 and decoded.startswith(ED25519_SPKI_PREFIX):
        return decoded[12:]
    raise ValueError("MEOW_APP_UPDATE_PUBLIC_KEY must be 32-byte raw base64 or Ed25519 PEM")


def sha256_file(path: Path) -> tuple[int, str]:
    h = hashlib.sha256()
    total = 0
    with path.open("rb") as f:
        while True:
            chunk = f.read(65536)
            if not chunk:
                break
            total += len(chunk)
            h.update(chunk)
    return total, h.hexdigest().lower()


def sign_and_verify(
    priv_pem: Path, pub_pem: Path, workdir: Path, payload: bytes, tag: str
) -> str:
    payload_path = workdir / f"payload-{tag}.bin"
    sig_path = workdir / f"sig-{tag}.bin"
    payload_path.write_bytes(payload)

    run_openssl(
        [
            "pkeyutl",
            "-sign",
            "-rawin",
            "-inkey",
            str(priv_pem),
            "-in",
            str(payload_path),
            "-out",
            str(sig_path),
        ]
    )
    sig_bytes = sig_path.read_bytes()
    if len(sig_bytes) != 64:
        raise RuntimeError(f"Unexpected Ed25519 signature length: {len(sig_bytes)}")

    # Independently self-verify every signature before writing the manifest.
    run_openssl(
        [
            "pkeyutl",
            "-verify",
            "-rawin",
            "-pubin",
            "-inkey",
            str(pub_pem),
            "-in",
            str(payload_path),
            "-sigfile",
            str(sig_path),
        ]
    )
    return base64.b64encode(sig_bytes).decode("ascii")


def main() -> int:
    parser = argparse.ArgumentParser(description="Generate signed Meow Desktop macOS update manifest")
    parser.add_argument("--version", required=True, help="Release semver (with or without leading v)")
    parser.add_argument("--assets-dir", required=True, help="Directory holding Meow-<ver>-macos-<arch>.zip")
    parser.add_argument("--output", required=True, help="Output JSON manifest path")
    parser.add_argument("--repo", default="xxxxzb/meow-desktop", help="GitHub owner/repo")
    parser.add_argument("--private-key-env", default="MEOW_APP_UPDATE_PRIVATE_KEY")
    parser.add_argument("--private-key-file", default="")
    parser.add_argument("--public-key-env", default="MEOW_APP_UPDATE_PUBLIC_KEY")
    parser.add_argument("--public-key-file", default="")
    parser.add_argument("--published-at", default="")
    parser.add_argument("--notes", default="")
    parser.add_argument("--require-all-arches", action="store_true")
    args = parser.parse_args()

    version = args.version.strip().lstrip("v")
    if not SEMVER_RE.match(version):
        print(f"error: invalid semantic version: {args.version}", file=sys.stderr)
        return 2

    if args.private_key_file:
        raw_priv = Path(args.private_key_file).read_text(encoding="utf-8")
    else:
        raw_priv = os.environ.get(args.private_key_env, "")
    if not raw_priv.strip():
        print(
            f"error: missing signing private key (set {args.private_key_env} or --private-key-file)",
            file=sys.stderr,
        )
        return 1

    raw_pub = ""
    if args.public_key_file:
        raw_pub = Path(args.public_key_file).read_text(encoding="utf-8")
    elif args.public_key_env:
        raw_pub = os.environ.get(args.public_key_env, "")

    assets_dir = Path(args.assets_dir)
    if not assets_dir.is_dir():
        print(f"error: assets directory does not exist: {assets_dir}", file=sys.stderr)
        return 2

    published_at = (
        args.published_at.strip()
        or dt.datetime.now(dt.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")
    )
    release_tag = f"v{version}"
    release_url = f"https://github.com/{args.repo}/releases/tag/{release_tag}"
    download_base = f"https://github.com/{args.repo}/releases/download/{release_tag}"

    with tempfile.TemporaryDirectory(prefix="meow-manifest-sign-") as tmp:
        workdir = Path(tmp)
        os.chmod(workdir, 0o700)

        priv_pem = workdir / "signing_key.pem"
        priv_pem.write_bytes(normalize_private_key_pem(raw_priv))
        os.chmod(priv_pem, 0o600)

        pub_pem = workdir / "verifying_key.pem"
        pub_pem_bytes = run_openssl(["pkey", "-in", str(priv_pem), "-pubout"])
        pub_pem.write_bytes(pub_pem_bytes)

        pub_der = run_openssl(["pkey", "-in", str(priv_pem), "-pubout", "-outform", "DER"])
        if len(pub_der) != 44 or not pub_der.startswith(ED25519_SPKI_PREFIX):
            print("error: derived public key is not a valid Ed25519 key", file=sys.stderr)
            return 1
        derived_pub_raw = pub_der[12:]

        if raw_pub.strip():
            expected_pub_raw = decode_expected_public_key_raw(raw_pub, workdir)
            if expected_pub_raw != derived_pub_raw:
                print(
                    "error: MEOW_APP_UPDATE_PRIVATE_KEY does not match MEOW_APP_UPDATE_PUBLIC_KEY",
                    file=sys.stderr,
                )
                return 1

        platforms: dict[str, dict[str, object]] = {}
        for arch in SUPPORTED_ARCHES:
            asset_name = f"Meow-{version}-macos-{arch}.zip"
            zip_path = assets_dir / asset_name
            if not zip_path.is_file():
                if args.require_all_arches:
                    print(f"error: missing required release asset {asset_name}", file=sys.stderr)
                    return 1
                continue

            size, digest = sha256_file(zip_path)
            if size <= 0:
                print(f"error: empty archive {asset_name}", file=sys.stderr)
                return 1

            payload = canonical_signing_payload(version, arch, asset_name, size, digest)
            signature_b64 = sign_and_verify(priv_pem, pub_pem, workdir, payload, arch)
            platforms[f"macos-{arch}"] = {
                "asset_name": asset_name,
                "url": f"{download_base}/{asset_name}",
                "size": size,
                "sha256": digest,
                "signature": signature_b64,
            }

        if not platforms:
            print(
                f"error: no Meow-{version}-macos-<arch>.zip archives found in {assets_dir}",
                file=sys.stderr,
            )
            return 1

        manifest = {
            "schema_version": 1,
            "version": version,
            "published_at": published_at,
            "release_url": release_url,
            "notes": args.notes.strip() or None,
            "platforms": platforms,
        }

        out_path = Path(args.output)
        out_path.parent.mkdir(parents=True, exist_ok=True)
        out_path.write_text(json.dumps(manifest, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
        print(
            f"Generated and verified {out_path} for v{version} "
            f"({', '.join(sorted(platforms.keys()))}, pubkey={base64.b64encode(derived_pub_raw).decode('ascii')})"
        )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
