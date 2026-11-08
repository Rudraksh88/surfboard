import QtQuick
import Surfboard.Stacks.Native
import "surfaces"

// The Grid's scrolling body. It spans the whole panel, so rows scroll up under
// the header and down to the bottom edge, where progressive blur and fade
// strips take them (surfaces/ScrollEdges.qml; also while a Grid that fits
// bounces). Wheel and touchpad scrolling with momentum and a bounce at both
// ends (MomentumFlickable, shared with Settings). Cells go in `cells`, laid
// out from the header's lower edge, so contentY 0 still shows the first row
// just below the header.
MomentumFlickable {
    id: scroll
    property real headerHeight: 0
    property real bottomPadding: 0
    // Height of the laid-out rows.
    property real rowsHeight: 0
    // The header pill's backdrop, shown by the edges (HeaderBackdrop).
    property HeaderBackdrop glassBackdrop: null
    default property alias cells: body.data
    // The visible height between the header and the bottom padding.
    readonly property real bodyHeight: height - headerHeight - bottomPadding
    contentHeight: headerHeight + rowsHeight + bottomPadding
    clip: true

    Item {
        id: body
        y: scroll.headerHeight
        width: scroll.width
        height: scroll.rowsHeight
    }

    // Always on: a Grid that fits still bounces under its edges, and rows
    // between the strips pass through untouched.
    layer.enabled: true
    layer.smooth: true
    layer.effect: ScrollEdges {
        topHeight: scroll.headerHeight + GridStyle.headerEdgeBelow
        // Fades out over the last strip's height of scrolling.
        bottomStrength: Math.max(0, Math.min(1, (scroll.bounds.hi - scroll.contentY) / GridStyle.bottomEdgeHeight))
        glassBackdrop: scroll.glassBackdrop
    }
}
