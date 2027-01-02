// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts

// Notes that are not in the folder: a list on the left, the text on the right.
Item {
    id: shelf
    property string title
    property string heading
    property string summary
    property alias model: list.model
    property var describe: row => row.path
    property var read: row => row.text
    readonly property int count: list.count
    readonly property int index: list.currentIndex
    onItemChanged: if (item) turn.play(0, Style.pageTravel / 2)
    Arrival { id: turn }
    readonly property var item: index >= 0 ? list.model[index] ?? null : null
    property alias tools: tools.data
    default property alias actions: actions.data
    // How far the left edge of the page looks away from where it is.
    property real lag
    onVisibleChanged: if (visible) arrival.play(0, Style.pageTravel)
    Arrival { id: arrival }
    signal accepted()
    signal removed()

    function start() {
        list.currentIndex = list.count ? 0 : -1
        list.forceActiveFocus()
    }
    RowLayout {
        id: tools
        width: parent.width
        height: Style.top - 4
        Label { Layout.leftMargin: 16 + shelf.lag; text: shelf.title; font: Style.actionFont; Layout.fillWidth: true }
    }
    Rectangle { x: shelf.lag; y: Style.top - 5; width: parent.width - x; height: 1; color: Style.line }
    ColumnLayout {
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.horizontalCenterOffset: shelf.lag / 2
        y: Style.top + 20
        opacity: arrival.opacity
        transform: arrival.shift
        width: Math.min(1040,parent.width - 52)
        height: parent.height - y - 22
        spacing: 8
        Label { text: shelf.heading; font: Style.type(26,640,112) }
        Label {
            Layout.fillWidth: true
            text: shelf.summary
            wrapMode: Text.Wrap
            color: Style.ink2
            font: Style.type(14,450,100)
        }
        RowLayout {
            Layout.topMargin: 10
            Layout.fillHeight: true
            Layout.fillWidth: true
            spacing: 0
            ListView {
                id: list
                ScrollWheel { view: list; line: 56 }
                Layout.fillHeight: true
                Layout.preferredWidth: Math.round(parent.width * 0.48)
                clip: true
                boundsBehavior: Flickable.StopAtBounds
                activeFocusOnTab: true
                Accessible.role: Accessible.List
                Accessible.name: shelf.heading
                Keys.onDeletePressed: if (shelf.item) shelf.removed()
                Keys.onReturnPressed: if (shelf.item) shelf.accepted()
                onCurrentItemChanged: if (arrival.left) sheet.rest(currentItem); else sheet.go(currentItem)
                Glide { id: sheet; z: -1; color: Style.page3 }
                delegate: Pressable {
                    id: entry
                    required property var modelData
                    required property int index
                    width: list.width
                    height: 56
                    horizontalPadding: 14
                    text: modelData.name
                    Accessible.selected: ListView.isCurrentItem
                    fill: ListView.isCurrentItem ? sheet.going ? Style.clear : Style.page3 : down ? Style.page3 : hovered ? Style.page2 : Style.clear
                    onClicked: list.currentIndex = index
                    onActiveFocusChanged: if (activeFocus) list.currentIndex = index
                    contentItem: Column {
                        topPadding: 10
                        spacing: 4
                        Label { width: parent.width; text: entry.text; font: Style.actionFont }
                        Label { width: parent.width; text: shelf.describe(entry.modelData); color: Style.ink2 }
                    }
                }
            }
            Rectangle {
                Layout.fillWidth: true
                Layout.alignment: Qt.AlignTop
                Layout.preferredHeight: Math.min(340,parent.height)
                color: shelf.item ? Style.page3 : Style.clear
                ColumnLayout {
                    opacity: turn.opacity
                    transform: turn.shift
                    visible: !!shelf.item
                    anchors.fill: parent
                    anchors.margins: width > 310 ? 28 : 12
                    spacing: 12
                    Label { Layout.fillWidth: true; text: shelf.item?.name ?? ""; font: Style.headingFont }
                    Flickable {
                        id: page
                        ScrollWheel { view: page }
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        clip: true
                        boundsBehavior: Flickable.StopAtBounds
                        contentHeight: words.height
                        Label {
                            id: words
                            width: page.width
                            text: shelf.item ? shelf.read(shelf.item) || shelf.item.path : ""
                            onTextChanged: page.contentY = 0
                            font: Style.type(15,450,100)
                            lineHeight: 1.45
                            wrapMode: Text.Wrap
                        }
                    }
                    Flow { id: actions; Layout.fillWidth: true; Layout.topMargin: 10; spacing: 6 }
                }
            }
        }
    }
}
