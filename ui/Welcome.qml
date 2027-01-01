// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import QtQuick

Column {
    id: welcome
    signal openFolder()
    signal createFolder()
    signal setUp()
    spacing: 18
    opacity: arrival.opacity
    transform: Translate { x: welcome.lag / 2; y: arrival.y }
    // How far the window has opened, 0 to 1.
    property real opened: 1
    // How far the left edge of the page looks away from where it is.
    property real lag
    onVisibleChanged: if (visible && opened > 0) arrival.play(0, Style.pageTravel)
    Arrival { id: arrival }

    Row {
        anchors.horizontalCenter: parent.horizontalCenter
        spacing: 11
        Logo { anchors.verticalCenter: parent.verticalCenter; part: welcome.opened; size: 36 }
        Label { text: qsTr("Zehin"); font: Style.type(36,650,112) }
    }
    Label {
        anchors.horizontalCenter: parent.horizontalCenter
        text: qsTr("An Obsidian folder opens as it is.")
        font: Style.type(15,450,100)
        color: Style.ink2
    }
    Row {
        spacing: 8
        Button { variant: "primary"; iconName: "folder"; text: qsTr("Open a folder"); onClicked: welcome.openFolder() }
        Button { iconName: "mem"; text: qsTr("Set up a second brain"); objectName: "setUp"; onClicked: welcome.setUp() }
        Button { iconName: "plus"; text: qsTr("Create an empty folder"); onClicked: welcome.createFolder() }
    }
}
