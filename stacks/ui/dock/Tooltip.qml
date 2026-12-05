// The name tooltip (docs/qml-dock-parity.md section 5c): the native helper
// draws it; this measures the text as the page's hidden element did and sends
// the box, hidden while the thumbnail popup is up or a stack or a menu covers
// that part of the band.
import QtQuick
import "lib/tooltip-zones.mjs" as Zones
import "lib/tooltip-shape.mjs" as Shape

Item {
    id: tooltip
    required property var dock
    required property var magnifier
    required property var popups
    required property var menus

    property string lastSent: ""
    property int index: -1
    property real nearestX: 0

    // The page measures in weight 660, in system-ui (Adwaita Sans on the user's
    // system, rig and live). Plain `font.weight` matches the page's widths within
    // 0.1 px for it; for a variable font whose named instances Qt does not match
    // (GitLab Sans live: 600/660/700 all measured Regular) only the wght axis
    // reaches 660, which in turn is 0.3 px narrow for Adwaita Sans. The wider of
    // the two holds in every case measured. No opsz: the CSS 'opsz' 19 changed
    // no page width.
    TextMetrics {
        id: metrics
        font.family: tooltip.dock.systemFont || Qt.application.font.family
        font.pixelSize: 14
        font.weight: 660
        font.letterSpacing: -0.2
    }
    TextMetrics {
        id: axisMetrics
        font.family: metrics.font.family
        font.pixelSize: 14
        font.weight: 660
        font.letterSpacing: -0.2
        font.variableAxes: ({ "wght": 660 })
    }

    // The tile nearest the cursor and its x from the resting plate's left.
    function set(nearest, at) {
        index = nearest;
        nearestX = at;
        refresh();
    }

    function hide() {
        if (lastSent === "0") return;
        lastSent = "0";
        dock.send({ type: "tooltip", visible: false, cx: 0, w: 1, h: 1, bottom: 0, name: "" });
    }

    function refresh() {
        const tile = index >= 0 ? dock.displayTiles[index] : null;
        const name = tile && tile.kind !== "separator" ? (tile.name || "") : "";
        if (popups.thumbs || !dock.startupDone || !magnifier.hoverInside || !name) {
            hide();
            return;
        }
        const pad = dock.surfaceSettings.tooltip || {};
        const padX = pad.padding_x === undefined ? 15 : pad.padding_x;
        const padY = pad.padding_y === undefined ? 6 : pad.padding_y;
        metrics.text = name;
        axisMetrics.text = name;
        const textWidth = Math.max(metrics.advanceWidth, axisMetrics.advanceWidth);
        const offsetWidth = Math.round(textWidth + 2 * padX);
        const h = Math.max(1, Math.ceil(18 + 2 * padY));
        // Short names widen to the narrowest box that keeps the tooltip's
        // shape (lib/tooltip-shape.mjs); the name stays centred.
        const w = Math.min(340, Math.max(Shape.tooltipMinWidth(pad, h), Math.ceil(offsetWidth + 4)));
        const cx = Math.round(nearestX - dock.plateWidth / 2);
        if (Zones.tooltipOverlapsSpan(cx, w, popups.stackZone) || Zones.tooltipObstructed(cx, w, menus.zone)) {
            hide();
            return;
        }
        const bottom = dock.tooltipAnchorBottom;
        const key = `1:${cx}:${w}:${h}:${bottom}:${name}`;
        if (key === lastSent) return;
        lastSent = key;
        dock.send({ type: "tooltip", visible: true, cx: cx, w: w, h: h, bottom: bottom, name: name });
    }
}
