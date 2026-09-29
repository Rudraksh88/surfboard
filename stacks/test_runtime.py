"""Resource discovery must select one complete bundle; Quickshell is the system's."""
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest

from runtime import check_qt, installed_qt, resolve


class RuntimeTests(unittest.TestCase):
    def setUp(self):
        self.temporary = tempfile.TemporaryDirectory(prefix="surfboard runtime ")
        self.addCleanup(self.temporary.cleanup)
        self.root = Path(self.temporary.name)
        # The system Quickshell, found on PATH.
        self.binary = self.root / "bin/quickshell"
        self.binary.parent.mkdir()
        self.binary.touch(mode=0o755)
        self.environ = {"PATH": os.fspath(self.binary.parent)}

    def bundle(self, development=False):
        root = self.root / ("stacks" if development else "usr/lib/surfboard/stacks")
        if development:
            (self.root / "Cargo.toml").touch()
        imports = self.root / "build/stacks-native" if development else root / "qml"
        module = imports / "Surfboard/Stacks/Native"
        adapter = (self.root / "target/debug" if development else root.parent) / "surfboard-stack-folder"
        adapter.parent.mkdir(parents=True, exist_ok=True)
        adapter.touch(mode=0o755)
        files = [root / "ui/shell.qml", module / "qmldir",
                 module / "libstacks-nativeplugin.so",
                 (imports if development else module) / "libstacks-native.so"]
        for file in files:
            file.parent.mkdir(parents=True, exist_ok=True)
            file.touch()
        return root, imports

    def test_installed_bundle_is_relocatable_even_inside_a_checkout(self):
        (self.root / "Cargo.toml").touch()
        root, imports = self.bundle()
        paths = resolve(root, self.environ)
        self.assertEqual(paths["binary"], self.binary)
        self.assertEqual(paths["imports"], imports)
        self.assertEqual(paths["backend"], root.parent / "surfboard-stack-folder")

    def test_development_uses_checkout_files_with_the_system_quickshell(self):
        root, imports = self.bundle(development=True)
        paths = resolve(root, self.environ)
        self.assertEqual(paths["binary"], self.binary)
        self.assertEqual(paths["imports"], imports)
        self.assertEqual(paths["ui"], root / "ui/shell.qml")

    def test_the_folder_adapter_is_the_docks_sibling_or_the_build(self):
        root, _ = self.bundle(development=True)
        debug = self.root / "target/debug/surfboard-stack-folder"
        self.assertEqual(resolve(root, self.environ)["backend"], debug)
        release = self.root / "target/release/surfboard-stack-folder"
        release.parent.mkdir(parents=True)
        release.touch(mode=0o755)
        debug.unlink()
        self.assertEqual(resolve(root, self.environ)["backend"], release)
        # The dock names its own sibling, whichever build it is.
        named = self.root / "elsewhere/surfboard-stack-folder"
        named.parent.mkdir()
        named.touch(mode=0o755)
        self.assertEqual(resolve(root, dict(self.environ, SURFBOARD_STACK_BACKEND=os.fspath(named)))["backend"], named)
        named.chmod(0o644)
        with self.assertRaisesRegex(ValueError, "not executable: .*surfboard-stack-folder"):
            resolve(root, dict(self.environ, SURFBOARD_STACK_BACKEND=os.fspath(named)))
        release.unlink()
        with self.assertRaisesRegex(ValueError, "missing .*target/debug/surfboard-stack-folder"):
            resolve(root, self.environ)

    def test_missing_quickshell_asks_for_the_package(self):
        for development in (False, True):
            with self.subTest(development=development):
                root, _ = self.bundle(development)
                with self.assertRaisesRegex(ValueError, "install the quickshell package"):
                    resolve(root, {"PATH": os.fspath(self.root / "empty")})

    def test_missing_native_module_and_nonexecutable_override_are_actionable(self):
        root, imports = self.bundle()
        override = self.root / "custom quickshell"
        override.touch(mode=0o644)
        with self.assertRaisesRegex(ValueError, "not executable"):
            resolve(root, dict(self.environ, SURFBOARD_QUICKSHELL=os.fspath(override)))
        with self.assertRaisesRegex(ValueError, "missing .*absent"):
            resolve(root, dict(self.environ, SURFBOARD_QUICKSHELL=os.fspath(self.root / "absent")))
        (imports / "Surfboard/Stacks/Native/libstacks-native.so").unlink()
        with self.assertRaisesRegex(ValueError, "missing .*libstacks-native.so"):
            resolve(root, self.environ)

    def qt(self, version, manifest="6.11.1"):
        """Fake installed Qt libraries and the bundle's record of its build Qt."""
        root, _ = self.bundle()
        libraries = self.root / "lib"
        libraries.mkdir(exist_ok=True)
        for library in ("Qt6Core", "Qt6Quick", "Qt6WaylandClient"):
            (libraries / f"lib{library}.so.{version}").touch()
            link = libraries / f"lib{library}.so.6"
            link.unlink(missing_ok=True)
            link.symlink_to(f"lib{library}.so.{version}")
        (root / "qt-versions.json").write_text(json.dumps(
            {"Qt6Core": manifest, "Qt6Quick": manifest, "Qt6WaylandClient": manifest}))
        return root, dict(self.environ, LD_LIBRARY_PATH=os.fspath(libraries))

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
        environ["PATH"] += os.pathsep + os.environ.get("PATH", os.defpath)
        result = subprocess.run([sys.executable, os.fspath(root / "launch.py"), "--host"],
                                env=dict(os.environ, **environ), capture_output=True, text=True, timeout=10)
        self.assertEqual(result.returncode, 2)
        message = json.loads(result.stdout.splitlines()[0])
        self.assertEqual(message["event"], "failed")
        self.assertIn("Qt 6.12.0 is now installed", message["error"])

    def test_explicit_binary_override_preserves_bundle_resources(self):
        root, imports = self.bundle()
        override = self.root / "custom quickshell"
        override.touch(mode=0o755)
        paths = resolve(root, {"SURFBOARD_QUICKSHELL": os.fspath(override)})
        self.assertEqual(paths["binary"], override)
        self.assertEqual(paths["imports"], imports)


if __name__ == "__main__":
    unittest.main()
