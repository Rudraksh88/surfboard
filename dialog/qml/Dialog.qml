import QtQuick
import QtQuick.Dialogs
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import org.kde.layershell as LayerShell
import "SquircleGeometry.js" as Squircle

Window {
    id: root

    property var dialogSpec: ({})
    property var textSpec: null
    property var iconSpec: null
    readonly property bool hasText: textSpec !== null
    readonly property bool hasIcon: iconSpec !== null

    readonly property color accent: "#0876d6"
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
    readonly property real rimIntensity: 1.0

    function snapUp(value) {
        return Math.ceil(value / pixelGrid) * pixelGrid
    }
    function snapNear(value) {
        return Math.round(value / pixelGrid) * pixelGrid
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
    property bool seenActive: false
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

    readonly property int buttonSpacing: 8
    readonly property real rowButtonWidth:
        (cardWidth - pad * 2 - buttonSpacing) / 2
    readonly property bool sideBySide: {
        const widest = Math.max(cancelMeasure.implicitWidth, saveMeasure.implicitWidth)
        return widest > 0 && widest + 32 <= rowButtonWidth
    }

    readonly property string previewValue: {
        if (!hasIcon)
            return ""
        if (iconReset)
            return iconSpec.defaultPreview || ""
        if (iconTouched)
            return iconEntry.text
        return iconSpec.preview || ""
    }
    readonly property string previewKind: iconSource(previewValue)

    visible: false
    color: "transparent"
    width: cardWidth + shadowMargin * 2
    height: cardHeight + shadowMargin * 2

    LayerShell.Window.layer: LayerShell.Window.LayerOverlay
    LayerShell.Window.anchors:
        LayerShell.Window.AnchorTop | LayerShell.Window.AnchorLeft
    LayerShell.Window.margins: ({
        "right": 0,
        "bottom": 0,
        "left": Math.max(0, snapNear((Screen.width - width) / 2)),
        "top": Math.max(0, snapNear(
            (Screen.height - height) / 2 - Math.round(Screen.height * 0.16)))
    })
    LayerShell.Window.keyboardInteractivity:
        LayerShell.Window.KeyboardInteractivityExclusive
    LayerShell.Window.exclusionZone: -1
    LayerShell.Window.scope: "surfboard-dialog"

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

        nameEntry.text = textSpec ? (textSpec.value || "") : ""
        nameEntry.placeholder = textSpec ? (textSpec.placeholder || "") : ""

        const override = iconSpec ? iconSpec.override : null
        initialIconText = override && override.value !== undefined
            ? String(override.value) : ""
        iconEntry.text = initialIconText
        iconTouched = false
        iconReset = false

        awaitingVerdict = false
        busy = false
        bodyOverride = ""
        errorState = false
        errorField = ""
        kbNav = false
        seenActive = false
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
            const result = ({ "changed": iconTouched })
            if (iconTouched) {
                if (iconReset) {
                    result.icon = null
                } else {
                    result.icon = ({
                        "src": iconSource(iconEntry.text),
                        "value": iconEntry.text
                    })
                }
            }
            values[String(iconSpec.id)] = result
        }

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
        if (hasIcon) {
            candidates.push(iconEntry)
            candidates.push(chooseButton)
            candidates.push(resetButton)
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
        } else {
            saveButton.takeFocus(false)
        }
    }

    function chooseIcon() {
        if (awaitingVerdict)
            return
        filePickerOpen = true
        iconPicker.open()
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
        const centreX = shadowMargin + cardWidth / 2
        const centreY = shadowMargin + cardHeight / 2
        const points = Squircle.flattenedPoints(
            cardWidth, cardHeight, radius, squircleK, 0, 24)
        const output = []
        for (let i = 0; i < points.length; ++i) {
            output.push(Qt.point(
                centreX + (points[i].x + shadowMargin - centreX) * scale,
                centreY + (points[i].y + shadowMargin - centreY) * scale))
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
    onActiveChanged: {
        if (active) {
            seenActive = true
        } else if (seenActive && visible && !leaving && !awaitingVerdict
                   && !filePickerOpen && !dialogBridge.noFocusDismiss) {
            Qt.callLater(function() {
                if (!root.active && !root.filePickerOpen && !root.leaving
                    && !root.awaitingVerdict) {
                    root.cancelDialog()
                }
            })
        }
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
            qsTr("Images (*.png *.jpg *.jpeg *.webp *.svg *.svgz *.bmp *.gif *.ico)"),
            qsTr("All files (*)")
        ]
        onAccepted: {
            const path = dialogBridge.localFilePath(selectedFile)
            root.iconTouched = true
            root.iconReset = false
            iconEntry.text = path
            root.filePickerOpen = false
            if (!root.leaving) {
                root.requestActivate()
                iconEntry.takeFocus(true)
            }
        }
        onRejected: {
            root.filePickerOpen = false
            if (!root.leaving) {
                root.requestActivate()
                iconEntry.takeFocus(false)
            }
        }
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
        x: root.shadowMargin
        y: root.shadowMargin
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

        Keys.onEscapePressed: root.cancelDialog()
        Keys.onReturnPressed: root.submitDialog()
        Keys.onEnterPressed: root.submitDialog()

        TapHandler { onTapped: root.kbNav = false }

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

            MacWhiteLabel {
                Layout.fillWidth: true
                Layout.leftMargin: 5
                Layout.rightMargin: 5
                text: root.dialogSpec.title || ""
                variant: "main"
                font.pixelSize: 15
                wrapMode: Text.WordWrap
                lineHeight: 1.1
                Layout.topMargin: 5
                Layout.bottomMargin: 18
            }

            ColumnLayout {
                visible: root.hasText
                Layout.fillWidth: true
                spacing: 6
                Layout.bottomMargin: 14

                MacWhiteLabel {
                    Layout.fillWidth: true
                    Layout.leftMargin: 2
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
                visible: root.hasIcon
                Layout.fillWidth: true
                spacing: 6
                Layout.bottomMargin: 14

                MacWhiteLabel {
                    Layout.fillWidth: true
                    Layout.leftMargin: 2
                    text: root.iconSpec ? (root.iconSpec.label || "Icon") : "Icon"
                    variant: "sub"
                    font.pixelSize: 13
                }

                RowLayout {
                    Layout.fillWidth: true
                    spacing: 10

                    Rectangle {
                        Layout.preferredWidth: 48
                        Layout.preferredHeight: 48
                        Layout.alignment: Qt.AlignTop
                        radius: 12
                        color: Qt.rgba(0, 0, 0, 0.20)
                        border.width: 1
                        border.color: Qt.rgba(1, 1, 1, 0.08)

                        Kirigami.Icon {
                            anchors.fill: parent
                            anchors.margins: 3
                            visible: root.previewKind === "theme"
                            source: root.previewValue
                            roundToIconSize: false
                        }
                        Image {
                            anchors.fill: parent
                            anchors.margins: 3
                            visible: root.previewKind !== "theme"
                            source: visible ? root.previewValue : ""
                            fillMode: Image.PreserveAspectFit
                            asynchronous: true
                            cache: false
                        }
                    }

                    ColumnLayout {
                        Layout.fillWidth: true
                        spacing: 6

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
                                root.iconTouched = true
                                root.iconReset = false
                                if (errorActive)
                                    root.errorState = false
                            }
                            onNavigate: (delta) => root.navigate(delta)
                        }

                        RowLayout {
                            spacing: 6
                            PillButton {
                                id: chooseButton
                                text: qsTr("Choose File…")
                                compact: true
                                blocked: root.awaitingVerdict
                                showFocusRing: root.showFocusRing
                                accent: root.accent
                                onActivated: root.chooseIcon()
                                onNavigate: (delta) => root.navigate(delta)
                            }
                            PillButton {
                                id: resetButton
                                text: qsTr("Reset")
                                compact: true
                                blocked: root.awaitingVerdict
                                showFocusRing: root.showFocusRing
                                accent: root.accent
                                onActivated: root.resetIcon()
                                onNavigate: (delta) => root.navigate(delta)
                            }
                            Item { Layout.fillWidth: true }
                        }
                    }
                }
            }

            // A fixed slot means a rejection replaces the prior message rather
            // than appending another row or changing the card's geometry.
            Item {
                Layout.fillWidth: true
                Layout.preferredHeight: 34
                Layout.bottomMargin: 10

                MacWhiteLabel {
                    anchors.fill: parent
                    anchors.leftMargin: 5
                    anchors.rightMargin: 5
                    text: root.bodyOverride
                    visible: text.length > 0
                    variant: "sub"
                    font.pixelSize: 13
                    wrapMode: Text.WordWrap
                    maximumLineCount: 2
                    elide: Text.ElideRight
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
