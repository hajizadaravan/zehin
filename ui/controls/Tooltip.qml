// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import QtQuick
import QtQuick.Templates as T

T.ToolTip {
    id: tip

    property string shortcutText
    property string agent

    x: parent ? (parent.width - width) / 2 : 0
    y: parent ? parent.height + Style.labelGap : 0
    margins: Style.inset
    delay: Style.tooltipDelay
    horizontalPadding: Style.inset
    implicitWidth: implicitContentWidth + horizontalPadding * 2
    implicitHeight: Style.tipHeight
    closePolicy: T.Popup.CloseOnEscape | T.Popup.CloseOnPressOutside
    property real risen: 1
    readonly property real lift: Style.moves ? -Style.radius * (1 - risen) : 0
    enter: Transition {
        NumberAnimation { property: "opacity"; from: 0; to: 1; duration: Style.fast }
        NumberAnimation { target: tip; property: "risen"; from: 0; to: 1; duration: Style.normal; easing.type: Style.curve }
    }
    exit: Transition {
        NumberAnimation { property: "opacity"; from: 1; to: 0; duration: Style.fast }
    }
    background: Rectangle { radius: Style.radius; color: Style.ink; transform: Translate { y: tip.lift } }
    contentItem: Row {
        transform: Translate { y: tip.lift }
        spacing: Style.tipGap
        AgentLogo {
            anchors.verticalCenter: parent.verticalCenter
            visible: tip.agent !== ""
            agent: tip.agent
            color: Style.page
        }
        Text {
            anchors.verticalCenter: parent.verticalCenter
            text: tip.text
            width: Math.ceil(implicitWidth * scale)
            textFormat: Text.PlainText
            font: Style.bodyFont
            transformOrigin: Item.Left
            scale: Style.tipSize / font.pixelSize
            color: Style.page
        }
        Text {
            anchors.verticalCenter: parent.verticalCenter
            visible: text.length > 0
            text: tip.shortcutText
            textFormat: Text.PlainText
            font: Style.keyFont
            color: Style.page
            opacity: Style.shortcutOpacity
        }
    }
}
