pragma Singleton
import QtQuick

// The Grid's appearance in one place (cells, header pill, scroll edges), for
// the settings stage to take over. Text colours stand in for MacWhiteLabel's
// main and subdued vibrancy over the Grid's usual dark glass with plain alpha:
// per-label effect layers for 50 cells are not worth it yet.
QtObject {
    id: style
    readonly property string fontFamily: "Inter Variable"
    readonly property var fontFeatures: ({ "cv03": 1, "cv04": 1, "ss04": 1 })
    readonly property real letterSpacing: -0.1
    // File names; their size and kind a pixel smaller at the regular weight,
    // which the search field shares.
    readonly property int fontPixelSize: 14
    readonly property int nameFontWeight: 600
    readonly property var nameFontVariableAxes: ({ "wght": 600 })
    readonly property int detailFontPixelSize: 13
    readonly property int fontWeight: 550
    readonly property var fontVariableAxes: ({ "wght": 550 })
    // Label measurers, shared by every cell. A label's own FontMetrics would
    // still hold the default UI font when its rows are first measured (a
    // component's bindings run before its children's), and nothing measures
    // them again; the singleton is complete before any label reads it.
    readonly property FontMetrics nameMetrics: FontMetrics {
        font.family: style.fontFamily
        font.pixelSize: style.fontPixelSize
        font.weight: style.nameFontWeight
        font.variableAxes: style.nameFontVariableAxes
        font.features: style.fontFeatures
        font.letterSpacing: style.letterSpacing
    }
    readonly property FontMetrics detailMetrics: FontMetrics {
        font.family: style.fontFamily
        font.pixelSize: style.detailFontPixelSize
        font.weight: style.fontWeight
        font.variableAxes: style.fontVariableAxes
        font.features: style.fontFeatures
        font.letterSpacing: style.letterSpacing
    }
    // Size and kind rows shrink with their text, so the selection fill pads
    // them as it pads the name.
    readonly property real rowHeight: 19
    readonly property real detailRowHeight: Math.round(rowHeight * detailFontPixelSize / fontPixelSize)
    readonly property color nameColor: Qt.rgba(1, 1, 1, 0.85)
    readonly property color detailColor: Qt.rgba(1, 1, 1, 0.5)
    readonly property color selectedTextColor: "white"
    // Labels (and the search field's text) select on white instead of the
    // mockup's blue #067CE2 (user, 2026-09-27); the KDE accent here is grey.
    // An accent setting comes later.
    readonly property color selectionColor: Qt.rgba(1, 1, 1, 0.2)
    // Label rows: padding round each text row and the shoulder radius, as in
    // the user's Dolphin fork (7 / 2 / 5).
    readonly property real labelPaddingX: 7
    readonly property real labelPaddingY: 2
    readonly property real labelRadius: 5
    // Thumbnail highlight: light added by the subdued vibrancy, sized to the
    // mockup's lift (about +36/255 over the glass). A selected square shows
    // this share of it, fainter than the label's fill (user, 2026-09-27);
    // hover shows the selected look (square and label fill) at hoverOpacity,
    // without selecting.
    readonly property real highlightLift: 0.14
    readonly property real selectedSquareOpacity: 0.6
    readonly property real hoverOpacity: 0.5
    readonly property real highlightRadius: 6
    readonly property int highlightFadeMs: 150
    // The header's action pill (HeaderActions): a light fill in place of the
    // tooltip's, and the glass's dark ring at this share of its strength.
    readonly property color pillFillColor: Qt.rgba(1, 1, 1, 0.1)
    readonly property real pillRingStrength: 0.6
    // Scroll edges (ScrollEdges.qml): content under the header blurs to this
    // Gaussian sigma and fades to this opacity at the panel's top, over this
    // share of the strip; a shallower strip does the same at the bottom edge
    // while more content remains (the mockup's last label lines, over about
    // 44 px).
    readonly property real headerEdgeBlur: 12
    // The header strip reaches this far below the header: rows start to blur
    // just before they pass under it.
    readonly property real headerEdgeBelow: 15
    readonly property real headerEdgeAlpha: 0.1
    readonly property real headerEdgeFadeEnd: 1
    readonly property real bottomEdgeHeight: 44
    readonly property real bottomEdgeBlur: 3.5
    readonly property real bottomEdgeAlpha: 0.35
    // Behind the header's pill, rows blur evenly to this sigma instead
    // (HeaderBackdrop.qml), so the pill reads as a layer over the strip.
    readonly property real pillBackdropBlur: 12
}
