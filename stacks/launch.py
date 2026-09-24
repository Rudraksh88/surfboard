#!/usr/bin/env python3
"""Development launcher for the bounded Quickshell stacks UI."""
import argparse
import json
import os
import math
from pathlib import Path
import shutil


def tooltip_settings():
    """The dock's live `surfaces.tooltip` settings as JSON, so stack pills track
    the active preset. Read-only; empty when unavailable (QML falls back to the
    helper defaults)."""
    base = Path(os.environ.get("XDG_CONFIG_HOME") or Path.home() / ".config")
    try:
        with open(base / "surfboard" / "config.json", encoding="utf-8") as handle:
            return json.dumps(json.load(handle)["surfaces"]["tooltip"])
    except (OSError, ValueError, KeyError, TypeError):
        return ""


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--folder", type=Path, default=Path.home() / "Downloads")
    parser.add_argument("--view", choices=["fan", "grid"], default="fan")
    parser.add_argument("--limit", type=int)
    parser.add_argument("--pin-x", type=float, default=-1, help="Output-local logical anchor x")
    parser.add_argument("--bottom", type=int, default=90, help="Logical distance above screen bottom")
    parser.add_argument("--cache", type=Path)
    parser.add_argument("--capture", type=Path, help="Save a content-only PNG after opening")
    parser.add_argument("--timeout", type=int, default=0, help="Close after milliseconds (0: interactive)")
    parser.add_argument("--host", action="store_true", help="Read dock requests from stdin; reuse the helper")
    args = parser.parse_args()
    if args.limit is not None and not 1 <= args.limit <= 50:
        parser.error("--limit must be between 1 and 50")
    if args.bottom < 0 or args.timeout < 0:
        parser.error("--bottom and --timeout must be nonnegative")
    if not math.isfinite(args.pin_x):
        parser.error("--pin-x must be finite")
    repo = Path(__file__).resolve().parents[1]
    local = repo / "build/quickshell-local/src/quickshell"
    binary = os.environ.get("SURFBOARD_QUICKSHELL") or (str(local) if local.exists() else shutil.which("quickshell"))
    if not binary:
        parser.error("Quickshell 0.3.1 is required; see docs/stacks-plan.md")
    env = os.environ.copy()
    if args.host:
        env["SURFBOARD_STACK_HOST"] = "1"
    native = repo / "build/stacks-native"
    if not (native / "Surfboard/Stacks/Native/qmldir").is_file():
        parser.error("Build the native module with bash scripts/stacks-run.sh (see docs/stacks-plan.md)")
    env["QML_IMPORT_PATH"] = str(native) + (os.pathsep + env["QML_IMPORT_PATH"] if env.get("QML_IMPORT_PATH") else "")
    if not env.get("SURFBOARD_STACK_TOOLTIP"):
        env["SURFBOARD_STACK_TOOLTIP"] = tooltip_settings()
    env.update(SURFBOARD_STACK_FOLDER=str(args.folder.expanduser().absolute()),
               SURFBOARD_STACK_VIEW=args.view, SURFBOARD_STACK_X=str(args.pin_x),
               SURFBOARD_STACK_BOTTOM=str(args.bottom), SURFBOARD_STACK_TIMEOUT=str(args.timeout),
               SURFBOARD_STACK_LIMIT=str(args.limit or (50 if args.view == "grid" else 8)),
               SURFBOARD_STACK_BACKEND=str(repo / "stacks/folder.py"),
               SURFBOARD_STACK_CACHE=str(args.cache.absolute()) if args.cache else "",
               SURFBOARD_STACK_CAPTURE=str(args.capture.absolute()) if args.capture else "")
    # An older, hidden opening may still own an accepted file job or clipboard.
    os.execve(binary, [binary, "--path", str(repo / "stacks/ui/shell.qml")], env)


if __name__ == "__main__":
    main()
