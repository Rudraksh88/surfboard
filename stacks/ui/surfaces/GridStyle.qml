pragma Singleton
import QtQuick

// The Grid's appearance in one place (cells, header pill, scroll edges), for
// the settings stage to take over. Text colours stand in for MacWhiteLabel's
// main and subdued vibrancy over the Grid's usual dark glass with plain alpha:
// per-label effect layers for 50 cells are not worth it yet.
QtObject {
    id: style
    readonly property string fontFamily: "Inter Variable"
    readonly property var fontFeatures: ({ "cv03": 1, "cv04": 1, "ss04": 1 })
    readonly property real letterSpacing: -0.1
    // File names; their size and kind a pixel smaller at the regular weight,
    // which the search field shares.
    readonly property int fontPixelSize: 14
    readonly property int nameFontWeight: 600
    readonly property var nameFontVariableAxes: ({ "wght": 600 })
    readonly property int detailFontPixelSize: 13
    readonly property int fontWeight: 550
    readonly property var fontVariableAxes: ({ "wght": 550 })
    // Label measurers, shared by every cell. A label's own FontMetrics would
    // still hold the default UI font when its rows are first measured (a
    // component's bindings run before its children's), and nothing measures
    // them again; the singleton is complete before any label reads it.
    readonly property FontMetrics nameMetrics: FontMetrics {
        font.family: style.fontFamily
        font.pixelSize: style.fontPixelSize
        font.weight: style.nameFontWeight
        font.variableAxes: style.nameFontVariableAxes
        font.features: style.fontFeatures
        font.letterSpacing: style.letterSpacing
    }
    readonly property FontMetrics detailMetrics: FontMetrics {
        font.family: style.fontFamily
        font.pixelSize: style.detailFontPixelSize
        font.weight: style.fontWeight
        font.variableAxes: style.fontVariableAxes
        font.features: style.fontFeatures
        font.letterSpacing: style.letterSpacing
    }
    // Size and kind rows shrink with their text, so the selection fill pads
    // them as it pads the name.
    readonly property real rowHeight: 19
    readonly property real detailRowHeight: Math.round(rowHeight * detailFontPixelSize / fontPixelSize)
    readonly property color nameColor: Qt.rgba(1, 1, 1, 0.85)
    readonly property color detailColor: Qt.rgba(1, 1, 1, 0.5)
    // The fill behind selected labels (and the search field's selected text),
    // resolved by the host from Settings → Stacks → Selection color (White,
    // System accent or Custom) and sent with an opening when it changed
    // (shell.qml `applyStyle`). White at 0.2 until then (user, 2026-09-27).
    property var settings: ({})
    readonly property color selectionColor: {
        const color = Qt.color(settings.selection_color || "#FFFFFF");
        const opacity = typeof settings.selection_opacity === "number" ? settings.selection_opacity : 0.2;
        return Qt.rgba(color.r, color.g, color.b, Math.max(0, Math.min(1, opacity)));
    }
    // Selected text stays white unless the fill is light enough to wash it
    // out: relative luminance times coverage over the dark glass.
    readonly property color selectedTextColor: {
        const linear = c => c <= 0.04045 ? c / 12.92 : Math.pow((c + 0.055) / 1.055, 2.4);
        const c = selectionColor;
        const luminance = 0.2126 * linear(c.r) + 0.7152 * linear(c.g) + 0.0722 * linear(c.b);
        return luminance * c.a > 0.45 ? Qt.rgba(0, 0, 0, 0.85) : "white";
    }
    // Label rows: padding round each text row and the shoulder radius, as in
    // the user's Dolphin fork (7 / 2 / 5).
    readonly property real labelPaddingX: 7
    readonly property real labelPaddingY: 2
    readonly property real labelRadius: 5
    // Thumbnail highlight: light added by the subdued vibrancy, sized to the
    // mockup's lift (about +36/255 over the glass). A selected square shows
    // this share of it, fainter than the label's fill (user, 2026-09-27);
    // hover shows the selected look (square and label fill) at hoverOpacity,
    // without selecting.
    readonly property real highlightLift: 0.14
    readonly property real selectedSquareOpacity: 0.6
    readonly property real hoverOpacity: 0.5
    readonly property real highlightRadius: 6
    readonly property int highlightFadeMs: 150
    // The marquee (Marquee.qml) in the selection colour's hue at these
    // opacities, whatever the colour's own (System accent is opaque), with
    // a border of one whole device pixel at the window's scale, rounded; the
    // border toned down from 0.7 (user, 2026-10-25). Released, it fades out.
    readonly property real marqueeFillOpacity: 0.2
    readonly property real marqueeBorderOpacity: 0.5
    readonly property real marqueeRadius: 4
    readonly property int marqueeFadeMs: 200
    // The header's action pill (HeaderActions): a light fill in place of the
    // tooltip's, and its own glass, fitted to Safari's toolbar pills (macOS 26,
    // measured from a screenshot; docs/stacks-grid-revamp.md "Safari's pill
    // glass"): a crisp rim on the outline over a glow that falls off within
    // about 6 pt, the bell light's caps fading out at mid-height, and a dark
    // ring strongest across the caps' middles. Up a cap it fades by angle to
    // a third along the top and bottom by about 55 degrees, as in the
    // Settings and Safari nav pills (light appearance, 2026-11-25; the
    // shares 0.74, 0.64, 0.48, 0.34 at 15, 30, 45, 60 degrees).
    readonly property color pillFillColor: Qt.rgba(1, 1, 1, 0.1)
    // Its caps (GlassBlob): Apple's continuous capsule, fitted first to the
    // macOS 26 Notes toolbar and tab pills at full resolution (reach 1.18,
    // 2.05 to 2.25), then jointly to the Settings and Safari nav pills: each
    // cap is round at its tip and eases into the top and bottom over 1.10
    // radii, its exponent going from 2.04 at the tip to 2.24 where it meets
    // them (rms 0.0037 and 0.0072 of the radius off those pills, where 1.18
    // gave 0.0053 and 0.0108). The tooltip's corner (k 0.6073, 2.18
    // everywhere) read boxy; a reach of 1.48 at 1.95 pointed.
    readonly property real pillCornerExponent: 2.04
    readonly property real pillCapReach: 1.1
    readonly property real pillCapJunctionExponent: 2.24
    readonly property real pillRimDepth: 0.8
    readonly property real pillRimLight: 0.24
    readonly property real pillGlowDepth: 8
    readonly property real pillGlowLight: 0.07
    readonly property real pillGlowFalloff: 3.5
    readonly property real pillRingWidth: 0.75
    readonly property real pillRingOpacity: 0.4
    readonly property real pillRingCenterStrength: 0.34
    readonly property real pillRingFadeAngle: 55 * Math.PI / 180
    // Pressed, the pill lights up under the pointer, after iOS 26's glass
    // (TouchGlow.js): white light adding this much at the pointer, a Gaussian
    // of this radius, spreading out as it fades once let go.
    readonly property color pillTouchGlowColor: Qt.rgba(1, 1, 1, 0.12)
    readonly property real pillTouchGlowRadius: 20
    // Hovered, the same glow at this share of the light, coming up as the
    // pointer arrives and fading where it is as it leaves (0.45 read a
    // little faint: user).
    readonly property real pillHoverGlow: 0.5
    // Scroll edges (ScrollEdges.qml): content under the header blurs to this
    // Gaussian sigma and fades to this opacity at the panel's top, over this
    // share of the strip; a shallower strip does the same at the bottom edge
    // while more content remains (the mockup's last label lines, over about
    // 44 px).
    readonly property real headerEdgeBlur: 12
    // The header strip reaches this far below the header: rows start to blur
    // just before they pass under it.
    readonly property real headerEdgeBelow: 15
    readonly property real headerEdgeAlpha: 0.1
    readonly property real headerEdgeFadeEnd: 1
    readonly property real bottomEdgeHeight: 44
    readonly property real bottomEdgeBlur: 3.5
    readonly property real bottomEdgeAlpha: 0.35
    // Behind the header's pill, rows blur evenly to this sigma instead
    // (HeaderBackdrop.qml), so the pill reads as a layer over the strip.
    readonly property real pillBackdropBlur: 12
}
