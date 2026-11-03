import QtQuick
import "../lib/slider-value.mjs" as Slider
import ".."

// The macOS settings row with a slider and a stepper field (frontend
// SliderRow.svelte), same contract: the slider and the steppers preview
// live and commit 220 ms after the last move; typing previews in-range
// values and commits on Enter or leaving the field; Escape restores. The
// slider's keys commit each step, as a release does; the field's Up/Down take
// the stepper path.
FormRow {
    id: row

    property real value: current !== undefined ? Number(current) : 0
    property real min: 0
    property real max: 100
    property real step: 1
    property string unit

    property real draft: 0
    property bool editing: false
    // the field's text while it is being typed, else null
    property var typed: null
    readonly property bool collapsed: Slider.collapsed(min, max)

    format: v => v + unit

    function sync() {
        if (editing) return;
        const next = Slider.shown(value, min, max);
        if (next !== null) draft = next;
    }
    // A normalized echo can keep the same number (e.g. 60.4 rounds to 60).
    // Its new source object must still replace an already-finished draft.
    onSourceChanged: sync()
    onValueChanged: sync()
    onMinChanged: sync()
    onMaxChanged: sync()
    onEditingChanged: sync()
    Component.onCompleted: sync()
    onCancelEdit: {
        idle.stop();
        typed = null;
        editing = false;
        sync();
        field.refresh();
    }

    // the slider and stepper path: live preview plus the idle commit
    function schedule(raw) {
        const next = Slider.bounded(raw, min, max);
        if (next === null) return;
        editing = true;
        draft = next;
        sendPreview(next);
        idle.restart();
    }
    function commitSlider() {
        idle.stop();
        if (!editing) return;
        // Bounds can shrink during an edit (the indicator's coupled range).
        // Keep the bounded input before clearing editing resyncs the host echo.
        const next = Slider.shown(draft, min, max);
        editing = false;
        if (next === null) return;
        draft = next;
        sendCommit(next);
    }
    function typedInput(raw) {
        editing = true;
        // WebKit's number input reads "" for anything not a number
        if (raw.trim() === "" || !Number.isFinite(Number(raw))) return;
        typed = raw;
        const numeric = Number(raw);
        if (numeric >= min && numeric <= max) {
            draft = numeric;
            sendPreview(numeric);
        }
    }
    function settleNumber() {
        if (!editing && typed === null) return;
        // Focus alone (Tab passing through) typed nothing and has no step
        // pending: it commits nothing, so no echo it held back is undone.
        if (typed === null && !idle.running) {
            editing = false;
            field.refresh();
            return;
        }
        const next = Slider.bounded(typed !== null ? typed : draft, min, max);
        typed = null;
        editing = false;
        field.refresh();
        if (next === null) {
            draft = Number(value);
            return;
        }
        draft = next;
        sendPreview(next);
        sendCommit(next);
    }
    function cancelNumber() {
        idle.stop();
        typed = null;
        editing = false;
        draft = Number(value);
        field.refresh();
        sendPreview(draft);
    }

    Timer {
        id: idle
        interval: 220
        onTriggered: row.commitSlider()
    }

    Row {
        spacing: Style.rowGap

        RangeSlider {
            anchors.verticalCenter: parent.verticalCenter
            width: 158
            value: row.draft
            min: row.min
            max: row.max
            step: row.step
            onPressed: row.editing = true
            onMoved: value => row.schedule(value)
            onReleased: changed => changed ? row.commitSlider() : row.settleIdlePress()
        }
        Row {
            anchors.verticalCenter: parent.verticalCenter
            spacing: 5
            StepperField {
                id: field
                text: row.typed !== null ? row.typed : Slider.format(row.draft, row.step)
                collapsed: row.collapsed
                dirty: row.typed !== null || idle.running
                function refresh() {
                    input.text = Qt.binding(() => field.text);
                }
                onFocused: row.editing = true
                onEdited: text => row.typedInput(text)
                onSettled: row.settleNumber()
                onCancelled: row.cancelNumber()
                onStepped: direction => {
                    row.typed = null;
                    row.schedule(row.draft + direction * row.step);
                    // typed text the step replaced (the field keeps focus)
                    refresh();
                }
            }
            UiText {
                anchors.verticalCenter: parent.verticalCenter
                width: 16
                text: row.unit
                color: Style.inkLo
                font.pixelSize: 11
                elide: Text.ElideNone
            }
        }
    }

    // A press that never moved the knob sends no change event in WebKit and
    // left the row marked as editing; it ends here instead.
    function settleIdlePress() {
        if (!idle.running) editing = false;
    }
}
