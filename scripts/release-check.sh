#!/usr/bin/env bash
# Surfboard release gate: everything scriptable before a packaged release.
# Run from anywhere; manual acceptance items are printed at the end.

set -euo pipefail
cd "$(dirname "$0")/.."

echo "== host tests"
cargo test
echo "== frontend tests + production build"
(cd frontend && bun run test && bun run build)
echo "== stacks logic"
python3 -m unittest discover -s stacks -p 'test_*.py'
node --test stacks/fan-layout.test.cjs stacks/label-shape.test.cjs stacks/split-motion.test.cjs stacks/scroll-motion.test.cjs stacks/marks.test.cjs stacks/dock-libs.test.cjs
echo "== stacks native build + tests"
scripts/stacks-run.sh --check
ctest --test-dir build/stacks-native --output-on-failure
echo "== release build"
cargo build --release

echo "== artifacts"
for bin in surfboard surfboard-plate surfboard-tooltip surfboard-menu \
           surfboard-thumbnailer surfboard-klauncher surfboard-dialog \
           surfboard-stack-folder; do
  if [[ -x "target/release/$bin" ]]; then
    echo "  ok $bin"
  else
    echo "  MISSING target/release/$bin" >&2
    exit 1
  fi
done
[[ -f frontend/dist/index.html && -f frontend/dist/settings.html ]] \
  && echo "  ok frontend dist" || { echo "  MISSING frontend dist" >&2; exit 1; }

echo "== grant sanity"
# KWin matches a grant's Exec= against /proc/PID/exe. Local dev grants in
# ~/.local/share/applications SHADOW packaged ones in /usr/share/applications;
# after installing the package, remove the dev grants (install-desktop.sh
# writes them) or the packaged dock loses window management silently.
for entry in "${XDG_DATA_HOME:-$HOME/.local/share}"/applications/surfboard*.desktop; do
  [[ -e "$entry" ]] || continue
  echo "  local dev grant present: $entry -> $(grep -m1 '^Exec=' "$entry")"
done

cat <<'EOF'
== manual acceptance (run against the installed package)
  1. systemctl --user enable --now surfboard.service; dock appears.
  2. surfboard --check-wm             -> OK + live window identity fields.
  3. Hover a grouped icon             -> thumbnails (screencast grant works).
  4. Launch an app; systemctl --user list-units 'app-*' shows it in app.slice;
     /proc/<pid>/cgroup differs from the dock's.
  5. systemctl --user restart surfboard -> launched apps survive; dock returns.
  6. Launched window takes focus (activation token).
  7. Right-click menus: instant, Kvantum-styled; dock auto-hide resumes after
     the menu closes.
  8. Dock modes (dodge/auto-hide) behave; edge reveal works.
  9. Settings window opens; per-setting restore dots intact (config migrated).
 10. Build packaging/PKGBUILD; test with the checkout inaccessible and no
     SURFBOARD_QUICKSHELL / QML_IMPORT_PATH development overrides.
     /usr/bin/surfboard --stacks --check resolves only packaged paths.
 11. Folder pins: Fan/Grid open, image/video previews, Escape/close tile,
     native menus and drag-out. Reopen reuses the helper; missing FFmpeg keeps
     video icons. Repeat on a second output and after hot-unplug when available.
EOF
