import QtQuick
import ".."

// The page's `use:tip`: resting on the parent for 500 ms shows its tooltip
// below it (or above), leaving or pressing hides it.
Item {
    id: tip

    property string text
    property bool above: false

    anchors.fill: parent

    function hide() {
        delay.stop();
        Overlays.hideTip(tip);
    }

    HoverHandler {
        onHoveredChanged: hovered ? delay.restart() : tip.hide()
    }
    PointHandler {
        acceptedButtons: Qt.AllButtons
        onActiveChanged: if (active) tip.hide()
    }
    Timer {
        id: delay
        interval: 500
        onTriggered: if (tip.text) Overlays.showTip(tip, tip.text, tip.above)
    }
    onTextChanged: Overlays.updateTip(tip, text)
    Component.onDestruction: hide()
}
