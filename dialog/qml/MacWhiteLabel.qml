/*
    SPDX-FileCopyrightText: 2026 Rudraksh Tripathi

    SPDX-License-Identifier: GPL-2.0-only OR GPL-3.0-only OR LicenseRef-KDE-Accepted-GPL
*/

import QtQuick
import QtQuick.Effects

// Keep the root as QtQuick.Text. Replacing only this root with the Plasma label
// wrapper was enough to make the same glyphs visibly soft in macdialog.
Text {
    id: control

    property string variant: "main"
    readonly property bool __sub: variant === "sub"
    property int __fontWeight: __sub ? Font.Medium : Font.Bold

    textFormat: Text.PlainText
    color: __sub ? "#08FFFFFF" : Qt.rgba(1, 1, 1, 0.88)
    opacity: __sub ? 1.0 : 0.48
    font.weight: __fontWeight
    font.letterSpacing: __sub ? 0 : 0.2
    font.features: ({ "cpsp": 1, "ss04": 1, "cv03": 1, "cv04": 1 })
    font.family: "Inter Variable"
    font.variableAxes: ({ "wght": __fontWeight })

    layer.enabled: visible
    // Secondary text starts at 8/255 alpha. RGBA8 leaves only eight nonzero
    // coverage steps before MultiEffect amplifies them into visible jaggies.
    layer.format: ShaderEffectSource.RGBA16F
    layer.smooth: true
    layer.mipmap: true
    // Explicit textureSize is in physical pixels; Qt does not apply the
    // output scale to it. Keep a 2x sample grid at every DPR and filter its
    // reduction, including while the card animates, instead of skipping texels.
    layer.textureSize: Qt.size(Math.max(1, Math.ceil(width * Screen.devicePixelRatio)) * 2,
                               Math.max(1, Math.ceil(height * Screen.devicePixelRatio)) * 2)
    layer.effect: MultiEffect {
        brightness: control.__sub ? 10.0 : 0.88
        contrast: control.__sub ? 8.8 : 0.1
        saturation: control.__sub ? 0.0 : 1.0
    }
}
