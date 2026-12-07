"""Exercise packaging in an isolated fixture, without touching the live app/profile."""
import pathlib
import plistlib
import shutil
import subprocess
import tempfile
import unittest


class MacPackagingTest(unittest.TestCase):
    def test_bundle_executable_is_native_and_keeps_identity(self):
        with tempfile.TemporaryDirectory(prefix="zingalo-package-") as tmp:
            root = pathlib.Path(tmp)
            (root / "scripts").mkdir()
            script = root / "scripts/package-macos.py"
            shutil.copy2(pathlib.Path(__file__).with_name("package-macos.py"), script)
            target = root / "vendor/zalo-rust/target/debug"
            target.mkdir(parents=True)
            source = root / "main.c"
            source.write_text("int main(void) { return 0; }\n")
            subprocess.run(["/usr/bin/clang", str(source), "-o", str(target / "ZaloRust")], check=True)
            assets = root / "vendor/zalo-rust/crates/zalo-app/assets"
            assets.mkdir(parents=True)
            shutil.copy2(pathlib.Path(__file__).resolve().parent.parent / "vendor/zalo-rust/crates/zalo-app/assets/zalo_rust.ico", assets / "zalo_rust.ico")
            (root / "vendor/zalo-rust/LICENSE").write_text("fixture license")
            (root / "THIRD_PARTY_NOTICES.md").write_text("fixture notices")
            packaged = subprocess.run(["python3", str(script), "debug"], capture_output=True, text=True)
            self.assertEqual(packaged.returncode, 0, packaged.stderr)
            app = root / "dist/AloChat.app/Contents"
            info = plistlib.loads((app / "Info.plist").read_bytes())
            exe = app / "MacOS" / info["CFBundleExecutable"]
            self.assertIn(exe.read_bytes()[:4], [b"\xcf\xfa\xed\xfe", b"\xca\xfe\xba\xbe"],
                          "UserNotifications must see the actual Mach-O as the bundle executable")
            self.assertEqual(info["CFBundleIdentifier"], "io.github.alochat.desktop")
            self.assertEqual(info["AloChatBuildConfiguration"], "debug")
            self.assertIn("CFBundleIconFile", info, "macOS notifications need a declared bundle icon")
            icon = app / "Resources" / info["CFBundleIconFile"]
            self.assertEqual(icon.read_bytes()[:4], b"icns")
            self.assertEqual(info.get("CFBundleIconName"), icon.stem,
                             "Modern macOS icon lookup needs the declared icon resource name")
            extracted = root / "extracted.iconset"
            subprocess.run(["/usr/bin/iconutil", "-c", "iconset", str(icon), "-o", str(extracted)], check=True)
            self.assertTrue((extracted / "icon_32x32@2x.png").is_file())
            self.assertTrue((extracted / "icon_256x256.png").is_file())
            subprocess.run([str(exe)], check=True)
            subprocess.run(["/usr/bin/codesign", "--verify", "--deep", "--strict", str(app.parent)], check=True)


if __name__ == "__main__":
    unittest.main()
