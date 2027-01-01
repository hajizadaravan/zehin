// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import QtQuick
import QtQuick.Templates as T

T.Popup {
    id: toast

    property string text
    property string action
    property int timeout: action ? Style.actionTimeout : Style.toastTimeout
    signal triggered()

    function show(message, label = "") {
        text = message
        action = label
        open()
        if (timeout > 0)
            timer.restart()
    }

    closePolicy: T.Popup.NoAutoClose
    focus: false
    x: parent ? (parent.width - width) / 2 : 0
    y: parent ? parent.height - height - Style.toastBottom : 0
    implicitWidth: implicitContentWidth + leftPadding + rightPadding
    implicitHeight: Style.toastHeight
    leftPadding: Style.toastPadding
    rightPadding: action ? Style.toastPadding - Style.inset : Style.toastPadding
    margins: Style.inset

    Timer {
        id: timer
        interval: toast.timeout
        running: toast.visible && toast.timeout > 0
        onTriggered: toast.close()
    }

    property real risen: 1
    readonly property real lift: Style.moves ? Style.toastTravel * (1 - risen) : 0
    enter: Transition {
        NumberAnimation { property: "opacity"; from: 0; to: 1; duration: Style.fast }
        NumberAnimation { target: toast; property: "risen"; from: 0; to: 1; duration: Style.slow; easing.type: Style.curve }
    }
    exit: Transition {
        NumberAnimation { property: "opacity"; from: 1; to: 0; duration: Style.normal }
        NumberAnimation { target: toast; property: "risen"; from: 1; to: 0; duration: Style.normal; easing.type: Easing.InCubic }
    }

    background: Rectangle {
        color: Style.ink
        radius: Style.radius
        transform: Translate { y: toast.lift }
    }
    contentItem: Row {
        transform: Translate { y: toast.lift }
        spacing: Style.toastPadding
        Text {
            anchors.verticalCenter: parent.verticalCenter
            text: toast.text
            textFormat: Text.PlainText
            font: Style.bodyFont
            color: Style.page
            Accessible.role: Accessible.AlertMessage
        }
        Button {
            anchors.verticalCenter: parent.verticalCenter
            visible: text.length > 0
            text: toast.action
            horizontalPadding: Style.inset
            font: Style.actionFont
            Rectangle {
                visible: !parent.hovered
                anchors.horizontalCenter: parent.horizontalCenter
                y: (parent.height + Style.icon) / 2
                width: parent.availableWidth
                height: Style.hairline
                color: Style.page
            }
            foreground: hovered ? Style.ink : Style.page
            fill: hovered ? Style.page : Style.clear
            onClicked: {
                toast.close()
                toast.triggered()
            }
        }
    }
}
