#!/usr/bin/env python3
"""Generate latest.json + SHA256SUMS.txt for AloChat auto-updater.

Usage:
    python3 scripts/generate-latest-json.py \
        --version 1.0.7 \
        --repo phucph1998/alochat \
        --assets-dir release-assets \
        --notes "Release notes..."

Optional Ed25519 signing:
    Set env UPDATER_SIGNING_KEY to a base64-encoded 32-byte raw Ed25519 private seed
    (or PEM private key). Signs the lowercase SHA-256 hex string of each asset so
    `ring::signature::ED25519` inside `zalo-app` verifies it directly.
"""

from __future__ import annotations

import argparse
import base64
import datetime
import hashlib
import json
import os
from pathlib import Path
from typing import Optional


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(1024 * 1024), b""):
            h.update(chunk)
    return h.hexdigest()


def load_ed25519_signer(raw_secret: str):
    secret = raw_secret.strip()
    if not secret:
        return None
    from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey
    from cryptography.hazmat.primitives.serialization import load_pem_private_key

    if secret.startswith("-----BEGIN"):
        key = load_pem_private_key(secret.encode("utf-8"), password=None)
        if not isinstance(key, Ed25519PrivateKey):
            raise SystemExit("UPDATER_SIGNING_KEY PEM must be an Ed25519 private key")
        return key

    raw = base64.b64decode(secret)
    if len(raw) == 32:
        return Ed25519PrivateKey.from_private_bytes(raw)
    if len(raw) == 64:
        return Ed25519PrivateKey.from_private_bytes(raw[:32])
    raise SystemExit(
        f"UPDATER_SIGNING_KEY decoded to {len(raw)} bytes; expected 32-byte raw seed or PEM"
    )


def match_platform_key(filename: str) -> Optional[str]:
    low = filename.lower()
    if not low.endswith(".zip"):
        return None
    if "macos" in low or "darwin" in low:
        return "macos"
    if "windows" in low or "win" in low:
        return "windows"
    return None


def generate_manifest(
    version: str,
    repo: str,
    assets_dir: Path,
    notes: str = "",
    signing_key_raw: str = "",
) -> dict:
    clean_ver = version.strip().lstrip("vV")
    tag = f"v{clean_ver}"
    signer = load_ed25519_signer(signing_key_raw)

    platforms: dict[str, dict] = {}
    sha_lines: list[str] = []

    for entry in sorted(assets_dir.iterdir()):
        if not entry.is_file():
            continue
        if entry.name in ("latest.json", "SHA256SUMS.txt"):
            continue
        digest = sha256_file(entry)
        sha_lines.append(f"{digest}  {entry.name}")
        plat_key = match_platform_key(entry.name)
        if not plat_key:
            continue
        url = f"https://github.com/{repo}/releases/download/{tag}/{entry.name}"
        plat_obj: dict[str, object] = {
            "name": entry.name,
            "url": url,
            "size": entry.stat().st_size,
            "sha256": digest,
        }
        if signer is not None:
            sig = signer.sign(digest.encode("ascii"))
            plat_obj["signature"] = base64.b64encode(sig).decode("ascii")
        platforms[plat_key] = plat_obj

    manifest = {
        "version": clean_ver,
        "tag": tag,
        "notes": notes.strip(),
        "pub_date": datetime.datetime.now(datetime.timezone.utc)
        .replace(microsecond=0)
        .isoformat()
        .replace("+00:00", "Z"),
        "platforms": platforms,
    }

    (assets_dir / "latest.json").write_text(
        json.dumps(manifest, indent=2, ensure_ascii=False) + "\n",
        encoding="utf-8",
    )
    (assets_dir / "SHA256SUMS.txt").write_text(
        "\n".join(sha_lines) + ("\n" if sha_lines else ""),
        encoding="utf-8",
    )
    return manifest


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--version", required=True)
    parser.add_argument("--repo", default="phucph1998/alochat")
    parser.add_argument("--assets-dir", required=True)
    parser.add_argument("--notes", default="")
    args = parser.parse_args()

    assets_dir = Path(args.assets_dir)
    if not assets_dir.is_dir():
        raise SystemExit(f"Assets directory not found: {assets_dir}")

    signing_key = os.environ.get("UPDATER_SIGNING_KEY", "")
    manifest = generate_manifest(
        version=args.version,
        repo=args.repo,
        assets_dir=assets_dir,
        notes=args.notes,
        signing_key_raw=signing_key,
    )
    print(json.dumps({"tag": manifest["tag"], "platforms": list(manifest["platforms"].keys())}))


if __name__ == "__main__":
    main()
