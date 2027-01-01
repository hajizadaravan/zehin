// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import QtQuick
import QtQuick.Templates as T

T.Slider {
    id: slider

    property bool over: hovered
    property bool onHighlight: false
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

    // The line stops short of the thumb on both sides. The thumb grows under the
    // pointer and turns into a thin needle while it is dragged.
    readonly property real middle: handle.x + handle.width / 2
    readonly property real clearing: thumb.width / 2 + Style.radius

    background: Item {
        y: (slider.height - height) / 2
        height: Style.trackHeight
        Rectangle {
            width: Math.max(0, slider.middle - slider.clearing)
            height: parent.height
            color: Style.ink
        }
        Rectangle {
            x: slider.middle + slider.clearing
            width: Math.max(0, parent.width - x)
            height: parent.height
            color: slider.onHighlight ? Style.link3 : Style.link2
        }
    }

    handle: Item {
        x: slider.visualPosition * (slider.availableWidth - width)
        y: (slider.height - height) / 2
        width: Style.thumbWidth
        height: Style.sliderHeight
        Rectangle {
            id: thumb
            objectName: "thumb"
            anchors.centerIn: parent
            width: slider.pressed ? Style.needleWidth : Style.thumbWidth
            height: slider.pressed ? Style.sliderHeight : slider.over ? Style.thumbReach : Style.thumbHeight
            radius: Style.smallRadius
            color: Style.ink
            Behavior on width { NumberAnimation { duration: Style.toggleTime; easing.type: Style.curve } }
            Behavior on height { NumberAnimation { duration: Style.toggleTime; easing.type: Style.curve } }
        }
    }

    FocusRing { visible: slider.visualFocus }
}
