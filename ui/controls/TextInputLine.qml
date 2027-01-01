// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import QtQuick
import QtQuick.Templates as T

T.TextField {
    id: field

    property string iconName
    property bool onGround: false
    property bool onHighlight: false

    implicitWidth: Style.inputWidth
    implicitHeight: Style.field
    opacity: enabled ? 1 : Style.disabledOpacity
    focusPolicy: Qt.StrongFocus
    hoverEnabled: true
    selectByMouse: true
    verticalAlignment: TextInput.AlignVCenter
    font: Style.bodyFont
    color: onGround ? Style.ink2 : Style.ink
    selectionColor: Style.selection
    selectedTextColor: Style.ink
    placeholderTextColor: Style.ink3
    readonly property int edge: onGround ? Style.inset : Style.segmentPadding
    rightPadding: edge
    leftPadding: edge + (iconName ? Style.smallIcon + Style.inset : 0)

    background: Rectangle {
        radius: Style.radius
        color: field.onGround ? (field.hovered ? Style.ground3 : Style.ground2)
                              : field.onHighlight ? Style.page : Style.page2
        Icon {
            anchors.verticalCenter: parent.verticalCenter
            x: field.edge
            name: field.iconName
            size: Style.smallIcon
            color: field.color
        }
        Text {
            x: field.leftPadding
            width: field.width - field.leftPadding - field.rightPadding
            height: parent.height
            verticalAlignment: Text.AlignVCenter
            text: field.placeholderText
            textFormat: Text.PlainText
            font: field.font
            color: field.placeholderTextColor
            elide: Text.ElideRight
            visible: !field.length && !field.preeditText
        }
    }

    FocusRing { visible: field.activeFocus }
}
