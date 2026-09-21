import QtQuick

// Wait for initial focus before treating its loss as dismissal. Recheck on the
// next event-loop turn so a transient loss/regain does not close the surface.
QtObject {
    id: root
    property bool enabled: false
    property bool active: false
    property bool suspended: false
    property bool armed: false
    signal dismissed()

    function observe() {
        if (!enabled) armed = false;
        else if (active) armed = true;
        else if (armed && !suspended) Qt.callLater(checkLoss);
    }
    function checkLoss() {
        if (!enabled || !armed || active || suspended) return;
        armed = false;
        dismissed();
    }
    onActiveChanged: observe()
    onEnabledChanged: observe()
    onSuspendedChanged: observe()
}
