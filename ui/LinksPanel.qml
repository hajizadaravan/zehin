// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts
import Zehin.App
import Zehin.Editor

// Links to the open note, and when present, open contradictions beside it.
Rectangle {
    id: panel
    signal opened()
    signal closed()
    property Editor editor: null
    property bool alone: false
    property string tab: "links"
    readonly property LinksModel links: Workspace.links
    readonly property var conflicts: Workspace.memory.active ? Workspace.memory.noteConflicts : []
    readonly property bool hasConflicts: conflicts.length > 0
    readonly property bool showingOutdated: hasConflicts && tab === "outdated"
    readonly property int gutter: showingOutdated && !alone ? 48 : 0
    property int bandTick: 0

    color: showingOutdated && !alone ? Style.ground : Style.page
    onHasConflictsChanged: if (!hasConflicts) tab = "links"
    onVisibleChanged: {
        if (visible) {
            arrival.play(Style.pageTravel, 0)
            Qt.callLater(() => { panel.bandTick++ })
        }
    }
    onWidthChanged: bandTick++
    onHeightChanged: bandTick++
    onShowingOutdatedChanged: Qt.callLater(() => { panel.bandTick++ })
    onConflictsChanged: Qt.callLater(() => { panel.bandTick++ })
    Arrival { id: arrival }

    Connections {
        target: panel.editor
        function onConflictAnchorsChanged() { panel.bandTick++ }
        function onContentYChanged() { panel.bandTick++ }
    }

    function begin() {
        if (showingOutdated) outdatedFlick.forceActiveFocus(Qt.TabFocusReason)
        else hits.begin()
    }
    function openOutdated() {
        if (hasConflicts) tab = "outdated"
    }
    function editorAnchorFor(id: string): var {
        if (!editor) return null
        const list = editor.conflictAnchors
        for (let i = 0; i < list.length; ++i)
            if (list[i].id === id) return list[i]
        return null
    }

    Rectangle {
        visible: !panel.showingOutdated || panel.alone
        width: Style.hairline
        height: parent.height
        color: Style.line
    }
    RowLayout {
        id: top
        x: panel.showingOutdated && !panel.alone ? panel.gutter + 4 : 16
        width: parent.width - x - 12
        height: Style.bar
        spacing: 4
        Label {
            visible: !panel.hasConflicts
            text: qsTr("Linked from")
            font: Style.actionFont
        }
        Label {
            Layout.fillWidth: true
            Layout.leftMargin: 4
            visible: !panel.hasConflicts && panel.links.count > 0
            text: String(panel.links.notes)
            color: Style.ink3
        }
        Item { Layout.fillWidth: true; visible: !panel.hasConflicts && panel.links.count === 0 }

        Pressable {
            id: linksTabBtn
            objectName: "linksTab"
            visible: panel.hasConflicts
            horizontalPadding: 9
            text: qsTr("Links")
            Accessible.role: Accessible.PageTab
            Accessible.selected: !panel.showingOutdated
            fill: !panel.showingOutdated
                ? (panel.showingOutdated && !panel.alone ? Style.ground3 : Style.page3)
                : hovered ? (panel.showingOutdated && !panel.alone ? Style.ground2 : Style.page2) : Style.clear
            foreground: !panel.showingOutdated || hovered ? Style.ink : Style.ink2
            onClicked: panel.tab = "links"
            contentItem: Row {
                spacing: 6
                Label {
                    anchors.verticalCenter: parent.verticalCenter
                    text: linksTabBtn.text
                    font: !panel.showingOutdated ? Style.buttonFont : Style.mediumFont
                    color: linksTabBtn.foreground
                }
                Label {
                    anchors.verticalCenter: parent.verticalCenter
                    visible: panel.links.count > 0
                    text: String(panel.links.notes)
                    font: Style.smallFont
                    color: Style.ink3
                }
            }
        }
        Pressable {
            id: outdatedTabBtn
            objectName: "outdatedTab"
            visible: panel.hasConflicts
            horizontalPadding: 9
            text: qsTr("Outdated")
            Accessible.role: Accessible.PageTab
            Accessible.selected: panel.showingOutdated
            Accessible.name: qsTr("Outdated (%1)").arg(panel.conflicts.length)
            fill: panel.showingOutdated
                ? (panel.alone ? Style.page3 : Style.ground3)
                : hovered ? Style.page2 : Style.clear
            foreground: panel.showingOutdated || hovered ? Style.ink : Style.ink2
            onClicked: panel.tab = "outdated"
            contentItem: Row {
                spacing: 6
                Label {
                    anchors.verticalCenter: parent.verticalCenter
                    text: outdatedTabBtn.text
                    font: panel.showingOutdated ? Style.buttonFont : Style.mediumFont
                    color: outdatedTabBtn.foreground
                }
                Rectangle {
                    anchors.verticalCenter: parent.verticalCenter
                    width: Math.max(18, badgeCount.implicitWidth + 10)
                    height: 17
                    radius: Style.smallRadius
                    color: Style.hot
                    Label {
                        id: badgeCount
                        anchors.centerIn: parent
                        text: String(panel.conflicts.length)
                        font: Style.type(11, 640, 100)
                        color: Style.hotInk
                    }
                }
            }
        }
        Item { Layout.fillWidth: true; visible: panel.hasConflicts }
        IconButton {
            objectName: "closeLinks"
            name: "x"
            size: Style.smallIcon
            onPage: !panel.showingOutdated || panel.alone
            text: qsTr("Close")
            onClicked: panel.closed()
        }
    }
    Rectangle {
        visible: !panel.showingOutdated || panel.alone
        y: Style.bar - Style.hairline
        width: parent.width
        height: Style.hairline
        color: Style.line
    }

    // Links tab body
    Item {
        visible: !panel.showingOutdated
        anchors.fill: parent
        anchors.topMargin: Style.bar
        opacity: arrival.opacity
        transform: arrival.shift
        Hits {
            id: hits
            objectName: "linkHits"
            anchors.fill: parent
            anchors.leftMargin: 9
            anchors.rightMargin: 8
            topMargin: 8
            bottomMargin: 16
            onPage: true
            model: panel.links
            Accessible.name: qsTr("Linked from")
            onOpened: panel.opened()
        }
        Column {
            visible: panel.links.count === 0
            x: 17
            y: 14
            width: parent.width - 34
            spacing: 6
            Label {
                width: parent.width
                wrapMode: Text.Wrap
                text: panel.links.reading ? qsTr("Reading the notes…") : qsTr("No other note links here yet.")
                color: Style.ink2
            }
            Label {
                width: parent.width
                visible: !panel.links.reading
                wrapMode: Text.Wrap
                text: qsTr("Write [[%1]] in another note, and its line appears here.").arg(Workspace.tabs.title)
                lineHeight: 1.25
                font: Style.smallFont
                color: Style.ink3
            }
        }
    }

    // Folded yellow bands connecting the note's sentences to cards in the Outdated tab.
    Repeater {
        model: panel.showingOutdated && !panel.alone ? panel.conflicts : []
        Fold {
            id: band
            required property var modelData
            required property int index
            objectName: "outdatedBand-" + index
            readonly property var anchor: {
                void panel.bandTick
                return panel.editorAnchorFor(modelData.id)
            }
            readonly property OutdatedCard targetCard: outdatedRepeater.itemAt(index) as OutdatedCard
            readonly property Item targetSentence: targetCard ? targetCard.sentenceItem : null
            readonly property var fromRange: {
                void panel.bandTick
                if (!anchor || !panel.editor) return { y0: 0, y1: 0 }
                const p0 = panel.editor.mapToItem(panel, 0, anchor.top)
                const p1 = panel.editor.mapToItem(panel, 0, anchor.bottom)
                return { y0: Math.max(Style.bar, p0.y), y1: Math.min(panel.height, p1.y) }
            }
            readonly property var toRange: {
                void panel.bandTick
                if (!targetSentence) return { y0: 0, y1: 0 }
                const p0 = targetSentence.mapToItem(panel, 0, 0)
                const h = Math.min(targetSentence.height, 26)
                return { y0: Math.max(Style.bar, p0.y), y1: Math.min(panel.height, p0.y + h) }
            }
            readonly property bool lit: Workspace.memory.activeConflictId === modelData.id
            x: 0
            y: 0
            width: panel.gutter
            height: panel.height
            from0: fromRange.y0
            from1: fromRange.y1
            to0: toRange.y0
            to1: toRange.y1
            colour: lit ? Style.hot2 : Style.hot
            back: lit ? Style.hot3 : Style.hot2
            visible: from1 - from0 > 2 && to1 - to0 > 2
        }
    }

    // Outdated tab body
    Flickable {
        id: outdatedFlick
        objectName: "outdatedList"
        ScrollWheel { view: outdatedFlick }
        visible: panel.showingOutdated
        x: panel.gutter
        y: Style.bar
        width: parent.width - x
        height: parent.height - y
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        contentWidth: width
        contentHeight: cardsColumn.implicitHeight + 32
        opacity: arrival.opacity
        transform: arrival.shift
        onContentYChanged: panel.bandTick++

        Column {
            id: cardsColumn
            x: panel.alone ? 16 : 0
            y: 12
            width: parent.width - x - 16
            spacing: 24

            Repeater {
                id: outdatedRepeater
                model: panel.conflicts
                OutdatedCard {}
            }
        }
    }

    component OutdatedCard: Item {
        id: card
        required property var modelData
        required property int index
        readonly property var other: modelData.otherSide
        readonly property var mine: modelData.thisSide
        readonly property Item sentenceItem: sentenceText
        readonly property bool hovered: cardHover.hovered || Workspace.memory.activeConflictId === modelData.id
        objectName: "outdatedCard-" + index
        width: cardsColumn.width
        implicitHeight: cardBody.implicitHeight
        height: implicitHeight

        HoverHandler {
            id: cardHover
            onHoveredChanged: {
                if (hovered) Workspace.memory.activeConflictId = card.modelData.id
                else if (Workspace.memory.activeConflictId === card.modelData.id)
                    Workspace.memory.activeConflictId = ""
            }
        }

        Column {
            id: cardBody
            width: parent.width
            spacing: 6

            RowLayout {
                width: parent.width
                spacing: 8
                Pressable {
                    id: noteLink
                    Layout.maximumWidth: parent.width - whenLabel.implicitWidth - 12
                    implicitHeight: 22
                    leftPadding: 0
                    rightPadding: 0
                    fill: Style.clear
                    text: card.other.title
                    Accessible.name: qsTr("Open %1").arg(card.other.title)
                    onClicked: {
                        if (Workspace.openAt(card.other.note, card.other.line, card.other.from, card.other.to, !Settings.sameTab))
                            panel.opened()
                    }
                    contentItem: Item {
                        implicitWidth: titleText.implicitWidth
                        implicitHeight: titleText.implicitHeight
                        Label {
                            id: titleText
                            anchors.verticalCenter: parent.verticalCenter
                            text: noteLink.text
                            font: Style.type(14, 620, 100)
                            color: Style.ink
                        }
                        Rectangle {
                            visible: noteLink.hovered
                            anchors.left: parent.left
                            anchors.right: parent.right
                            anchors.bottom: parent.bottom
                            height: Style.hairline
                            color: Style.ink
                        }
                    }
                }
                Label {
                    id: whenLabel
                    visible: !!text
                    text: card.other.when
                    font: Style.smallFont
                    color: Style.ink2
                }
                Item { Layout.fillWidth: true }
            }

            Label {
                width: parent.width
                visible: !!text
                text: card.other.heading
                font: Style.type(12, 600, 100)
                color: Style.ink3
            }

            Label {
                width: parent.width
                visible: !!text
                text: card.other.previous
                font: Style.smallFont
                color: Style.ink3
            }

            ConflictText {
                id: sentenceText
                width: parent.width
                plain: card.other.text
                from: card.other.from
                to: card.other.to
                parts: card.other.parts
                highlighted: card.hovered
                onHeightChanged: panel.bandTick++
            }

            Label {
                width: parent.width
                visible: !!text
                text: card.other.next
                font: Style.smallFont
                color: Style.ink3
            }

            Label {
                width: parent.width
                wrapMode: Text.Wrap
                font: Style.smallFont
                color: Style.ink2
                text: {
                    const c = card.modelData
                    if (!c.orderKnown)
                        return qsTr("Order is unknown. Choose which note to update.")
                    if (c.thisShort && c.otherShort)
                        return c.thisIsOlder
                            ? qsTr("Here %1, there %2. The other note is newer.").arg(c.thisShort, c.otherShort)
                            : qsTr("Here %1, there %2. This note is newer.").arg(c.thisShort, c.otherShort)
                    return c.thisIsOlder ? qsTr("The other note is newer.") : qsTr("This note is newer.")
                }
            }

            Flow {
                width: parent.width
                topPadding: 4
                spacing: 6

                Button {
                    objectName: "conflictUpdate-" + card.index
                    visible: card.modelData.orderKnown
                    variant: "primary"
                    enabled: !Workspace.memory.busy
                    text: card.modelData.updateValue
                        ? qsTr("Update to %1").arg(card.modelData.updateValue)
                        : card.modelData.thisIsOlder
                            ? qsTr("Update this note")
                            : qsTr("Update “%1”").arg(card.other.title)
                    onClicked: Workspace.memory.decide(
                        card.modelData.id, "update", card.modelData.older,
                        [card.mine.note, card.other.note])
                }
                Button {
                    objectName: "conflictUpdateHere-" + card.index
                    visible: !card.modelData.orderKnown
                    onGround: !panel.alone
                    enabled: !Workspace.memory.busy
                    text: card.modelData.otherShort
                        ? qsTr("Update here to %1").arg(card.modelData.otherShort)
                        : qsTr("Update this note")
                    onClicked: Workspace.memory.decide(
                        card.modelData.id, "update", card.modelData.thisSideKey,
                        [card.mine.note, card.other.note])
                }
                Button {
                    objectName: "conflictUpdateOther-" + card.index
                    visible: !card.modelData.orderKnown
                    onGround: !panel.alone
                    enabled: !Workspace.memory.busy
                    text: card.modelData.thisShort
                        ? qsTr("Update other to %1").arg(card.modelData.thisShort)
                        : qsTr("Update “%1”").arg(card.other.title)
                    onClicked: Workspace.memory.decide(
                        card.modelData.id, "update", card.modelData.otherSideKey,
                        [card.mine.note, card.other.note])
                }
                Button {
                    objectName: "conflictKeep-" + card.index
                    onGround: !panel.alone
                    enabled: !Workspace.memory.busy
                    text: qsTr("Keep both")
                    onClicked: Workspace.memory.decide(
                        card.modelData.id, "keep", "",
                        [card.mine.note, card.other.note])
                }
                Button {
                    objectName: "conflictReject-" + card.index
                    onGround: !panel.alone
                    enabled: !Workspace.memory.busy
                    text: qsTr("Not a contradiction")
                    onClicked: Workspace.memory.decide(
                        card.modelData.id, "reject", "",
                        [card.mine.note, card.other.note])
                }
            }
        }
    }
}
