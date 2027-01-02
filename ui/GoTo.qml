// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Templates as T
import Zehin.App

// Goes to a note by a part of its name.
Sheet {
    id: sheet
    signal chosen()
    readonly property QuickOpen notes: Workspace.quickOpen
    readonly property int rowHeight: 34
    readonly property real room: parent ? parent.height * 0.7 - 90 : 0

    function choose(row: int, other: bool) {
        if (row < 0 || !notes.choose(row, Settings.sameTab === other)) return
        close()
        chosen()
    }
    parent: T.Overlay.overlay
    anchors.centerIn: null
    x: parent ? Math.round((parent.width - width) / 2) : 0
    y: parent ? Math.round(parent.height * 0.13) : 0
    width: parent ? Math.min(560, parent.width - 32) : 0
    padding: 10
    height: body.implicitHeight + 2 * padding
    closePolicy: T.Popup.CloseOnEscape | T.Popup.CloseOnPressOutside
    onAboutToShow: {
        notes.query = ""
        list.currentIndex = 0
        field.forceActiveFocus()
    }
    contentItem: Column {
        id: body
        transform: sheet.lift
        spacing: 8
        TextInputLine {
            id: field
            objectName: "goToField"
            width: parent.width
            height: 38
            font: Style.type(15, 450, 100)
            iconName: "search"
            placeholderText: qsTr("Go to a note…")
            Accessible.name: qsTr("Go to a note")
            text: sheet.notes.query
            onTextEdited: {
                sheet.notes.query = text
                list.currentIndex = 0
                list.positionViewAtBeginning()
            }
            Keys.onDownPressed: list.incrementCurrentIndex()
            Keys.onUpPressed: list.decrementCurrentIndex()
            Keys.onPressed: event => {
                if (event.key !== Qt.Key_Return && event.key !== Qt.Key_Enter) return
                sheet.choose(list.currentIndex, !!(event.modifiers & Qt.ControlModifier))
                event.accepted = true
            }
        }
        ListView {
            id: list
            ScrollWheel { view: list; line: sheet.rowHeight }
            objectName: "goToList"
            width: parent.width
            height: Math.min(contentHeight, sheet.rowHeight * 10, sheet.room)
            visible: count > 0
            clip: true
            model: sheet.notes
            boundsBehavior: Flickable.StopAtBounds
            keyNavigationWraps: true
            highlightMoveDuration: 0
            highlightMoveVelocity: -1
            Accessible.role: Accessible.List
            Accessible.name: qsTr("Notes")
            delegate: Pressable {
                id: row
                required property int index
                required property string title
                required property string folder
                required property var marks
                required property var folderMarks
                required property bool isNew
                readonly property bool current: ListView.isCurrentItem
                width: list.width
                height: sheet.rowHeight
                text: title
                focusPolicy: Qt.NoFocus
                Accessible.role: Accessible.ListItem
                Accessible.description: folder
                Accessible.selected: current
                fill: down ? Style.page3 : current ? Style.link : hovered ? Style.page2 : Style.clear
                onClicked: sheet.choose(index, false)
                contentItem: Item {
                    Icon {
                        id: icon
                        x: 10
                        anchors.verticalCenter: parent.verticalCenter
                        name: row.isNew ? "plus" : "note"
                        size: Style.smallIcon
                        color: row.current ? Style.ink : Style.ink3
                    }
                    Marked {
                        id: name
                        anchors.left: icon.right
                        anchors.leftMargin: 10
                        width: Math.min(implicitWidth, parent.width - x - 10)
                        height: parent.height
                        plain: row.isNew ? qsTr("Create “%1”").arg(row.title) : row.title
                        marks: row.isNew ? [] : row.marks
                        color: row.current || !marks.length ? Style.ink : Style.ink2
                        font: Style.type(14, 500, 100)
                    }
                    Marked {
                        anchors.left: name.right
                        anchors.leftMargin: 14
                        anchors.right: parent.right
                        anchors.rightMargin: 10
                        height: parent.height
                        visible: width > 24
                        horizontalAlignment: Text.AlignRight
                        plain: row.folder
                        marks: row.folderMarks
                        strong: row.current ? Style.ink : Style.ink2
                        color: row.current ? Style.ink2 : Style.ink3
                        font: Style.smallFont
                    }
                }
            }
        }
        Label {
            width: parent.width
            visible: list.count === 0
            leftPadding: 10
            bottomPadding: 6
            text: field.text ? qsTr("No matching notes") : qsTr("The notes you open will be listed here.")
            color: Style.ink3
        }
    }
}
