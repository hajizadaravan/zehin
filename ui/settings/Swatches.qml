// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

pragma ComponentBehavior: Bound
import QtQuick

Row {
    id: swatches
    required property var spec
    required property string value
    signal picked(string choice)
    readonly property bool theme: spec.kind === "theme"
    spacing: 14
    component Sample: Rectangle {
        id: sample
        property bool dark
        color: Style.sample(dark,"ground")
        clip: true
        Rectangle {
            x: 14; y: 12
            width: 86; height: 80
            color: Style.sample(sample.dark,"page")
        }
        Rectangle {
            x: 14; y: 22
            width: parent.width
            height: 20
            color: Style.sample(sample.dark,"hot")
        }
        Label {
            x: 22; y: 24
            text: qsTr("96 seats")
            color: Style.sample(false,"ink")
            font: Style.type(11,500,100)
        }
        Label {
            x: 22; y: 64
            text: qsTr("Tickets")
            color: Style.sample(sample.dark,"ink")
            font: Style.type(11,600,100)
        }
    }
    Repeater {
        model: swatches.spec.choices
        Pressable {
            id: pick
            required property int index
            required property string modelData
            text: modelData
            readonly property bool chosen: swatches.value === swatches.spec.values[index]
            Accessible.role: Accessible.RadioButton
            Accessible.checked: chosen
            width: Math.min(swatches.theme ? 158 : 118, (swatches.width - (swatches.spec.choices.length - 1) * swatches.spacing) / swatches.spec.choices.length)
            height: (swatches.theme ? 92 : 30) + 25
            onClicked: swatches.picked(swatches.spec.values[index])
            contentItem: Item {
                Rectangle {
                    x: -4; y: -4
                    width: parent.width + 8
                    height: parent.height - 17
                    color: Style.clear
                    border.width: 2
                    border.color: pick.chosen ? Style.ink : pick.hovered ? Style.link2 : Style.clear
                }
                Loader {
                    width: parent.width
                    height: parent.height - 25
                    sourceComponent: swatches.theme ? themeCard : paletteCard
                }
                Component {
                    id: themeCard
                    Row {
                        Sample { height: parent.height; width: pick.index === 2 ? parent.width / 2 : parent.width; dark: pick.index === 1 }
                        Sample { height: parent.height; width: parent.width / 2; visible: pick.index === 2; dark: true }
                    }
                }
                Component {
                    id: paletteCard
                    Row {
                        id: chips
                        Repeater {
                            model: Style.swatches[pick.index]
                            Rectangle {
                                required property string modelData
                                width: chips.width / 3
                                height: chips.height
                                color: modelData
                            }
                        }
                    }
                }
                Label {
                    width: parent.width
                    anchors.bottom: parent.bottom
                    text: pick.text
                    color: pick.chosen ? Style.ink : Style.ink2
                    font: pick.chosen ? Style.actionFont : Style.smallFont
                }
            }
        }
    }
}
