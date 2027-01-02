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
    readonly property bool wide: width >= 700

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
        contentHeight: body.implicitHeight + 80
        Accessible.role: Accessible.Pane
        Accessible.name: qsTr("Memory")

        Column {
            id: body
            readonly property real pad: page.wide ? 40 : 16
            readonly property real colWidth: Math.min(1040, Math.max(200, flick.width - pad * 2))
            x: Math.round((flick.width - colWidth) / 2)
            y: 24
            width: colWidth
            spacing: 8
            opacity: arrival.opacity
            transform: arrival.shift

            Label {
                width: parent.width
                wrapMode: Text.Wrap
                text: page.conflicts.length > 0 ? qsTr("Waiting for decision") : qsTr("Memory")
                font: Style.type(26, 640, 112)
            }
            Label {
                objectName: "memorySummary"
                width: parent.width
                wrapMode: Text.Wrap
                color: Style.ink2
                font: Style.type(14, 450, 100)
                lineHeight: 1.45
                text: page.conflicts.length > 0
                    ? qsTr("A newer note disagrees with an older one. Nothing changes until you choose.")
                    : qsTr("When two notes disagree, both sentences appear here for you to decide.")
            }

            Column {
                width: parent.width
                topPadding: page.conflicts.length > 0 ? 12 : 0
                spacing: 30

                Repeater {
                    model: page.conflicts
                    ConflictPair {
                        width: body.width
                        wide: page.wide
                        onOpenSide: (note, line, from, to) => {
                            if (Workspace.openAt(note, line, from, to, !Settings.sameTab))
                                page.opened()
                        }
                    }
                }

                Button {
                    objectName: "moreConflicts"
                    visible: Workspace.memory.conflictsHasMore
                    text: qsTr("Show more")
                    onClicked: Workspace.memory.loadMoreConflicts()
                }
            }

            // Past decisions below open contradictions.
            Column {
                id: decisionsSection
                visible: page.decisions.length > 0
                width: parent.width
                topPadding: page.conflicts.length > 0 ? 28 : 20
                spacing: 4

                Row {
                    spacing: 8
                    bottomPadding: 6
                    Label {
                        text: qsTr("Decisions made")
                        font: Style.type(14, 620, 100)
                    }
                    Label {
                        text: String(page.decisions.length)
                        font: Style.mediumFont
                        color: Style.ink3
                    }
                }

                Repeater {
                    model: page.decisions
                    DecisionRow {
                        width: body.width
                        wide: page.wide
                        onOpenNote: path => {
                            if (path && Workspace.tabs.open(path, !Settings.sameTab))
                                page.opened()
                        }
                    }
                }

                Item { width: 1; height: 6; visible: Workspace.memory.decisionsHasMore }
                Button {
                    objectName: "moreDecisions"
                    visible: Workspace.memory.decisionsHasMore
                    text: qsTr("Show more")
                    onClicked: Workspace.memory.loadMoreDecisions()
                }
            }
        }
    }

    component SideBlock: Column {
        id: side
        required property var sideData
        property bool isNewer: false
        property bool highlighted: false
        property bool leadRight: false
        readonly property Item sentenceItem: sentence
        signal openNote(string note, int line, int from, int to)
        spacing: 5

        RowLayout {
            width: parent.width
            spacing: 8
            Pressable {
                id: noteBtn
                Layout.maximumWidth: Math.max(80, parent.width - dateText.implicitWidth - newerText.implicitWidth - 20)
                implicitHeight: 22
                leftPadding: 0
                rightPadding: 0
                fill: Style.clear
                text: side.sideData.title ?? ""
                Accessible.name: qsTr("Open %1").arg(side.sideData.title ?? "")
                onClicked: side.openNote(side.sideData.note, side.sideData.line, side.sideData.from, side.sideData.to)
                contentItem: Item {
                    implicitWidth: btnLabel.implicitWidth
                    implicitHeight: btnLabel.implicitHeight
                    Label {
                        id: btnLabel
                        anchors.verticalCenter: parent.verticalCenter
                        text: noteBtn.text
                        font: Style.type(14, 620, 100)
                        color: Style.ink
                    }
                    Rectangle {
                        visible: noteBtn.hovered
                        anchors.left: parent.left
                        anchors.right: parent.right
                        anchors.bottom: parent.bottom
                        height: Style.hairline
                        color: Style.ink
                    }
                }
            }
            Label {
                id: dateText
                visible: !!text
                text: side.sideData.when ?? ""
                font: Style.smallFont
                color: Style.ink3
            }
            Label {
                id: newerText
                visible: side.isNewer
                text: qsTr("newer")
                font: Style.smallFont
                color: Style.ink2
            }
            Item { Layout.fillWidth: true }
        }
        Label {
            width: parent.width
            visible: !!text
            text: side.sideData.heading ?? ""
            font: Style.type(12, 600, 100)
            color: Style.ink3
        }
        Label {
            width: parent.width
            visible: !!text
            text: side.sideData.previous ?? ""
            font: Style.smallFont
            color: Style.ink3
        }
        Item {
            id: sentence
            width: parent.width
            implicitHeight: words.implicitHeight
            height: implicitHeight
            TextMetrics {
                id: prefixMetrics
                font: words.font
                text: (side.sideData.text ?? "").slice(0, side.sideData.from ?? 0)
            }
            // Continue the yellow band cleanly to the fold when the sentence ends early.
            Rectangle {
                visible: side.leadRight && words.implicitHeight > 0 && (side.sideData.to ?? 0) > (side.sideData.from ?? 0)
                x: Math.max(0, Math.min(parent.width, prefixMetrics.advanceWidth))
                y: 1
                width: Math.max(0, parent.width - x)
                height: Math.min(Math.max(0, parent.height - 2), 24)
                color: side.highlighted ? Style.hot2 : Style.hot
            }
            ConflictText {
                id: words
                width: parent.width
                plain: side.sideData.text ?? ""
                from: side.sideData.from ?? 0
                to: side.sideData.to ?? 0
                parts: side.sideData.parts ?? []
                highlighted: side.highlighted
                font: Style.type(15, 450, 100)
                lineSpacing: 1.55
            }
        }
        Label {
            width: parent.width
            visible: !!text
            text: side.sideData.next ?? ""
            font: Style.smallFont
            color: Style.ink3
        }
    }

    component ConflictPair: Column {
        id: pair
        required property var modelData
        required property int index
        property bool wide: true
        signal openSide(string note, int line, int from, int to)

        readonly property bool swapped: modelData.orderKnown && modelData.newer === "left"
        readonly property var firstSide: swapped ? modelData.right : modelData.left
        readonly property var secondSide: swapped ? modelData.left : modelData.right
        readonly property string firstKey: swapped ? "right" : "left"
        readonly property string secondKey: swapped ? "left" : "right"
        readonly property string firstShort: firstSide.shortValue ?? ""
        readonly property string secondShort: secondSide.shortValue ?? ""
        readonly property int gutterW: Math.min(84, Math.max(48, Math.round(width * 0.08)))
        readonly property bool hovered: pairHover.hovered

        objectName: "memoryPair-" + index
        spacing: 10

        HoverHandler { id: pairHover }

        Label {
            width: parent.width
            wrapMode: Text.Wrap
            text: pair.modelData.heading ?? ""
            font: Style.type(18, 640, 108)
        }

        // Wide: both sentences side by side with the folded yellow band between them.
        Item {
            id: splitRow
            visible: pair.wide
            width: parent.width
            implicitHeight: Math.max(leftBlock.implicitHeight, rightBlock.implicitHeight)
            height: implicitHeight

            SideBlock {
                id: leftBlock
                width: Math.round((parent.width - pair.gutterW) / 2)
                sideData: pair.firstSide
                isNewer: false
                highlighted: pair.hovered
                leadRight: true
                onOpenNote: (n, l, f, t) => pair.openSide(n, l, f, t)
            }
            Fold {
                id: pairBand
                objectName: "memoryBand-" + pair.index
                readonly property real f0: leftBlock.sentenceItem.y + 1
                readonly property real f1: f0 + Math.min(Math.max(0, leftBlock.sentenceItem.height - 2), 24)
                readonly property real t0: rightBlock.sentenceItem.y + 1
                readonly property real t1: t0 + Math.min(Math.max(0, rightBlock.sentenceItem.height - 2), 24)
                x: leftBlock.width
                y: 0
                width: pair.gutterW
                height: splitRow.height
                from0: f0
                from1: f1
                to0: t0
                to1: t1
                colour: pair.hovered ? Style.hot2 : Style.hot
                back: pair.hovered ? Style.hot3 : Style.hot2
                visible: pair.wide && f1 - f0 > 2 && t1 - t0 > 2
            }
            SideBlock {
                id: rightBlock
                x: leftBlock.width + pair.gutterW
                width: parent.width - x
                sideData: pair.secondSide
                isNewer: pair.modelData.orderKnown
                highlighted: pair.hovered
                onOpenNote: (n, l, f, t) => pair.openSide(n, l, f, t)
            }
        }

        // Narrow (640px): stack both sides cleanly with a quiet yellow edge.
        Column {
            visible: !pair.wide
            width: parent.width
            spacing: 14

            Row {
                width: parent.width
                spacing: 10
                Rectangle { width: 3; height: stackedFirst.implicitHeight; color: Style.hot }
                SideBlock {
                    id: stackedFirst
                    width: parent.width - 13
                    sideData: pair.firstSide
                    isNewer: false
                    highlighted: pair.hovered
                    onOpenNote: (n, l, f, t) => pair.openSide(n, l, f, t)
                }
            }
            Row {
                width: parent.width
                spacing: 10
                Rectangle { width: 3; height: stackedSecond.implicitHeight; color: Style.hot2 }
                SideBlock {
                    id: stackedSecond
                    width: parent.width - 13
                    sideData: pair.secondSide
                    isNewer: pair.modelData.orderKnown
                    highlighted: pair.hovered
                    onOpenNote: (n, l, f, t) => pair.openSide(n, l, f, t)
                }
            }
        }

        Flow {
            width: parent.width
            topPadding: 4
            spacing: 6

            Button {
                objectName: "memoryUpdate-" + pair.index
                visible: pair.modelData.orderKnown
                variant: "primary"
                enabled: !Workspace.memory.busy
                text: pair.modelData.updateValue
                    ? qsTr("Update to %1").arg(pair.modelData.updateValue)
                    : qsTr("Update “%1”").arg(pair.firstSide.title ?? "")
                onClicked: Workspace.memory.decide(
                    pair.modelData.id, "update", pair.modelData.older,
                    [pair.firstSide.note, pair.secondSide.note])
            }
            Button {
                objectName: "memoryUpdateFirst-" + pair.index
                visible: !pair.modelData.orderKnown
                enabled: !Workspace.memory.busy
                text: pair.secondShort
                    ? qsTr("Update “%1” to %2").arg(pair.firstSide.title ?? "", pair.secondShort)
                    : qsTr("Update “%1”").arg(pair.firstSide.title ?? "")
                onClicked: Workspace.memory.decide(
                    pair.modelData.id, "update", pair.firstKey,
                    [pair.firstSide.note, pair.secondSide.note])
            }
            Button {
                objectName: "memoryUpdateSecond-" + pair.index
                visible: !pair.modelData.orderKnown
                enabled: !Workspace.memory.busy
                text: pair.firstShort
                    ? qsTr("Update “%1” to %2").arg(pair.secondSide.title ?? "", pair.firstShort)
                    : qsTr("Update “%1”").arg(pair.secondSide.title ?? "")
                onClicked: Workspace.memory.decide(
                    pair.modelData.id, "update", pair.secondKey,
                    [pair.firstSide.note, pair.secondSide.note])
            }
            Button {
                objectName: "memoryKeep-" + pair.index
                enabled: !Workspace.memory.busy
                text: qsTr("Keep both")
                onClicked: Workspace.memory.decide(
                    pair.modelData.id, "keep", "",
                    [pair.firstSide.note, pair.secondSide.note])
            }
            Button {
                objectName: "memoryReject-" + pair.index
                enabled: !Workspace.memory.busy
                text: qsTr("Not a contradiction")
                onClicked: Workspace.memory.decide(
                    pair.modelData.id, "reject", "",
                    [pair.firstSide.note, pair.secondSide.note])
            }
        }
    }

    component DecisionRow: Rectangle {
        id: drow
        required property var modelData
        required property int index
        property bool wide: true
        signal openNote(string path)

        readonly property string outcome: {
            const a = modelData.action
            if (a === "update") return qsTr("Updated")
            if (a === "keep") return modelData.revoked ? qsTr("Kept both (reopened)") : qsTr("Kept both")
            if (a === "reject") return modelData.revoked ? qsTr("Dismissed (reopened)") : qsTr("Not a contradiction")
            if (a === "reopen") return qsTr("Reopened")
            return a
        }

        readonly property font struckFont: {
            const f = Style.bodyFont
            return Qt.font({ family: f.family, pixelSize: f.pixelSize, weight: f.weight, strikeout: true })
        }

        objectName: "decisionRow-" + index
        implicitHeight: wide ? Math.max(38, wideContent.implicitHeight + 12) : narrowContent.implicitHeight + 16
        height: implicitHeight
        color: rowHover.hovered ? Style.page2 : Style.clear
        radius: Style.radius

        HoverHandler { id: rowHover }

        RowLayout {
            id: wideContent
            visible: drow.wide
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.leftMargin: 10
            anchors.rightMargin: 10
            anchors.verticalCenter: parent.verticalCenter
            spacing: 12

            Label {
                Layout.preferredWidth: 108
                text: drow.modelData.when ?? ""
                font: Style.smallFont
                color: Style.ink3
            }
            RowLayout {
                Layout.fillWidth: true
                Layout.minimumWidth: 120
                spacing: 6
                Label {
                    visible: drow.modelData.available && !!drow.modelData.oldValue
                    Layout.maximumWidth: 220
                    text: drow.modelData.oldValue ?? ""
                    font: drow.modelData.action === "update" ? drow.struckFont : Style.bodyFont
                    color: drow.modelData.action === "update" ? Style.ink3 : Style.ink
                }
                Icon {
                    visible: drow.modelData.available && drow.modelData.action === "update" && !!drow.modelData.newValue
                    name: "fwd"
                    size: Style.chevron
                    color: Style.ink3
                }
                Label {
                    visible: drow.modelData.available && drow.modelData.action !== "update" && !!drow.modelData.oldValue && !!drow.modelData.newValue
                    text: "·"
                    font: Style.bodyFont
                    color: Style.ink3
                }
                Label {
                    visible: drow.modelData.available && !!drow.modelData.newValue
                    Layout.fillWidth: true
                    text: drow.modelData.newValue ?? ""
                    font: drow.modelData.action === "update" ? Style.type(13, 620, 100) : Style.bodyFont
                    color: Style.ink
                }
                Label {
                    visible: !drow.modelData.available
                    Layout.fillWidth: true
                    text: drow.modelData.remote ? qsTr("From another computer") : qsTr("Text no longer available")
                    font: Style.bodyFont
                    color: Style.ink3
                }
            }
            Pressable {
                id: decNote
                visible: !!drow.modelData.noteTitle
                Layout.maximumWidth: 180
                implicitHeight: 24
                horizontalPadding: 4
                fill: hovered ? Style.page3 : Style.clear
                text: drow.modelData.noteTitle ?? ""
                Accessible.name: qsTr("Open %1").arg(drow.modelData.noteTitle ?? "")
                onClicked: drow.openNote(drow.modelData.note)
                contentItem: Label {
                    text: decNote.text
                    font: Style.smallFont
                    color: decNote.hovered ? Style.ink : Style.ink3
                }
            }
            Label {
                text: drow.outcome
                font: Style.smallFont
                color: Style.ink3
            }
            Button {
                objectName: "reopenDecision-" + drow.index
                visible: drow.modelData.canReopen
                variant: "text"
                enabled: !Workspace.memory.busy
                text: qsTr("Reopen")
                onClicked: Workspace.memory.reopenDecision(drow.modelData.id)
            }
        }

        Column {
            id: narrowContent
            visible: !drow.wide
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.margins: 10
            anchors.verticalCenter: parent.verticalCenter
            spacing: 4

            RowLayout {
                width: parent.width
                spacing: 8
                Label {
                    text: drow.modelData.when ?? ""
                    font: Style.smallFont
                    color: Style.ink3
                }
                Label {
                    Layout.fillWidth: true
                    text: drow.outcome
                    font: Style.smallFont
                    color: Style.ink2
                }
                Button {
                    objectName: "reopenDecisionNarrow-" + drow.index
                    visible: drow.modelData.canReopen
                    variant: "text"
                    enabled: !Workspace.memory.busy
                    text: qsTr("Reopen")
                    onClicked: Workspace.memory.reopenDecision(drow.modelData.id)
                }
            }
            Label {
                width: parent.width
                wrapMode: Text.Wrap
                font: Style.bodyFont
                color: Style.ink
                text: !drow.modelData.available
                    ? (drow.modelData.remote ? qsTr("From another computer") : qsTr("Text no longer available"))
                    : drow.modelData.action === "update" && drow.modelData.oldValue && drow.modelData.newValue
                        ? qsTr("%1 → %2").arg(drow.modelData.oldValue, drow.modelData.newValue)
                        : (drow.modelData.oldValue || drow.modelData.newValue || drow.modelData.noteTitle || "")
            }
        }
    }
}
