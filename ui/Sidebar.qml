// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts
import Zehin.App

Item {
    id: side
    signal settings()
    signal trash()
    signal hideSidebar()
    signal chooseFolder()
    signal selected()
    property Item held
    // The logo stands still while the sidebar slides, so it is drawn elsewhere.
    property bool moving
    property real opened: 1
    signal fileActions(string path, Item place, real at)
    signal rename(string path)
    signal remove(string path)

    function rowOf(path: string): Item { return tree.rowOf(path) }
    function holds(row: Item): bool { return row.parent === tree.contentItem }
    function focusFilter() { filter.forceActiveFocus(); filter.selectAll() }
    function addFolder() {
        const path = Workspace.newFolder("")
        if (path) side.rename(path)
    }

    RowLayout {
        id: brand
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.leftMargin: 10
        anchors.rightMargin: 8
        height: Style.top
        spacing: 4
        Pressable {
            id: name
            objectName: "folderButton"
            Layout.fillWidth: true
            implicitHeight: 34
            leftPadding: 3
            rightPadding: 6
            fill: recent.held ? Style.link : down ? Style.ground3 : hovered ? Style.ground2 : Style.clear
            text: Workspace.folderName
            onClicked: recent.hang(name, -1)
            contentItem: RowLayout {
                spacing: 9
                Logo { part: side.opened; opacity: side.moving ? 0 : 1 }
                Label { text: name.text; font: Style.folderFont; Layout.minimumWidth: 0; Layout.maximumWidth: Math.max(0,name.availableWidth - Style.logo - Style.chevron - 18) }
                Icon { name: "down"; size: Style.chevron; color: Style.ink3 }
                Item { Layout.fillWidth: true }
            }
            PopupMenu {
                id: recent
                objectName: "recentMenu"
                model: [{text: qsTr("Open a folder…"), icon: "folder", shortcut: Settings.shortcuts.openFolder},
                        {separator: true}].concat(Array.from(Workspace.recent).map(
                    path => ({text: path.split("/").pop() || path,checked: path === Workspace.folder})))
                onTriggered: i => i === 0 ? side.chooseFolder() : Workspace.openRecent(Workspace.recent[i-2])
            }
        }
        IconButton { name: "side"; text: qsTr("Hide sidebar"); shortcutText: Settings.shortcuts.sidebar; onClicked: side.hideSidebar() }
    }
    RowLayout {
        id: filterBar
        anchors.top: brand.bottom
        anchors.topMargin: 2
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.leftMargin: 10
        anchors.rightMargin: 10
        spacing: 4
        TextInputLine {
            id: filter
            objectName: "filter"
            Layout.fillWidth: true
            Layout.minimumWidth: 0
            iconName: "search"
            placeholderText: qsTr("Filter notes")
            Accessible.name: placeholderText
            onGround: true
            text: Workspace.tree.filter
            onTextEdited: Workspace.tree.filter = text
            Keys.onEscapePressed: Workspace.tree.filter = ""
            Keys.onDownPressed: tree.forceActiveFocus(Qt.TabFocusReason)
            onAccepted: tree.openFirst()
        }
        IconButton {
            objectName: "newNote"
            name: "plus"
            text: qsTr("New note")
            shortcutText: Settings.shortcuts.newNote
            implicitWidth: Style.field
            implicitHeight: Style.field
            fill: down ? Style.link2 : hovered ? Style.ground3 : Style.ground2
            foreground: Style.ink
            onClicked: Workspace.newNote()
        }
    }
    RowLayout {
        id: tools
        anchors.top: filterBar.bottom
        anchors.topMargin: 14
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.leftMargin: 16
        anchors.rightMargin: 8
        Label { text: qsTr("Folders"); font: Style.buttonFont; Layout.fillWidth: true }
        IconButton {
            name: "folder"
            size: Style.smallIcon
            text: qsTr("New folder")
            onClicked: side.addFolder()
        }
    }
    FolderTree {
        id: tree
        anchors.top: tools.bottom
        anchors.topMargin: 4
        anchors.left: parent.left
        anchors.leftMargin: 8
        anchors.right: parent.right
        anchors.bottom: sideFooter.top
        onSelected: side.selected()
        held: side.held
        onFileActions: (path, place, at) => side.fileActions(path,place,at)
        onRename: path => side.rename(path)
        onTrashRequested: path => side.remove(path)
    }
    Row {
        id: sideFooter
        anchors.bottom: parent.bottom
        anchors.left: parent.left
        anchors.leftMargin: 9
        height: Style.foot
        spacing: Style.gap
        IconButton { anchors.verticalCenter: parent.verticalCenter; name: "gear"; text: qsTr("Settings"); shortcutText: Settings.shortcuts.settings; onClicked: side.settings() }
        IconButton { anchors.verticalCenter: parent.verticalCenter; name: "trash"; text: qsTr("Trash"); onClicked: side.trash() }
    }
}
