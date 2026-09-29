"""Resolve one complete stacks runtime; never mix checkout and installed files.
Quickshell itself is the system package in both cases."""
import json
import os
from pathlib import Path
import shutil


def backend(root, development, environ):
    """The folder adapter binary: the one the dock names (its own sibling),
    else the package's, else a checkout's build (debug first)."""
    if environ.get("SURFBOARD_STACK_BACKEND"):
        return Path(environ["SURFBOARD_STACK_BACKEND"])
    if not development:
        return root.parent / "surfboard-stack-folder"
    builds = [root.parent / "target" / profile / "surfboard-stack-folder" for profile in ("debug", "release")]
    return next((build for build in builds if build.is_file()), builds[0])


def resolve(root, environ):
    root = Path(root).resolve()
    development = root.name == "stacks" and (root.parent / "Cargo.toml").is_file()
    native = root.parent / "build/stacks-native" if development else root / "qml"
    command = environ.get("SURFBOARD_QUICKSHELL") or "quickshell"
    found = shutil.which(command, path=environ.get("PATH", os.defpath))
    if not found and os.sep not in command:
        raise ValueError("Quickshell is not installed; install the quickshell package")
    binary = Path(found or command).absolute()
    paths = {"binary": binary, "imports": native, "backend": backend(root, development, environ),
             "ui": root / "ui/shell.qml"}
    required = [binary, paths["backend"], paths["ui"],
                native / "Surfboard/Stacks/Native/qmldir", native / "Surfboard/Stacks/Native/libstacks-nativeplugin.so",
                (root.parent / "build/stacks-native/libstacks-native.so") if development
                else native / "Surfboard/Stacks/Native/libstacks-native.so"]
    for path in required:
        if not path.is_file():
            raise ValueError(f"Stacks runtime is incomplete: missing {path}")
    for program in (binary, paths["backend"]):
        if not os.access(program, os.X_OK):
            raise ValueError(f"Stacks runtime is not executable: {program}")
    if not development:
        library_dirs = [d for d in environ.get("LD_LIBRARY_PATH", "").split(os.pathsep) if d] + ["/usr/lib"]
        check_qt(root / "qt-versions.json", library_dirs)
    return paths


def check_qt(manifest, library_dirs):
    """The bundle uses private Qt APIs, which only hold for the Qt it was built with."""
    if not manifest.is_file():
        return
    try:
        built = json.loads(manifest.read_text())
        built = {str(library): str(version) for library, version in built.items()}
    except (OSError, ValueError, AttributeError) as error:
        raise ValueError(f"Stacks runtime has an unreadable {manifest.name}: {error}") from None
    for library, version in built.items():
        found = installed_qt(library, library_dirs)
        if found is not None and found != version:
            raise ValueError(f"Folder stacks need a rebuild: surfboard was built with Qt {version}, "
                             f"and Qt {found} is now installed.")


def installed_qt(library, library_dirs):
    """The version suffix of the file the loader would pick, e.g. libQt6Core.so.6.11.1."""
    for directory in library_dirs:
        path = Path(directory) / f"lib{library}.so.6"
        if path.exists():
            name = path.resolve().name
            prefix = f"lib{library}.so."
            version = name[len(prefix):] if name.startswith(prefix) else ""
            # An unversioned file name says nothing; don't report a false mismatch.
            return version if version.count(".") >= 2 else None
    return None
