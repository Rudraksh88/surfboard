#!/usr/bin/env python3
"""Launch the bounded stacks UI from a checkout or an installed runtime bundle."""
import argparse
import json
import os
import math
from pathlib import Path
from runtime import resolve


def standalone_style():
    """The dock's saved style for a standalone launch, as JSON strings: the
    tooltip's `surfaces.tooltip` (pills, the Grid's arrow) and the Grid
    panel's glass (`stacks.grid.glass`, or the plate's `surfaces.plate` while it
    matches the plate). Read-only; empty when unavailable (QML falls back to the
    dock's defaults). Hosted, the dock sends these with the first opening."""
    base = Path(os.environ.get("XDG_CONFIG_HOME") or Path.home() / ".config")
    try:
        with open(base / "surfboard" / "config.json", encoding="utf-8") as handle:
            config = json.load(handle)
    except (OSError, ValueError):
        return {}
    style = {}
    try:
        style["tooltip"] = json.dumps(config["surfaces"]["tooltip"])
    except (KeyError, TypeError):
        pass
    try:
        glass = ((config.get("stacks") or {}).get("grid") or {}).get("glass")
        style["plate"] = json.dumps(glass or config["surfaces"]["plate"])
    except (AttributeError, KeyError, TypeError):
        pass
    return style


def state_file():
    """Where the stacks UI keeps small state across runs (the Grid subtitle
    mode). Empty when the directory cannot be created: nothing is saved."""
    base = Path(os.environ.get("XDG_STATE_HOME") or Path.home() / ".local/state") / "surfboard"
    try:
        base.mkdir(parents=True, exist_ok=True)
    except OSError:
        return ""
    return str(base / "stacks.json")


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
    parser.add_argument("--check", action="store_true", help="Validate runtime files and print their resolved paths")
    args = parser.parse_args()
    if args.limit is not None and not 1 <= args.limit <= 50:
        parser.error("--limit must be between 1 and 50")
    if args.bottom < 0 or args.timeout < 0:
        parser.error("--bottom and --timeout must be nonnegative")
    if not math.isfinite(args.pin_x):
        parser.error("--pin-x must be finite")
    try:
        paths = resolve(Path(__file__).resolve().parent, os.environ)
    except ValueError as error:
        if args.host:
            # The dock shows this reason instead of a generic startup failure.
            print(json.dumps({"event": "failed", "error": str(error)}), flush=True)
        parser.error(str(error))
    if args.check:
        print(json.dumps({key: str(value) for key, value in paths.items()}))
        return
    env = os.environ.copy()
    if args.host:
        env["SURFBOARD_STACK_HOST"] = "1"
    env["QML_IMPORT_PATH"] = str(paths["imports"]) + (os.pathsep + env["QML_IMPORT_PATH"] if env.get("QML_IMPORT_PATH") else "")
    env["QS_APP_ID"] = "surfboard-stacks"
    if not env.get("SURFBOARD_STACK_STATE"):
        env["SURFBOARD_STACK_STATE"] = state_file()
    if not args.host:
        saved = standalone_style()
        for name in ("tooltip", "plate"):
            key = "SURFBOARD_STACK_" + name.upper()
            if not env.get(key):
                env[key] = saved.get(name, "")
    env.update(SURFBOARD_STACK_FOLDER=str(args.folder.expanduser().absolute()),
               SURFBOARD_STACK_VIEW=args.view, SURFBOARD_STACK_X=str(args.pin_x),
               SURFBOARD_STACK_BOTTOM=str(args.bottom), SURFBOARD_STACK_TIMEOUT=str(args.timeout),
               SURFBOARD_STACK_LIMIT=str(args.limit or (50 if args.view == "grid" else 8)),
               SURFBOARD_STACK_BACKEND=str(paths["backend"]),
               SURFBOARD_STACK_CACHE=str(args.cache.absolute()) if args.cache else "",
               SURFBOARD_STACK_CAPTURE=str(args.capture.absolute()) if args.capture else "")
    # An older, hidden opening may still own an accepted file job or clipboard.
    os.execve(paths["binary"], [str(paths["binary"]), "--path", str(paths["ui"])], env)


if __name__ == "__main__":
    main()
