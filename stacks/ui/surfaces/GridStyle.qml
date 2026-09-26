pragma Singleton
import QtQuick

// Grid cell appearance in one place, for the settings stage to take over.
// Text colours approximate MacWhiteLabel's vibrancy over the Grid's usual dark
// glass with plain alpha (its main variant ≈ white 0.9, subdued ≈ white 0.6):
// per-label effect layers for 50 cells are not worth it yet.
QtObject {
    readonly property string fontFamily: "Inter Variable"
    readonly property int fontPixelSize: 13
    readonly property int fontWeight: 500
    readonly property var fontVariableAxes: ({ "wght": 500 })
    readonly property var fontFeatures: ({ "cv03": 1, "cv04": 1, "ss04": 1 })
    readonly property real rowHeight: 17
    readonly property color nameColor: Qt.rgba(1, 1, 1, 0.9)
    readonly property color detailColor: Qt.rgba(1, 1, 1, 0.6)
    readonly property color selectedTextColor: "white"
    // The mockup's selection blue; the KDE accent here is grey. An accent
    // setting comes later.
    readonly property color selectionColor: "#067CE2"
    // Label rows: padding round each text row and the shoulder radius, as in
    // the user's Dolphin fork (7 / 2 / 5).
    readonly property real labelPaddingX: 7
    readonly property real labelPaddingY: 2
    readonly property real labelRadius: 5
    // Thumbnail highlight: light added by the subdued vibrancy, sized to the
    // mockup's lift (about +36/255 over the glass).
    readonly property real highlightLift: 0.14
    readonly property real highlightRadius: 6
    readonly property int highlightFadeMs: 150
    // Scroll edges (ScrollEdges.qml): content under the header blurs to this
    // Gaussian sigma and fades to this opacity at the panel's top, over this
    // share of the strip; a shallower strip does the same at the bottom edge
    // while more content remains (the mockup's last label lines, over about
    // 44 px).
    readonly property real headerEdgeBlur: 7
    // The header strip reaches this far below the header: rows start to blur
    // just before they pass under it.
    readonly property real headerEdgeBelow: 30
    readonly property real headerEdgeAlpha: 0.3
    readonly property real headerEdgeFadeEnd: 1
    readonly property real bottomEdgeHeight: 44
    readonly property real bottomEdgeBlur: 3.5
    readonly property real bottomEdgeAlpha: 0.35
}
