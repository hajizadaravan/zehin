// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import QtQuick

Pressable {
    id: button

    property string variant: "default"
    property string iconName
    property bool onGround: false
    property bool onHighlight: false

    horizontalPadding: variant === "text" ? Style.inset : Style.buttonPadding
    spacing: Style.labelGap
    foreground: !enabled ? Style.ink3 : variant === "primary" ? Style.page
        : variant === "danger" ? (down ? Style.badOnLink : Style.bad) : variant === "text" && !over ? Style.ink2 : Style.ink
    fill: !enabled ? Style.page2
        : variant === "primary" ? (down ? Style.ink3 : over ? Style.ink2 : Style.ink)
        : variant === "text" ? (down ? Style.page3 : over ? Style.page2 : Style.clear)
        // A row that is lit up has the colour of `link` itself.
        : down ? (onHighlight ? Style.link2 : Style.link) : onGround ? (over ? Style.ground3 : Style.ground2)
        : onHighlight ? (over ? Style.page2 : Style.page) : over ? Style.page3 : Style.page2

    contentItem: Row {
        spacing: button.spacing
        Icon {
            anchors.verticalCenter: parent.verticalCenter
            name: button.iconName
            visible: name.length > 0
            size: Style.smallIcon
            color: button.foreground
        }
        Text {
            height: parent.height
            verticalAlignment: Text.AlignVCenter
            text: button.text
            textFormat: Text.PlainText
            font: button.font
            color: button.foreground
        }
    }
}
