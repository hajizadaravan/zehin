// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

pragma ComponentBehavior: Bound
import QtQuick

Rectangle {
    id: group

    property list<string> model
    property int currentIndex: 0
    property bool onHighlight: false
    signal activated(int index)

    function itemAt(index: int): Item {
        return buttons.itemAt(index)
    }

    implicitWidth: row.implicitWidth
    implicitHeight: Style.control
    radius: Style.radius
    color: onHighlight ? Style.page : Style.page2
    opacity: enabled ? 1 : Style.disabledOpacity

    // The dark piece slides to the segment that was chosen.
    function show() { glide.go(itemAt(currentIndex)) }
    onCurrentIndexChanged: if (glide.target) show()
    // The first choice is there from the beginning.
    Component.onCompleted: Qt.callLater(show)
    Glide { id: glide; color: Style.ink; radius: Style.radius }

    Row {
        id: row

        Repeater {
            id: buttons
            model: group.model

            Pressable {
                id: segment
                required property int index
                required property string modelData

                text: modelData
                highlighted: group.currentIndex === index
                Accessible.role: Accessible.RadioButton
                Accessible.checked: highlighted
                horizontalPadding: Style.segmentPadding
                readonly property color resting: over ? Style.ink : Style.ink2
                foreground: highlighted ? glide.going ? Style.blend(resting, Style.page, glide.way) : Style.page
                    : glide.going && glide.source === segment ? Style.blend(Style.page, resting, glide.way) : resting
                fill: highlighted ? glide.going ? Style.clear : Style.ink : !over ? Style.clear : group.onHighlight ? Style.page2 : Style.page3
                font: highlighted ? Style.buttonFont : Style.mediumFont
                z: visualFocus ? 1 : 0

                contentItem: Text {
                    verticalAlignment: Text.AlignVCenter
                    color: segment.foreground
                    text: segment.text
                    textFormat: Text.PlainText
                    font: segment.font
                }

                onClicked: {
                    group.currentIndex = index
                    group.activated(index)
                }

                function move(step: int) {
                    const next = (index + step + buttons.count) % buttons.count
                    group.itemAt(next).forceActiveFocus(Qt.TabFocusReason)
                    group.currentIndex = next
                    group.activated(next)
                }

                Keys.onLeftPressed: move(-1)
                Keys.onRightPressed: move(1)
            }
        }
    }
}
