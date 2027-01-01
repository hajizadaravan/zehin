// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import QtQuick
import QtQuick.Layouts

Rectangle {
    id: banner

    property string text
    property string action
    property string secondaryAction
    property bool error: false
    // Neither answer stands out.
    property bool neutral: false
    signal triggered(int index)

    implicitWidth: content.implicitWidth + Style.toastPadding * 2
    implicitHeight: Math.max(Style.toastHeight, content.implicitHeight + Style.inset * 2)
    color: Style.page2
    Accessible.role: Accessible.AlertMessage
    Accessible.name: text

    RowLayout {
        id: content

        anchors.fill: parent
        anchors.leftMargin: Style.toastPadding
        anchors.rightMargin: Style.toastPadding
        spacing: Style.labelGap
        Icon { name: "info"; color: banner.error ? Style.bad : Style.ink2 }
        Text {
            Layout.fillWidth: true
            text: banner.text
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            color: Style.ink
            font: Style.bodyFont
        }
        Button {
            text: banner.action
            visible: text.length > 0
            variant: banner.neutral ? "default" : "primary"
            onHighlight: banner.neutral
            onClicked: banner.triggered(0)
        }
        Button {
            text: banner.secondaryAction
            visible: text.length > 0
            onHighlight: true
            onClicked: banner.triggered(1)
        }
    }
}
