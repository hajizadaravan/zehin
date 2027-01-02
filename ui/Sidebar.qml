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
    signal memory()
    signal agents()
    signal hideSidebar()
    signal chooseFolder()
    signal selected()
    property string page: "notes"
    property Item held
    // The logo stands still while the sidebar slides, so it is drawn elsewhere.
    property bool moving
    property real opened: 1
    signal fileActions(string path, Item place, real at)
    signal rename(string path)
    signal remove(string path)

    function rowOf(path: string): Item { return tree.rowOf(path) }
    function holds(row: Item): bool { return row.parent === tree.contentItem }
    readonly property SearchModel search: Workspace.search
    readonly property bool searching: search.query.trim() !== ""
    function focusSearch() { field.forceActiveFocus(); field.selectAll() }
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
            id: field
            objectName: "search"
            Layout.fillWidth: true
            Layout.minimumWidth: 0
            iconName: "search"
            placeholderText: qsTr("Search notes")
            Accessible.name: placeholderText
            onGround: true
            rightPadding: length ? clear.width + 2 : edge
            text: side.search.query
            onTextEdited: side.search.query = text
            Keys.onEscapePressed: event => {
                event.accepted = length > 0
                side.search.query = ""
            }
            Keys.onDownPressed: if (side.searching) hits.begin(); else tree.forceActiveFocus(Qt.TabFocusReason)
            onAccepted: if (side.searching) hits.activate(0); else tree.openFirst()
            IconButton {
                id: clear
                objectName: "clearSearch"
                anchors.right: parent.right
                height: parent.height
                implicitWidth: 26
                visible: field.length > 0
                focusPolicy: Qt.NoFocus
                name: "x"
                size: Style.chevron
                text: qsTr("Clear")
                onClicked: { side.search.query = ""; field.forceActiveFocus() }
            }
        }
        IconButton {
            objectName: "dailyNote"
            name: "day"
            text: qsTr("Today’s note")
            shortcutText: Settings.shortcuts.daily
            implicitWidth: Style.field
            implicitHeight: Style.field
            onClicked: if (Workspace.openDaily()) side.selected()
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
    Column {
        id: memoryNavGroup
        visible: Workspace.memory.active && !side.searching
        anchors.top: filterBar.bottom
        anchors.topMargin: 10
        anchors.left: parent.left
        anchors.leftMargin: 8
        anchors.right: parent.right
        spacing: 2

        Pressable {
            id: memoryEntry
            objectName: "memoryNav"
            readonly property bool selected: side.page === "memory"
            width: parent.width
            height: Style.row
            leftPadding: 8
            rightPadding: 12
            text: qsTr("Memory")
            Accessible.name: Workspace.memory.conflictCount > 0
                ? qsTr("Memory (%1)").arg(Workspace.memory.conflictCount)
                : qsTr("Memory")
            Accessible.selected: selected
            foreground: selected || hovered ? Style.ink : Style.ink2
            fill: selected ? Style.page : down ? Style.ground3 : hovered ? Style.ground2 : Style.clear
            background: Rectangle {
                color: memoryEntry.fill
                topLeftRadius: Style.radius
                bottomLeftRadius: Style.radius
            }
            onClicked: side.memory()
            contentItem: RowLayout {
                spacing: 10
                Icon {
                    name: "mem"
                    color: memoryEntry.selected || memoryEntry.hovered ? Style.ink : Style.ink2
                }
                Label {
                    Layout.fillWidth: true
                    text: memoryEntry.text
                    color: memoryEntry.foreground
                    font: memoryEntry.selected ? Style.type(13, 600, 100) : Style.mediumFont
                }
                Rectangle {
                    objectName: "memoryBadge"
                    visible: Workspace.memory.conflictCount > 0
                    Layout.preferredWidth: Math.max(18, memCount.implicitWidth + 10)
                    Layout.preferredHeight: 17
                    radius: Style.smallRadius
                    color: Style.hot
                    Label {
                        id: memCount
                        anchors.centerIn: parent
                        text: String(Workspace.memory.conflictCount)
                        font: Style.type(11, 640, 100)
                        color: Style.hotInk
                    }
                }
            }
        }

        Pressable {
            id: agentsEntry
            objectName: "agentsNav"
            readonly property bool selected: side.page === "agents"
            width: parent.width
            height: Style.row
            leftPadding: 8
            rightPadding: 12
            text: qsTr("Agents")
            Accessible.name: qsTr("Agents")
            Accessible.selected: selected
            foreground: selected || hovered ? Style.ink : Style.ink2
            fill: selected ? Style.page : down ? Style.ground3 : hovered ? Style.ground2 : Style.clear
            background: Rectangle {
                color: agentsEntry.fill
                topLeftRadius: Style.radius
                bottomLeftRadius: Style.radius
            }
            onClicked: side.agents()
            contentItem: RowLayout {
                spacing: 10
                Icon {
                    name: "agent"
                    color: agentsEntry.selected || agentsEntry.hovered ? Style.ink : Style.ink2
                }
                Label {
                    Layout.fillWidth: true
                    text: agentsEntry.text
                    color: agentsEntry.foreground
                    font: agentsEntry.selected ? Style.type(13, 600, 100) : Style.mediumFont
                }
            }
        }
    }
    RowLayout {
        id: tools
        anchors.top: memoryNavGroup.visible ? memoryNavGroup.bottom : filterBar.bottom
        anchors.topMargin: 14
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.leftMargin: 16
        anchors.rightMargin: 8
        Label {
            objectName: "searchSummary"
            Layout.fillWidth: true
            Layout.minimumHeight: Style.control
            text: !side.searching ? qsTr("Folders")
                : side.search.notes === 0 ? (side.search.busy || side.search.reading ? qsTr("Searching…") : qsTr("Nothing found"))
                : side.search.notes === 1 ? qsTr("In 1 note") : qsTr("In %1 notes").arg(side.search.notes)
            font: Style.buttonFont
        }
        IconButton {
            visible: !side.searching
            name: "folder"
            size: Style.smallIcon
            text: qsTr("New folder")
            onClicked: side.addFolder()
        }
    }
    Hits {
        id: hits
        objectName: "searchHits"
        visible: side.searching
        anchors.top: tools.bottom
        anchors.topMargin: 4
        anchors.left: parent.left
        anchors.leftMargin: 8
        anchors.right: parent.right
        anchors.rightMargin: 8
        anchors.bottom: sideFooter.top
        model: side.search
        Accessible.name: qsTr("Search results")
        onOpened: side.selected()
        onAbove: side.focusSearch()
        onExpand: path => side.search.expand(path)
        Keys.onEscapePressed: { side.search.query = ""; field.forceActiveFocus() }
        // Another search begins at its best result.
        Connections {
            target: side.search
            function onQueryChanged() { hits.currentIndex = -1; hits.positionViewAtBeginning() }
        }
    }
    Label {
        visible: side.searching && side.search.reading
        anchors.left: parent.left
        anchors.leftMargin: 16
        anchors.right: parent.right
        anchors.bottom: sideFooter.top
        height: Style.row
        text: qsTr("Some notes are still being read.")
        font: Style.smallFont
        color: Style.ink3
    }
    FolderTree {
        id: tree
        visible: !side.searching
        active: side.page === "notes"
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
