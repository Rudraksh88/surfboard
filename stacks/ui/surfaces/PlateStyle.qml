pragma Singleton
import QtQuick
import Quickshell

// The Grid panel's glass: the dock plate's `surfaces.plate` settings, or the
// Grid's own (`stacks.grid.glass`) once it leaves Match dock plate. The host
// sends the resolved values with an opening whenever they changed (shell.qml
// `applyStyle`); a standalone launch passes them as JSON in
// SURFBOARD_STACK_PLATE. Fallbacks mirror the plate defaults in src/config.rs
// (`default_plate_*`, `default_glass_*`).
QtObject {
    id: style
    property var settings: {
        try { return JSON.parse(Quickshell.env("SURFBOARD_STACK_PLATE") || "{}") || {}; }
        catch (_) { console.warn("SURFBOARD_STACK_PLATE is not valid JSON; using plate defaults"); return {}; }
    }
    function value(key, fallback) {
        const v = settings[key];
        return v === undefined || v === null ? fallback : v;
    }

    readonly property string outlineStyle: value("outline_style", "dual")
    readonly property real radius: value("radius", 28)
    readonly property real cornerRatio: value("k", 0.8)
    readonly property color fillColor: TooltipStyle.withAlpha(value("background_color", "#000000"),
        value("background_opacity", 0.3))
    readonly property color outerOutlineColor: Qt.color(value("outer_outline_color", "#121212"))
    readonly property color innerOutlineColor: Qt.color(value("inner_outline_color", "#FFFFFF"))
    readonly property real glassDeepDepth: value("glass_deep_depth", 25.6)
    readonly property real glassDeepLight: value("glass_deep_light", 0.06556862745098039)
    readonly property real glassRimDepth: value("glass_rim_depth", 2.4)
    readonly property real glassRimLight: value("glass_rim_light", 0.38149019607843135)
    readonly property real glassOuterWidth: value("glass_outer_width", 1)
    readonly property real glassOuterOpacity: value("glass_outer_opacity", 0.5)
    readonly property bool glassOuterPlusDarker: value("glass_outer_plus_darker", true)
    readonly property real glassOuterCenterStrength: value("glass_outer_center_strength", 0.45)
    readonly property real glassOuterCornerReach: value("glass_outer_corner_reach", 0.3)
}
