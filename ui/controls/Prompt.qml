// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import QtQuick
import QtQuick.Templates as T

Sheet {
    id: prompt
    property string heading
    property string message
    property string acceptText
    property string value
    property bool editing: false
    property bool destructive: false
    signal accepted(string value)

    width: Math.min(400, parent.width - 32)
    height: body.implicitHeight + 2 * padding
    closePolicy: T.Popup.CloseOnEscape

    // What is typed right after it opens already belongs here.
    onVisibleChanged: {
        if (!visible) return
        if (editing) {
            field.text = value
            field.forceActiveFocus()
            field.selectAll()
        } else cancel.forceActiveFocus(Qt.TabFocusReason)
    }
    contentItem: Column {
        id: body
        spacing: 14
        transform: prompt.lift
        Label { width: parent.width; text: prompt.heading; font: Style.type(17, 640, 100) }
        Label {
            width: parent.width
            text: prompt.message
            visible: !!text
            wrapMode: Text.Wrap
            color: Style.ink2
        }
        TextInputLine {
            id: field
            objectName: "promptField"
            width: parent.width
            visible: prompt.editing
            Accessible.name: prompt.heading
            onAccepted: confirm.click()
        }
        Row {
            anchors.right: parent.right
            spacing: Style.labelGap
            Button { id: cancel; text: qsTr("Cancel"); onClicked: prompt.close() }
            Button {
                id: confirm
                variant: prompt.destructive ? "danger" : "primary"
                text: prompt.acceptText
                enabled: !prompt.editing || field.text.trim().length > 0
                onClicked: prompt.accepted(field.text)
            }
        }
    }
}
