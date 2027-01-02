// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import QtQuick

// The name of a note that opens it.
Pressable {
    id: link
    implicitHeight: 22
    horizontalPadding: 0
    fill: Style.clear
    font: Style.type(14, 620, 100)
    Accessible.role: Accessible.Link
    Accessible.name: qsTr("Open %1").arg(text)
    contentItem: Label {
        text: link.text
        font: link.font
        color: link.foreground
        Rectangle {
            visible: link.hovered
            width: Math.min(parent.width, parent.implicitWidth)
            y: parent.height - 2
            height: Style.hairline
            color: Style.ink
        }
    }
}
