// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts
import Zehin.App

// Open contradictions waiting for a decision, and past decisions below them.
Item {
    id: page
    property real lag
    signal opened()

    readonly property var conflicts: Workspace.memory.conflicts
    readonly property var decisions: Workspace.memory.decisions
    readonly property bool wide: width >= 760
    // A page of them at a time. Each pair is a dozen pieces.
    property int shown: 20

    onVisibleChanged: {
        if (visible) {
            arrival.play(0, Style.pageTravel)
            Workspace.memory.refreshConflicts()
            Workspace.memory.refreshDecisions()
            flick.forceActiveFocus(Qt.TabFocusReason)
        }
    }
    Arrival { id: arrival }

    RowLayout {
        width: parent.width
        height: Style.top - 4
        Label {
            Layout.leftMargin: 16 + page.lag
            Layout.fillWidth: true
            text: qsTr("Memory")
            font: Style.actionFont
        }
    }
    Rectangle { x: page.lag; y: Style.top - 5; width: parent.width - x; height: Style.hairline; color: Style.line }

    Flickable {
        id: flick
        objectName: "memoryFlick"
        ScrollWheel { view: flick }
        x: page.lag
        y: Style.top - 4
        width: parent.width - x
        height: parent.height - y
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        activeFocusOnTab: true
        contentWidth: width
        contentHeight: body.y + body.implicitHeight + 60
        Accessible.role: Accessible.Pane
        Accessible.name: qsTr("Memory")

        Column {
            id: body
            readonly property real pad: page.wide ? 40 : 16
            width: Math.min(1040, flick.width - pad * 2)
            x: Math.round((flick.width - width) / 2)
            y: page.wide ? 24 : 16
            opacity: arrival.opacity
            transform: arrival.shift

            Label {
                width: parent.width
                wrapMode: Text.Wrap
                text: page.conflicts.length > 0 ? qsTr("Waiting for decision") : qsTr("Nothing waits for a decision")
                font: Style.type(26, 640, 112)
            }
            Label {
                objectName: "memorySummary"
                width: parent.width
                topPadding: 5
                wrapMode: Text.Wrap
                color: Style.ink2
                font: Style.type(14, 450, 100)
                lineHeight: 1.3
                text: page.conflicts.length > 0
                    ? qsTr("A newer note disagrees with an older one. Nothing changes until you choose.")
                    : qsTr("When two notes disagree, both sentences appear here for you to decide.")
            }

            Repeater {
                model: page.conflicts.slice(0, page.shown)
                ConflictPair { width: body.width }
            }
            Item {
                visible: more.visible
                width: 1
                height: 30
            }
            Button {
                id: more
                objectName: "moreConflicts"
                visible: page.conflicts.length > page.shown || Workspace.memory.conflictsHasMore
                text: qsTr("Show more")
                onClicked: {
                    page.shown += 20
                    if (page.shown > page.conflicts.length && Workspace.memory.conflictsHasMore)
                        Workspace.memory.loadMoreConflicts()
                }
            }

            Row {
                visible: page.decisions.length > 0
                topPadding: 34
                bottomPadding: 4
                spacing: 7
                Label {
                    text: qsTr("Decisions made")
                    font: Style.type(14, 620, 100)
                }
                Label {
                    text: page.decisions.length + (Workspace.memory.decisionsHasMore ? "+" : "")
                    font: Style.type(14, 500, 100)
                    color: Style.ink3
                }
            }
            Repeater {
                model: page.decisions
                DecisionRow {
                    x: -12
                    width: body.width + 24
                }
            }
            Item {
                visible: older.visible
                width: 1
                height: 8
            }
            Button {
                id: older
                objectName: "moreDecisions"
                visible: Workspace.memory.decisionsHasMore
                text: qsTr("Show more")
                onClicked: Workspace.memory.loadMoreDecisions()
            }
        }
    }

    component Beside: Label {
        width: parent.width
        visible: !!text
        height: 24
        font: Style.type(14, 450, 100)
        color: Style.ink3
    }

    component SideBlock: Column {
        id: side
        required property var sideData
        property bool newer: false
        property bool lead: false
        property bool lit: false
        readonly property real sentenceTop: sentence.y
        readonly property real sentenceHeight: Math.min(3, sentence.count) * sentence.pitch

        Row {
            width: parent.width
            height: 28
            spacing: 9
            NoteLink {
                id: name
                width: Math.min(implicitWidth, parent.width - when.implicitWidth - parent.spacing)
                text: side.sideData.title ?? ""
                onClicked: {
                    const at = side.sideData
                    if (Workspace.openAt(at.note, at.line, at.from, at.to, !Settings.sameTab))
                        page.opened()
                }
            }
            Label {
                id: when
                height: name.height
                color: Style.ink3
                text: {
                    const day = side.sideData.when ?? ""
                    return !side.newer ? day : day ? qsTr("%1, newer").arg(day) : qsTr("newer")
                }
            }
        }
        Beside { text: side.sideData.above ?? "" }
        Streak {
            id: sentence
            width: parent.width
            plain: side.sideData.sentence ?? ""
            marks: side.sideData.marks ?? []
            lead: side.lead
            colour: side.lit ? Style.hot2 : Style.hot
        }
        Beside { text: side.sideData.below ?? "" }
    }

    component ConflictPair: Column {
        id: pair
        required property var modelData
        required property int index

        readonly property bool swapped: modelData.orderKnown && modelData.newer === "left"
        readonly property var first: swapped ? modelData.right : modelData.left
        readonly property var second: swapped ? modelData.left : modelData.right
        readonly property string firstKey: swapped ? "right" : "left"
        readonly property string secondKey: swapped ? "left" : "right"
        readonly property var both: [first.note, second.note]
        readonly property bool lit: over.hovered
        readonly property int gap: 84
        objectName: "memoryPair-" + index
        topPadding: index ? 38 : 30

        function decide(action: string, target: string) {
            Workspace.memory.decide(modelData.id, action, target, both)
        }

        Label {
            width: parent.width
            bottomPadding: 9
            wrapMode: Text.Wrap
            text: pair.modelData.heading ?? ""
            font: Style.type(18, 640, 108)
        }

        // Side by side with the fold between them, or the older one above the secondSide.
        Item {
            width: parent.width
            height: page.wide ? Math.max(firstSide.height, secondSide.height) : secondSide.y + secondSide.height
            HoverHandler { id: over }
            SideBlock {
                id: firstSide
                width: page.wide ? Math.round((parent.width - pair.gap) / 2) : parent.width
                sideData: pair.first
                lead: page.wide
                lit: pair.lit
            }
            Fold {
                objectName: "memoryBand-" + pair.index
                visible: page.wide
                x: firstSide.width
                width: pair.gap - 3
                height: parent.height
                from0: firstSide.sentenceTop
                from1: from0 + 26
                to0: secondSide.sentenceTop
                to1: to0 + secondSide.sentenceHeight
                colour: pair.lit ? Style.hot2 : Style.hot
                back: pair.lit ? Style.hot3 : Style.hot2
            }
            SideBlock {
                id: secondSide
                x: page.wide ? firstSide.width + pair.gap : 0
                y: page.wide ? 0 : firstSide.height + 12
                width: parent.width - x
                sideData: pair.second
                newer: pair.modelData.orderKnown
                lit: pair.lit
            }
        }

        Flow {
            width: parent.width
            topPadding: 14
            spacing: 6

            Button {
                objectName: "memoryUpdate-" + pair.index
                visible: pair.modelData.orderKnown
                variant: "primary"
                enabled: !Workspace.memory.busy
                text: pair.modelData.updateValue
                    ? qsTr("Update to %1").arg(pair.modelData.updateValue)
                    : qsTr("Update “%1”").arg(pair.first.title ?? "")
                onClicked: pair.decide("update", pair.modelData.older)
            }
            Button {
                objectName: "memoryUpdateFirst-" + pair.index
                visible: !pair.modelData.orderKnown
                enabled: !Workspace.memory.busy
                text: pair.second.shortValue
                    ? qsTr("Update “%1” to %2").arg(pair.first.title ?? "").arg(pair.second.shortValue)
                    : qsTr("Update “%1”").arg(pair.first.title ?? "")
                onClicked: pair.decide("update", pair.firstKey)
            }
            Button {
                objectName: "memoryUpdateSecond-" + pair.index
                visible: !pair.modelData.orderKnown
                enabled: !Workspace.memory.busy
                text: pair.first.shortValue
                    ? qsTr("Update “%1” to %2").arg(pair.second.title ?? "").arg(pair.first.shortValue)
                    : qsTr("Update “%1”").arg(pair.second.title ?? "")
                onClicked: pair.decide("update", pair.secondKey)
            }
            Button {
                objectName: "memoryKeep-" + pair.index
                enabled: !Workspace.memory.busy
                text: qsTr("Keep both")
                onClicked: pair.decide("keep", "")
            }
            Button {
                objectName: "memoryReject-" + pair.index
                enabled: !Workspace.memory.busy
                text: qsTr("Not a contradiction")
                onClicked: pair.decide("reject", "")
            }
        }
    }

    component DecisionRow: Rectangle {
        id: row
        required property var modelData
        required property int index
        readonly property bool updated: modelData.action === "update"
        readonly property string outcome: updated ? qsTr("updated")
            : modelData.revoked || modelData.action === "reopen" ? qsTr("opened again")
            : modelData.action === "keep" ? qsTr("both kept") : qsTr("not a contradiction")
        readonly property string topic: modelData.available ? modelData.topic
            : modelData.remote ? qsTr("From another computer") : qsTr("The text is no longer available")
        readonly property font struck: Qt.font({family: Style.bodyFont.family, pixelSize: 13, strikeout: true,
                                                variableAxes: Style.bodyFont.variableAxes})
        // What is left for the three columns in the middle, in the proportions of the heading line.
        readonly property real room: width - 24 - 100 - 128 - 4 * 14
        objectName: "decisionRow-" + index
        height: page.wide ? 38 : 58
        color: inside.hovered ? Style.page2 : Style.clear
        HoverHandler { id: inside }

        Label {
            id: day
            x: 12
            width: 100
            height: 38
            text: row.modelData.when
            color: Style.ink3
        }
        Label {
            x: page.wide ? day.x + day.width + 14 : 12
            y: page.wide ? 0 : 28
            width: page.wide ? Math.round(row.room * 0.36) : parent.width - 24
            height: page.wide ? 38 : 22
            text: row.topic
            color: row.modelData.available ? Style.ink : Style.ink3
        }
        Row {
            visible: row.modelData.available
            x: page.wide ? day.x + day.width + 28 + Math.round(row.room * 0.36) : day.x + day.width + 14
            width: page.wide ? Math.round(row.room * 0.36) : parent.width - x - 12 - result.width
            height: 38
            spacing: 8
            clip: true
            Label {
                id: was
                height: parent.height
                width: Math.min(implicitWidth, row.updated ? parent.width / 2 - 16 : parent.width)
                text: row.updated || !is.text ? row.modelData.oldValue : qsTr("%1 and %2").arg(row.modelData.oldValue).arg(is.text)
                font: row.updated ? row.struck : Style.bodyFont
                color: row.updated ? Style.ink3 : Style.ink
            }
            Icon {
                visible: row.updated && !!was.text && !!is.text
                anchors.verticalCenter: parent.verticalCenter
                name: "fwd"
                size: Style.chevron
                color: Style.ink2
            }
            Label {
                id: is
                visible: row.updated
                height: parent.height
                width: Math.min(implicitWidth, parent.width / 2 - 16)
                text: row.modelData.newValue
                font: row.updated ? Style.type(13, 620, 100) : Style.bodyFont
            }
        }
        NoteLink {
            visible: page.wide && !!text
            x: result.x - 14 - Math.round(row.room * 0.28)
            width: Math.min(implicitWidth, Math.round(row.room * 0.28))
            height: 38
            font: Style.bodyFont
            foreground: Style.ink3
            text: row.modelData.noteTitle
            onClicked: if (Workspace.tabs.open(row.modelData.note, !Settings.sameTab)) page.opened()
        }
        Label {
            id: result
            x: parent.width - 12 - width
            width: page.wide ? 128 : implicitWidth
            height: 38
            visible: !again.opacity
            text: row.outcome
            color: Style.ink3
        }
        // The way back shows in the place of the outcome.
        Button {
            id: again
            objectName: "reopenDecision-" + row.index
            x: result.x - (page.wide ? horizontalPadding : 0)
            y: 5
            visible: row.modelData.canReopen
            opacity: inside.hovered || activeFocus ? 1 : 0
            variant: "text"
            foreground: Style.ink
            fill: hovered ? Style.page3 : Style.clear
            enabled: !Workspace.memory.busy
            text: qsTr("Open again")
            onClicked: Workspace.memory.reopenDecision(row.modelData.id)
        }
    }
}
