import QtQuick
import ".."

// A form row that goes somewhere else in Settings (PreviewsSection.svelte
// .link-row): the label and hint, a chevron, and a hover tint faded over
// 200 ms. The tint fills the row's border box, under its hairline, with the
// card's inner corner radius where the row starts or ends the group. The
// chevron lands on its CSS box's centre; WebKit's drew 0.7 device px lower.
// A Tab stop; Space or Return follows it. Its ring, which the page lacked,
// lies inside the tint's shape, since the card's edges and the neighbouring
// rows sit right outside it.
FormRow {
    id: row

    signal activated()

    readonly property bool last: !parent
        || parent.visibleChildren[parent.visibleChildren.length - 1] === row

    activeFocusOnTab: true
    Keys.onPressed: event => { if (KeyFocus.activation(event, row)) row.activated(); }

    Rectangle {
        parent: row
        z: -1
        anchors.fill: parent
        topLeftRadius: row.first ? 11 : 0
        topRightRadius: row.first ? 11 : 0
        bottomLeftRadius: row.last ? 11 : 0
        bottomRightRadius: row.last ? 11 : 0
        color: Qt.rgba(1, 1, 1, area.containsMouse && row.enabled ? 0.035 : 0)
        Behavior on color { ColorAnimation { duration: 200; easing.type: Easing.BezierSpline; easing.bezierCurve: Style.easeOut } }
    }
    Rectangle {
        parent: row
        anchors.fill: parent
        topLeftRadius: row.first ? 11 : 0
        topRightRadius: row.first ? 11 : 0
        bottomLeftRadius: row.last ? 11 : 0
        bottomRightRadius: row.last ? 11 : 0
        color: "transparent"
        border.width: 3
        border.color: Style.accentSoft
        visible: row.activeFocus && KeyFocus.visible
    }
    MouseArea {
        id: area
        parent: row
        z: -1
        anchors.fill: parent
        hoverEnabled: true
        onPressed: row.forceActiveFocus()
        onClicked: row.activated()
    }

    Icon {
        folder: "glyphs"
        name: "link-chevron"
        size: 13
        opacity: 0.28
    }
}
