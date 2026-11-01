import QtQuick
import Surfboard.Stacks.Native
import "lib/settings-channel.mjs" as Channel

// The host side of Settings in one place (src/settings_view.rs): the host
// calls the page's window.__settings entries by name over JSON lines, and the
// page's messages go back as {"msg": ..}. The window's own lines (opened,
// size, zoom, closing) go out through `window()`.
Item {
    id: host

    property var snapshot: null
    property var catalog: []
    property var runtimeStatus: null
    property var updatesStatus: null
    property var presetNotice: null
    signal present()
    signal disconnected()

    function send(message) {
        channel.send({ msg: message });
    }
    function window(line) {
        channel.send(line);
    }

    readonly property var entries: ({
        applySnapshot: next => {
            host.snapshot = next && typeof next === "object" ? next : null;
            if (next && next.runtime) host.runtimeStatus = next.runtime;
        },
        applyCatalog: applications => {
            host.catalog = Array.isArray(applications) ? applications : [];
        },
        applyRuntimeStatus: next => {
            if (next && typeof next === "object") host.runtimeStatus = next;
        },
        applyUpdatesStatus: next => {
            if (next && typeof next === "object") host.updatesStatus = next;
        },
        // file-chooser results that never reached a dialog; a stale line
        // beside the buttons reads as current state, so it clears itself
        applyPresetNotice: next => {
            host.presetNotice = next && typeof next === "object" ? next : null;
            if (host.presetNotice) noticeTimer.restart();
            else noticeTimer.stop();
        },
    })

    HostChannel {
        id: channel
        onReceived: message => {
            if (message.present) {
                host.present();
                return;
            }
            const entry = host.entries[message.call];
            if (entry) entry.apply(null, message.args || []);
        }
        onDisconnected: host.disconnected()
    }
    Timer {
        id: noticeTimer
        interval: 9000
        onTriggered: host.presetNotice = null
    }

    // The patch channels' frame clock (the page used requestAnimationFrame):
    // callbacks queued during a frame run on the next one.
    property var queued: ({})
    property int nextFrameId: 0
    function schedule(callback) {
        nextFrameId += 1;
        queued[nextFrameId] = callback;
        frames.running = true;
        return nextFrameId;
    }
    function cancel(id) {
        delete queued[id];
    }
    FrameAnimation {
        id: frames
        onTriggered: {
            const batch = host.queued;
            host.queued = {};
            running = false;
            for (const id in batch) batch[id]();
        }
    }

    function patchChannel(previewType, commitType, resetType) {
        return Channel.createPatchChannel(send, {
            previewType: previewType,
            commitType: commitType,
            resetType: resetType,
            schedule: schedule,
            cancel: cancel,
        });
    }
    readonly property var surface: patchChannel("surfacepreview", "surfacecommit", "resetsurface")
    readonly property var layout: patchChannel("layoutpreview", "layoutcommit", "resetlayout")
    readonly property var behavior: patchChannel("behaviorpreview", "behaviorcommit", "resetbehavior")
    readonly property var windowPreview: patchChannel("previewsettingspreview", "previewsettingscommit", "resetpreviewsettings")
    readonly property var filesMenu: patchChannel("filesmenupreview", "filesmenucommit", "resetfilesmenu")
    readonly property var stacks: patchChannel("stackspreview", "stackscommit", "resetstacks")
}
