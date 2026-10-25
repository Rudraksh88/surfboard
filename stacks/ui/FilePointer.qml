import QtQuick

MouseArea {
    id: root
    property string uri: ""
    property string icon: "folder"
    property string preview: ""
    property string pressedUri: ""
    property string pressedIcon: ""
    property string pressedPreview: ""
    property point pressPoint
    property bool dragged: false
    // Grid: a press selects the item and a double click opens it, as in a
    // file manager; the Grid reads Ctrl and Shift from the press and hears
    // when it ends as a click. Fan opens on a single click.
    property bool clickSelects: false
    signal selectRequested(int modifiers, int button)
    signal selectClicked()
    signal activated(string uri)
    signal menuRequested(var anchor, string uri, point position)
    signal dragRequested(string uri, string icon, string preview)
    acceptedButtons: Qt.LeftButton | Qt.RightButton
    hoverEnabled: true
    preventStealing: true // a vertical file drag must not turn into Grid scrolling
    onPressed: mouse => {
        pressedUri = uri;
        pressedIcon = icon;
        pressedPreview = preview;
        pressPoint = Qt.point(mouse.x, mouse.y);
        dragged = false;
        if (clickSelects) selectRequested(mouse.modifiers, mouse.button);
    }
    onPositionChanged: mouse => {
        if (!pressed || !(pressedButtons & Qt.LeftButton) || dragged || !pressedUri) return;
        if (Math.abs(mouse.x-pressPoint.x) + Math.abs(mouse.y-pressPoint.y) < drag.threshold) return;
        dragged = true;
        dragRequested(pressedUri, pressedIcon, pressedPreview);
    }
    onClicked: mouse => {
        if (dragged || !pressedUri) return;
        if (mouse.button === Qt.RightButton) menuRequested(root, pressedUri, Qt.point(mouse.x, mouse.y));
        else if (clickSelects) selectClicked();
        else activated(pressedUri);
    }
    // Not with Ctrl or Shift: two quick Ctrl+clicks toggle an item twice
    // rather than open it.
    onDoubleClicked: mouse => {
        if (clickSelects && mouse.button === Qt.LeftButton && pressedUri
            && !(mouse.modifiers & (Qt.ControlModifier | Qt.ShiftModifier))) activated(pressedUri);
    }
}
