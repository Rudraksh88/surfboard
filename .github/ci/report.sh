#!/usr/bin/env bash
# What one distribution's build used: the versions it built against and the
# packages it installed (by name, for docs/install.md), into the job's
# summary and report-<name>.md (kept as an artifact).
#
#   .github/ci/report.sh <name> arch|fedora|tumbleweed|debian|ubuntu

set -uo pipefail

name=${1:?which job}
family=${2:?which distribution}
ws=${GITHUB_WORKSPACE:-$PWD}
build=$ws/build/install
report=$ws/report-$name.md

cmake_version() { # package
    local file
    file=$(find /usr -name "$1ConfigVersion.cmake" -print -quit 2> /dev/null)
    [[ -n "$file" ]] && sed -n 's/^set(PACKAGE_VERSION "\([^"]*\)").*/\1/p' "$file" | head -n1
}

pc() { pkg-config --modversion "$1" 2> /dev/null; }

# The KWin this distribution ships, from its repository (not installed here).
kwin() {
    case "$family" in
        arch) pacman -Si kwin 2> /dev/null | sed -n 's/^Version *: //p' ;;
        fedora) dnf -q repoquery --latest-limit 1 --qf '%{version}\n' kwin 2> /dev/null | head -n1 ;;
        tumbleweed) zypper -n info kwin6 2> /dev/null | sed -n 's/^Version *: //p' ;;
        debian | ubuntu) apt-cache policy kwin-wayland 2> /dev/null | sed -n 's/^ *Candidate: //p' ;;
    esac
}

# Package names: Fedora's and openSUSE's lists ask by CMake and pkg-config
# name, so ask the package database which packages those were.
packages() {
    local item
    while IFS= read -r item; do
        if [[ "$item" == *"("* ]]; then
            rpm -q --whatprovides "$item" --qf '%{NAME}\n' > /dev/null 2>&1 \
                && rpm -q --whatprovides "$item" --qf '%{NAME}\n' | head -n1 \
                || printf '%s\n' "$item"
        else
            printf '%s\n' "$item"
        fi
    done < "$ws/report-packages.txt" | sort -u | tr '\n' ' '
}

row() { printf '| %s | %s |\n' "$1" "${2:--}"; }

{
    printf '### %s\n\n| | |\n| --- | --- |\n' "$name"
    row Qt "$(sed -n 's/.*"Qt6Core": "\([^"]*\)".*/\1/p' "$build/stacks-native/qt-versions.json" 2> /dev/null \
        || true; [[ -f "$build/stacks-native/qt-versions.json" ]] || cmake_version Qt6Core)"
    row "KDE Frameworks (KIO)" "$(cmake_version KF6KIO)"
    row LayerShellQt "$(cmake_version LayerShellQt)"
    row "Plasma Wayland protocols" "$(cmake_version PlasmaWaylandProtocols)"
    row GTK "$(pc gtk4)"
    row gtk4-layer-shell "$(pc gtk4-layer-shell-0)"
    row wayland-client "$(pc wayland-client)"
    row cairo "$(pc cairo)"
    row dav1d "$(pc dav1d)"
    row TurboJPEG "$(pc libturbojpeg)"
    row SQLite "$(pc sqlite3)"
    row Quickshell "$(quickshell --version 2> /dev/null | head -n1)"
    row "KWin (repository)" "$(kwin)"
    row Rust "$(cat "$ws/report-rust.txt" 2> /dev/null)"
    row CMake "$(cmake --version 2> /dev/null | head -n1)"
    printf '\nInstalled:\n\n```\n%s\n```\n' "$(packages)"
    if [[ -s "$ws/report-missing.txt" ]]; then
        printf '\nNot available:\n\n```\n%s\n```\n' "$(tr '\n' ' ' < "$ws/report-missing.txt")"
    fi
} > "$report"

cat "$report"
[[ -z "${GITHUB_STEP_SUMMARY:-}" ]] || cat "$report" >> "$GITHUB_STEP_SUMMARY"
