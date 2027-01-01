// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import QtQuick
import QtQuick.Layouts
import Zehin.App

RowLayout {
    id: bar
    property bool source
    property bool writing
    readonly property int words: visible && writing && Workspace.tabs.note ? Workspace.tabs.note.displayWords : -1
    signal shortcuts()
    signal toggleTheme()
    signal toggleSource()

    spacing: Style.gap
    Label {
        Layout.leftMargin: 21
        Layout.rightMargin: 14
        visible: bar.writing
        text: bar.words < 0 ? "" : bar.words === 1 ? qsTr("1 word") : qsTr("%1 words").arg(bar.words)
        font: Style.smallFont
        color: Style.ink2
    }
    Label {
        Layout.rightMargin: 7
        visible: bar.writing && bar.width > 510
        text: bar.words < 0 ? "" : qsTr("%1 min read").arg(Math.max(1,Math.round(bar.words / 180)))
        font: Style.smallFont
        color: Style.ink2
    }
    Button {
        visible: bar.writing
        iconName: "md"
        variant: "text"
        font: Style.smallFont
        text: bar.source ? qsTr("Markdown source") : qsTr("Markdown")
        fill: down ? Style.ground3 : hovered || bar.source ? Style.ground2 : Style.clear
        onClicked: bar.toggleSource()
    }
    Pressable {
        id: path
        visible: bar.writing && bar.width > 640
        Layout.maximumWidth: bar.width * 0.45
        horizontalPadding: 7
        fill: down ? Style.ground3 : hovered ? Style.ground2 : Style.clear
        text: Workspace.folderName + "/" + Workspace.tabs.path
        contentItem: Label { text: path.text; color: path.hovered ? Style.ink : Style.ink3; font: Style.smallFont; elide: Text.ElideMiddle }
        Tooltip { visible: path.hovered; text: qsTr("Copy path") }
        onClicked: Workspace.copyPath(Workspace.tabs.path)
    }
    Item { Layout.fillWidth: true }
    Label {
        visible: bar.writing && Workspace.tabs.note !== null && Workspace.tabs.note.dirty
        text: qsTr("Unsaved")
        font: Style.smallFont
        color: Style.ink2
    }
    IconButton { name: "keys"; size: Style.smallIcon; text: qsTr("Keyboard shortcuts"); onClicked: bar.shortcuts() }
    IconButton {
        Layout.rightMargin: 12
        name: Style.night ? "sun" : "moon"
        size: Style.smallIcon
        text: Style.night ? qsTr("Day mode") : qsTr("Night mode")
        shortcutText: Settings.shortcuts.theme
        onClicked: bar.toggleTheme()
    }
}
