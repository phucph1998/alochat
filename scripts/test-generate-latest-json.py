#!/usr/bin/env python3
"""Tests for scripts/generate-latest-json.py."""

import hashlib
import importlib.util
import json
from pathlib import Path
import tempfile
import unittest


def load_module():
    path = Path(__file__).resolve().parent / "generate-latest-json.py"
    spec = importlib.util.spec_from_file_location("generate_latest_json", path)
    mod = importlib.util.module_from_spec(spec)
    assert spec and spec.loader
    spec.loader.exec_module(mod)
    return mod


class GenerateLatestJsonTests(unittest.TestCase):
    def test_generates_manifest_and_sha256sums_for_macos_and_windows(self) -> None:
        mod = load_module()
        with tempfile.TemporaryDirectory() as tmp:
            assets = Path(tmp)
            mac_zip = assets / "AloChat-macOS.zip"
            win_zip = assets / "AloChat-Windows.zip"
            mac_zip.write_bytes(b"mac-binary-zip-content")
            win_zip.write_bytes(b"win-binary-zip-content")

            manifest = mod.generate_manifest(
                version="v1.0.7",
                repo="phucph1998/alochat",
                assets_dir=assets,
                notes="Test release",
            )
            self.assertEqual(manifest["version"], "1.0.7")
            self.assertEqual(manifest["tag"], "v1.0.7")
            self.assertIn("macos", manifest["platforms"])
            self.assertIn("windows", manifest["platforms"])

            expected_mac_sha = hashlib.sha256(b"mac-binary-zip-content").hexdigest()
            self.assertEqual(manifest["platforms"]["macos"]["sha256"], expected_mac_sha)
            self.assertEqual(
                manifest["platforms"]["macos"]["url"],
                "https://github.com/phucph1998/alochat/releases/download/v1.0.7/AloChat-macOS.zip",
            )

            latest_file = json.loads((assets / "latest.json").read_text(encoding="utf-8"))
            self.assertEqual(latest_file["tag"], "v1.0.7")

            sums = (assets / "SHA256SUMS.txt").read_text(encoding="utf-8")
            self.assertIn(f"{expected_mac_sha}  AloChat-macOS.zip", sums)


if __name__ == "__main__":
    unittest.main()
