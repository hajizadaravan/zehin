// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

pragma ComponentBehavior: Bound
import QtQuick
import Zehin.App

Column {
    id: sample
    required property var spec
    required property var today
    readonly property string dailyPath: today.path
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
    component Reported: Item {
        id: reported
        property string words
        property string number
        property bool emphasis
        width: parent.width
        height: 34
        Streak {
            x: 6; y: 6
            width: parent.width - 12
            size: 14
            pitch: 22
            plain: reported.words
            marks: Workspace.memory.reviewEnabled
                ? [plain.indexOf(reported.number), plain.indexOf(reported.number) + reported.number.length] : []
            colour: Workspace.memory.reviewEnabled ? Style.hot : Style.clear
            ink: Workspace.memory.reviewEnabled ? Style.hotInk : Style.ink
        }
    }
    Rectangle {
        id: card
        width: sample.width
        // The keyboard lies on the ground itself.
        readonly property bool bare: sample.section === "shortcuts"
        implicitHeight: content.implicitHeight + (bare ? 0 : 32)
        color: bare ? Style.clear : Style.page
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
            x: card.bare ? 0 : 18
            y: card.bare ? 0 : 16
            width: parent.width - 2 * x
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
                    readonly property bool emphasis: ["bodySize","fontFamily","mathFace","lineWidth","lineHeight","markers","paragraphGap"].includes(sample.key)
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
                Rectangle {
                    visible: sample.section === "editor"
                    width: parent.width
                    height: authorSample.implicitHeight + 10
                    readonly property bool emphasis: sample.key === "authorMarks"
                    color: Style.clear
                    Hatch {
                        visible: Settings.authorMarks
                        x: 4
                        y: 4
                        height: authorSample.implicitHeight + 2
                    }
                    Label {
                        id: authorSample
                        x: Settings.authorMarks ? 18 : 6
                        y: 5
                        width: parent.width - x - 6
                        font: Style.bodyFont
                        wrapMode: Text.Wrap
                        text: qsTr("The last row was removed, leaving 84 seats.")
                    }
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
                visible: sample.section === "daily"
                width: parent.width
                Line { value: qsTr("Today’s note"); face: Style.actionFont }
                Line { visible: !!sample.today.error; value: sample.today.error; ink: Style.bad; emphasis: true }
                Line {
                    visible: !!sample.dailyPath
                    value: sample.dailyPath.includes("/") ? sample.dailyPath.slice(0, sample.dailyPath.lastIndexOf("/")) : qsTr("Main folder")
                    emphasis: sample.key === "dailyFolder"
                }
                Line {
                    visible: !!sample.dailyPath
                    value: sample.dailyPath.slice(sample.dailyPath.lastIndexOf("/") + 1)
                    emphasis: sample.key !== "dailyFolder"
                    face: Style.headingFont
                }
            }
            Column {
                visible: sample.section === "files" && sample.key !== "agentReview"
                width: parent.width
                Line { value: Workspace.folderName || qsTr("Notes"); emphasis: sample.key === "folder"; face: Style.actionFont }
                Line { value: qsTr("    Rules.md"); visible: sample.key === "places"; emphasis: true }
                Line { value: qsTr("    Site") }
                Line { value: qsTr("        Ticket sales.md") }
                Line { value: (Settings.beside ? "        " : "    ") + qsTr("Untitled.md"); emphasis: sample.key === "beside" }
                Line { value: qsTr("    Programme"); emphasis: sample.key === "hidden"; ink: emphasis ? Style.ink3 : Style.ink }
                Line { value: qsTr("    Trash"); emphasis: sample.key === "askBeforeDeleting" }
            }
            // The sentence an agent reported turns yellow in both notes.
            Column {
                visible: sample.key === "agentReview"
                width: parent.width
                Line { value: qsTr("Ticket sales"); face: Style.actionFont }
                Reported { words: qsTr("The hall has %1 seats.").arg(96); number: "96" }
                Line { value: qsTr("14 January"); face: Style.actionFont }
                Reported { words: qsTr("The hall has %1 seats.").arg(84); number: "84"; emphasis: true }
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
                spacing: 12
                Loader {
                    width: parent.width
                    active: sample.section === "shortcuts"
                    sourceComponent: KeyboardPicture { shortcut: sample.spec.sequence ?? "" }
                }
                Line { value: sample.spec.label + "  ·  " + (sample.spec.sequence ?? ""); emphasis: true }
            }
            Column {
                visible: sample.section === "appearance"
                width: parent.width
                Rectangle {
                    width: parent.width; height: 28
                    readonly property bool emphasis: ["theme","palette","titleButtons","animation","animationSpeed"].includes(sample.key)
                    color: emphasis ? Style.clear : Style.ground2
                    readonly property var sides: Style.buttonSides(Settings.titleButtons === "system" ? Desktop.windowButtons : Settings.titleButtons)
                    component Signs: Row {
                        id: signs
                        property var names
                        height: parent.height
                        spacing: 9
                        Repeater {
                            model: signs.names
                            Icon { required property string modelData; anchors.verticalCenter: parent?.verticalCenter; name: modelData; size: 12 }
                        }
                    }
                    Signs { id: before; x: 8; names: parent.sides[0] }
                    Label {
                        x: before.width ? before.width + 18 : 7; height: parent.height
                        text: qsTr("Ticket sales")
                        font: Style.smallFont
                    }
                    Signs { anchors.right: parent.right; anchors.rightMargin: 8; names: parent.sides[1] }
                }
                Row {
                    width: parent.width
                    Rectangle {
                        readonly property bool emphasis: ["sidebarWidth","density","scrollSpeed","smoothScrolling"].includes(sample.key)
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
        text: sample.section === "daily" ? qsTr("Zehin uses this folder’s Obsidian settings until you change them here.")
            : sample.spec.kind === "key" ? qsTr("Select a shortcut, then press the new keys.") : sample.spec.hint ?? sample.spec.label
        color: Style.ink2
    }
}
