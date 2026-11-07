import QtQuick
import Surfboard.Stacks.Native
import "surfaces"
import "FanLayout.js" as Layout

Item {
    id: root
    required property var source
    property real progress: 0
    property bool nativeFade: false
    // Where "N More in …" opens the folder.
    property string fileManager: ""
    readonly property int iconSize: Layout.iconSize
    readonly property real bend: FanStyle.bend
    readonly property real originX: Layout.originX(width, bend)
    signal activated(string uri)
    signal menuRequested(var anchor, string uri, point position)
    signal dragRequested(string uri, string icon, string preview)
    readonly property bool overflow: source.matches > source.model.count
    readonly property int count: source.model.count + (overflow ? 1 : 0)
    // The folder's error, or no files to show: one message where the dock
    // tooltip would be (shell.qml sizes the window to it). Its pointer aims
    // at messageArrowX, in this item's x.
    readonly property bool showsMessage: !!source.error || (source.selected && source.model.count === 0)
    readonly property alias message: messageLabel
    property real messageArrowX: Number.NaN

    // Adaptive label text (docs/adaptive-dots.md, "Fan labels"): Better
    // Blur DX reads the blurred backdrop behind this window at points along
    // each row's label room at rest (and the overflow row's folder glyph, and
    // the message) whenever it re-blurs the window, and signals only on
    // change; each label averages the points under its own text and turns it
    // black over a light backdrop (BackdropTone). The points follow the
    // resting layout (row count, window size, curve), never the animation or
    // the delegates, so they are registered before the window maps, and a
    // Fan reopened with the same rows has its last reading from the first
    // frame. The key is utility-type only: the dock is the same executable.
    // `probeAppId` empty or `probing` off (the Grid): no probe.
    property string probeAppId: ""
    property bool probing: false
    // The window's size at rest: while hidden the window takes a new size
    // only as it maps, after the points must be registered (shell.qml binds
    // these to its implicit size).
    property real restWidth: width
    property real restHeight: height
    readonly property real restOriginX: Layout.originX(restWidth, bend)
    readonly property real labelRoom: Layout.maximumLabelWidth(restWidth, bend)
    // Per row: {label: [first, count], glyph: [first, count]} of its points
    // in the probe's list; for the message, `message`.
    property var probeRuns: ({rows: [], message: [0, 0]})
    BackdropProbe {
        id: backdropProbe
        appId: root.probeAppId
        requiredCapability: "surface-key-utility"
        settleMs: 0
        enabled: root.probing && root.probeAppId !== ""
        onStateChanged: console.log("Fan backdrop probe:", status)
    }
    // While hidden nothing moves the points (the labels resize as the window
    // loses its scale): shell.qml lays them out as the next selection arrives.
    function scheduleProbe() { if (root.visible) Qt.callLater(root.relayoutProbe); }
    function relayoutProbe() { if (root.visible) root.layoutProbe(); }
    onRestWidthChanged: scheduleProbe()
    onRestHeightChanged: scheduleProbe()
    onBendChanged: scheduleProbe()
    onCountChanged: scheduleProbe()
    onShowsMessageChanged: scheduleProbe()
    // Called on layout changes, and by shell.qml as a selection or error
    // arrives, before the window maps: the effect has the points before the
    // first frame. While a selection loads, the last points stay.
    function layoutProbe() {
        if (!root.showsMessage && !root.source.selected) return;
        const points = [];
        // Whole 2 px: a sub-pixel change (the label's width as the window
        // learns its scale) does not register the points again.
        const add = samples => {
            const first = points.length;
            for (let i = 0; i < samples.length; i++)
                points.push(Qt.point(2 * Math.round(samples[i][0] / 2), 2 * Math.round(samples[i][1] / 2)));
            return [first, samples.length];
        };
        const runs = {rows: [], message: [0, 0]};
        if (root.showsMessage) {
            // The window is the label (shell.qml), whatever size it has yet.
            // Its text's span in whole 8 px: the width moves by a pixel or two
            // with the window's scale.
            const m = messageLabel;
            const span = 8 * Math.floor(Math.max(0, m.width - 2 * m.paddingX) / 8);
            runs.message = add(Layout.lineSamples(m.paddingX, m.paddingX + span,
                (m.height - m.arrowHeight) / 2, Layout.probePoints));
        } else {
            const most = Math.max(1, Math.floor(Layout.probePoints / (root.count + (root.overflow ? 1 : 0))));
            const run = Layout.labelRun(root.labelRoom, TooltipStyle.paddingX);
            for (let i = 0; i < root.count; i++) {
                const more = root.overflow && i === root.count - 1;
                runs.rows.push({
                    label: add(Layout.rowSamples(i, root.count, root.bend, root.restOriginX, root.restHeight, run[0], run[1], most)),
                    glyph: more ? add(Layout.rowSamples(i, root.count, root.bend, root.restOriginX, root.restHeight, -12, 12, most))
                        : [0, 0]
                });
            }
        }
        // New points first: they drop the old values before the runs move.
        backdropProbe.points = points;
        root.probeRuns = runs;
    }

    // Horizontal span of the bottom row (pill and icon) at its final pose, in
    // this item's coordinates, or null before the selection arrives. Only this
    // row sits in the dock's tooltip band; higher rows clear it.
    function bottomRowExtent() {
        const pair = rows.count > 0 ? rows.itemAt(0) : null;
        if (!pair) return null;
        return [root.originX - root.iconSize / 2 - Layout.labelGap - pair.labelWidth,
            root.originX + root.iconSize / 2];
    }

    Repeater {
        id: rows
        // A count model rebuilds every row whenever it changes, and a
        // selection arrives one append at a time (its overflow row first): on
        // a helper not yet shown (visible) that built 1 + 2 + ... + 9 = 45
        // rows for nine. The rows wait for the whole selection.
        model: root.visible && root.source.selected ? root.count : 0
        delegate: Item {
            id: pair
            readonly property real labelWidth: label.width
            required property int index
            readonly property var probeRun: root.probeRuns.rows[index] || null
            // The row's points under this label's text: the room's last ones.
            readonly property var labelPoints: probeRun
                ? Layout.labelPoints(labelWidth, root.labelRoom, TooltipStyle.paddingX, probeRun.label[1]) : [0, 0]
            BackdropTone {
                id: labelTone
                probe: backdropProbe
                fresh: root.progress <= 0
                first: pair.probeRun ? pair.probeRun.label[0] + pair.labelPoints[0] : 0
                count: pair.labelPoints[1]
            }
            BackdropTone {
                id: glyphTone
                probe: backdropProbe
                fresh: root.progress <= 0
                first: pair.probeRun ? pair.probeRun.glyph[0] : 0
                count: pair.probeRun ? pair.probeRun.glyph[1] : 0
            }
            readonly property bool more: index === root.source.model.count
            readonly property var record: more ? null : root.source.model.get(index)
            readonly property real pose: Layout.pose(root.progress, index, root.count)
            readonly property bool hovered: labelPointer.containsMouse || fileIcon.hovered
                || moreLabel.containsMouse || moreIcon.containsMouse
            // Tilted rows resample anyway; the untilted row renders directly,
            // snapped to the device grid so its textures map 1:1 (1.5x scale
            // puts odd logical coordinates on half device pixels).
            readonly property bool tilted: Layout.angle(index, root.count, root.bend) > 0
            // The window's ratio, not the output's integer one (1.5, not 2).
            readonly property real dpr: Window.window ? Window.window.devicePixelRatio : Screen.devicePixelRatio
            function snap(v) { return Math.round(v * dpr) / dpr; }
            x: snap(root.originX - width/2 + Layout.offset(index, root.count, root.bend) * pose)
            y: snap(root.height - Layout.bottomPadding - height - index * Layout.step * pose)
            width: root.iconSize; height: root.iconSize
            rotation: Layout.angle(index, root.count, root.bend) * pose
            // Preserve the stagger without applying the whole-window fade twice.
            opacity: root.nativeFade ? (root.progress > 0 ? pose/root.progress : 0) : pose
            scale: 0.8 + 0.2 * pose
            // Filename pills are the dock tooltip without its arrow.
            TooltipLabel {
                id: label
                anchors.right: parent.left
                anchors.rightMargin: Layout.labelGap
                anchors.verticalCenter: parent.verticalCenter
                text: pair.more ? qsTr("%1 More in %2").arg(root.source.matches-root.source.model.count)
                    .arg(root.fileManager || qsTr("File Manager")) : pair.record.name
                maximumWidth: Layout.maximumLabelWidth(root.width, root.bend)
                elide: pair.more ? Text.ElideRight : Text.ElideMiddle
                hovered: pair.hovered
                darkText: labelTone.dark
                // Before the first frame (labels settle their widths as the
                // window maps) the colour switches at once.
                animateText: root.progress > 0
                // Tilted rows resample one 2x texture with bilinear 2:1
                // sampling, which keeps the pill crisp (mipmaps blurred it);
                // the label pre-filters its glyphs in a nested layer.
                supersample: pair.tilted ? 2 : 1
                layer.enabled: pair.tilted
                layer.smooth: true
                layer.textureSize: Qt.size(Math.ceil(width * pair.dpr * 2), Math.ceil(height * pair.dpr * 2))
                FilePointer {
                    id: labelPointer
                    anchors.fill: parent
                    enabled: !pair.more
                    uri: pair.record ? pair.record.uri : ""
                    icon: pair.record ? pair.record.app_icon || pair.record.icon : "folder"
                    preview: pair.record ? pair.record.preview : ""
                    onActivated: uri => root.activated(uri)
                    onMenuRequested: (anchor, uri, position) => root.menuRequested(anchor, uri, position)
                    onDragRequested: (uri, icon, preview) => root.dragRequested(uri, icon, preview)
                }
                MouseArea {
                    id: moreLabel
                    anchors.fill: parent
                    enabled: pair.more
                    hoverEnabled: true
                    onClicked: root.activated(root.source.folderUri)
                }
            }
            TooltipBubble {
                anchors.fill: parent
                visible: pair.more
                radius: width / 2
                cornerRatio: 0.55228475 // a true circle; the tooltip's squircle handle would bulge it
                hovered: pair.hovered
                OpenFolderGlyph {
                    anchors.centerIn: parent; width: 36; height: 36
                    color: glyphTone.dark ? "black" : TooltipStyle.textColor
                    Behavior on color { enabled: root.progress > 0; ColorAnimation { duration: 150 } }
                }
                MouseArea {
                    id: moreIcon
                    anchors.fill: parent
                    enabled: pair.more
                    hoverEnabled: true
                    onClicked: root.activated(root.source.folderUri)
                }
            }
            StackItem {
                id: fileIcon
                anchors.fill: parent
                visible: !pair.more
                hoverHighlight: false
                supersample: pair.tilted ? 2 : 1
                directory: pair.record ? !!pair.record.directory : false
                name: pair.record ? pair.record.name : ""
                uri: pair.record ? pair.record.uri : ""
                preview: pair.record ? pair.record.preview : ""
                mime: pair.record ? pair.record.mime : ""
                icon: pair.record ? pair.record.icon : "folder"
                appIcon: pair.record ? pair.record.app_icon || "" : ""
                missing: pair.record ? pair.record.app === "not-installed" : false
                onActivated: uri => root.activated(uri)
                onMenuRequested: (anchor, uri, position) => root.menuRequested(anchor, uri, position)
                onDragRequested: (uri, icon, preview) => root.dragRequested(uri, icon, preview)
            }
        }
    }

    // Where a dock tooltip would be: its body above the window's bottom, the
    // dock tooltip's arrow tip, pointing at the folder tile.
    BackdropTone {
        id: messageTone
        probe: backdropProbe
        fresh: root.progress <= 0
        first: root.probeRuns.message[0]
        count: root.probeRuns.message[1]
    }
    TooltipLabel {
        id: messageLabel
        visible: root.showsMessage
        anchors.bottom: parent.bottom
        anchors.horizontalCenter: parent.horizontalCenter
        arrowHeight: TooltipStyle.arrowHeight
        text: root.source.error || (root.source.query ? "No matching files" : "This folder is empty")
        maximumWidth: Layout.windowWidth(root.bend) - 20
        darkText: messageTone.dark
        animateText: root.progress > 0
        opacity: root.nativeFade ? 1 : root.progress
        onWidthChanged: root.scheduleProbe()
        onHeightChanged: root.scheduleProbe()
    }
    // The pointer follows the window's placement, which follows the label's
    // width; any surface property (arrowX too) notifies `supersample`, which
    // that width reads, so the pointer is applied after the size settles.
    Binding {
        target: messageLabel
        property: "arrowX"
        value: root.messageArrowX - messageLabel.x
        delayed: true
    }
}
