// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import QtQuick
import QtQuick.Templates as T

// A question or a page of its own over a dimmed window.
T.Popup {
    id: sheet
    property real risen: 1
    readonly property Translate lift: Translate { y: Style.moves ? Style.sheetTravel * (1 - sheet.risen) : 0 }

    anchors.centerIn: T.Overlay.overlay
    modal: true
    focus: true
    padding: 22
    T.Overlay.modal: Rectangle {
        color: Style.veil
        Behavior on opacity { NumberAnimation { duration: Style.normal; easing.type: Easing.OutCubic } }
    }
    background: Rectangle {
        color: Style.page
        radius: Style.radius
        // At night the window behind it is as dark as the sheet.
        border.width: Style.night ? Style.hairline : 0
        border.color: Style.link2
        transform: sheet.lift
    }
    enter: Transition {
        NumberAnimation { property: "opacity"; from: 0.3; to: 1; duration: Style.fast }
        NumberAnimation { target: sheet; property: "risen"; from: 0; to: 1; duration: Style.slow; easing.type: Style.curve }
    }
    exit: Transition {
        NumberAnimation { property: "opacity"; from: 1; to: 0; duration: Style.fast }
    }
}
