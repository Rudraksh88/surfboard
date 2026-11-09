import QtQuick
import QtQuick.Dialogs
import QtQuick.Effects
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import org.kde.layershell as LayerShell
import "SquircleGeometry.js" as Squircle

Window {
    id: root

    property var dialogSpec: ({})
    property var textSpec: null
    property var iconSpec: null
    property var choiceSpec: null
    readonly property bool hasText: textSpec !== null
    readonly property bool hasIcon: iconSpec !== null
    readonly property bool hasChoice: choiceSpec !== null

    // Spec-driven: a destructive confirmation turns the primary pill (and the
    // rings that follow it) system red, the way an AppKit alert does. Every
    // other spec keeps the standard accent.
    readonly property color accent:
        dialogSpec && dialogSpec.destructive ? "#A6fb2c36" : "#0876d6"
    // An alert's informative text, under the headline (macdialog Plate.qml:911).
    // A card that sends one is stating a consequence, not labelling a field.
    readonly property string specBody:
        dialogSpec && dialogSpec.body ? String(dialogSpec.body) : ""
    readonly property int pad: 20
    readonly property real radius: 32
    readonly property real squircleK: 0.757
    readonly property int pixelGrid: 4
    readonly property real focusRingWidth: 4
    readonly property real focusRingAlpha: 0.45
    readonly property real focusRingGap: 0

    readonly property real shadowBlurMax: 84
    readonly property real shadowOpacity: 1.0
    readonly property real shadowOffsetY: 16
    readonly property real shadowSpread: 1.1
    readonly property bool rimAdditive: true
    // The glass edge's light, as a multiple of the values below: the rim knob.
    // Those are the Grid's glass values, tuned on its lighter panel; on this
    // card's dark fill they read brighter, so the card takes 0.75 of them.
    readonly property real rimIntensity: 0.75
    // The Grid panel's bell light (SquircleSurface, shaders/bellrim.frag) in
    // place of the flat 1 px rim, at the Grid's glass values
    // (stacks.grid.glass: rim and glow depth and strength).
    readonly property bool bellRim: true
    readonly property real rimDepth: 1.0
    readonly property real rimLight: 0.328
    readonly property real glowDepth: 30.7
    readonly property real glowLight: 0.04
    // The outline's dark ring (SquircleSurface): full at the sides, this
    // share of it across the top and bottom. 1 is the flat outline.
    readonly property real outlineCenterStrength: 0.45
    readonly property real outlineCornerReach: 0.3

    function snapUp(value) {
        return Math.ceil(value / pixelGrid) * pixelGrid
    }
    function snapNear(value) {
        return Math.round(value / pixelGrid) * pixelGrid
    }
    // Wayland fractional scales are expressed in 120ths. Find the smallest
    // whole logical step that also lands on whole physical pixels, so the
    // integer QRegion blur mask and the painted border translate together.
    readonly property int dragGrid: {
        let numerator = Math.round(dialogBridge.surfaceScale * 120)
        let denominator = 120
        while (denominator !== 0) {
            const remainder = numerator % denominator
            numerator = denominator
            denominator = remainder
        }
        return 120 / numerator
    }
    function snapDragPosition(value, limit) {
        return Math.max(0, Math.min(Math.floor(limit / dragGrid), Math.round(value / dragGrid))) * dragGrid
    }

    readonly property int cardWidth: Math.max(
        240, Math.min(snapUp(340),
                      pixelGrid * Math.floor((Screen.width - 24) / pixelGrid)))
    readonly property real rawCardHeight: content.implicitHeight + pad * 2
    readonly property int cardHeight: snapUp(rawCardHeight)
    readonly property real cardPadTop: (cardHeight - rawCardHeight) / 2
    readonly property real shadowSpreadX:
        cardWidth * Math.max(0, shadowSpread - 1) / 2
    readonly property real shadowSpreadY:
        cardHeight * Math.max(0, shadowSpread - 1) / 2
    readonly property int shadowPadLeft:
        Math.ceil(shadowBlurMax + shadowSpreadX + 4)
    readonly property int shadowPadRight: shadowPadLeft
    readonly property int shadowPadTop: Math.ceil(
        shadowBlurMax + shadowSpreadY + Math.max(0, -shadowOffsetY) + 4)
    readonly property int shadowPadBottom: Math.ceil(
        shadowBlurMax + shadowSpreadY + Math.max(0, shadowOffsetY) + 4)
    readonly property int shadowMargin: snapUp(Math.max(
        shadowPadLeft, shadowPadRight, shadowPadTop, shadowPadBottom))

    readonly property real entranceFrom: 0.90
    readonly property int entranceDuration: 300
    readonly property real entranceOvershoot: 2.2
    readonly property real exitScale: 0.94
    readonly property int exitDuration: 150

    property bool shown: false
    property bool leaving: false
    property bool filePickerOpen: false
    property bool kbNav: false
    readonly property bool showFocusRing: kbNav

    property bool awaitingVerdict: false
    property bool busy: false
    property string bodyOverride: ""
    property bool errorState: false
    property string errorField: ""

    property string initialIconText: ""
    property bool iconTouched: false
    property bool iconReset: false
    property string choiceValue: ""
    // Icon-input tips, disclosed from the help affordance. The card grows for
    // them because the user asked for them; a rejection message must not.
    property bool helpOpen: false

    readonly property int buttonSpacing: 8
    readonly property real rowButtonWidth:
        (cardWidth - pad * 2 - buttonSpacing) / 2
    readonly property bool sideBySide: {
        const widest = Math.max(cancelMeasure.implicitWidth, saveMeasure.implicitWidth)
        return widest > 0 && widest + 32 <= rowButtonWidth
    }

    readonly property string tipsText: qsTr(
        "Enter an icon theme name (firefox), an absolute file path, or a "
        + "data:image/… URI. SVG, PNG, JPEG and WebP are supported, up to "
        + "8 MiB. Resolved icons are cached — after editing the source file, "
        + "use Reload Icon in the tile's menu.")

    readonly property string previewValue: {
        if (!hasIcon)
            return ""
        if (iconReset || (iconTouched && iconEntry.text.trim() === ""))
            return iconSpec.defaultPreview || ""
        if (iconTouched)
            return iconEntry.text
        return iconSpec.preview || ""
    }
    readonly property string previewKind: iconSource(previewValue)
    // Never hand Image a bare path: see DialogBridge::fileUrl. A data: URI is
    // already absolute, so base resolution cannot touch it.
    readonly property url previewSource: {
        if (previewValue === "")
            return ""
        if (previewKind === "path")
            return dialogBridge.fileUrl(previewValue)
        return previewValue
    }

    visible: false
    color: "transparent"
    // The surface covers the output and the card is placed INSIDE it. Moving
    // the surface itself is what made dragging unusable: pointer positions are
    // surface-local and arrive faster than the compositor applies a margin
    // change, so every event re-applied a stale delta and the card bolted. A
    // stationary surface makes the drag plain arithmetic on an Item's x/y.
    // Input is confined to the card by the same QRegion that drives the blur
    // (QWindow::setMask is the input region on Wayland), so clicks outside it
    // still reach the backdrop rather than being swallowed here.
    width: Screen.width
    height: Screen.height

    LayerShell.Window.layer: LayerShell.Window.LayerOverlay
    LayerShell.Window.anchors: (LayerShell.Window.AnchorTop
                                | LayerShell.Window.AnchorBottom
                                | LayerShell.Window.AnchorLeft
                                | LayerShell.Window.AnchorRight)
    // Where the card sits inside the surface, plus whatever the user dragged.
    property real dragOffsetX: 0
    property real dragOffsetY: 0
    property bool dragging: false
    readonly property int restingLeft: snapNear((Screen.width - cardWidth) / 2)
    readonly property int restingTop: snapNear(
        (Screen.height - cardHeight) / 2 - Math.round(Screen.height * 0.16))
    // Move paint and blur on their shared grid: 2 logical / 3 physical pixels
    // at 150%. Physical-only snapping leaves fractional logical coordinates
    // that the blur mask rounds separately. Use the window's actual scale,
    // not Screen.devicePixelRatio, and retain the 4px rest grid on release.
    // Clamp the card to the output; its shadow may run off the edge.
    readonly property int placedLeft: dragging
        ? snapDragPosition(restingLeft + dragOffsetX, Screen.width - cardWidth)
        : Math.max(0, Math.min(Screen.width - cardWidth,
                             snapNear(restingLeft + dragOffsetX)))
    readonly property int placedTop: dragging
        ? snapDragPosition(restingTop + dragOffsetY, Screen.height - cardHeight)
        : Math.max(0, Math.min(Screen.height - cardHeight,
                             snapNear(restingTop + dragOffsetY)))

    LayerShell.Window.margins: ({ "left": 0, "top": 0, "right": 0, "bottom": 0 })
    LayerShell.Window.keyboardInteractivity:
        LayerShell.Window.KeyboardInteractivityExclusive
    LayerShell.Window.exclusionZone: -1
    // WindowType::Dock — see menu/main.cpp. The card animates itself; without
    // this the KWin effects animate it too, into their window heap.
    LayerShell.Window.scope: "dock"

    function fieldOfType(spec, type) {
        const fields = spec && spec.fields ? spec.fields : []
        for (let i = 0; i < fields.length; ++i) {
            if (fields[i].type === type)
                return fields[i]
        }
        return null
    }

    function iconSource(value) {
        if (value && value.indexOf("/") === 0)
            return "path"
        if (value && value.indexOf("data:image/") === 0)
            return "dataurl"
        return "theme"
    }

    function presentDialog(incoming) {
        busyTimer.stop()
        errorTimer.stop()
        dialogSpec = incoming || ({})
        textSpec = fieldOfType(dialogSpec, "text")
        iconSpec = fieldOfType(dialogSpec, "icon")
        choiceSpec = fieldOfType(dialogSpec, "choice")

        nameEntry.text = textSpec ? (textSpec.value || "") : ""
        nameEntry.placeholder = textSpec ? (textSpec.placeholder || "") : ""

        const override = iconSpec ? iconSpec.override : null
        initialIconText = override && override.value !== undefined
            ? String(override.value) : ""
        iconEntry.text = initialIconText
        iconTouched = false
        iconReset = false
        choiceValue = choiceSpec ? String(choiceSpec.value || "") : ""

        awaitingVerdict = false
        busy = false
        bodyOverride = ""
        errorState = false
        errorField = ""
        kbNav = false
        helpOpen = false
        dragOffsetX = 0
        dragOffsetY = 0
        filePickerOpen = false
        leaving = false
        shown = false
        visible = true
        updateBlurRegion()
        settleTimer.restart()
        requestActivate()
    }

    function beginClose() {
        if (leaving)
            return
        leaving = true
        if (filePickerOpen) {
            filePickerOpen = false
            iconPicker.close()
        }
        awaitingVerdict = false
        shown = false
        exitTimer.restart()
    }

    function rejectDialog(message) {
        awaitingVerdict = false
        bodyOverride = message || ""
        errorField = iconTouched && hasIcon
            ? String(iconSpec.id || "icon")
            : (hasText ? String(textSpec.id || "name")
                       : String(iconSpec ? iconSpec.id || "icon" : ""))
        errorState = true
        errorTimer.restart()

        if (hasIcon && errorField === String(iconSpec.id || "icon")) {
            iconEntry.reject()
            iconEntry.takeFocus(true)
        } else if (hasText) {
            nameEntry.reject()
            nameEntry.takeFocus(true)
        }
    }

    function submitDialog() {
        if (awaitingVerdict || leaving)
            return

        const values = ({})
        if (hasText)
            values[String(textSpec.id)] = nameEntry.text
        if (hasIcon) {
            const iconText = iconEntry.text.trim()
            const result = ({ "changed": iconTouched })
            if (iconTouched) {
                if (iconReset || iconText === "") {
                    result.icon = null
                } else {
                    result.icon = ({
                        "src": iconSource(iconText),
                        "value": iconText
                    })
                }
            }
            values[String(iconSpec.id)] = result
        }
        if (hasChoice)
            values[String(choiceSpec.id)] = choiceValue

        if (dialogBridge.submit(values)) {
            bodyOverride = ""
            errorState = false
            errorField = ""
            awaitingVerdict = true
        }
    }

    function cancelDialog() {
        if (!leaving)
            dialogBridge.cancel()
    }

    function navItems() {
        const candidates = []
        if (hasText)
            candidates.push(nameEntry)
        if (hasChoice) {
            for (let i = 0; i < choiceRepeater.count; ++i)
                candidates.push(choiceRepeater.itemAt(i))
        }
        if (hasIcon) {
            candidates.push(iconEntry)
            candidates.push(chooseButton)
            candidates.push(resetButton)
            candidates.push(helpButton)
        }
        candidates.push(cancelButton)
        candidates.push(saveButton)

        const items = []
        for (let i = 0; i < candidates.length; ++i) {
            if (candidates[i] && candidates[i].navEnabled)
                items.push(candidates[i])
        }
        return items
    }

    function stepFocus(delta) {
        const items = navItems()
        if (items.length === 0)
            return
        let current = -1
        for (let i = 0; i < items.length; ++i) {
            if (items[i].hasActiveFocus) {
                current = i
                break
            }
        }
        const next = current < 0
            ? (delta > 0 ? 0 : items.length - 1)
            : (current + delta + items.length) % items.length
        items[next].takeFocus(false)
    }

    function navigate(delta) {
        kbNav = true
        stepFocus(delta)
    }

    function focusInitial() {
        const target = String(dialogSpec.focus || "")
        if (hasIcon && target === String(iconSpec.id || "icon")) {
            iconEntry.takeFocus(true)
        } else if (hasText) {
            nameEntry.takeFocus(true)
        } else if (hasIcon) {
            iconEntry.takeFocus(true)
        } else if (hasChoice && choiceRepeater.count > 0) {
            choiceRepeater.itemAt(0).takeFocus(false)
        } else {
            saveButton.takeFocus(false)
        }
    }

    function chooseIcon() {
        if (awaitingVerdict)
            return
        filePickerOpen = true
        // The card is an Overlay-layer surface, so it floats over the portal's
        // chooser and would swallow every click inside its own bounds. Unmap it
        // for the duration; `shown` stays true, so coming back is instant and
        // does not replay the entrance. The dim stays up and keeps the modal
        // reading.
        dialogBridge.setBlurPolygon([])
        visible = false
        // The dim is an Overlay layer surface and the chooser is an ordinary
        // window: it would open underneath. Take the backdrop down with the
        // card and bring both back together.
        dialogBridge.setBackdrop(false)
        iconPicker.open()
    }

    function restoreAfterPicker(selectEntry) {
        filePickerOpen = false
        if (leaving)
            return
        visible = true
        dialogBridge.setBackdrop(true)
        updateBlurRegion()
        dialogBridge.refreshBlurSoon()
        requestActivate()
        iconEntry.takeFocus(selectEntry)
    }

    function resetIcon() {
        if (awaitingVerdict)
            return
        iconTouched = true
        iconReset = true
        iconEntry.text = ""
        if (errorField === String(iconSpec.id || "icon"))
            errorState = false
        iconEntry.takeFocus(false)
    }

    function updateBlurRegion() {
        if (!visible || cardWidth <= 0 || cardHeight <= 0
            || (leaving && card.opacity < 0.06)) {
            dialogBridge.setBlurPolygon([])
            return
        }

        const scale = card.scale
        const centreX = card.x + cardWidth / 2
        const centreY = card.y + cardHeight / 2
        const points = Squircle.flattenedPoints(
            cardWidth, cardHeight, radius, squircleK, 0, 24)
        const output = []
        for (let i = 0; i < points.length; ++i) {
            output.push(Qt.point(
                centreX + (points[i].x + card.x - centreX) * scale,
                centreY + (points[i].y + card.y - centreY) * scale))
        }
        dialogBridge.setBlurPolygon(output)
    }

    onWidthChanged: {
        updateBlurRegion()
        if (visible && !shown)
            settleTimer.restart()
    }
    onHeightChanged: {
        updateBlurRegion()
        if (visible && !shown)
            settleTimer.restart()
    }
    onAwaitingVerdictChanged: {
        if (awaitingVerdict) {
            busyTimer.restart()
        } else {
            busyTimer.stop()
            busy = false
        }
    }

    Timer {
        id: busyTimer
        interval: 140
        onTriggered: root.busy = root.awaitingVerdict
    }
    Timer {
        id: settleTimer
        interval: 32
        onTriggered: {
            root.shown = true
            root.focusInitial()
        }
    }
    Timer {
        id: errorTimer
        interval: 1600
        onTriggered: root.errorState = false
    }
    Timer {
        id: exitTimer
        interval: root.exitDuration + 20
        onTriggered: {
            dialogBridge.setBlurPolygon([])
            root.visible = false
            root.leaving = false
            dialogBridge.animationFinished()
        }
    }

    FileDialog {
        id: iconPicker
        title: qsTr("Choose Icon")
        fileMode: FileDialog.OpenFile
        nameFilters: [
            qsTr("Images (*.png *.jpg *.jpeg *.webp *.svg)"),
            qsTr("All files (*)")
        ]
        onAccepted: {
            const path = dialogBridge.localFilePath(selectedFile)
            root.iconTouched = true
            root.iconReset = false
            iconEntry.text = path
            root.restoreAfterPicker(true)
        }
        onRejected: root.restoreAfterPicker(false)
    }

    // Hidden copies keep the row/stack decision tied to precisely the same font
    // configuration that the real button labels use.
    Item {
        visible: false
        Text {
            id: cancelMeasure
            text: root.dialogSpec.cancelLabel || "Cancel"
            font.family: "Inter Variable"
            font.weight: Font.DemiBold
            font.variableAxes: ({ "wght": Font.DemiBold })
            font.features: ({ "cpsp": 1, "ss04": 1, "cv03": 1, "cv04": 1 })
            font.pixelSize: 15
            font.letterSpacing: -0.2
        }
        Text {
            id: saveMeasure
            text: root.dialogSpec.okLabel || "Save"
            font.family: cancelMeasure.font.family
            font.weight: cancelMeasure.font.weight
            font.variableAxes: ({ "wght": Font.DemiBold })
            font.features: cancelMeasure.font.features
            font.pixelSize: cancelMeasure.font.pixelSize
            font.letterSpacing: cancelMeasure.font.letterSpacing
        }
    }

    Item {
        id: card
        x: root.placedLeft
        y: root.placedTop
        width: root.cardWidth
        height: root.cardHeight
        opacity: root.shown ? 1 : 0
        scale: root.shown ? 1 : (root.leaving ? root.exitScale : root.entranceFrom)
        transformOrigin: Item.Center
        focus: true

        Behavior on opacity {
            NumberAnimation {
                duration: root.leaving ? root.exitDuration : 180
                easing.type: root.leaving ? Easing.InCubic : Easing.OutCubic
            }
        }
        Behavior on scale {
            NumberAnimation {
                duration: root.leaving ? root.exitDuration : root.entranceDuration
                easing.type: root.leaving ? Easing.InCubic : Easing.OutBack
                easing.overshoot: root.entranceOvershoot
            }
        }
        onScaleChanged: root.updateBlurRegion()
        onOpacityChanged: if (root.leaving) root.updateBlurRegion()
        onXChanged: root.updateBlurRegion()
        onYChanged: root.updateBlurRegion()
        onWidthChanged: root.updateBlurRegion()
        onHeightChanged: root.updateBlurRegion()

        Keys.onEscapePressed: root.cancelDialog()
        Keys.onReturnPressed: root.submitDialog()
        Keys.onEnterPressed: root.submitDialog()

        // Help affordance, top-right (macdialog Plate.qml:832). Marked with
        // "i" rather than "?" — it discloses input rules, it does not open a
        // help browser.
        Rectangle {
            id: helpButton

            property bool blocked: root.awaitingVerdict
            readonly property bool hasActiveFocus: activeFocus
            readonly property bool navEnabled: visible && !blocked

            function takeFocus() { forceActiveFocus() }

            visible: root.hasIcon
            width: 28
            height: 28
            radius: height / 2
            color: "transparent"
            anchors.top: parent.top
            anchors.right: parent.right
            anchors.topMargin: 16 + root.cardPadTop
            anchors.rightMargin: 16
            activeFocusOnTab: true
            opacity: blocked ? 0.4 : 1
            Behavior on opacity { NumberAnimation { duration: 140 } }
            z: 3

            Keys.onSpacePressed: if (!blocked) root.helpOpen = !root.helpOpen
            Keys.onReturnPressed: if (!blocked) root.helpOpen = !root.helpOpen
            Keys.onEnterPressed: if (!blocked) root.helpOpen = !root.helpOpen
            Keys.onPressed: (event) => {
                switch (event.key) {
                case Qt.Key_Tab:
                case Qt.Key_Down:
                case Qt.Key_Right:
                    root.navigate(1)
                    event.accepted = true
                    break
                case Qt.Key_Backtab:
                case Qt.Key_Up:
                case Qt.Key_Left:
                    root.navigate(-1)
                    event.accepted = true
                    break
                }
            }

            Rectangle {
                anchors.fill: parent
                radius: parent.radius
                antialiasing: true
                color: root.helpOpen ? "#FFFFFFFF" : "#08FFFFFF"
                opacity: root.helpOpen ? 1.0 : (helpHover.hovered ? 0.25 : 0.15)
                Behavior on opacity { NumberAnimation { duration: 90 } }

                layer.enabled: visible && !root.helpOpen
                layer.smooth: true
                layer.samples: 4
                layer.effect: MultiEffect {
                    brightness: 10
                    contrast: 6
                    saturation: 1.0
                }
            }

            Text {
                anchors.centerIn: parent
                text: "?"
                color: root.helpOpen ? "#FF000000" : Qt.rgba(1, 1, 1, 0.92)
                font.family: "Inter Variable"
                font.weight: Font.DemiBold
                font.variableAxes: ({ "wght": Font.DemiBold })
                font.features: ({ "cpsp": 1, "ss04": 1, "cv03": 1, "cv04": 1 })
                font.pixelSize: 15
                font.letterSpacing: -0.2
            }

            FocusRing {
                ringWidth: root.focusRingWidth
                gap: root.focusRingGap
                ringColor: Qt.rgba(root.accent.r, root.accent.g, root.accent.b,
                                   root.focusRingAlpha)
                active: root.showFocusRing && helpButton.activeFocus
                        && !helpButton.blocked
            }

            HoverHandler {
                id: helpHover
                enabled: !helpButton.blocked
                cursorShape: Qt.PointingHandCursor
            }
            TapHandler {
                enabled: !helpButton.blocked
                onTapped: root.helpOpen = !root.helpOpen
            }
        }

        MouseArea {
            id: cardDrag

            property real pressX: 0
            property real pressY: 0

            anchors.fill: parent
            z: 1
            cursorShape: Qt.ArrowCursor
            acceptedButtons: Qt.LeftButton
            onPressed: (mouse) => {
                pressX = mouse.x
                pressY = mouse.y
                root.kbNav = false
                root.dragging = true
            }
            onPositionChanged: (mouse) => {
                if (!pressed)
                    return
                // Surface-local coordinates are stable now, so this is the
                // real pointer delta since the press.
                root.dragOffsetX += mouse.x - pressX
                root.dragOffsetY += mouse.y - pressY
            }
            onReleased: root.dragging = false
            onCanceled: root.dragging = false
        }

        SquircleSurface {
            anchors.fill: parent
            radius: root.radius
            handleFactor: root.squircleK
            shadowMargin: root.shadowMargin
            shadowBlurMax: root.shadowBlurMax
            shadowOpacity: root.shadowOpacity
            shadowOffsetY: root.shadowOffsetY
            shadowSpread: root.shadowSpread
            rimAdditive: root.rimAdditive
            rimIntensity: root.rimIntensity
            bellRim: root.bellRim
            rimDepth: root.rimDepth
            rimLight: root.rimLight
            glowDepth: root.glowDepth
            glowLight: root.glowLight
            outlineCenterStrength: root.outlineCenterStrength
            outlineCornerReach: root.outlineCornerReach
        }

        ColumnLayout {
            id: content
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            anchors.margins: root.pad
            anchors.topMargin: root.pad + root.cardPadTop
            spacing: 0
            z: 2

            // The subject's icon leads the card (macdialog's Plate order:
            // icon, headline, body), and it is the primary way to change it —
            // clicking opens the picker. The icon row below carries no second
            // preview of the same thing.
            Item {
                id: iconSlot
                visible: root.hasIcon
                Layout.preferredWidth: 64
                Layout.preferredHeight: 64
                Layout.topMargin: 6
                Layout.leftMargin: 6
                Layout.bottomMargin: 22
                scale: iconTap.pressed ? 0.94 : (iconHover.hovered ? 1.08 : 1)
                Behavior on scale {
                    NumberAnimation { duration: 150; easing.type: Easing.OutCubic }
                }

                // `applicable` is deliberately independent of `status`: binding
                // visibility straight into source would loop through the
                // loader's own status.
                Kirigami.Icon {
                    id: themePreview

                    readonly property bool applicable:
                        root.previewKind === "theme" && root.previewValue !== ""

                    anchors.fill: parent
                    visible: applicable && status !== Kirigami.Icon.Error
                    source: applicable ? root.previewValue : ""
                    // The shared placeholder below speaks for every unresolved
                    // value, so this must report the failure rather than quietly
                    // substituting its own fallback art.
                    fallback: ""
                    roundToIconSize: false
                }

                Image {
                    id: filePreview

                    readonly property bool applicable:
                        root.previewKind !== "theme" && root.previewValue !== ""
                    // Qt applies DPR to SVG file requests itself, but cannot
                    // infer the format from a data URI (the host's usual path).
                    readonly property real rasterScale:
                        root.previewKind === "path" && /\.(svg|svgz)$/.test(root.previewValue)
                            ? 1 : Screen.devicePixelRatio

                    anchors.fill: parent
                    visible: applicable && status !== Image.Error
                    source: applicable ? root.previewSource : ""
                    fillMode: Image.PreserveAspectFit
                    // SVG/data-URI previews may have a tiny intrinsic size.
                    // Decode once above the displayed physical size, with
                    // headroom for hover/entrance zoom. Mipmaps also filter
                    // large raster overrides without shimmering as they scale.
                    sourceSize: Qt.size(Math.ceil(width * rasterScale) * 2,
                                        Math.ceil(height * rasterScale) * 2)
                    smooth: true
                    mipmap: true
                    asynchronous: true
                    cache: false
                }

                // A name, path, or URI that resolves to nothing reads as the
                // unknown icon — never as an empty hole, which looks like the
                // dialog lost the icon rather than the value being wrong.
                Kirigami.Icon {
                    anchors.fill: parent
                    visible: !themePreview.visible && !filePreview.visible
                    source: "unknown"
                    roundToIconSize: false
                }

                HoverHandler {
                    id: iconHover
                    enabled: !root.awaitingVerdict
                    cursorShape: Qt.PointingHandCursor
                }
                TapHandler {
                    id: iconTap
                    enabled: !root.awaitingVerdict
                    onTapped: root.chooseIcon()
                }
            }

            MacWhiteLabel {
                Layout.fillWidth: true
                Layout.leftMargin: 6
                Layout.rightMargin: 12
                text: root.dialogSpec.title || ""
                variant: "main"
                font.pixelSize: 15
                wrapMode: Text.WordWrap
                lineHeight: 1.1
                Layout.topMargin: root.hasIcon ? 0 : 5
                // A body belongs to the headline, so it closes up against it;
                // without one the next thing is a field and keeps its air.
                Layout.bottomMargin: root.specBody ? 5 : 18
            }

            // Informative text: same secondary label and 15px size macdialog
            // uses, and it takes the rejection in place of the body — a card
            // with no fields has nowhere else to point an error.
            MacWhiteLabel {
                Layout.fillWidth: true
                Layout.leftMargin: 6
                Layout.rightMargin: 12
                Layout.bottomMargin: 22
                visible: text.length > 0
                text: root.bodyOverride || root.specBody
                variant: "sub"
                font.pixelSize: 15
                wrapMode: Text.WordWrap
            }

            ColumnLayout {
                visible: root.hasText
                Layout.fillWidth: true
                spacing: 6
                Layout.bottomMargin: 14

                MacWhiteLabel {
                    Layout.fillWidth: true
                    Layout.leftMargin: 6
                    text: root.textSpec ? (root.textSpec.label || "Name") : "Name"
                    variant: "sub"
                    font.pixelSize: 13
                }
                EntryField {
                    id: nameEntry
                    Layout.fillWidth: true
                    accent: root.accent
                    busy: root.busy
                    errorActive: root.errorState
                                 && root.hasText
                                 && root.errorField === String(root.textSpec.id || "name")
                    onAccepted: root.submitDialog()
                    onEdited: {
                        if (errorActive)
                            root.errorState = false
                    }
                    onNavigate: (delta) => root.navigate(delta)
                }
            }

            ColumnLayout {
                visible: root.hasChoice
                Layout.fillWidth: true
                spacing: 6
                Layout.bottomMargin: 14

                MacWhiteLabel {
                    Layout.fillWidth: true
                    Layout.leftMargin: 6
                    text: root.choiceSpec ? (root.choiceSpec.label || "Choose") : "Choose"
                    variant: "sub"
                    font.pixelSize: 13
                }

                Repeater {
                    id: choiceRepeater
                    model: root.hasChoice && root.choiceSpec.options
                        ? root.choiceSpec.options : []

                    ChoiceOption {
                        required property var modelData

                        Layout.fillWidth: true
                        value: String(modelData.value || "")
                        label: String(modelData.label || modelData.value || "")
                        detail: String(modelData.detail || "")
                        selected: root.choiceValue === value
                        blocked: root.awaitingVerdict || Boolean(modelData.disabled)
                        showFocusRing: root.showFocusRing
                        accent: root.accent
                        onChosen: (next) => {
                            root.choiceValue = next
                            root.errorState = false
                        }
                        onNavigate: (delta) => root.navigate(delta)
                    }
                }
            }

            ColumnLayout {
                visible: root.hasIcon
                Layout.fillWidth: true
                spacing: 6
                Layout.bottomMargin: 8

                MacWhiteLabel {
                    Layout.fillWidth: true
                    Layout.leftMargin: 6
                    text: root.iconSpec ? (root.iconSpec.label || "Icon") : "Icon"
                    variant: "sub"
                    font.pixelSize: 13
                }

                EntryField {
                    id: iconEntry
                    Layout.fillWidth: true
                    placeholder: qsTr("Theme name, /path, or data:image/…")
                    accent: root.accent
                    busy: root.busy
                    errorActive: root.errorState
                                 && root.hasIcon
                                 && root.errorField === String(root.iconSpec.id || "icon")
                    onAccepted: root.submitDialog()
                    onEdited: (text) => {
                        root.iconReset = false
                        root.iconTouched = text !== root.initialIconText
                        if (errorActive)
                            root.errorState = false
                    }
                    onNavigate: (delta) => root.navigate(delta)
                }

                RowLayout {
                    Layout.fillWidth: true
                    Layout.leftMargin: 1
                    Layout.topMargin: 2
                    spacing: 2

                    TextButton {
                        id: chooseButton
                        text: qsTr("Choose File…")
                        blocked: root.awaitingVerdict
                        showFocusRing: root.showFocusRing
                        accent: root.accent
                        onActivated: root.chooseIcon()
                        onNavigate: (delta) => root.navigate(delta)
                    }
                    TextButton {
                        id: resetButton
                        text: qsTr("Reset")
                        blocked: root.awaitingVerdict
                        showFocusRing: root.showFocusRing
                        accent: root.accent
                        onActivated: root.resetIcon()
                        onNavigate: (delta) => root.navigate(delta)
                    }
                    Item { Layout.fillWidth: true }
                }

                // Disclosed tips. `clip` keeps the text from spilling while the
                // slot animates, and the card height follows the layout.
                Item {
                    Layout.fillWidth: true
                    Layout.leftMargin: 6
                    Layout.rightMargin: 6
                    Layout.preferredHeight: root.helpOpen ? tips.implicitHeight + 6 : 0
                    visible: Layout.preferredHeight > 0.5
                    clip: true

                    Behavior on Layout.preferredHeight {
                        NumberAnimation { duration: 170; easing.type: Easing.OutCubic }
                    }

                    MacWhiteLabel {
                        id: tips
                        width: parent.width
                        y: parent.height - implicitHeight
                        text: root.tipsText
                        variant: "sub"
                        font.pixelSize: 12
                        lineHeight: 1.25
                        wrapMode: Text.WordWrap
                        opacity: root.helpOpen ? 1 : 0
                        Behavior on opacity { NumberAnimation { duration: 140 } }
                    }
                }
            }

            // One line is always reserved so the common single-line rejection
            // never moves the card; a longer message takes a second line and
            // the card grows by exactly that line. A rejection still REPLACES
            // the previous message rather than appending.
            Item {
                Layout.fillWidth: true
                // Reserved only on a card with fields, where the point is that
                // a rejection must not move anything. A confirmation has no
                // form to validate and shows its error in the body instead, so
                // reserving a line here would just be a gap above the buttons.
                Layout.preferredHeight: root.specBody
                    ? 0
                    : Math.max(17, errorLabel.implicitHeight)
                Layout.bottomMargin: visible && errorLabel.visible ? 20 : 0

                MacWhiteLabel {
                    id: errorLabel
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.bottom: parent.bottom
                    anchors.leftMargin: 6
                    anchors.rightMargin: 6
                    text: root.specBody ? "" : root.bodyOverride
                    visible: text.length > 0
                    variant: "sub"
                    font.pixelSize: 13
                    wrapMode: Text.WordWrap
                    maximumLineCount: 2
                    elide: Text.ElideRight
                }

                Behavior on Layout.bottomMargin {
                    NumberAnimation { duration: 170; easing.type: Easing.OutCubic }
                }
            }

            GridLayout {
                Layout.fillWidth: true
                Layout.preferredHeight: root.sideBySide ? 34 : 76
                columns: root.sideBySide ? 2 : 1
                columnSpacing: root.buttonSpacing
                rowSpacing: root.buttonSpacing

                PillButton {
                    id: cancelButton
                    text: root.dialogSpec.cancelLabel || "Cancel"
                    Layout.fillWidth: true
                    Layout.preferredWidth: 1
                    Layout.preferredHeight: 34
                    Layout.row: root.sideBySide ? 0 : 1
                    Layout.column: 0
                    showFocusRing: root.showFocusRing
                    accent: root.accent
                    onActivated: root.cancelDialog()
                    onNavigate: (delta) => root.navigate(delta)
                }
                PillButton {
                    id: saveButton
                    text: root.dialogSpec.okLabel || "Save"
                    primary: true
                    blocked: root.awaitingVerdict
                    waiting: root.busy
                    Layout.fillWidth: true
                    Layout.preferredWidth: 1
                    Layout.preferredHeight: 34
                    Layout.row: 0
                    Layout.column: root.sideBySide ? 1 : 0
                    showFocusRing: root.showFocusRing
                    accent: root.accent
                    onActivated: root.submitDialog()
                    onNavigate: (delta) => root.navigate(delta)
                }
            }
        }
    }
}
