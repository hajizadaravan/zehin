// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import QtQuick
import QtQuick.Shapes

// A paper strip that leaves one edge, folds once and arrives at another.
Shape {
    id: fold
    property real from0
    property real from1
    property real to0
    property real to1
    property color colour: Style.link
    property color back: Style.link2
    // The hatch stands for an agent, as in the margin of a note.
    property bool hatched: false
    readonly property real drop: (to0 + to1 - from0 - from1) / 2
    readonly property real reach: width / 2 - Math.min(10,width * 0.15)
    readonly property real lean: Math.min(Math.abs(drop) * 0.22, 11, reach / 2,
                                          (from1 - from0 + to1 - to0) * 0.22 + 2) * Math.sign(drop)
    readonly property real side: reach - Math.abs(lean)
    readonly property real middle: width / 2
    readonly property point tl: Qt.point(middle - side + lean,from0)
    readonly property point tr: Qt.point(middle + side + lean,to0)
    readonly property point br: Qt.point(middle + side - lean,to1)
    readonly property point bl: Qt.point(middle - side - lean,from1)
    preferredRendererType: Shape.CurveRenderer
    ShapePath {
        strokeWidth: -1
        fillColor: fold.colour
        PathPolyline { path: [Qt.point(0,fold.from0),fold.tl,fold.tr,Qt.point(fold.width,fold.to0),
                              Qt.point(fold.width,fold.to1),fold.br,fold.bl,Qt.point(0,fold.from1),Qt.point(0,fold.from0)] }
    }
    ShapePath {
        strokeWidth: -1
        fillColor: fold.back
        PathPolyline { path: [fold.tl,fold.tr,fold.br,fold.bl,fold.tl] }
    }
    ShapePath {
        strokeWidth: -1
        fillColor: Style.clear
        fillGradient: LinearGradient {
            x1: 0; y1: 0; x2: 4; y2: 4
            spread: ShapeGradient.RepeatSpread
            GradientStop { position: 0; color: Style.clear }
            GradientStop { position: 0.64; color: Style.clear }
            GradientStop { position: 0.68; color: Style.ink }
            GradientStop { position: 0.96; color: Style.ink }
            GradientStop { position: 1; color: Style.clear }
        }
        PathPolyline { path: fold.hatched ? [fold.tl,fold.tr,fold.br,fold.bl,fold.tl] : [] }
    }
}
