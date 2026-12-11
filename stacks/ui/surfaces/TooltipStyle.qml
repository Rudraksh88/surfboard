pragma Singleton
import QtQuick
import Quickshell

// The dock icon tooltip's appearance, shared by every stack surface that must
// match it. Shape and outline values come from the dock's live
// `surfaces.tooltip` settings: the host sends them with an opening whenever
// they changed (shell.qml `applyStyle`), a standalone launch passes them as
// JSON in SURFBOARD_STACK_TOOLTIP. Fallbacks mirror the helper defaults in
// src/config.rs (`default_tooltip_*`). Label typography is fixed in the
// helper's CSS (`.tooltip-label` in src/bin/surfboard-tooltip.rs).
QtObject {
    id: style
    property var settings: {
        try { return JSON.parse(Quickshell.env("SURFBOARD_STACK_TOOLTIP") || "{}") || {}; }
        catch (_) { console.warn("SURFBOARD_STACK_TOOLTIP is not valid JSON; using tooltip defaults"); return {}; }
    }
    function value(key, fallback) {
        const v = settings[key];
        return v === undefined || v === null ? fallback : v;
    }
    function withAlpha(hex, alpha) {
        const c = Qt.color(hex);
        return Qt.rgba(c.r, c.g, c.b, alpha);
    }

    readonly property string outlineStyle: value("outline_style", "glass")
    // Glass uses its own body radius (config.rs `effective_radius`).
    readonly property real radius: outlineStyle === "glass" ? value("glass_radius", 16) : value("radius", 6)
    readonly property real cornerRatio: value("k", 0.6073)
    readonly property real arrowHeight: value("arrow_height", 0)
    readonly property real arrowHalfWidth: value("arrow_half", 8)
    readonly property real arrowShoulder: value("shoulder", 4.8)
    readonly property real arrowTipRadius: value("tip_radius", 3)
    readonly property real inset: value("inset", 1)
    readonly property real paddingX: value("padding_x", 16)
    readonly property real paddingY: value("padding_y", 7)
    readonly property color fillColor: withAlpha(value("background_color", "#D1D1D6"), value("background_opacity", 0.08))
    readonly property color outerOutlineColor: Qt.color(value("outer_outline_color", "#121212"))
    readonly property color innerOutlineColor: Qt.color(value("inner_outline_color", "#FFFFFF"))
    readonly property real glassDeepDepth: value("glass_deep_depth", 5.7)
    readonly property real glassDeepLight: value("glass_deep_light", 0.038)
    readonly property real glassRimDepth: value("glass_rim_depth", 0.8)
    readonly property real glassRimLight: value("glass_rim_light", 0.208)
    readonly property real glassOuterWidth: value("glass_outer_width", 1)
    readonly property real glassOuterOpacity: value("glass_outer_opacity", 0.32)
    readonly property bool glassOuterPlusDarker: value("glass_outer_plus_darker", true)
    readonly property real glassOuterCenterStrength: value("glass_outer_center_strength", 0.45)
    readonly property real glassOuterCornerReach: value("glass_outer_corner_reach", 0.3)

    // .tooltip-label: system-ui 14px, weight 550, 'opsz' 19, white at 0.85.
    readonly property string fontFamily: "system-ui"
    readonly property int fontPixelSize: 14
    readonly property int fontWeight: 550
    readonly property var fontVariableAxes: ({ "wght": 550, "opsz": 19 })
    readonly property color textColor: Qt.rgba(1, 1, 1, 0.85)
    // GTK rasterizes the helper's label through FreeType hinting.
    readonly property int textRenderType: Text.NativeRendering
}
