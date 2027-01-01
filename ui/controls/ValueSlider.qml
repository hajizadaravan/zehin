// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import QtQuick
import QtQuick.Templates as T

T.Slider {
    id: slider

    property bool over: hovered
    implicitWidth: Style.sliderWidth
    implicitHeight: Style.sliderHeight
    focusPolicy: Qt.StrongFocus
    hoverEnabled: true
    snapMode: T.Slider.SnapAlways
    stepSize: 1
    opacity: enabled ? 1 : Style.disabledOpacity
    Keys.onPressed: event => {
        if (event.key === Qt.Key_Home || event.key === Qt.Key_End) {
            value = event.key === Qt.Key_Home ? from : to
            moved()
            event.accepted = true
        }
    }

    background: Rectangle {
        y: (slider.height - height) / 2
        height: Style.trackHeight
        color: Style.link2
        Rectangle {
            width: slider.handle.x + slider.handle.width / 2
            height: parent.height
            color: Style.ink
        }
    }

    handle: Rectangle {
        x: slider.visualPosition * (slider.availableWidth - width)
        y: (slider.height - height) / 2
        width: Style.thumbWidth
        height: Style.thumbHeight
        radius: Style.smallRadius
        color: Style.ink
        Rectangle {
            anchors.fill: parent
            anchors.margins: -Style.radius
            radius: Style.radius + Style.smallRadius
            border.width: Style.radius
            border.color: Style.link
            color: Style.clear
            visible: slider.over || slider.pressed
        }
    }

    FocusRing { visible: slider.visualFocus }
}
