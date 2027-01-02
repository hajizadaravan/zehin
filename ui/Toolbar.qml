// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts
import Zehin.Editor
import Zehin.App

Rectangle {
    id: bar
    required property Editor editor
    // The file menu hangs from the button while it holds it.
    property Item held
    signal fileActions(Item place)
    signal toggleReading()
    signal toggleLinks()
    signal toggleOutdated()
    property bool linksShown
    property bool outdatedShown
    // The left edge of the page while the sidebar slides.
    property real lag
    color: lag > 0 ? Style.clear : Style.page
    implicitHeight: Style.bar

    component Divider: Rectangle {
        Layout.leftMargin: 5
        Layout.rightMargin: 5
        width: Style.hairline
        height: Style.smallIcon
        color: Style.line
    }
    component Tool: IconButton {
        id: tool
        property string glyph
        property string command
        property string block
        onPage: true
        focusPolicy: Qt.TabFocus
        enabled: bar.editor.note !== null && !bar.editor.note.readOnly
        visible: !bar.editor.reading
        checked: !!block && bar.editor.blockKind === block
        onClicked: {
            if (command) bar.editor.format(command)
            if (block) bar.editor.setBlock(block)
            bar.editor.forceActiveFocus()
        }
        Label {
            anchors.centerIn: parent
            text: tool.glyph
            color: tool.foreground
            font.pixelSize: 14
            font.family: Style.textFamily
            font.weight: 600
            font.italic: tool.command === "italic"
            font.strikeout: tool.command === "strike"
        }
    }
    RowLayout {
        anchors.fill: parent
        anchors.leftMargin: 10 + bar.lag
        anchors.rightMargin: 12
        spacing: 1
        Label {
            Layout.leftMargin: 8
            visible: bar.editor.reading
            text: qsTr("Reading mode")
            font: Style.buttonFont
            color: Style.ink2
        }
        Pressable {
            id: kind
            objectName: "blockButton"
            visible: !bar.editor.reading
            implicitWidth: 100
            leftPadding: 8
            rightPadding: 4
            fill: blocks.held ? Style.link : down ? Style.page3 : hovered ? Style.page2 : Style.clear
            text: blocks.labels[Math.max(0,blocks.currentIndex)]
            enabled: bar.editor.note !== null && !bar.editor.note.readOnly
            onClicked: blocks.hang(kind, -1)
            foreground: hovered || blocks.held ? Style.ink : Style.ink2
            opacity: enabled ? 1 : Style.disabledOpacity
            contentItem: RowLayout {
                Label { text: kind.text; font: Style.buttonFont; color: kind.foreground; Layout.fillWidth: true }
                Icon { name: "down"; size: Style.chevron; color: kind.foreground }
            }
            PopupMenu {
                id: blocks
                objectName: "blockMenu"
                readonly property list<string> kinds: ["text","h1","h2","h3","bullet","number","task","quote","code"]
                readonly property list<string> labels: [qsTr("Text"),qsTr("Heading 1"),qsTr("Heading 2"),qsTr("Heading 3"),qsTr("List"),qsTr("Numbered list"),qsTr("Task"),qsTr("Quote"),qsTr("Code block")]
                model: labels.map((title,i) => ({text:title,icon:["type","h","h","h","ul","ul","task","quote","code"][i]}))
                currentIndex: kinds.indexOf(bar.editor.blockKind)
                onTriggered: i => { bar.editor.setBlock(kinds[i]); bar.editor.forceActiveFocus() }
            }
        }
        Divider { visible: !bar.editor.reading }
        Tool { glyph: "B"; command: "bold"; text: qsTr("Bold"); shortcutText: Settings.shortcuts.bold }
        Tool { glyph: "I"; command: "italic"; text: qsTr("Italic"); shortcutText: Settings.shortcuts.italic }
        Tool { glyph: "S"; command: "strike"; text: qsTr("Strikethrough") }
        Tool { name: "mark"; command: "highlight"; text: qsTr("Highlight") }
        Tool { name: "code"; command: "code"; text: qsTr("Inline code") }
        Divider { visible: !bar.editor.reading }
        Tool { name: "link"; command: "link"; text: qsTr("Insert link") }
        Tool { visible: !bar.editor.reading && bar.width > 510; name: "task"; block: "task"; text: qsTr("Task") }
        Tool { visible: !bar.editor.reading && bar.width > 510; name: "ul"; block: "bullet"; text: qsTr("List") }
        Tool { visible: !bar.editor.reading && bar.width > 510; name: "quote"; block: "quote"; text: qsTr("Quote") }
        Divider { visible: !bar.editor.reading && bar.width > 440 }
        IconButton {
            visible: !bar.editor.reading && bar.width > 440
            name: "undo"; onPage: true; text: qsTr("Undo"); shortcutText: Settings.shortcuts.undo
            enabled: bar.editor.canUndo
            onClicked: { bar.editor.undo(); bar.editor.forceActiveFocus() }
        }
        IconButton {
            visible: !bar.editor.reading && bar.width > 440
            name: "undo"; onPage: true; text: qsTr("Redo"); shortcutText: Settings.shortcuts.redo
            transform: Scale { origin.x: Style.control / 2; xScale: -1 }
            enabled: bar.editor.canRedo
            onClicked: { bar.editor.redo(); bar.editor.forceActiveFocus() }
        }
        Item { Layout.fillWidth: true }
        Pressable {
            id: outdated
            objectName: "outdatedButton"
            // The panel has the same word and number on its tab.
            visible: Workspace.memory.active && Workspace.memory.noteConflicts.length > 0 && !bar.outdatedShown
            leftPadding: 7
            rightPadding: 6
            text: qsTr("Outdated")
            Accessible.name: qsTr("Outdated (%1)").arg(Workspace.memory.noteConflicts.length)
            foreground: hovered ? Style.ink : Style.ink2
            fill: down ? Style.page3 : hovered ? Style.page2 : Style.clear
            onClicked: bar.toggleOutdated()
            contentItem: Row {
                spacing: 6
                Label {
                    anchors.verticalCenter: parent.verticalCenter
                    visible: bar.width > 420
                    text: outdated.text
                    font: Style.buttonFont
                    color: outdated.foreground
                }
                Rectangle {
                    anchors.verticalCenter: parent.verticalCenter
                    width: Math.max(18, outdatedCount.implicitWidth + 10)
                    height: 17
                    radius: Style.smallRadius
                    color: Style.hot
                    Label {
                        id: outdatedCount
                        anchors.centerIn: parent
                        text: String(Workspace.memory.noteConflicts.length)
                        font: Style.type(11, 640, 100)
                        color: Style.hotInk
                    }
                }
            }
        }
        Pressable {
            id: incoming
            objectName: "linksButton"
            visible: !!Workspace.folder
            leftPadding: 5
            rightPadding: count.visible ? 7 : 5
            text: bar.linksShown ? qsTr("Hide links to this note") : qsTr("Links to this note")
            foreground: hovered || bar.linksShown ? Style.ink : Style.ink2
            fill: down ? Style.page3 : hovered || bar.linksShown ? Style.page2 : Style.clear
            onClicked: bar.toggleLinks()
            contentItem: Row {
                spacing: 5
                Icon { anchors.verticalCenter: parent.verticalCenter; name: "into"; color: incoming.foreground }
                Label {
                    id: count
                    anchors.verticalCenter: parent.verticalCenter
                    visible: Workspace.links.count > 0
                    text: String(Workspace.links.notes)
                    color: incoming.foreground
                    font: Style.smallFont
                }
            }
            Pressable.Hint {
                text: incoming.text
                shortcutText: Settings.shortcuts.links
                wanted: incoming.hovered && !incoming.down
            }
        }
        IconButton {
            objectName: "readingButton"
            name: "eye"
            onPage: true
            highlighted: bar.editor.reading
            text: bar.editor.reading ? qsTr("Back to writing") : qsTr("Reading mode")
            shortcutText: Settings.shortcuts.reading
            onClicked: bar.toggleReading()
        }
        IconButton {
            id: dots
            objectName: "noteActions"
            visible: !!Workspace.folder
            name: "dots"
            onPage: true
            held: bar.held === dots
            text: qsTr("Note actions")
            onClicked: bar.fileActions(dots)
        }
    }
    Rectangle { x: bar.lag; anchors.bottom: parent.bottom; width: parent.width - x; height: Style.hairline; color: Style.line }
}
