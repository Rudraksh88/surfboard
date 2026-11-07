import QtQuick
import "BackdropText.js" as BackdropText

// Whether a tooltip-style pill's text shows black (docs/adaptive-dots.md,
// "Fan labels"): the mean of the backdrop probe's values over the pill's run
// of points, under the pill's fill, with the dock tooltip's gap
// (BackdropText.js). Decided only when a reading arrives or the run moves,
// and `dark` changes only on a flip, so a reading redraws nothing else. No
// reading (no capable effect, or new points not read yet): the text keeps
// what it shows.
QtObject {
    id: tone
    property var probe: null
    property int first: 0
    property int count: 0
    // At creation a reading the probe already holds (the same points at the
    // last opening) decides; afterwards only `sample` changes it. The Fan
    // shows a change before its first frame at once (TooltipLabel
    // animateText), so a reopened Fan has the right text from that frame.
    property bool dark: BackdropText.nextDark(false, under())

    function under() {
        if (!probe || !probe.reading || count < 1) return -1;
        return BackdropText.underText(probe.meanLuma(first, count), TooltipStyle.fillColor);
    }
    function sample() {
        const next = BackdropText.nextDark(dark, under());
        if (next !== dark) dark = next;
    }
    onFirstChanged: sample()
    onCountChanged: sample()
    // The creation-time value stays; the binding goes.
    Component.onCompleted: dark = dark

    property Connections readings: Connections {
        target: tone.probe
        function onLumaChanged() { tone.sample(); }
    }
}
