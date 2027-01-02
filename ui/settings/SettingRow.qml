// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

pragma ComponentBehavior: Bound
import QtQuick
import Zehin.App

Rectangle {
    id: row
    required property var spec
    required property DailyNotes notes
    required property bool selected
    readonly property var config: spec.memory ? Workspace.memory : Settings
    readonly property string field: spec.setting ?? spec.key
    readonly property var value: config[field]
    readonly property bool samples: spec.kind === "theme" || spec.kind === "palette"
    readonly property bool stacked: samples || spec.kind === "daily" || width < 430
    signal preview()
    signal requested()
    objectName: "setting-" + spec.key
    implicitHeight: stacked ? labels.height + control.height + 32 : Math.max(48,labels.height + 14)
    color: Style.clear
    HoverHandler { onHoveredChanged: if (hovered) row.preview() }
    onActiveFocusChanged: if (activeFocus) preview()

    Column {
        id: labels
        x: 12
        width: Math.max(0,row.width - 40 - (row.stacked ? 0 : control.width + 16))
        y: row.stacked ? 8 : (parent.height - height) / 2
        Label {
            width: parent.width
            text: row.spec.label
            wrapMode: Text.Wrap
            font: Style.type(14,500,100)
            lineHeightMode: Text.FixedHeight
            lineHeight: 20
        }
        Label {
            visible: !!text
            width: parent.width
            text: row.spec.key === "dailyReset" ? row.notes.preview.error || row.notes.preview.path : row.spec.hint ?? ""
            font: Style.smallFont
            wrapMode: Text.Wrap
            lineHeightMode: Text.FixedHeight
            lineHeight: 17
            color: row.spec.key === "dailyReset" && row.notes.preview.error ? Style.bad : row.selected ? Style.ink : Style.ink3
        }
    }
    Loader {
        id: control
        x: row.stacked ? 12 : parent.width - width - 28
        y: row.stacked ? labels.height + 18 : (parent.height - height) / 2
        width: row.samples || row.spec.kind === "daily" ? parent.width - 40 : implicitWidth
        sourceComponent: row.samples ? sampleControl
            : row.spec.kind === "daily" ? dailyControl
            : row.spec.kind === "slider" ? sliderControl
            : row.spec.kind === "segments" ? segmentsControl
            : row.spec.kind === "drop" ? choiceControl
            : row.spec.kind === "key" ? keyControl
            : row.spec.kind === "action" ? actionControl : toggleControl
    }
    Component {
        id: dailyControl
        TextInputLine {
            readonly property bool folder: row.spec.key === "dailyFolder"
            objectName: row.spec.key
            Accessible.name: row.spec.label
            enabled: !!Workspace.folder
            onHighlight: row.selected
            text: folder ? row.notes.folder : row.notes.format
            onTextEdited: {
                if (folder) row.notes.folder = text
                else row.notes.format = text
            }
            onEditingFinished: row.notes.save()
        }
    }
    Component {
        id: sampleControl
        Swatches {
            spec: row.spec
            value: row.value
            onPicked: choice => row.config[row.field] = choice
        }
    }
    Component {
        id: toggleControl
        Toggle {
            enabled: !row.spec.disabled
            text: row.spec.label
            onHighlight: row.selected
            checked: row.spec.off === undefined ? row.value : row.value !== row.spec.off
            onToggled: row.config[row.field] = row.spec.off === undefined ? checked : checked ? row.spec.on() : row.spec.off
        }
    }
    Component {
        id: sliderControl
        Row {
            spacing: 8
            ValueSlider {
                id: slider
                onHighlight: row.selected
                Accessible.name: row.spec.label
                from: row.spec.min
                to: row.spec.max
                stepSize: row.spec.step ?? 1
                value: row.value
                onMoved: row.config[row.field] = Math.round(value * 100) / 100
            }
            Label {
                width: Style.valueWidth
                height: slider.height
                horizontalAlignment: Text.AlignRight
                text: row.value + (row.spec.unit ?? qsTr(" px"))
                font: Style.buttonFont
            }
        }
    }
    Component {
        id: segmentsControl
        Segmented {
            model: row.spec.choices
            onHighlight: row.selected
            enabled: row.spec.values.includes(row.value)
            Accessible.name: row.spec.label
            Binding on currentIndex { value: row.spec.values.indexOf(row.value) }
            onActivated: index => row.config[row.field] = row.spec.values[index]
        }
    }
    Component {
        id: choiceControl
        Dropdown {
            model: row.spec.choices
            onHighlight: row.selected
            Accessible.name: row.spec.label + " · " + text
            Binding on currentIndex { value: row.spec.values.indexOf(row.value) }
            onActivated: index => row.config[row.field] = row.spec.values[index]
        }
    }
    Component {
        id: actionControl
        Button {
            enabled: !row.spec.disabled
            onHighlight: row.selected
            text: row.spec.action
            Accessible.name: row.spec.label + " · " + text
            onClicked: row.requested()
        }
    }
    Component {
        id: keyControl
        Pressable {
            id: keyButton
            text: row.spec.sequence
            Accessible.name: row.spec.label + " · " + text
            leftPadding: 0
            rightPadding: 0
            fill: Style.clear
            onClicked: row.requested()
            contentItem: Row {
                spacing: 4
                Repeater {
                    model: row.spec.sequence.replace("Return","Enter").split("+")
                    Rectangle {
                        required property string modelData
                        anchors.verticalCenter: parent?.verticalCenter
                        width: Math.max(height, key.implicitWidth + 14)
                        height: 24
                        radius: Style.smallRadius
                        color: row.selected ? keyButton.hovered ? Style.ground : Style.page : Style.page2
                        Behavior on color { ColorAnimation { duration: Style.fast } }
                        Label { id: key; anchors.centerIn: parent; text: parent.modelData; font: Style.smallFont }
                    }
                }
            }
        }
    }
}
