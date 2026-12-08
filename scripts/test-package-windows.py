"""Exercise Windows packaging in an isolated fixture, without touching live files."""
import json
import os
import pathlib
import shutil
import subprocess
import sys
import tempfile
import unittest


class WindowsPackagingTest(unittest.TestCase):
    def test_windows_bundle_contents_and_version(self):
        with tempfile.TemporaryDirectory(prefix="alochat-win-pkg-") as tmp:
            root = pathlib.Path(tmp)
            (root / "scripts").mkdir()
            script = root / "scripts/package-windows.py"
            shutil.copy2(pathlib.Path(__file__).with_name("package-windows.py"), script)

            target = root / "vendor/zalo-rust/target/release"
            target.mkdir(parents=True)
            (target / "ZaloRust.exe").write_bytes(b"MZ_FIXTURE_EXE")
            (root / "vendor/zalo-rust/LICENSE").write_text("fixture license", encoding="utf-8")
            (root / "THIRD_PARTY_NOTICES.md").write_text("fixture notices", encoding="utf-8")

            env = os.environ.copy()
            env["ALOCHAT_VERSION"] = "v1.2.3"
            packaged = subprocess.run(
                [sys.executable, str(script), "release"],
                capture_output=True,
                text=True,
                env=env,
            )
            self.assertEqual(packaged.returncode, 0, packaged.stderr)
            info = json.loads(packaged.stdout)
            self.assertEqual(info["version"], "1.2.3")
            self.assertEqual(info["build_mode"], "release")

            out_dir = root / "dist/AloChat-Windows"
            self.assertEqual((out_dir / "AloChat.exe").read_bytes(), b"MZ_FIXTURE_EXE")
            self.assertEqual((out_dir / "VERSION").read_text(encoding="utf-8").strip(), "1.2.3")
            self.assertTrue((out_dir / "ZaloRust-MIT-LICENSE.txt").is_file())
            self.assertTrue((out_dir / "THIRD_PARTY_NOTICES.md").is_file())


if __name__ == "__main__":
    unittest.main()
