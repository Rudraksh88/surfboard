#!/usr/bin/env bash
# Keep compositor-wide effects from overriding surfboard-dialog's own shape,
# blur region, and animations. Safe to run repeatedly.

set -euo pipefail

GROUP="Effect-better-blur-dx"

command -v kreadconfig6 >/dev/null || {
    echo "kreadconfig6 not found" >&2
    exit 1
}
command -v kwriteconfig6 >/dev/null || {
    echo "kwriteconfig6 not found" >&2
    exit 1
}

backup="$HOME/.config/kwinrc.bak-surfboard-dialog"
[[ -e "$backup" ]] || cp "$HOME/.config/kwinrc" "$backup"
echo "kwinrc backed up to $backup"

# WindowClasses is Better Blur DX's exclusion list when BlurNonMatching=true.
# The card supplies its exact squircle region itself; force-blurring its full
# rectangular surface would frost the transparent shadow margin. The backdrop
# must remain unblurred altogether.
classes=$(kreadconfig6 --file kwinrc --group "$GROUP" --key WindowClasses)
for class in surfboard-dialog surfboard-dialog-dim; do
    if ! printf '%s' "$classes" | grep -qx "$class"; then
        classes="$classes"$'\n'"$class"
        echo "added $class to WindowClasses (force-blur exclusions)"
    fi
done
kwriteconfig6 --file kwinrc --group "$GROUP" --key WindowClasses "$classes"

# Remove an obsolete force-shape override if an earlier dialog setup left one.
# The client-supplied QRegion is the sole blur geometry now.
overrides=$(kreadconfig6 --file kwinrc --group "$GROUP" --key WindowOverrides)
if printf '%s' "$overrides" | grep -q '^surfboard-dialog'; then
    kwriteconfig6 --file kwinrc --group "$GROUP" --key WindowOverrides \
        "$(printf '%s' "$overrides" | grep -v '^surfboard-dialog' || true)"
    echo "removed obsolete surfboard-dialog override rules"
fi

# These layer surfaces report managed + normalWindow, so kinetic_scale's
# catch-all matcher otherwise animates both and temporarily force-blurs the
# card's whole rectangular surface. This third-party patch is best-effort and
# retains the reference script's guarded-anchor and backup behavior.
scale_js="$HOME/.local/share/kwin/effects/kinetic_scale/contents/code/main.js"
if [[ -f "$scale_js" ]] \
    && { ! grep -q 'surfboard-dialog surfboard-dialog' "$scale_js" \
         || ! grep -q 'surfboard-dialog-dim surfboard-dialog-dim' "$scale_js"; }; then
    if grep -q '"spectacle org.kde.spectacle", // wayland' "$scale_js"; then
        [[ -e "$scale_js.bak-surfboard-dialog" ]] \
            || cp "$scale_js" "$scale_js.bak-surfboard-dialog"
        sed -i '/"surfboard-dialog surfboard-dialog",/d' "$scale_js"
        sed -i '/"surfboard-dialog-dim surfboard-dialog-dim",/d' "$scale_js"
        sed -i 's|"spectacle org.kde.spectacle", // wayland|&\n\n    // surfboard-dialog animates both surfaces itself; kinetic_scale would also\n    // force blur onto the card whole window while its animation runs.\n    "surfboard-dialog surfboard-dialog",\n    "surfboard-dialog-dim surfboard-dialog-dim",|' "$scale_js"
        echo "blacklisted surfboard-dialog and surfboard-dialog-dim in kinetic_scale"
        qdbus6 org.kde.KWin /Effects \
            org.kde.kwin.Effects.unloadEffect kinetic_scale >/dev/null 2>&1 || true
        qdbus6 org.kde.KWin /Effects \
            org.kde.kwin.Effects.loadEffect kinetic_scale >/dev/null 2>&1 || true
    else
        echo "kinetic_scale present but its blacklist looks different — skipping" >&2
    fi
fi

# Matching here is a case-insensitive substring, so the card class also covers
# surfboard-dialog-dim. Without it, the effect paints a window-rect outline in
# the card's transparent shadow margin.
if kreadconfig6 --file kwinrc --group Round-Corners \
    --key Exclusions >/dev/null 2>&1; then
    corner_ex=$(kreadconfig6 --file kwinrc --group Round-Corners --key Exclusions)
    if ! printf '%s' "$corner_ex" | tr ',' '\n' | grep -qix 'surfboard-dialog'; then
        kwriteconfig6 --file kwinrc --group Round-Corners --key Exclusions \
            "${corner_ex:+$corner_ex,}surfboard-dialog"
        echo "added surfboard-dialog to [Round-Corners] Exclusions"
        qdbus6 org.kde.KWin /Effects \
            org.kde.kwin.Effects.unloadEffect kwin4_effect_shapecorners \
            >/dev/null 2>&1 || true
        qdbus6 org.kde.KWin /Effects \
            org.kde.kwin.Effects.loadEffect kwin4_effect_shapecorners \
            >/dev/null 2>&1 || true
    fi
fi

# KWin reconfigure does not make these effects re-read their keys.
qdbus6 org.kde.KWin /Effects \
    org.kde.kwin.Effects.unloadEffect better_blur_dx >/dev/null 2>&1 || true
qdbus6 org.kde.KWin /Effects \
    org.kde.kwin.Effects.loadEffect better_blur_dx >/dev/null 2>&1 || true
echo "reloaded better_blur_dx"
