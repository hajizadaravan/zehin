// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import QtQuick
import QtQuick.Templates as T

T.Button {
    id: button

    property bool over: hovered
    property color fill: Style.clear
    property color foreground: Style.ink
    property int corner: Style.radius

    implicitWidth: implicitContentWidth + leftPadding + rightPadding
    implicitHeight: Style.control
    focusPolicy: Qt.StrongFocus
    hoverEnabled: true
    font: Style.buttonFont
    Accessible.name: text
    Keys.onReturnPressed: click()
    Keys.onEnterPressed: click()

    background: Rectangle {
        color: button.fill
        radius: button.corner
    }

    FocusRing { visible: button.visualFocus }
}
