pragma Singleton
import QtQuick

// The Fan's curve from Settings → Stacks, sent with an opening whenever it
// changed (shell.qml `applyStyle`): how far the top row sits right of the
// bottom one. FanLayout.js derives the rows, tilts and window width from it.
QtObject {
    property var settings: ({})
    readonly property real bend: typeof settings.bend === "number" && isFinite(settings.bend)
        ? Math.max(0, Math.min(150, settings.bend)) : 75
}
