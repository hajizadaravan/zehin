// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

pragma ComponentBehavior: Bound
import QtQuick
import Zehin
import "qrc:/qt/qml/Zehin/icons.js" as Icons

WindowFrame {
    id: gallery

    title: qsTr("Zehin")
    minimumWidth: 1280
    minimumHeight: 880

    component Label: Text {
        font: Style.bodyFont
        color: Style.ink
        textFormat: Text.PlainText
        verticalAlignment: Text.AlignVCenter
    }
    component Heading: Label {
        font: Style.type(14, 620, 100)
        height: 28
    }
    component Example: Row {
        property string caption
        spacing: 12
        height: 42
        Label {
            text: parent.caption
            width: 108
            height: Style.control
            color: Style.ink2
        }
    }

    Row {
        parent: gallery.headerItem
        anchors.bottom: parent.bottom
        spacing: Style.inset
        Rectangle {
            width: 116
            height: 34
            topLeftRadius: Style.radius
            topRightRadius: Style.radius
            color: Style.page
            Row {
                anchors.centerIn: parent
                spacing: Style.inset
                Icon { name: "gear"; size: Style.smallIcon }
                Label { text: qsTr("Controls"); font: Style.type(13, 600, 100) }
            }
        }
    }

    Column {
        parent: gallery.sidebarItem
        x: 16
        y: 8
        spacing: 12
        Heading { text: qsTr("Appearance") }
        Segmented {
            model: [qsTr("Day"), qsTr("Night"), qsTr("System")]
            currentIndex: ["day", "night", "system"].indexOf(Style.theme)
            onActivated: index => Style.theme = ["day", "night", "system"][index]
        }
        Dropdown {
            width: 200
            model: [qsTr("Ink"), qsTr("Bloom"), qsTr("Grey"), qsTr("High contrast"), qsTr("System")]
            onActivated: index => Style.palette = ["ink", "bloom", "grey", "contrast", "system"][index]
        }
        Grid {
            columns: 3
            Repeater {
                model: [Style.hot, Style.src, Style.link, Style.hot2, Style.src2, Style.link2,
                        Style.hot3, Style.src3, Style.link3]
                Rectangle {
                    required property color modelData
                    width: 66
                    height: 24
                    color: modelData
                }
            }
        }
        Heading { text: qsTr("Type") }
        Label { text: qsTr("Archivo"); font: Style.headingFont }
        Label { text: qsTr("ə  ı  ö  ğ  ş  ç  İ"); font: Style.type(16, 450, 100) }
        Label {
            text: qsTr("Martian Mono\nə ı ö ğ ş ç İ")
            lineHeight: 1.65
            font.family: Style.codeFamily
            font.pixelSize: 14
            font.variableAxes: ({ "wght": 450 })
        }
        Heading { text: qsTr("Icons") }
        Grid {
            columns: 7
            rowSpacing: 10
            columnSpacing: 12
            Repeater {
                model: Object.keys(Icons.paths)
                Icon {
                    required property string modelData
                    name: modelData
                    color: Style.ink2
                }
            }
        }
    }

    Rectangle {
        parent: gallery.pageItem
        anchors.right: parent.right
        width: parent.width - 728
        height: parent.height
        color: Style.ground
        Column {
            anchors.horizontalCenter: parent.horizontalCenter
            y: 24
            width: Math.min(360, parent.width - 36)
            spacing: 16
            Heading { text: qsTr("Menu") }
            Item {
                width: parent.width
                height: 210
                PopupMenu {
                    id: menu
                    focus: false
                    closePolicy: PopupMenu.NoAutoClose
                    model: [
                        { text: qsTr("New note"), icon: "note", shortcut: qsTr("Ctrl N") },
                        { text: qsTr("New folder"), icon: "folder" },
                        { text: qsTr("Rename"), icon: "pen", shortcut: qsTr("F2") },
                        { text: qsTr("Pin"), icon: "pin", checked: true },
                        { text: qsTr("Move"), icon: "fwd", enabled: false },
                        { separator: true },
                        { text: qsTr("Move to trash"), icon: "trash", danger: true }
                    ]
                    onOpened: highlightedIndex = 2
                    onTriggered: Qt.callLater(open)
                    Component.onCompleted: open()
                }
            }
            Heading { text: qsTr("Tooltip") }
            Item {
                width: parent.width
                height: 34
                Tooltip {
                    x: 0
                    y: 0
                    text: qsTr("New note")
                    shortcutText: qsTr("Ctrl N")
                    delay: 0
                    closePolicy: Tooltip.NoAutoClose
                    Component.onCompleted: open()
                }
            }
            Heading { text: qsTr("Toast") }
            Item {
                width: parent.width
                height: 104
                Toast {
                    x: 0
                    y: 0
                    timeout: 0
                    text: qsTr("Your changes were saved.")
                    Component.onCompleted: open()
                }
                Toast {
                    x: 0
                    y: 50
                    timeout: 0
                    text: qsTr("Note moved to trash.")
                    action: qsTr("Undo")
                    onTriggered: Qt.callLater(open)
                    Component.onCompleted: open()
                }
            }
            Heading { text: qsTr("On the sidebar") }
            Row {
                spacing: Style.inset
                TextInputLine {
                    width: Math.min(182, gallery.width - 1140)
                    iconName: "search"
                    onGround: true
                    placeholderText: qsTr("Filter notes")
                }
                IconButton { name: "plus"; text: qsTr("New note"); highlighted: true }
            }
            Row {
                spacing: Style.gap
                IconButton { name: "gear"; text: qsTr("Settings") }
                IconButton { name: "trash"; text: qsTr("Trash") }
                IconButton { name: "side"; text: qsTr("Sidebar"); checkable: true; checked: true }
                IconButton { name: "fwd"; text: qsTr("Forward"); enabled: false }
            }
            Heading { text: qsTr("On a highlighted row") }
            Rectangle {
                width: parent.width
                height: 48
                color: Style.link
                Row {
                    anchors.centerIn: parent
                    spacing: 12
                    Toggle { y: 5; onHighlight: true; text: qsTr("Show toolbar") }
                    Dropdown { onHighlight: true; model: [qsTr("Wide"), qsTr("Normal"), qsTr("Narrow")] }
                    Button { y: 1; onHighlight: true; text: qsTr("Reset") }
                }
            }
        }
    }

    Column {
        parent: gallery.pageItem
        x: 40
        y: 24
        spacing: 8
        Label {
            height: 46
            text: qsTr("Controls")
            font: Style.type(26, 640, 112)
        }
        Heading { text: qsTr("Actions") }
        Repeater {
            model: [qsTr("Default"), qsTr("Hover"), qsTr("Pressed"), qsTr("Disabled")]
            Example {
                id: sample
                required property int index
                required property string modelData
                caption: modelData
                Repeater {
                    model: ["default", "primary", "danger", "text"]
                    Button {
                        required property string modelData
                        required property int index
                        text: [qsTr("Open folder"), qsTr("Save a copy"), qsTr("Delete"), qsTr("Cancel")][index]
                        variant: modelData
                        iconName: index === 0 ? "folder" : ""
                        over: hovered || sample.index === 1 || sample.index === 2
                        down: pressed || sample.index === 2
                        enabled: sample.index !== 3
                    }
                }
                IconButton {
                    onPage: true
                    name: "gear"
                    text: qsTr("Settings")
                    over: hovered || sample.index === 1 || sample.index === 2
                    down: pressed || sample.index === 2
                    enabled: sample.index !== 3
                }
            }
        }
        Example {
            caption: qsTr("Keyboard focus")
            Button {
                text: qsTr("Try again")
                Component.onCompleted: Qt.callLater(() => forceActiveFocus(Qt.TabFocusReason))
            }
            IconButton { name: "pin"; onPage: true; checkable: true; checked: true; text: qsTr("Unpin") }
            IconButton { name: "note"; onPage: true; text: qsTr("New note") }
        }
        Heading { text: qsTr("Preferences") }
        Example {
            caption: qsTr("Toggle")
            Repeater {
                model: 4
                Toggle {
                    required property int index
                    y: 4
                    checked: index % 2 === 1
                    enabled: index < 2
                    text: qsTr("Toolbar")
                }
            }
        }
        Example {
            caption: qsTr("Segmented")
            Segmented { model: [qsTr("Compact"), qsTr("Normal"), qsTr("Roomy")]; currentIndex: 1 }
            Segmented { model: [qsTr("Left"), qsTr("Right")]; enabled: false }
        }
        Example {
            caption: qsTr("Slider")
            ValueSlider { id: slider; from: 200; to: 300; value: 236; Accessible.name: qsTr("Sidebar width") }
            Label { height: 24; text: qsTr("%1 px").arg(slider.value); font: Style.buttonFont }
            ValueSlider { width: 100; from: 0; to: 10; value: 0; over: true }
            ValueSlider { width: 100; from: 0; to: 10; value: 10; enabled: false }
        }
        Example {
            caption: qsTr("Dropdown")
            Dropdown { model: [qsTr("Last session"), qsTr("Empty note")] }
            Dropdown { model: [qsTr("System"), qsTr("English")]; over: true }
            Dropdown { model: [qsTr("Archivo")]; enabled: false }
        }
        Example {
            caption: qsTr("Text field")
            TextInputLine { width: 148; placeholderText: qsTr("Folder name") }
            TextInputLine { width: 148; text: qsTr("Bakı · Şəki") }
            TextInputLine { width: 148; text: qsTr("Read only"); enabled: false }
        }
        Heading { text: qsTr("Banners") }
        Banner {
            width: 650
            text: qsTr("This file can only be read here.")
            action: qsTr("Save a copy")
        }
        Banner {
            width: 650
            text: qsTr("The folder is not reachable. Your text is safe.")
            error: true
            action: qsTr("Try again")
            secondaryAction: qsTr("Close")
        }
    }

    Label {
        parent: gallery.statusItem
        x: 20
        height: parent.height
        color: Style.ink2
        font: Style.smallFont
        text: qsTr("Tab to move between controls. Press Space or Enter to activate.")
    }
}
