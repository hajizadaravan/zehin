// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

pragma ComponentBehavior: Bound
import QtQuick

// What one agent does with the notes, in the order of a session. The lines in
// its settings are there for whoever asks.
Column {
    id: card
    // Without one this is about any agent that Zehin does not know.
    property var agent
    property bool on
    property string sentence
    property bool onHighlight
    property bool open
    signal copy()

    readonly property bool was: agent?.on ?? false
    readonly property bool renewed: on && was && agent.adds.length > 0
    readonly property var parts: !agent ? [] : was && !renewed ? agent.takes : agent.adds
    readonly property string files: parts.map(part => part.file).join(", ")
    readonly property color quiet: onHighlight ? Style.ink : Style.ink2
    onAgentChanged: open = false
    spacing: 16

    component Words: Label {
        width: parent?.width ?? 0
        wrapMode: Text.Wrap
        lineHeight: 1.35
        color: card.quiet
    }
    component Moment: Item {
        id: moment
        required property string when
        required property string what
        property bool last
        width: parent?.width ?? 0
        height: told.height + (last ? 0 : 14)
        Rectangle { x: 3; y: 10; width: 1; height: moment.height; visible: !moment.last; color: card.onHighlight ? Style.link3 : Style.link2 }
        Rectangle { y: 7; width: 7; height: 7; radius: Style.hairline; color: Style.ink }
        Column {
            id: told
            x: 20
            width: moment.width - x
            spacing: 1
            Label { width: parent.width; height: 20; text: moment.when; font: Style.mediumFont }
            Words { text: moment.what }
        }
    }

    Words {
        visible: !!text
        text: card.agent?.fault ?? ""
        wrapMode: Text.WrapAtWordBoundaryOrAnywhere
        color: Style.bad
    }
    Column {
        visible: !!card.agent && !card.agent.fault
        width: parent.width
        Moment {
            when: card.agent?.late ? qsTr("With its first step") : qsTr("When a session begins")
            what: qsTr("It gets your rules, your decisions and what is still open.")
        }
        Moment {
            when: qsTr("While it works")
            what: qsTr("Zehin keeps which lines in your notes came from it.")
        }
        Moment {
            when: qsTr("Before it stops")
            what: qsTr("If it worked and wrote nothing down, it is asked once for a short note.")
            last: true
        }
    }
    Column {
        visible: !!step.text
        width: parent.width
        spacing: 1
        Label { width: parent.width; height: 20; text: card.agent?.untried ? qsTr("Not tried yet") : qsTr("One step is yours"); font: Style.mediumFont }
        Words {
            id: step
            text: !card.agent || card.agent.fault ? ""
                : card.agent.untried ? qsTr("This was made from the documentation of %1. Nobody has seen it work there yet.").arg(card.agent.title)
                : card.agent.name === "codex" ? qsTr("Open /hooks once in Codex and approve the commands of Zehin.")
                : card.agent.name === "grok" ? qsTr("Grok asks once in every folder whether you trust it. Zehin is called where you do.") : ""
        }
    }

    Words {
        visible: !card.agent
        text: qsTr("Any agent that can run commands can use these notes. Put this into its instructions:")
    }
    Rectangle {
        visible: !card.agent
        width: parent.width
        height: quoted.height + 24
        color: card.onHighlight ? Style.page : Style.page2
        Words { id: quoted; x: 12; y: 12; width: parent.width - 24; text: card.sentence; color: Style.ink }
    }
    Button {
        visible: !card.agent
        text: copied.running ? qsTr("Copied") : qsTr("Copy")
        iconName: copied.running ? "check" : "copy"
        onHighlight: card.onHighlight
        onClicked: {
            card.copy()
            copied.restart()
        }
        Timer { id: copied; interval: Style.toastTimeout }
    }
    Words {
        visible: !card.agent
        text: qsTr("It has to follow this by itself. Zehin does not notice when it begins or stops.")
    }

    Column {
        visible: !!card.agent && !card.agent.fault
        width: parent.width
        spacing: 10
        Rectangle { width: parent.width; height: 1; color: card.onHighlight ? Style.link2 : Style.line }
        Words {
            objectName: "agentFile"
            wrapMode: Text.WrapAtWordBoundaryOrAnywhere
            font: Style.smallFont
            text: (!card.on && !card.was ? qsTr("Off. Turning it on adds lines to %1.")
                : !card.on ? qsTr("Its lines are taken out of %1.")
                : !card.was ? qsTr("Lines are added to %1.")
                : card.renewed ? qsTr("Its lines in %1 are renewed.")
                : qsTr("Its lines are in %1.")).arg(card.files)
        }
        Button {
            objectName: "showLines"
            x: -Style.inset
            variant: "text"
            onHighlight: card.onHighlight
            text: card.open ? qsTr("Hide the lines") : qsTr("Show the lines")
            onClicked: card.open = !card.open
        }
        Repeater {
            model: card.open ? card.parts : []
            Column {
                id: part
                required property var modelData
                width: card.width
                spacing: 4
                Words { visible: card.parts.length > 1; text: part.modelData.file; font: Style.smallFont; wrapMode: Text.WrapAnywhere }
                Words {
                    objectName: "agentLines"
                    text: part.modelData.lines
                    wrapMode: Text.WrapAnywhere
                    font: Qt.font({family: Style.codeFamily, pixelSize: 11})
                    lineHeight: 1.45
                }
            }
        }
    }
}
