// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import QtQuick
import QtQuick.Templates as T
import Zehin.App

// Shows a report letter by letter. Nothing in it is chosen in advance: both
// answers look the same, and Enter does not press either of them.
Sheet {
    id: sheet
    property bool example: false
    readonly property bool sending: Reports.state === Reports.Sending

    width: Math.min(520, parent.width - 32)
    height: body.implicitHeight + 2 * padding
    closePolicy: T.Popup.CloseOnEscape

    Connections {
        target: sheet.example ? null : Reports
        function onChanged() { if (Reports.state === Reports.Sent) sheet.close() }
    }
    contentItem: Column {
        id: body
        spacing: 14
        transform: sheet.lift
        Label {
            width: parent.width
            text: sheet.example ? qsTr("An example report") : qsTr("Error report")
            font: Style.headingFont
        }
        Label {
            width: parent.width
            text: sheet.example ? qsTr("A report from this computer would look like this. The lines at the end are places in the program.")
                : qsTr("This is everything that will be sent. The lines at the end are places in the program where the error happened.")
            wrapMode: Text.Wrap
            color: Style.ink2
        }
        Rectangle {
            width: parent.width
            height: Math.min(content.implicitHeight + 2 * Style.toastPadding, sheet.parent.height - 300)
            color: Style.page2
            radius: Style.smallRadius
            Flickable {
                id: page
                ScrollWheel { view: page }
                objectName: "reportPage"
                anchors.fill: parent
                anchors.margins: Style.toastPadding
                clip: true
                boundsBehavior: Flickable.StopAtBounds
                contentWidth: width
                contentHeight: content.implicitHeight
                Label {
                    id: content
                    objectName: "reportText"
                    width: page.width
                    text: sheet.example ? Reports.example() : Reports.text
                    wrapMode: Text.WrapAnywhere
                    lineHeight: 1.5
                    font: Qt.font({family: Style.codeFamily, pixelSize: 12})
                }
            }
        }
        Label {
            width: parent.width
            text: Reports.state === Reports.Failed && !sheet.example
                ? qsTr("Could not send the report. Try again later.")
                : qsTr("It goes to the developer of Zehin and is deleted after 180 days.")
            wrapMode: Text.Wrap
            color: Reports.state === Reports.Failed && !sheet.example ? Style.bad : Style.ink2
        }
        Row {
            anchors.right: parent.right
            spacing: Style.labelGap
            Button {
                objectName: "reportNo"
                text: sheet.example ? qsTr("Close") : qsTr("Don’t send")
                onClicked: sheet.close()
            }
            Button {
                objectName: "reportSend"
                visible: !sheet.example
                enabled: !sheet.sending
                text: sheet.sending ? qsTr("Sending…") : qsTr("Send")
                onClicked: Reports.send()
            }
        }
    }
}
