// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

pragma ComponentBehavior: Bound
import QtQuick
import Zehin.App

// The folders agents do not hear of, and what that does not protect from.
Sheet {
    id: sheet
    property string fault
    width: Math.min(480, parent.width - 32)
    height: body.implicitHeight + 2 * padding
    onOpened: {
        fault = ""
        add.forceActiveFocus(Qt.TabFocusReason)
    }
    function hide(folder: string, yes: bool) {
        fault = Workspace.hide(folder, yes) ? "" : Workspace.error
        add.forceActiveFocus(Qt.OtherFocusReason)
    }
    contentItem: Column {
        id: body
        spacing: 14
        transform: sheet.lift
        Label { width: parent.width; text: qsTr("Hidden from agents"); font: Style.type(17, 640, 100) }
        Label {
            width: parent.width
            text: qsTr("Agents do not get these folders on their first page or in their search. This is not a lock: an agent that opens a file itself can still read it.")
            wrapMode: Text.Wrap
            lineHeight: 1.35
            color: Style.ink2
        }
        ListView {
            id: list
            ScrollWheel { view: list }
            objectName: "hiddenList"
            width: parent.width
            visible: count > 0
            height: Math.min(contentHeight, Math.max(Style.row, (sheet.parent?.height ?? 0) - 300))
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            model: Workspace.tree.hidden
            delegate: Item {
                id: row
                required property string modelData
                readonly property bool needed: Workspace.agentsNeed(modelData)
                width: list.width
                height: Math.max(40, names.height + 12)
                Icon { id: sign; anchors.verticalCenter: parent.verticalCenter; name: "hide"; size: Style.smallIcon; color: Style.ink2 }
                Column {
                    id: names
                    spacing: 2
                    x: sign.width + 10
                    width: show.x - x - 12
                    anchors.verticalCenter: parent.verticalCenter
                    Label { width: parent.width; text: row.modelData; font: Style.mediumFont }
                    Label {
                        width: parent.width
                        visible: row.needed
                        text: qsTr("Agents no longer get the rules or the note about you in it.")
                        wrapMode: Text.Wrap
                        font: Style.smallFont
                        color: Style.bad
                    }
                }
                Button {
                    id: show
                    objectName: "show-" + row.modelData
                    anchors.right: parent.right
                    anchors.verticalCenter: parent.verticalCenter
                    text: qsTr("Show again")
                    Accessible.name: row.modelData + " · " + text
                    onClicked: sheet.hide(row.modelData, false)
                }
            }
        }
        Label { width: parent.width; visible: !!text; text: sheet.fault; wrapMode: Text.Wrap; color: Style.bad }
        Item {
            width: parent.width
            height: add.height
            Button {
                id: add
                objectName: "hideFolder"
                text: qsTr("Hide a folder…")
                iconName: "folder"
                enabled: folders.choices.length > 0
                onClicked: folders.hang(add, -1)
            }
            Button { anchors.right: parent.right; text: qsTr("Done"); onClicked: sheet.close() }
            PopupMenu {
                id: folders
                objectName: "hideMenu"
                readonly property var choices: sheet.visible ? Workspace.tree.directories.filter(dir => !Workspace.tree.isHidden(dir)) : []
                model: prepared ? choices.map(dir => ({text: dir, icon: "folder"})) : []
                onTriggered: (index, choice) => sheet.hide(choice.text, true)
            }
        }
    }
}
