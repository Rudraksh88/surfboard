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
    layer.smooth: true
    layer.textureSize: Qt.size(width * 2.2, height * 2.2)
    layer.effect: MultiEffect {
        brightness: control.__sub ? 10.0 : 0.88
        contrast: control.__sub ? 8.8 : 0.1
        saturation: control.__sub ? 0.0 : 1.0
    }
}
