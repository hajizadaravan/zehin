// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import QtQuick

// Lets something that has just appeared settle into its place. It can be read
// and used from the first frame. `left` is the part of the way still ahead.
NumberAnimation {
    id: arrival
    property real way: 1
    property point offset
    readonly property real left: Style.moves && running ? 1 - way : 0
    readonly property real x: offset.x * left
    readonly property real y: offset.y * left
    readonly property real opacity: 1 - 0.7 * left * left

    readonly property Translate shift: Translate { x: arrival.x; y: arrival.y }

    function play(dx: real, dy: real) {
        if (!Style.moves) return
        offset = Qt.point(dx, dy)
        restart()
    }

    target: arrival
    property: "way"
    from: 0
    to: 1
    duration: Style.slow
    easing.type: Style.curve
}
