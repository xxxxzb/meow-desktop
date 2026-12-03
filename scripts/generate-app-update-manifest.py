#!/usr/bin/env python3
"""Generate and verify signed schema-v1 macOS update manifests for Meow Desktop.

Uses only the Python 3 standard library with a self-contained RFC 8032 Ed25519
implementation (zero OpenSSL/LibreSSL or third-party dependencies).
Never emits unsigned or placeholder signatures.
"""

from __future__ import annotations

import argparse
import base64
import binascii
import datetime as dt
import hashlib
import json
import os
import re
import sys
from pathlib import Path

ED25519_PKCS8_PREFIX = bytes.fromhex("302e020100300506032b657004220420")
ED25519_SPKI_PREFIX = bytes.fromhex("302a300506032b6570032100")
SEMVER_RE = re.compile(
    r"^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)"
    r"(?:-(?:[0-9A-Za-z-]+)(?:\.[0-9A-Za-z-]+)*)?$"
)
SUPPORTED_ARCHES = ("arm64", "x86_64")
DEFAULT_ARCHES = "arm64"


def parse_arches(raw: str) -> tuple[str, ...]:
    if not raw.strip():
        raise ValueError(
            f"--arches must not be empty (expected comma-separated subset of {', '.join(SUPPORTED_ARCHES)})"
        )
    parts = [part.strip() for part in raw.split(",")]
    if any(not part for part in parts):
        raise ValueError(
            f"invalid --arches value '{raw}' (expected comma-separated subset of {', '.join(SUPPORTED_ARCHES)})"
        )
    unknown = [arch for arch in parts if arch not in SUPPORTED_ARCHES]
    if unknown:
        raise ValueError(
            f"unsupported architecture(s): {', '.join(unknown)} "
            f"(expected comma-separated subset of {', '.join(SUPPORTED_ARCHES)})"
        )
    return tuple(dict.fromkeys(parts))

