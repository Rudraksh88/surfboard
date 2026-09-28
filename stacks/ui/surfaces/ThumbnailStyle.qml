pragma Singleton
import QtQuick

// Thumbnail frames and shadow shared by Fan and Grid, what the folder adapter
// may preview of videos, and its preview cache budget: Settings → Stacks, resolved by the host and
// sent with an opening whenever they changed (shell.qml `applyStyle`). Until
// then (and in a standalone launch) the user-accepted look: a square 2 px
// frame in white at 0.7 with a drop shadow, videos up to 500 MB, and 64 MiB.
QtObject {
    id: style
    property var settings: ({})
    property var video: ({})
    property var cache: ({})
    function number(value, fallback) { return typeof value === "number" && isFinite(value) ? value : fallback; }

    // Photos only: video filmstrips keep their rails.
    readonly property real frameWidth: Math.max(0, number(settings.frame_width, 2))
    readonly property color frameColor: {
        const c = Qt.color(settings.frame_color || "#FFFFFF");
        return Qt.rgba(c.r, c.g, c.b, Math.max(0, Math.min(1, number(settings.frame_opacity, 0.7))));
    }
    readonly property real cornerRadius: Math.max(0, number(settings.corner_radius, 0))
    // Off drops the shadow's effect layer, not just its opacity.
    readonly property bool shadow: settings.shadow !== false

    readonly property bool videoPreviews: video.enabled !== false
    // Bytes; 0 has no limit (the adapter's --video-limit).
    readonly property real videoLimit: video.max_source_bytes === null ? 0
        : number(video.max_source_bytes, 500000000)
    // The preview cache across folders, in MiB (the adapter's --cache-mib).
    readonly property int cacheMib: Math.max(1, Math.round(number(cache.preview_mib, 64)))
}
