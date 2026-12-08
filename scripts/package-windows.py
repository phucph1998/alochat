#!/usr/bin/env python3
"""Package the integrated native Rust client for Windows; preserves upstream MIT attribution."""
import json
import os
from pathlib import Path
import re
import shutil
import sys


def resolve_app_version(root_dir: Path) -> str:
    env_ver = os.environ.get("ALOCHAT_VERSION", "").strip().lstrip("vV")
    if env_ver:
        return env_ver
    cargo_path = root_dir / "vendor/zalo-rust/Cargo.toml"
    if not cargo_path.is_file():
        return "1.0.1"
    cargo_toml = cargo_path.read_text(encoding="utf-8")
    m = re.search(r'^version\s*=\s*"([^"]+)"', cargo_toml, re.MULTILINE)
    return m.group(1) if m else "1.0.1"


def main() -> None:
    root = Path(__file__).resolve().parent.parent
    mode = sys.argv[1] if len(sys.argv) > 1 else "debug"
    if mode not in ("debug", "release"):
        raise SystemExit("Usage: package-windows.py [debug|release]")

    binary = root / "vendor/zalo-rust/target" / mode / "ZaloRust.exe"
    if not binary.is_file():
        raise SystemExit(f"Build the native Windows client first: {binary}")

    dest_dir = Path(
        os.environ.get(
            "ALOCHAT_PACKAGE_DEST",
            os.environ.get("ZINGALO_PACKAGE_DEST", str(root / "dist/AloChat-Windows")),
        )
    )
    dest_dir.mkdir(parents=True, exist_ok=True)

    launcher = dest_dir / "AloChat.exe"
    shutil.copy2(binary, launcher)
    shutil.copy2(root / "vendor/zalo-rust/LICENSE", dest_dir / "ZaloRust-MIT-LICENSE.txt")
    shutil.copy2(root / "THIRD_PARTY_NOTICES.md", dest_dir / "THIRD_PARTY_NOTICES.md")

    app_version = resolve_app_version(root)
    (dest_dir / "VERSION").write_text(f"{app_version}\n", encoding="utf-8")

    print(
        json.dumps(
            {
                "dir": str(dest_dir),
                "exe": str(launcher),
                "version": app_version,
                "build_mode": mode,
            }
        )
    )


if __name__ == "__main__":
    main()
