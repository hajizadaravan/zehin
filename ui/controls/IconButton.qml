// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import QtQuick

Pressable {
    id: button

    property string name
    property int size: Style.icon
    property bool onPage: false
    property string shortcutText
    // A menu hangs from the button.
    property bool held: false

    implicitWidth: Style.control
    opacity: enabled ? 1 : Style.disabledOpacity
    foreground: !enabled ? Style.ink3 : over || down || checked || highlighted ? Style.ink : Style.ink2
    fill: held ? Style.link : !enabled ? Style.clear : down ? (onPage ? Style.page3 : Style.ground3)
        : over || checked || highlighted ? (onPage ? Style.page2 : Style.ground2) : Style.clear

    contentItem: Item {
        Icon {
            anchors.centerIn: parent
            name: button.name
            size: button.size
            color: button.foreground
        }
    }

    Pressable.Hint {
        text: button.text
        shortcutText: button.shortcutText
        wanted: button.hovered && !button.down && !button.held && button.text.length > 0
    }
}
