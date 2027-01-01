// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import QtQuick
import QtQuick.Layouts
import Zehin.App

// The notes that link to the open one, beside it.
Rectangle {
    id: panel
    signal opened()
    signal closed()
    readonly property LinksModel links: Workspace.links
    color: Style.page
    onVisibleChanged: if (visible) arrival.play(Style.pageTravel, 0)
    Arrival { id: arrival }

    function begin() { hits.begin() }

    Rectangle { width: Style.hairline; height: parent.height; color: Style.line }
    RowLayout {
        id: top
        x: 16
        width: parent.width - x - 12
        height: Style.bar
        Label { text: qsTr("Linked from"); font: Style.actionFont }
        Label {
            Layout.fillWidth: true
            Layout.leftMargin: 4
            visible: panel.links.count > 0
            text: String(panel.links.notes)
            color: Style.ink3
        }
        Item { Layout.fillWidth: true; visible: panel.links.count === 0 }
        IconButton {
            objectName: "closeLinks"
            name: "x"
            size: Style.smallIcon
            onPage: true
            text: qsTr("Close")
            onClicked: panel.closed()
        }
    }
    Rectangle { y: Style.bar - Style.hairline; width: parent.width; height: Style.hairline; color: Style.line }
    Item {
        anchors.fill: parent
        anchors.topMargin: Style.bar
        opacity: arrival.opacity
        transform: arrival.shift
        Hits {
            id: hits
            objectName: "linkHits"
            anchors.fill: parent
            anchors.leftMargin: 9
            anchors.rightMargin: 8
            topMargin: 8
            bottomMargin: 16
            onPage: true
            model: panel.links
            Accessible.name: qsTr("Linked from")
            onOpened: panel.opened()
        }
        Column {
            visible: panel.links.count === 0
            x: 17
            y: 14
            width: parent.width - 34
            spacing: 6
            Label {
                width: parent.width
                wrapMode: Text.Wrap
                text: panel.links.reading ? qsTr("Reading the notes…") : qsTr("No other note links here yet.")
                color: Style.ink2
            }
            Label {
                width: parent.width
                visible: !panel.links.reading
                wrapMode: Text.Wrap
                text: qsTr("Write [[%1]] in another note, and its line appears here.").arg(Workspace.tabs.title)
                lineHeight: 1.25
                font: Style.smallFont
                color: Style.ink3
            }
        }
    }
}
