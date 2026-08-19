#!/usr/bin/env bash
# Drive surfboard-dialog on its own — no dock, no cargo, no makepkg.
#
#   scripts/dialog-preview.sh                 # build the helper, show a demo card
#   scripts/dialog-preview.sh --no-build      # QML-only edit: just restart
#   scripts/dialog-preview.sh --reject "Theme icon 'foo' was not found"
#   scripts/dialog-preview.sh --spec my.json  # your own spec line
#
# QML is loaded from dialog/qml/ (SURFBOARD_DIALOG_QML_DIR), so cosmetic edits
# need no compile at all — re-run with --no-build. Only main.cpp, the shader or
# a new .qml file being added to CMakeLists need the (2-second) cmake build.
#
# The script answers the protocol the way the host would: a submit is accepted
# (or rejected with --reject, to see the error line and shake), and a cancel
# ends the session. The card never dismisses on focus loss, so screenshotting or
# alt-tabbing while it is up is safe.

set -euo pipefail
cd "$(dirname "$0")/.."
ROOT=$PWD

BUILD_DIR=${SURFBOARD_DIALOG_BUILD:-$ROOT/build/dialog}
SPEC_FILE=""
REJECT=""
BUILD=1
LIVE_QML=1
KEEP=0
TITLE='Edit “Firefox”'
NAME_VALUE="Firefox"
ICON_PREVIEW="firefox"
FOCUS="name"

usage() {
    sed -n '2,20p' "$0" | sed 's/^# \?//'
    exit 0
}

while [[ $# -gt 0 ]]; do
    case "$1" in
        --no-build) BUILD=0 ;;
        --build-only) BUILD=1; KEEP=-1 ;;
        --no-live) LIVE_QML=0 ;;
        --keep) KEEP=1 ;;
        --spec) SPEC_FILE=${2:?--spec needs a file}; shift ;;
        --reject) REJECT=${2:?--reject needs a message}; shift ;;
        --title) TITLE=${2:?--title needs a string}; shift ;;
        --name) NAME_VALUE=${2:?--name needs a string}; shift ;;
        --icon) ICON_PREVIEW=${2:?--icon needs a theme name, path or data URI}; shift ;;
        --focus) FOCUS=${2:?--focus needs name or icon}; shift ;;
        -h|--help) usage ;;
        *) echo "unknown option: $1" >&2; exit 2 ;;
    esac
    shift
done

if [[ $BUILD -eq 1 ]]; then
    cmake -S "$ROOT/dialog" -B "$BUILD_DIR" -DCMAKE_BUILD_TYPE=Release >/dev/null
    cmake --build "$BUILD_DIR" --parallel >/dev/null
fi
if [[ $KEEP -eq -1 ]]; then echo "built $BUILD_DIR/surfboard-dialog"; exit 0; fi

BIN=$BUILD_DIR/surfboard-dialog
[[ -x $BIN ]] || { echo "no helper at $BIN — run without --no-build" >&2; exit 1; }

TOKEN="d-preview-$$"
if [[ -n $SPEC_FILE ]]; then
    SPEC=$(tr -d '\n' < "$SPEC_FILE")
else
    # The host sends resolved data URIs for the previews; a theme name renders
    # through the same Kirigami.Icon path and keeps the demo spec readable.
    SPEC=$(TOKEN="$TOKEN" TITLE="$TITLE" NAME_VALUE="$NAME_VALUE" \
           ICON_PREVIEW="$ICON_PREVIEW" FOCUS="$FOCUS" python3 - <<'PY'
import json, os
print(json.dumps({
    "token": os.environ["TOKEN"],
    "offsetX": 0, "bottom": 140,
    "title": os.environ["TITLE"],
    "focus": os.environ["FOCUS"],
    "okLabel": "Save", "cancelLabel": "Cancel",
    "fields": [
        {"type": "text", "id": "name", "label": "Name",
         "value": os.environ["NAME_VALUE"], "placeholder": os.environ["NAME_VALUE"]},
        {"type": "icon", "id": "icon", "label": "Icon",
         "preview": os.environ["ICON_PREVIEW"],
         "defaultPreview": os.environ["ICON_PREVIEW"],
         "override": None},
    ],
}))
PY
)
fi

WORK=$(mktemp -d)
FIFO=$WORK/ctl
mkfifo "$FIFO"
cleanup() {
    exec 3>&- 2>/dev/null || true
    [[ -n ${HELPER_PID:-} ]] && kill "$HELPER_PID" 2>/dev/null || true
    rm -rf "$WORK"
}
trap cleanup EXIT INT TERM

if [[ $LIVE_QML -eq 1 ]]; then export SURFBOARD_DIALOG_QML_DIR="$ROOT/dialog/qml"; fi

echo "helper: $BIN"
if [[ $LIVE_QML -eq 1 ]]; then echo "qml:    $ROOT/dialog/qml (live — no rebuild for .qml edits)"; fi
echo "submit: $([[ -n $REJECT ]] && echo "reject \"$REJECT\"" || echo accept)"
echo

# Hold the control end open so the helper never sees EOF between our lines.
# Read-write (3<>) rather than write-only: opening a FIFO for writing blocks
# until a reader arrives, which would deadlock against the helper we have not
# started yet.
"$BIN" < "$FIFO" > "$WORK/out" 2>"$WORK/err" &
HELPER_PID=$!
exec 3<>"$FIFO"
printf '%s\n' "$SPEC" >&3

# The helper's stdout is the host's input: answer submits, stop on cancel.
# `tail --pid` ends the read loop when the helper exits on its own.
while IFS= read -r line; do
    echo "-> $line"
    token=$(sed -n 's/.*"token":"\([^"]*\)".*/\1/p' <<<"$line")
    case "$line" in
        *'"action":"submit"'*)
            if [[ -n $REJECT ]]; then
                printf '{"op":"reject","token":"%s","message":"%s"}\n' "$token" "$REJECT" >&3
                echo "<- reject"
            else
                printf '{"op":"accept","token":"%s"}\n' "$token" >&3
                echo "<- accept"
                [[ $KEEP -eq 1 ]] || break
            fi
            ;;
        *'"action":"cancel"'*)
            [[ $KEEP -eq 1 ]] || break
            ;;
    esac
done < <(tail -n +1 -f "$WORK/out" --pid="$HELPER_PID" 2>/dev/null)

if [[ -s $WORK/err ]]; then echo; echo "helper stderr:"; cat "$WORK/err"; fi
exit 0
