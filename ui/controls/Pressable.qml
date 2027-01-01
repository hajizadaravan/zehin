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

    // Only buttons the pointer reaches need their own tooltip.
    component Hint: Loader {
        required property bool wanted
        property string text
        property string shortcutText
        active: false
        sourceComponent: Tooltip { objectName: "buttonTip" }
        onLoaded: {
            const tip = item as Tooltip
            tip.parent = parent
            tip.text = Qt.binding(() => text)
            tip.shortcutText = Qt.binding(() => shortcutText)
        }
        onWantedChanged: {
            // Start the delay after construction, even on the first hover.
            if (wanted) active = true
            if (item) (item as Tooltip).visible = wanted
        }
    }

    background: Rectangle {
        color: button.fill
        radius: button.corner
    }

    FocusRing { visible: button.visualFocus }
}
