import QtQuick
import ".."

// Text in Settings' type: SF Pro Text as distance-field glyphs, unhinted, with
// grayscale antialiasing (the host sets QSG_DISTANCEFIELD_ANTIALIASING=gray).
// Rig A/B against WebKit (same advances): FreeType glyphs (NativeRendering)
// came out 16-35 % heavier, the outline renderer 5-10 % and about 70 MiB
// more for the page; distance fields match WebKit's ink within 1 %.
//
// Placed in its line box as CSS places it: WebKit rounds the font's ascent
// and descent to whole px, a `line-height` box puts the floor of half the rest
// above (the rig A/B: 16 px labels, 14 px hints and the 17 px title all match
// only with the floor), and the baseline sits round(ascent) below that.
// `lineBox` is the CSS line-height, which WebKit truncates to whole px (the
// footnotes' 11 x 1.45 lays out as 15 px lines); 0 is `normal` (rounded
// ascent + descent + line gap). Wrapped text gets the same box per line.
Text {
    id: label

    property real lineBox: 0

    readonly property real ascentPx: Math.round(metrics.ascent)
    readonly property real descentPx: Math.round(metrics.descent)
    readonly property real box: lineBox > 0 ? Math.floor(lineBox) : ascentPx + descentPx + Math.round(metrics.leading)

    font.family: Style.fontUi
    font.pixelSize: Style.labelSize
    font.hintingPreference: Font.PreferNoHinting
    color: Style.inkHi
    // Names, paths and status messages are literal text. Formatted
    // footnotes opt in to rich text explicitly.
    textFormat: Text.PlainText
    renderType: Text.QtRendering
    lineHeightMode: Text.FixedHeight
    lineHeight: box
    // Rich text (a footnote with an inline mono run, its line height set in
    // CSS by the caller) puts a fixed line's whole leading above the glyphs
    // where plain text puts half: move it up by the other half.
    readonly property bool rich: textFormat === Text.RichText
    topPadding: Math.floor((box - ascentPx - descentPx) / 2) + ascentPx - metrics.ascent
        - (rich ? (box - metrics.ascent - metrics.descent) / 2 : 0)
    height: rich ? Math.max(box, Math.round(contentHeight / box) * box) : Math.max(1, lineCount) * box
    verticalAlignment: Text.AlignTop
    elide: Text.ElideRight
    // centring anchors would round to whole logical px (1.5 device px)
    anchors.alignWhenCentered: false

    FontMetrics {
        id: metrics
        font: label.font
    }
}
