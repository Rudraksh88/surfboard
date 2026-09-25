"""Resource discovery must select one complete bundle without system fallbacks."""
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

from runtime import check_qt, installed_qt, resolve


class RuntimeTests(unittest.TestCase):
    def setUp(self):
        self.temporary = tempfile.TemporaryDirectory(prefix="surfboard runtime ")
        self.addCleanup(self.temporary.cleanup)
        self.root = Path(self.temporary.name)

    def bundle(self, development=False):
        root = self.root / ("stacks" if development else "usr/lib/surfboard/stacks")
        if development:
            (self.root / "Cargo.toml").touch()
        imports = self.root / "build/stacks-native" if development else root / "qml"
        binary = self.root / "build/quickshell-local/src/quickshell" if development else root / "quickshell"
        module = imports / "Surfboard/Stacks/Native"
        files = [root / "folder.py", root / "previews.py", root / "video_previews.py",
                 root / "ui/shell.qml", binary, module / "qmldir",
                 module / "libstacks-nativeplugin.so",
                 (imports if development else module) / "libstacks-native.so"]
        for file in files:
            file.parent.mkdir(parents=True, exist_ok=True)
            file.touch()
        binary.chmod(0o755)
        return root, binary, imports

    def test_installed_bundle_is_relocatable_even_inside_a_checkout(self):
        (self.root / "Cargo.toml").touch()
        root, binary, imports = self.bundle()
        paths = resolve(root, {})
        self.assertEqual(paths["binary"], binary)
        self.assertEqual(paths["imports"], imports)
        self.assertEqual(paths["backend"], root / "folder.py")

    def test_development_selects_local_runtime(self):
        root, binary, imports = self.bundle(development=True)
        paths = resolve(root, {})
        self.assertEqual(paths["binary"], binary)
        self.assertEqual(paths["imports"], imports)

    def test_missing_binary_never_falls_back_to_system_quickshell(self):
        for development in (False, True):
            with self.subTest(development=development):
                root, binary, _ = self.bundle(development)
                binary.unlink()
                with patch("runtime.shutil.which", return_value="/usr/bin/quickshell") as which:
                    with self.assertRaisesRegex(ValueError, "missing .*quickshell"):
                        resolve(root, {})
                    which.assert_not_called()

    def test_missing_native_module_and_nonexecutable_binary_are_actionable(self):
        root, binary, imports = self.bundle()
        binary.chmod(0o644)
        with self.assertRaisesRegex(ValueError, "not executable"):
            resolve(root, {})
        binary.chmod(0o755)
        (imports / "Surfboard/Stacks/Native/libstacks-native.so").unlink()
        with self.assertRaisesRegex(ValueError, "missing .*libstacks-native.so"):
            resolve(root, {})

    def qt(self, version, manifest="6.11.1"):
        """Fake installed Qt libraries and the bundle's record of its build Qt."""
        root, _, _ = self.bundle()
        libraries = self.root / "lib"
        libraries.mkdir(exist_ok=True)
        for library in ("Qt6Core", "Qt6Quick", "Qt6WaylandClient"):
            (libraries / f"lib{library}.so.{version}").touch()
            link = libraries / f"lib{library}.so.6"
            link.unlink(missing_ok=True)
            link.symlink_to(f"lib{library}.so.{version}")
        (root / "qt-versions.json").write_text(json.dumps(
            {"Qt6Core": manifest, "Qt6Quick": manifest, "Qt6WaylandClient": manifest}))
        return root, {"LD_LIBRARY_PATH": os.fspath(libraries)}

    def test_qt_update_since_the_build_asks_for_a_rebuild(self):
        root, environ = self.qt("6.11.1")
        resolve(root, environ)
        root, environ = self.qt("6.11.2")
        with self.assertRaisesRegex(ValueError, r"rebuild.*Qt 6\.11\.1.*Qt 6\.11\.2"):
            resolve(root, environ)
        (root / "qt-versions.json").write_text("[")
        with self.assertRaisesRegex(ValueError, "unreadable qt-versions.json"):
            resolve(root, environ)
        (root / "qt-versions.json").unlink()
        resolve(root, environ)

    def test_unknown_installed_qt_is_not_reported_as_a_mismatch(self):
        root, _ = self.qt("6.11.1")
        empty = self.root / "empty"
        empty.mkdir()
        self.assertEqual(installed_qt("Qt6Core", [empty]), None)
        (empty / "libQt6Core.so.6").touch()  # unversioned file name
        self.assertEqual(installed_qt("Qt6Core", [empty]), None)
        check_qt(root / "qt-versions.json", [empty])

    def test_host_launch_reports_the_preflight_failure_to_the_dock(self):
        root, environ = self.qt("6.12.0")
        for name in ("launch.py", "runtime.py"):
            shutil.copy(Path(__file__).resolve().parent / name, root / name)
        result = subprocess.run([sys.executable, os.fspath(root / "launch.py"), "--host"],
                                env=dict(os.environ, **environ), capture_output=True, text=True, timeout=10)
        self.assertEqual(result.returncode, 2)
        message = json.loads(result.stdout.splitlines()[0])
        self.assertEqual(message["event"], "failed")
        self.assertIn("Qt 6.12.0 is now installed", message["error"])

    def test_explicit_binary_override_preserves_bundle_resources(self):
        root, binary, imports = self.bundle()
        override = self.root / "custom quickshell"
        binary.rename(override)
        paths = resolve(root, {"SURFBOARD_QUICKSHELL": os.fspath(override)})
        self.assertEqual(paths["binary"], override)
        self.assertEqual(paths["imports"], imports)


if __name__ == "__main__":
    unittest.main()
