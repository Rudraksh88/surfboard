pragma Singleton
import QtQuick

// Settings' tokens (frontend settings.css, calibrated against the macOS 27
// kit: docs/settings-ui-redesign.md "v2 design system"). Every control reads
// these; nothing hard-codes a colour of its own.
QtObject {
    id: style

    readonly property string fontUi: "SF Pro Text"
    readonly property string fontDisplay: "SF Pro Display"
    readonly property string fontMono: "JetBrains Mono"

    // labels/primary..tertiary as white over the dark glass
    readonly property color inkHi: Qt.rgba(1, 1, 1, 0.85)
    readonly property color ink: Qt.rgba(1, 1, 1, 0.55)
    readonly property color inkLo: Qt.rgba(1, 1, 1, 0.28)
    readonly property color hairline: Qt.rgba(1, 1, 1, 0.065)
    readonly property color accent: "#0b6bdc"
    readonly property color accentSoft: Qt.rgba(11 / 255, 107 / 255, 220 / 255, 0.22)
    readonly property color accentLine: Qt.rgba(11 / 255, 107 / 255, 220 / 255, 0.45)
    readonly property color controlBg: Qt.rgba(1, 1, 1, 0.09)
    readonly property color fieldBg: Qt.rgba(0, 0, 0, 0.22)
    readonly property real controlRadius: 6
    // the "changed from baseline" dot
    readonly property color changed: "#5ac8fa"

    // Window
    // a squircle at the dock plate's k (SettingsWindow.cornerK, src/settings_surface.rs)
    readonly property real windowRadius: 22
    readonly property color shellFill: Qt.rgba(9 / 255, 10 / 255, 13 / 255, 0.46)
    readonly property real sidebarWidth: 250
    readonly property real topbarHeight: 76
    readonly property real columnMax: 580

    // Form rows (kit: 42 px rows, 16 px gaps, SF Pro Medium 13/16 + 11/14)
    readonly property real rowMinHeight: 42
    readonly property real rowPadX: 16
    readonly property real rowPadY: 10
    readonly property real rowGap: 16
    readonly property int labelSize: 13
    readonly property real labelLine: 16
    readonly property int hintSize: 11
    readonly property real hintLine: 14
    // CSS 510: WebKit asks fontconfig for Medium (its weight buckets)
    readonly property int labelWeight: Font.Medium
    // Rows centre their text's line boxes, as the page's CSS did, and SF
    // Pro's tall descent leaves the glyphs (cap top to last baseline) 0.6 to
    // 0.8 px above the row's centre, which read as sitting high (user,
    // 2026-11-03; WebKit drew them the same). Rows move their text down by
    // that much in whole device px (1 at 1.5), so glyphs keep their phase.
    function rowTextNudge(dpr) {
        return Math.round(0.6 * dpr) / dpr;
    }

    // CSS timing curves, as Easing.BezierSpline control points
    readonly property var easeOut: [0, 0, 0.2, 1, 1, 1]          // tailwind ease-out
    readonly property var ease: [0.25, 0.1, 0.25, 1, 1, 1]        // CSS `ease`
    readonly property var cssEaseOut: [0, 0, 0.58, 1, 1, 1]       // CSS `ease-out`
    readonly property var toggleKnob: [0.25, 0.8, 0.3, 1, 1, 1]

    // Shared metrics (a component's own FontMetrics would measure in the
    // default font before its bindings settle: qml-fontmetrics-binding-order).
    readonly property FontMetrics labelMetrics: FontMetrics {
        font.family: style.fontUi
        font.pixelSize: style.labelSize
        font.weight: style.labelWeight
    }
    readonly property FontMetrics hintMetrics: FontMetrics {
        font.family: style.fontUi
        font.pixelSize: style.hintSize
    }
    // the sidebar search field's text (SearchField)
    readonly property int searchSize: 13
    readonly property FontMetrics searchMetrics: FontMetrics {
        font.family: style.fontUi
        font.pixelSize: style.searchSize
    }
    // Its capitals' height. QML's FontMetrics has no capHeight, and its
    // tightBoundingRect is whole px (10 for SF Pro's 9.2 at 13), so "H" is
    // measured at 1000 px and scaled. Reading `ascent` makes the binding
    // measure again once the font is set.
    readonly property FontMetrics capMetrics: FontMetrics {
        font.family: style.fontUi
        font.pixelSize: 1000
    }
    readonly property real searchCapHeight: capMetrics.ascent > 0
        ? -capMetrics.tightBoundingRect("H").y * searchSize / 1000 : 0
    // The middle of the search field's "/" ink above its baseline: the slash
    // runs from above the capitals to below the baseline, so on the text's
    // baseline it sat 0.67 px low (user).
    readonly property real searchSlashMiddle: {
        if (capMetrics.ascent <= 0) return searchCapHeight / 2;
        const r = capMetrics.tightBoundingRect("/");
        return -(r.y + r.height / 2) * searchSize / 1000;
    }
}
