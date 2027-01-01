// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Shapes

// The logo is a strip that is folded twice. It can fold itself open.
Item {
    id: logo
    property int size: Style.logo
    // How much of the strip has been laid down.
    property real part: 1
    readonly property real unit: size / 28
    readonly property real laid: part * part * (3 - 2 * part)
    function stage(from: real): real { return Math.max(0, Math.min(1, (laid - from) * 3)) }
    readonly property real first: stage(0)
    readonly property real second: stage(1 / 3)
    readonly property real third: stage(2 / 3)
    implicitWidth: size
    implicitHeight: size

    component Piece: ShapePath {
        id: piece
        // Two corners that stay and two that move, in the units of the drawing.
        required property list<point> corners
        strokeWidth: -1
        PathPolyline { path: piece.corners.concat(piece.corners[0]).map(p => Qt.point(p.x * logo.unit, p.y * logo.unit)) }
    }
    Icon { visible: logo.part >= 1; name: "logo"; size: logo.size }
    Shape {
        visible: logo.part < 1
        anchors.fill: parent
        preferredRendererType: Shape.CurveRenderer
        Piece {
            fillColor: Style.ink
            corners: [Qt.point(1.5, 4.5), Qt.point(1.5 + 13 * logo.first, 4.5),
                      Qt.point(1.5 + 5.5 * logo.first, 12.5), Qt.point(1.5, 12.5)]
        }
        Piece {
            fillColor: Style.hot
            corners: [Qt.point(14.5, 4.5), Qt.point(14.5 + 6.5 * logo.second, 4.5 + 11 * logo.second),
                      Qt.point(7 + 6.5 * logo.second, 12.5 + 11 * logo.second), Qt.point(7, 12.5)]
        }
        Piece {
            fillColor: Style.ink
            corners: [Qt.point(21, 15.5), Qt.point(21 + 5.5 * logo.third, 15.5),
                      Qt.point(13.5 + 13 * logo.third, 23.5), Qt.point(13.5, 23.5)]
        }
    }
}
