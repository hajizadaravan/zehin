// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

pragma ComponentBehavior: Bound
import QtQuick
import Zehin.App

Column {
    id: sample
    required property var spec
    readonly property string section: spec.page
    readonly property string key: spec.key
    readonly property int headingWidth: Settings.headings === "wide" ? 112 : Settings.headings === "narrow" ? 88 : 100
    // Where the strip ends, behind what the setting changes.
    property rect mark
    spacing: 12
    function marked(item = content): Item {
        for (const child of item.children) {
            if (!child.visible) continue
            const hit = child.emphasis === true ? child : marked(child)
            if (hit) return hit
        }
        return null
    }
    Label { x: 12; text: qsTr("Preview"); font: Style.actionFont }
    Item { height: 8; width: 1 }

    component Line: Rectangle {
        id: line
        property string value
        property bool emphasis
        property color ink: Style.ink
        property font face: Style.bodyFont
        width: parent.width
        height: word.height + 10
        color: Style.clear
        Label {
            id: word
            x: 6; y: 5
            width: parent.width - 12
            font: line.face
            color: line.ink
            wrapMode: Text.Wrap
            text: line.value
        }
    }
    Rectangle {
        id: card
        width: sample.width
        implicitHeight: content.implicitHeight + 32
        color: Style.page
        Rectangle {
            x: sample.mark.x
            y: sample.mark.y - card.y
            width: sample.mark.width
            height: sample.mark.height
            visible: sample.marked() !== null
            color: Style.link
        }
        Column {
            id: content
            x: 18; y: 16
            width: parent.width - 36
            spacing: 8
            Column {
                visible: sample.section === "general"
                width: parent.width
                Line { value: qsTr("On startup"); face: Style.actionFont }
                Line {
                    emphasis: sample.key === "startup" || sample.key === "sameTab"
                    value: Settings.startup === "empty" ? qsTr("Untitled")
                         : Settings.sameTab ? qsTr("Ticket sales") : qsTr("Ticket sales     Payments      +")
                }
                Line { value: qsTr("Friday, 15 January"); face: Style.headingFont }
                Line { value: qsTr("Evening screening") }
                Line { value: qsTr("Doors open at 18:30") }
                Line {
                    emphasis: sample.key === "language"
                    value: Settings.language === "az" ? qsTr("Azerbaijani") : Settings.language === "en" ? qsTr("English") : qsTr("System language")
                }
            }
            Column {
                visible: sample.section === "text" || sample.section === "editor"
                width: parent.width
                spacing: Settings.paragraphGap
                Line {
                    value: qsTr("Before opening")
                    face: Style.type(20,640,sample.headingWidth)
                    emphasis: sample.key === "headings"
                }
                Rectangle {
                    width: parent.width
                    height: body.implicitHeight + 10
                    readonly property bool emphasis: ["bodySize","fontFamily","lineWidth","lineHeight","markers","paragraphGap"].includes(sample.key)
                    color: Style.clear
                    Label {
                        id: body
                        x: 6; y: 5
                        width: (parent.width - 12) * Math.min(1,Settings.lineWidth / 680)
                        font.pixelSize: Settings.bodySize
                        font.family: Settings.fontFamily === "mono" ? Style.codeFamily : Settings.fontFamily === "system" ? Settings.systemFont() : Style.textFamily
                        lineHeightMode: Text.FixedHeight
                        lineHeight: Settings.bodySize * Settings.lineHeight
                        wrapMode: Text.Wrap
                        text: sample.section === "editor" && Settings.markers === "always"
                              ? qsTr("A visitor picks **a seat** online and skips the queue.")
                              : qsTr("A visitor picks a seat online and skips the queue. The website and the box office must show the same auditorium.")
                    }
                }
                Line {
                    visible: sample.section === "editor"
                    value: Settings.closeBrackets ? qsTr("Seats (96)") : qsTr("Seats (96")
                    emphasis: ["closeBrackets","centerCursor"].includes(sample.key)
                }
                Line {
                    value: (Settings.lineNumbers ? "1  " : "") + "if (sold) {\n" + (Settings.lineNumbers ? "2  " : "")
                         + " ".repeat(Settings.tabSize) + "return false\n" + (Settings.lineNumbers ? "3  " : "") + "}"
                    face: Qt.font({family:Style.codeFamily,pixelSize:Math.round(Settings.codeSize)})
                    emphasis: ["codeSize","tabSize","lineNumbers"].includes(sample.key)
                    color: emphasis ? Style.clear : Style.page2
                }
            }
            Column {
                visible: sample.section === "files"
                width: parent.width
                Line { value: Workspace.folderName || qsTr("Notes"); emphasis: sample.key === "folder"; face: Style.actionFont }
                Line { value: qsTr("    Site") }
                Line { value: qsTr("        Ticket sales.md") }
                Line { value: (Settings.beside ? "        " : "    ") + qsTr("Untitled.md"); emphasis: sample.key === "beside" }
                Line { value: qsTr("    Programme") }
                Line { value: qsTr("    Trash"); emphasis: sample.key === "askBeforeDeleting" }
            }
            Column {
                visible: sample.section === "about"
                width: parent.width
                spacing: 16
                Icon { name: "logo"; size: 46 }
                Label { text: qsTr("Zehin"); font: Style.titleFont }
                Line { value: sample.spec.label; emphasis: true }
                Line { value: sample.spec.hint ?? qsTr("Open source") }
            }
            Column {
                visible: sample.section === "shortcuts"
                width: parent.width
                spacing: 4
                Repeater {
                    model: ["1 2 3 4 5 6 7 8 9 0","Q W E R T Y U I O P","A S D F G H J K L .","Z X C V B N M , ← →","Ctrl Alt Shift Tab Enter"]
                    Row {
                        id: keyboard
                        required property string modelData
                        spacing: 3
                        Repeater {
                            model: keyboard.modelData.split(" ")
                            Rectangle {
                                id: cap
                                required property string modelData
                                width: (content.width+3) / (keyboard.modelData.startsWith("Ctrl") ? 5 : 10) - 3
                                height: 25
                                readonly property bool hit: (sample.spec.sequence ?? "").replace("Return","Enter").replace("Left","←").replace("Right","→").split("+").includes(modelData)
                                color: hit ? Style.ink : Style.page2
                                Label { anchors.centerIn: parent; text: cap.modelData; color: cap.hit ? Style.page : Style.ink; font: Style.smallFont }
                            }
                        }
                    }
                }
                Line { value: sample.spec.label + "  ·  " + (sample.spec.sequence ?? ""); emphasis: true }
            }
            Column {
                visible: sample.section === "appearance"
                width: parent.width
                Rectangle {
                    width: parent.width; height: 28
                    readonly property bool emphasis: ["theme","palette","windowButtons","animation","animationSpeed"].includes(sample.key)
                    color: emphasis ? Style.clear : Style.ground2
                    Label {
                        x: 7; height: parent.height
                        text: qsTr("Ticket sales")
                        font: Style.smallFont
                    }
                    Label { anchors.right: parent.right; anchors.rightMargin: 8; height: parent.height; text: Settings.windowButtons === "hidden" ? "" : "−   □   ×" }
                }
                Row {
                    width: parent.width
                    Rectangle {
                        readonly property bool emphasis: ["sidebarWidth","density"].includes(sample.key)
                        color: emphasis ? Style.clear : Style.ground
                        width: parent.width * Settings.sidebarWidth / 820
                        height: 180
                        Column {
                            anchors.fill: parent
                            Repeater {
                                model: [qsTr("Cinema"),qsTr("Site"),qsTr("Tickets"),qsTr("Prices")]
                                Label {
                                    required property string modelData
                                    width: parent.width
                                    leftPadding: 5
                                    height: Settings.density
                                    text: modelData
                                    font: Style.smallFont
                                }
                            }
                        }
                    }
                    Column {
                        width: parent.width - parent.width * Settings.sidebarWidth / 820
                        Line { value: "B    I    S    </>    +"; visible: Settings.toolbar; emphasis: sample.key === "toolbar" }
                        Line { value: qsTr("Ticket sales"); face: Style.type(16,640,112) }
                        Line { value: qsTr("96 seats"); color: Style.hot; ink: Style.hotInk }
                        Line { value: qsTr("Opening night"); color: Style.src }
                    }
                }
                Line { visible: Settings.statusBar; value: qsTr("214 words"); emphasis: sample.key === "statusBar"; color: emphasis ? Style.clear : Style.ground }
            }
        }
    }
    Label {
        width: parent.width
        wrapMode: Text.Wrap
        text: sample.spec.kind === "key" ? qsTr("Select a shortcut, then press the new keys.") : sample.spec.hint ?? sample.spec.label
        color: Style.ink2
    }
}