# Pure-Python RFC 8032 Section 5.1 Ed25519 primitives (stdlib hashlib.sha512 only).
_P = (1 << 255) - 19
_L = (1 << 252) + 27742317777372353535851937790883648493
_D = (-121665 * pow(121666, _P - 2, _P)) % _P
_MODP_SQRT_M1 = pow(2, (_P - 1) // 4, _P)
_NEUTRAL = (0, 1, 1, 0)


def _recover_x(y: int, sign: int) -> int:
    if y >= _P:
        raise ValueError("non-canonical Ed25519 y coordinate")
    y2 = (y * y) % _P
    x2 = ((y2 - 1) * pow((_D * y2 + 1) % _P, _P - 2, _P)) % _P
    if x2 == 0:
        if sign:
            raise ValueError("invalid Ed25519 sign bit for x == 0")
        return 0
    x = pow(x2, (_P + 3) // 8, _P)
    if (x * x - x2) % _P != 0:
        x = (x * _MODP_SQRT_M1) % _P
    if (x * x - x2) % _P != 0:
        raise ValueError("point is not on the Ed25519 curve")
    if (x & 1) != sign:
        x = _P - x
    return x


_BY = (4 * pow(5, _P - 2, _P)) % _P
_BX = _recover_x(_BY, 0)
_BASE_POINT = (_BX, _BY, 1, (_BX * _BY) % _P)


def _point_add(
    p1: tuple[int, int, int, int], p2: tuple[int, int, int, int]
) -> tuple[int, int, int, int]:
    x1, y1, z1, t1 = p1
    x2, y2, z2, t2 = p2
    a = ((y1 - x1) * (y2 - x2)) % _P
    b = ((y1 + x1) * (y2 + x2)) % _P
    c = (2 * t1 * t2 * _D) % _P
    d = (2 * z1 * z2) % _P
    e = (b - a) % _P
    f = (d - c) % _P
    g = (d + c) % _P
    h = (b + a) % _P
    return ((e * f) % _P, (g * h) % _P, (f * g) % _P, (e * h) % _P)


def _point_mul(
    scalar: int, point: tuple[int, int, int, int]
) -> tuple[int, int, int, int]:
    acc = _NEUTRAL
    addend = point
    s = scalar
    while s > 0:
        if s & 1:
            acc = _point_add(acc, addend)
        addend = _point_add(addend, addend)
        s >>= 1
    return acc


def _point_equal(
    p1: tuple[int, int, int, int], p2: tuple[int, int, int, int]
) -> bool:
    x1, y1, z1, _ = p1
    x2, y2, z2, _ = p2
    return (x1 * z2 - x2 * z1) % _P == 0 and (y1 * z2 - y2 * z1) % _P == 0


def _point_compress(point: tuple[int, int, int, int]) -> bytes:
    x, y, z, _ = point
    z_inv = pow(z, _P - 2, _P)
    ax = (x * z_inv) % _P
    ay = (y * z_inv) % _P
    return (ay | ((ax & 1) << 255)).to_bytes(32, "little")


def _point_decompress(data: bytes) -> tuple[int, int, int, int]:
    if len(data) != 32:
        raise ValueError("Ed25519 compressed point must be 32 bytes")
    raw = int.from_bytes(data, "little")
    y = raw & ((1 << 255) - 1)
    sign = raw >> 255
    x = _recover_x(y, sign)
    return (x, y, 1, (x * y) % _P)


def ed25519_expand_seed(seed: bytes) -> tuple[int, bytes, bytes]:
    if len(seed) != 32:
        raise ValueError("Ed25519 private seed must be 32 bytes")
    digest = hashlib.sha512(seed).digest()
    scalar = int.from_bytes(digest[:32], "little")
    scalar &= (1 << 254) - 8
    scalar |= 1 << 254
    pub = _point_compress(_point_mul(scalar, _BASE_POINT))
    return scalar, digest[32:], pub


def ed25519_sign(seed: bytes, message: bytes) -> bytes:
    scalar, prefix, pub = ed25519_expand_seed(seed)
    r = int.from_bytes(hashlib.sha512(prefix + message).digest(), "little") % _L
    r_bytes = _point_compress(_point_mul(r, _BASE_POINT))
    k = int.from_bytes(hashlib.sha512(r_bytes + pub + message).digest(), "little") % _L
    s = (r + k * scalar) % _L
    return r_bytes + s.to_bytes(32, "little")


def ed25519_verify(pub: bytes, message: bytes, signature: bytes) -> bool:
    if len(pub) != 32 or len(signature) != 64:
        return False
    try:
        pub_pt = _point_decompress(pub)
        r_pt = _point_decompress(signature[:32])
    except ValueError:
        return False
    s = int.from_bytes(signature[32:], "little")
    if s >= _L:
        return False
    k = int.from_bytes(hashlib.sha512(signature[:32] + pub + message).digest(), "little") % _L
    return _point_equal(_point_mul(s, _BASE_POINT), _point_add(r_pt, _point_mul(k, pub_pt)))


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


def extract_pem_der(text: str, label: str) -> bytes:
    lines = [line.strip() for line in text.strip().splitlines() if line.strip()]
    begin = f"-----BEGIN {label}-----"
    end = f"-----END {label}-----"
    if len(lines) < 3 or lines[0] != begin or lines[-1] != end:
        raise ValueError(f"Invalid PEM block: expected {begin} / {end}")
    body = "".join("".join(line.split()) for line in lines[1:-1])
    return base64.b64decode(body, validate=True)


def decode_private_seed(raw_key: str) -> bytes:
    text = raw_key.strip()
    if not text:
        raise ValueError("Ed25519 private key is empty")
    if "-----BEGIN" in text:
        der = extract_pem_der(text, "PRIVATE KEY")
        if len(der) == 48 and der.startswith(ED25519_PKCS8_PREFIX):
            return der[16:]
        raise ValueError("PEM private key is not a valid 48-byte Ed25519 PKCS#8 key")

    compact = "".join(text.split())
    decoded = base64.b64decode(compact, validate=True)
    if b"-----BEGIN" in decoded:
        der = extract_pem_der(decoded.decode("ascii"), "PRIVATE KEY")
        if len(der) == 48 and der.startswith(ED25519_PKCS8_PREFIX):
            return der[16:]
        raise ValueError("Base64-wrapped PEM private key is not a valid Ed25519 PKCS#8 key")
    if len(decoded) == 32:
        return decoded
    if len(decoded) == 48 and decoded.startswith(ED25519_PKCS8_PREFIX):
        return decoded[16:]
    raise ValueError(
        "Private key must be PKCS#8 PEM, base64 PEM, 48-byte PKCS#8 DER, or 32-byte raw Ed25519 seed"
    )


def decode_expected_public_key_raw(raw_pub: str) -> bytes:
    text = raw_pub.strip()
    if not text:
        raise ValueError("Ed25519 public key is empty")
    if "-----BEGIN" in text:
        der = extract_pem_der(text, "PUBLIC KEY")
        if len(der) != 44 or not der.startswith(ED25519_SPKI_PREFIX):
            raise ValueError("Provided PEM public key is not a valid Ed25519 SPKI key")
        pub_raw = der[12:]
    else:
        compact = "".join(text.split())
        decoded = base64.b64decode(compact, validate=True)
        if len(decoded) == 32:
            pub_raw = decoded
        elif len(decoded) == 44 and decoded.startswith(ED25519_SPKI_PREFIX):
            pub_raw = decoded[12:]
        else:
            raise ValueError(
                "MEOW_APP_UPDATE_PUBLIC_KEY must be 32-byte raw base64, 44-byte Ed25519 SPKI base64, or Ed25519 PEM"
            )
    _point_decompress(pub_raw)
    return pub_raw


def read_public_key_input(public_key_file: str, public_key_env: str) -> str:
    if public_key_file:
        return Path(public_key_file).read_text(encoding="utf-8")
    if public_key_env:
        return os.environ.get(public_key_env, "")
    return ""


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


def sign_and_verify(seed: bytes, pub_raw: bytes, payload: bytes) -> str:
    sig_bytes = ed25519_sign(seed, payload)
    if len(sig_bytes) != 64:
        raise RuntimeError(f"Unexpected Ed25519 signature length: {len(sig_bytes)}")
    if not ed25519_verify(pub_raw, payload, sig_bytes):
        raise RuntimeError("Ed25519 self-verification failed before writing manifest")
    return base64.b64encode(sig_bytes).decode("ascii")


def main() -> int:
    parser = argparse.ArgumentParser(description="Generate signed Meow Desktop macOS update manifest")
    parser.add_argument(
        "--validate-public-key",
        action="store_true",
        help="Validate MEOW_APP_UPDATE_PUBLIC_KEY (or --public-key-file) and exit",
    )
    parser.add_argument("--version", default="", help="Release semver (with or without leading v)")
    parser.add_argument("--assets-dir", default="", help="Directory holding Meow-<ver>-macos-<arch>.zip")
    parser.add_argument("--output", default="", help="Output JSON manifest path")
    parser.add_argument("--repo", default="xxxxzb/meow-desktop", help="GitHub owner/repo")
    parser.add_argument("--private-key-env", default="MEOW_APP_UPDATE_PRIVATE_KEY")
    parser.add_argument("--private-key-file", default="")
    parser.add_argument("--public-key-env", default="MEOW_APP_UPDATE_PUBLIC_KEY")
    parser.add_argument("--public-key-file", default="")
    parser.add_argument("--published-at", default="")
    parser.add_argument("--notes", default="")
    parser.add_argument(
        "--arches",
        default=DEFAULT_ARCHES,
        help="Comma-separated macOS target architectures to include (default: arm64; valid: arm64, x86_64)",
    )
    parser.add_argument("--require-all-arches", action="store_true")
    args = parser.parse_args()

    if args.validate_public_key:
        try:
            raw_pub = read_public_key_input(args.public_key_file, args.public_key_env)
            if not raw_pub.strip():
                print(
                    f"error: missing public key (set {args.public_key_env} or --public-key-file)",
                    file=sys.stderr,
                )
                return 1
            pub_raw = decode_expected_public_key_raw(raw_pub)
        except (OSError, ValueError, UnicodeDecodeError, binascii.Error) as err:
            print(f"error: {err}", file=sys.stderr)
            return 1
        canonical_raw_b64 = base64.b64encode(pub_raw).decode("ascii")
        print(f"Valid Ed25519 public key (pubkey={canonical_raw_b64})")
        return 0

    missing_required = [
        flag
        for flag, value in (
            ("--version", args.version),
            ("--assets-dir", args.assets_dir),
            ("--output", args.output),
        )
        if not value
    ]
    if missing_required:
        parser.error(f"the following arguments are required: {', '.join(missing_required)}")

    version = args.version.strip().removeprefix("v")
    if not SEMVER_RE.match(version):
        print(f"error: invalid semantic version: {args.version}", file=sys.stderr)
        return 2

    try:
        target_arches = parse_arches(args.arches)
    except ValueError as err:
        print(f"error: {err}", file=sys.stderr)
        return 2

    try:
        if args.private_key_file:
            raw_priv = Path(args.private_key_file).read_text(encoding="utf-8")
        else:
            raw_priv = os.environ.get(args.private_key_env, "")
        raw_pub = read_public_key_input(args.public_key_file, args.public_key_env)
    except (OSError, UnicodeDecodeError) as err:
        print(f"error: {err}", file=sys.stderr)
        return 1

    if not raw_priv.strip():
        print(
            f"error: missing signing private key (set {args.private_key_env} or --private-key-file)",
            file=sys.stderr,
        )
        return 1

    assets_dir = Path(args.assets_dir)
    if not assets_dir.is_dir():
        print(f"error: assets directory does not exist: {assets_dir}", file=sys.stderr)
        return 2

    try:
        seed = decode_private_seed(raw_priv)
        _, _, derived_pub_raw = ed25519_expand_seed(seed)
        if args.public_key_file or raw_pub:
            expected_pub_raw = decode_expected_public_key_raw(raw_pub)
            if expected_pub_raw != derived_pub_raw:
                print(
                    "error: MEOW_APP_UPDATE_PRIVATE_KEY does not match MEOW_APP_UPDATE_PUBLIC_KEY",
                    file=sys.stderr,
                )
                return 1
    except (ValueError, UnicodeDecodeError, binascii.Error) as err:
        print(f"error: {err}", file=sys.stderr)
        return 1

    published_at = (
        args.published_at.strip()
        or dt.datetime.now(dt.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")
    )
    release_tag = f"v{version}"
    release_url = f"https://github.com/{args.repo}/releases/tag/{release_tag}"
    download_base = f"https://github.com/{args.repo}/releases/download/{release_tag}"

    platforms: dict[str, dict[str, object]] = {}
    for arch in target_arches:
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
        signature_b64 = sign_and_verify(seed, derived_pub_raw, payload)
        platforms[f"macos-{arch}"] = {
            "asset_name": asset_name,
            "url": f"{download_base}/{asset_name}",
            "size": size,
            "sha256": digest,
            "signature": signature_b64,
        }

    if not platforms:
        print(
            f"error: no Meow-{version}-macos-<arch>.zip archives found in {assets_dir} "
            f"for arches: {', '.join(target_arches)}",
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
