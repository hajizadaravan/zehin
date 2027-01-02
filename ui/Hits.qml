// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

pragma ComponentBehavior: Bound
import QtQuick
import Zehin.App

// Notes, and under each of them the lines that were found in it.
ListView {
    id: hits
    ScrollWheel { view: hits }
    property bool onPage: false
    signal opened()
    // Above the first row.
    signal above()
    signal expand(string path)

    function activate(row: int) {
        const item = itemAtIndex(row) as Pressable
        if (item) item.click()
    }
    function begin() {
        if (!count) return
        currentIndex = 0
        forceActiveFocus(Qt.TabFocusReason)
    }
    clip: true
    reuseItems: true
    boundsBehavior: Flickable.StopAtBounds
    highlightMoveDuration: 0
    highlightMoveVelocity: -1
    currentIndex: -1
    activeFocusOnTab: true
    onActiveFocusChanged: if (activeFocus && currentIndex < 0) currentIndex = 0
    Accessible.role: Accessible.List
    Keys.onReturnPressed: activate(currentIndex)
    Keys.onEnterPressed: activate(currentIndex)
    Keys.onUpPressed: if (currentIndex > 0) decrementCurrentIndex(); else above()
    Keys.onDownPressed: incrementCurrentIndex()

    delegate: Pressable {
        id: row
        required property int index
        required property string path
        required property bool isNote
        required property string title
        required property string folder
        // `text` belongs to the button.
        required property var model
        required property var marks
        required property int line
        required property int from
        required property int to
        required property int more
        readonly property bool current: hits.activeFocus && ListView.isCurrentItem
        readonly property bool open: isNote && path === Workspace.tabs.path
        readonly property int gap: isNote && index > 0 ? 8 : 0

        width: hits.width
        height: gap + body.implicitHeight
        topInset: gap
        topPadding: gap
        text: isNote ? title : model.text
        focusPolicy: Qt.NoFocus
        Accessible.role: Accessible.ListItem
        Accessible.description: folder
        foreground: hovered || open ? Style.ink : Style.ink2
        fill: down ? (hits.onPage ? Style.page3 : Style.ground3)
            : hovered || current ? (hits.onPage ? Style.page2 : Style.ground2) : Style.clear
        background: Rectangle { color: row.fill; radius: Style.radius }
        onClicked: {
            hits.currentIndex = index
            const fresh = !Settings.sameTab
            if (isNote ? Workspace.tabs.open(path, fresh) : Workspace.openAt(path, line, from, to, fresh)) hits.opened()
        }
        contentItem: Column {
            id: body
            Item {
                visible: row.isNote
                width: parent.width
                height: Style.row - Style.gap
                Marked {
                    id: name
                    x: 8
                    width: Math.min(implicitWidth, parent.width - 16)
                    height: parent.height
                    plain: row.isNote ? row.title : ""
                    marks: row.isNote ? row.marks : []
                    font: Style.type(13, 600, 100)
                }
                Label {
                    anchors.left: name.right
                    anchors.leftMargin: 8
                    anchors.right: parent.right
                    anchors.rightMargin: 8
                    height: parent.height
                    visible: width > 24
                    text: row.folder
                    elide: Text.ElideMiddle
                    horizontalAlignment: Text.AlignRight
                    font: Style.smallFont
                    color: Style.ink3
                }
            }
            // The strip that will run to the sentence starts here.
            Item {
                visible: !row.isNote
                width: parent.width
                height: words.height + 8
                Rectangle {
                    x: 8
                    y: 4
                    width: 3
                    height: words.height
                    color: row.hovered || row.current ? Style.link3 : Style.link2
                }
                Marked {
                    id: words
                    x: 19
                    y: 4
                    width: parent.width - x - 8
                    plain: row.isNote ? "" : row.model.text
                    marks: row.isNote ? [] : row.marks
                    maximumLineCount: 2
                    wrapMode: Text.Wrap
                    font: Style.smallFont
                    lineHeight: 1.25
                    color: row.foreground
                }
            }
            Pressable {
                visible: row.more > 0
                x: 15
                height: 24
                leftPadding: 4
                rightPadding: 4
                focusPolicy: Qt.NoFocus
                text: row.more === 1 ? qsTr("1 more line") : qsTr("%1 more lines").arg(row.more)
                fill: down ? (hits.onPage ? Style.page3 : Style.ground3) : Style.clear
                onClicked: hits.expand(row.path)
                contentItem: Label {
                    text: (parent as Pressable).text
                    font: Style.smallFont
                    color: (parent as Pressable).hovered ? Style.ink : Style.ink3
                }
            }
        }
        FocusRing { anchors.margins: 0; anchors.topMargin: row.gap; visible: row.current }
    }
}
