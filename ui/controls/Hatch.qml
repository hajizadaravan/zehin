// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

pragma ComponentBehavior: Bound
import QtQuick

// The mark an agent leaves in the margin of a note.
Item {
    id: hatch
    property color colour: Style.ink3
    width: 6
    clip: true
    Repeater {
        model: Math.ceil(hatch.height / 6) + 1
        Rectangle {
            required property int index
            x: -3
            y: index * 6 - 1
            width: 12
            height: 1.8
            rotation: -45
            antialiasing: true
            color: hatch.colour
        }
    }
}
