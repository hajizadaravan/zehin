// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import QtQuick

Pressable {
    id: box

    property list<string> model
    property int currentIndex: 0
    property bool onHighlight: false
    readonly property alias popup: menu
    signal activated(int index)

    implicitWidth: Math.min(Style.dropdownWidth, label.implicitWidth + leftPadding + rightPadding)
    implicitHeight: Style.field
    leftPadding: Style.buttonPadding
    rightPadding: Style.inset * 2 + Style.chevron
    font: Style.mediumFont
    text: model[currentIndex] ?? ""
    opacity: enabled ? 1 : Style.disabledOpacity
    // The menu is held by the colour of its strip, which a lit row has already.
    fill: menu.held ? (onHighlight ? Style.link2 : Style.link) : onHighlight ? (over ? Style.page2 : Style.page)
                                               : (over ? Style.page3 : Style.page2)
    Accessible.role: Accessible.ComboBox
    onClicked: menu.visible ? menu.close() : menu.hang(box, -1)
    Keys.onDownPressed: menu.hang(box, -1)
    Keys.onUpPressed: menu.hang(box, -1)

    contentItem: Text {
        id: label
        text: box.text
        font: box.font
        textFormat: Text.PlainText
        color: box.foreground
        verticalAlignment: Text.AlignVCenter
        elide: Text.ElideRight
    }
    Icon {
        anchors.right: parent.right
        anchors.rightMargin: Style.inset
        anchors.verticalCenter: parent.verticalCenter
        name: "down"
        size: Style.chevron
    }

    PopupMenu {
        id: menu
        model: box.model
        currentIndex: box.currentIndex
        closePolicy: PopupMenu.CloseOnEscape | PopupMenu.CloseOnPressOutsideParent
        onTriggered: index => {
            box.currentIndex = index
            box.activated(index)
        }
    }
}
