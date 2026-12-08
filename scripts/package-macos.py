#!/usr/bin/env python3
"""Package the integrated native Rust client; preserves upstream MIT attribution."""
import json
import os
from pathlib import Path
import plistlib
import shutil
import subprocess
import sys
import tempfile

root = Path(__file__).resolve().parent.parent
mode = sys.argv[1] if len(sys.argv) > 1 else "debug"
if mode not in ("debug", "release"):
    raise SystemExit("Usage: package-macos.py [debug|release]")
binary = root / "vendor/zalo-rust/target" / mode / "ZaloRust"
if not binary.is_file():
    raise SystemExit(f"Build the native client first: {binary}")
app = Path(os.environ.get("ALOCHAT_PACKAGE_DEST", os.environ.get("ZINGALO_PACKAGE_DEST", str(root / "dist/AloChat.app"))))
macos = app / "Contents/MacOS"
resources = app / "Contents/Resources"
macos.mkdir(parents=True, exist_ok=True)
resources.mkdir(parents=True, exist_ok=True)
# A native CFBundleExecutable is required by UserNotifications and LaunchServices.
launcher = macos / "AloChat"
shutil.copy2(binary, launcher)
launcher.chmod(0o755)
shutil.copy2(root / "vendor/zalo-rust/LICENSE", resources / "ZaloRust-MIT-LICENSE.txt")
shutil.copy2(root / "THIRD_PARTY_NOTICES.md", resources / "THIRD_PARTY_NOTICES.md")
for stale in (macos / "ZingAlo", resources / "ZingAlo.icns", resources / "zingalo-native"):
    if stale.exists():
        stale.unlink()
# macOS notifications/Finder use the bundle icon, not egui's window icon.
icon_source = root / "vendor/zalo-rust/crates/zalo-app/assets/zalo_rust.ico"
with tempfile.TemporaryDirectory(prefix="alochat-icon-") as icon_tmp:
    icon_tmp = Path(icon_tmp)
    source_png = icon_tmp / "source.png"
    subprocess.run(["/usr/bin/sips", "-s", "format", "png", str(icon_source), "--out", str(source_png)], check=True, capture_output=True)
    iconset = icon_tmp / "AloChat.iconset"
    iconset.mkdir()
    for size in (16, 32, 128, 256, 512):
        for scale in (1, 2):
            pixels = str(size * scale)
            filename = f"icon_{size}x{size}" + ("@2x" if scale == 2 else "") + ".png"
            subprocess.run(["/usr/bin/sips", "-z", pixels, pixels, str(source_png), "--out", str(iconset / filename)], check=True, capture_output=True)
    subprocess.run(["/usr/bin/iconutil", "-c", "icns", str(iconset), "-o", str(resources / "AloChat.icns")], check=True)
import re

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

app_version = resolve_app_version(root)
info = {
    "CFBundleDisplayName": "AloChat", "CFBundleName": "AloChat",
    "CFBundleIdentifier": "io.github.alochat.desktop", "CFBundleExecutable": "AloChat",
    "CFBundlePackageType": "APPL", "CFBundleShortVersionString": app_version,
    "CFBundleVersion": "6", "AloChatBuildConfiguration": mode, "CFBundleIconFile": "AloChat.icns", "CFBundleIconName": "AloChat", "LSMinimumSystemVersion": "14.0",
    "NSHighResolutionCapable": True,
    "NSMicrophoneUsageDescription": "Ghi âm tin nhắn và gọi thoại khi bạn chọn chức năng ghi âm hoặc gọi.",
    "NSCameraUsageDescription": "Sử dụng camera khi bạn thực hiện cuộc gọi video.",
    "NSHumanReadableCopyright": "AloChat (Community MIT); includes ZaloRust © 2026 PhamTriHien (MIT).",
}
(app / "Contents/Info.plist").write_bytes(plistlib.dumps(info))
subprocess.run(["codesign", "--force", "--sign", "-", str(launcher)], check=True)
subprocess.run(["codesign", "--force", "--sign", "-", str(app)], check=True)
subprocess.run(["codesign", "--verify", "--deep", "--strict", str(app)], check=True)

# Clean up bulky incremental/example build caches after packaging to prevent disk bloat
target_dir = root / "vendor/zalo-rust/target"
cleaned = []
for sub in ("debug/incremental", "release/incremental", "debug/examples", "release/examples"):
    p = target_dir / sub
    if p.exists():
        shutil.rmtree(p, ignore_errors=True)
        cleaned.append(str(p.relative_to(root)))

print(json.dumps({
    "app": str(app),
    "build_mode": mode,
    "signing": "ad-hoc local build",
    "notarized": False,
    "cleaned": cleaned,
}))
