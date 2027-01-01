// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import QtQuick

Pressable {
    id: toggle

    property bool onHighlight: false

    implicitWidth: Style.toggleWidth
    implicitHeight: Style.toggleHeight
    checkable: true
    Accessible.role: Accessible.CheckBox
    Accessible.checked: checked
    // How far the knob has come, 0 to 1. It keeps time while animations are off too,
    // so the switch that turns them on is the first thing to move.
    property real slid: checked ? 1 : 0
    readonly property real side: Style.moves ? slid : checked ? 1 : 0
    fill: Style.blend(onHighlight ? Style.link3 : Style.link2, Style.ink, side)
    Behavior on slid {
        NumberAnimation { duration: Style.toggleTime || 120; easing.type: Easing.OutCubic }
    }
    opacity: enabled ? 1 : Style.disabledOpacity

    contentItem: Item {
        Rectangle {
            anchors.verticalCenter: parent.verticalCenter
            x: inset + (parent.width - width - 2 * inset) * toggle.side
            readonly property real inset: (parent.height - height) / 2
            width: toggle.down ? Style.toggleReach + Style.radius : height
            height: toggle.hovered ? Style.toggleReach : Style.toggleKnob
            color: Style.page
            radius: Style.hairline
            Behavior on width { NumberAnimation { duration: Style.toggleTime; easing.type: Style.curve } }
            Behavior on height { NumberAnimation { duration: Style.toggleTime; easing.type: Style.curve } }
        }
    }
}
