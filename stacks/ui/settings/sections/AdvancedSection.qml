import QtQuick
import ".."
import "../controls"
import "../lib/diagnostics.mjs" as Diagnostics

// Advanced (AdvancedSection.svelte, reworded 2026-11-03 at the user's ask:
// plain status, no shape numbers or internal wording). Maintenance's three
// actions, then the blur and preview helper status with the reapply button.
// Copy Diagnostics still copies every raw value, as the page wrote them, and
// says Copied (or Copy Failed) for 1.8 s.
Column {
    id: section

    property var snapshot: null
    // host.runtimeStatus
    property var runtime: null
    // the settings surface's own size, as the page measured its viewport
    property real windowWidth: 0
    property real windowHeight: 0
    // the window's clipboard; true once the text is on it
    property var copyText: text => false
    signal send(var message)

    readonly property var rows: Diagnostics.statusRows(runtime)

    property string copyState: "idle"
    function copyDiagnostics() {
        const contract = Diagnostics.settingsContract(snapshot, windowWidth, windowHeight);
        const text = Diagnostics.diagnosticsText(snapshot, runtime, contract, new Date().toISOString());
        copyState = copyText(text) ? "copied" : "failed";
        copyReset.restart();
    }
    Timer {
        id: copyReset
        interval: 1800
        onTriggered: section.copyState = "idle"
    }

    spacing: 22

    GroupBlock {
        width: section.width
        title: "Maintenance"
        hasReset: false
        footnote: "Reload Dock UI rebuilds the dock from your pins and settings; Restart Surfboard restarts the whole app."

        // .action-row: three equal cells, 8 px apart, padding 10
        Item {
            id: actions
            readonly property real cell: (width - 20 - 16) / 3
            width: parent.width
            height: 10 + 24 + 10
            PushButton {
                x: 10
                y: 10
                width: actions.cell
                padding: 8
                text: "Reload Dock UI"
                onClicked: section.send({ type: "reloaddock" })
            }
            PushButton {
                x: 10 + actions.cell + 8
                y: 10
                width: actions.cell
                padding: 8
                text: "Restart Surfboard"
                onClicked: section.send({ type: "restartsurfboard" })
            }
            PushButton {
                x: 10 + 2 * (actions.cell + 8)
                y: 10
                width: actions.cell
                padding: 8
                text: section.copyState === "copied" ? "Copied"
                    : section.copyState === "failed" ? "Copy Failed" : "Copy Diagnostics"
                onClicked: section.copyDiagnostics()
            }
        }
    }

    GroupBlock {
        width: section.width
        title: "Status"
        hasReset: false
        footnote: "The blur behind the dock and its tooltips comes from the Better Blur effect in KWin."
        actions: GhostButton {
            anchors.verticalCenter: parent.verticalCenter
            icon: "resync"
            tip: "Reapply blur settings"
            onClicked: section.send({ type: "resyncbetterblur" })
        }

        DetailRow {
            label: section.rows[0].label
            hint: section.rows[0].hint
            detail: section.rows[0].detail
            status: section.rows[0].status
        }
        DetailRow {
            label: section.rows[1].label
            hint: section.rows[1].hint
            detail: section.rows[1].detail
            status: section.rows[1].status
        }
        DetailRow {
            label: section.rows[2].label
            hint: section.rows[2].hint
            detail: section.rows[2].detail
            status: section.rows[2].status
        }
    }
}
