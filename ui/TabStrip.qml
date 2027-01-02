// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts
import Zehin.App

Item {
    id: strip
    property string page
    signal selected()

    // Tabs that come back together with their folder are simply there.
    property bool settled: false
    Connections {
        target: strip.settled ? null : strip.Window.window
        function onFrameSwapped() { strip.settled = true }
    }
    Connections {
        target: Workspace.tabs
        function onModelAboutToBeReset() { strip.settled = false }
        function onCurrentChanged() { strip.mark() }
    }
    onPageChanged: mark()
    function mark() {
        list.forceLayout()
        const item = page !== "notes" ? special : list.itemAtIndex(Workspace.tabs.current)
        if (settled) sheet.go(item)
        else sheet.rest(item)
    }

    Glide {
        id: sheet
        topLeftRadius: Style.radius
        topRightRadius: Style.radius
        bounds: Qt.rect(list.x, 0, strip.width - list.x, strip.height)
    }
    RowLayout {
        anchors.fill: parent
        spacing: 0
        IconButton {
            Layout.leftMargin: 8
            name: "back"
            text: qsTr("Back")
            shortcutText: Settings.shortcuts.back
            enabled: Workspace.tabs.canGoBack
            onClicked: { Workspace.tabs.back(); strip.selected() }
        }
        IconButton {
            Layout.rightMargin: 8
            name: "fwd"
            text: qsTr("Forward")
            shortcutText: Settings.shortcuts.forward
            enabled: Workspace.tabs.canGoForward
            onClicked: { Workspace.tabs.forward(); strip.selected() }
        }
        ListView {
            id: list
            ScrollWheel { view: list; horizontal: true }
            objectName: "tabs"
            Layout.fillWidth: true
            Layout.preferredWidth: Math.max(contentWidth,0)
            Layout.maximumWidth: Math.max(contentWidth,0)
            Layout.minimumWidth: 0
            // Every tab exists, so the width of the whole row is known.
            cacheBuffer: 20000
            Layout.alignment: Qt.AlignBottom
            Layout.preferredHeight: 34
            orientation: ListView.Horizontal
            clip: true
            spacing: 1
            boundsBehavior: Flickable.StopAtBounds
            model: Workspace.tabs
            currentIndex: Workspace.tabs.current
            Accessible.role: Accessible.PageTabList
            Accessible.name: qsTr("Open notes")
            onCurrentIndexChanged: positionViewAtIndex(currentIndex,ListView.Contain)
            onWidthChanged: positionViewAtIndex(currentIndex,ListView.Contain)
            // Tabs that are opening or closing.
            property int turning: 0
            onContentWidthChanged: if (turning) positionViewAtIndex(currentIndex,ListView.Contain)
            delegate: Rectangle {
                id: tab
                required property int index
                required property string title
                required property string path
                required property bool dirty
                required property bool pinned
                readonly property bool active: strip.page === "notes" && Workspace.tabs.current === index && !closing
                readonly property real full: Math.min(strip.width < 850 ? 150 : 210, label.implicitWidth + 66)
                property real grown: 1
                property bool closing: false
                width: Style.moves ? full * grown : closing ? 0 : full
                clip: width < full
                opacity: Style.moves ? grown : 1
                ListView.onAdd: if (strip.settled && Style.moves) opens.start()
                ListView.onRemove: if (strip.settled && Style.moves) closes.start()
                NumberAnimation {
                    id: opens
                    target: tab
                    property: "grown"
                    from: 0
                    to: 1
                    duration: Style.normal
                    easing.type: Style.curve
                    onRunningChanged: list.turning += running ? 1 : -1
                }
                SequentialAnimation {
                    id: closes
                    onRunningChanged: list.turning += running ? 1 : -1
                    PropertyAction { target: tab; property: "ListView.delayRemove"; value: true }
                    PropertyAction { target: tab; property: "closing"; value: true }
                    NumberAnimation { target: tab; property: "grown"; to: 0; duration: Style.normal; easing.type: Style.curve }
                    PropertyAction { target: tab; property: "ListView.delayRemove"; value: false }
                }
                height: list.height
                topLeftRadius: Style.radius
                topRightRadius: Style.radius
                property PopupMenu menu
                function showMenu(at: real) {
                    if (!menu) menu = contextMenu.createObject(tab) as PopupMenu
                    menu.hang(tab, at)
                }
                color: menu?.held ? Style.link : active ? sheet.going ? Style.clear : Style.page : name.down ? Style.ground3 : hover.hovered ? Style.ground2 : Style.clear
                HoverHandler { id: hover }
                Pressable {
                    id: name
                    width: tab.full - 25
                    height: parent.height
                    text: tab.title
                    leftPadding: 12
                    Accessible.role: Accessible.PageTab
                    Accessible.selected: tab.active
                    onClicked: { Workspace.tabs.current = tab.index; strip.selected() }
                    onActiveFocusChanged: if (activeFocus) list.positionViewAtIndex(tab.index,ListView.Contain)
                    Keys.onPressed: event => {
                        if (event.key===Qt.Key_Menu || (event.key===Qt.Key_F10 && event.modifiers & Qt.ShiftModifier)) {
                            tab.showMenu(-1)
                            event.accepted = true
                        }
                    }
                    contentItem: RowLayout {
                        spacing: 8
                        Icon { name: tab.pinned ? "pin" : "note"; size: Style.smallIcon; color: label.color }
                        Label {
                            id: label
                            Layout.fillWidth: true
                            text: tab.title
                            font: tab.active ? Style.type(13,600,100) : Style.bodyFont
                            color: tab.active || hover.hovered || tab.menu?.held ? Style.ink : Style.ink2
                        }
                    }
                    Pressable.Hint { text: tab.path; wanted: name.hovered && !tab.menu?.visible }
                }
                IconButton {
                    width: 20
                    height: 20
                    x: tab.full - width - 5
                    anchors.verticalCenter: parent.verticalCenter
                    visible: tab.active || hover.hovered || tab.dirty || activeFocus
                    text: qsTr("Close %1").arg(tab.title)
                    size: Style.chevron
                    name: tab.dirty && !hovered ? "save" : "x"
                    onPage: true
                    onClicked: Workspace.tabs.close(tab.index)
                }
                TapHandler {
                    acceptedButtons: Qt.MiddleButton
                    onTapped: Workspace.tabs.close(tab.index)
                }
                TapHandler {
                    acceptedButtons: Qt.RightButton
                    onPressedChanged: if (pressed) tab.showMenu(point.position.x)
                }
                Component {
                    id: contextMenu
                    PopupMenu {
                        objectName: "tabMenu"
                        model: [{text: tab.pinned ? qsTr("Unpin") : qsTr("Pin"), icon:"pin"},
                                {text: qsTr("Move left"), enabled: tab.index>0, icon:"back"},
                                {text: qsTr("Move right"), enabled: tab.index+1 < list.count, icon:"fwd"},
                                {text: qsTr("Close tab"), icon:"x", shortcut:Settings.shortcuts.closeTab}]
                        onTriggered: i => {
                            if (i === 0) Workspace.tabs.pin(tab.index)
                            if (i === 1 || i === 2) Workspace.tabs.move(tab.index,tab.index + (i === 1 ? -1 : 1))
                            if (i === 3) Workspace.tabs.close(tab.index)
                        }
                    }
                }
            }
        }
        Rectangle {
            id: special
            objectName: "pageTab"
            // It keeps its name while it closes.
            property string kind
            readonly property bool open: strip.page !== "notes"
            property real grown: open ? 1 : 0
            readonly property real part: Style.moves ? grown : open ? 1 : 0
            Behavior on grown {
                enabled: strip.settled
                NumberAnimation { duration: Style.normal; easing.type: Style.curve }
            }
            Binding on kind { when: special.open; value: strip.page; restoreMode: Binding.RestoreNone }
            visible: part > 0
            Layout.alignment: Qt.AlignBottom
            implicitWidth: (names.implicitWidth + 20) * part
            implicitHeight: 34
            clip: part < 1
            color: open && !sheet.going ? Style.page : Style.clear
            topLeftRadius: Style.radius
            topRightRadius: Style.radius
            Row {
                id: names
                x: 10
                anchors.verticalCenter: parent.verticalCenter
                spacing: 7
                Icon {
                    anchors.verticalCenter: parent.verticalCenter
                    name: special.kind === "trash" ? "trash"
                        : special.kind === "drafts" ? "note"
                        : special.kind === "setup" || special.kind === "memory" ? "mem"
                        : special.kind === "agents" ? "agent" : "gear"
                    size: Style.smallIcon
                }
                Label {
                    anchors.verticalCenter: parent.verticalCenter
                    text: special.kind === "trash" ? qsTr("Trash")
                        : special.kind === "drafts" ? qsTr("Unsaved text")
                        : special.kind === "setup" ? qsTr("Second brain")
                        : special.kind === "memory" ? qsTr("Memory")
                        : special.kind === "agents" ? qsTr("Agents") : qsTr("Settings")
                    font: Style.actionFont
                }
                IconButton { width: 20; height: 20; name: "x"; onPage: true; text: qsTr("Close tab"); size: Style.chevron; onClicked: strip.selected() }
            }
        }
        IconButton {
            objectName: "newTab"
            Layout.leftMargin: 4
            Layout.bottomMargin: 3
            Layout.alignment: Qt.AlignBottom
            name: "plus"
            visible: Workspace.folder !== ""
            text: qsTr("New note")
            shortcutText: Settings.shortcuts.newNote
            onClicked: Workspace.newNote()
        }
        Item { Layout.fillWidth: true }
    }
}
