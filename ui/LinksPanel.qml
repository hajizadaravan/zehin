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
    // Beside a note with contradictions the panel lies on the ground, and the folds cross the gap.
    readonly property bool onGround: hasConflicts && !alone
    readonly property int gutter: onGround ? width > 420 ? 64 : 44 : 16
    property int bandTick: 0
    property bool following: false

    color: onGround ? Style.ground : Style.page
    onHasConflictsChanged: if (!hasConflicts) tab = "links"
    onVisibleChanged: {
        if (visible) {
            arrival.play(Style.pageTravel, 0)
            reveal()
        }
    }
    onShowingOutdatedChanged: reveal()
    onWidthChanged: Qt.callLater(settle)
    onHeightChanged: Qt.callLater(settle)
    onConflictsChanged: Qt.callLater(settle)
    onAloneChanged: Qt.callLater(settle)
    Arrival { id: arrival }

    Connections {
        target: panel.editor
        function onConflictAnchorsChanged() { panel.settle() }
        function onContentYChanged() { panel.settle() }
        function onContentHeightChanged() { Qt.callLater(panel.settle) }
    }

    function begin() {
        if (showingOutdated) outdatedFlick.forceActiveFocus(Qt.TabFocusReason)
        else hits.begin()
    }
    function openOutdated() {
        if (hasConflicts) tab = "outdated"
    }
    function anchorOf(id: string): var {
        return editor ? editor.conflictAnchors.find(anchor => anchor.id === id) ?? null : null
    }
    // Each card stands beside its sentence and moves with the page. Cards that would
    // meet are pushed down in order.
    function settle() {
        if (!showingOutdated || !visible) return
        const shift = editor && !alone ? editor.mapToItem(outdatedFlick, 0, 0).y + editor.contentY : 0
        let end = 4
        for (let i = 0; i < cards.count; ++i) {
            const card = cards.itemAt(i) as OutdatedCard
            if (!card) continue
            const anchor = alone ? null : anchorOf(card.modelData.id)
            card.y = Math.round(Math.max(end, anchor ? anchor.top + shift - card.sentenceTop : end))
            end = card.y + card.height + 32
        }
        following = true
        outdatedFlick.contentHeight = Math.max(end, editor && !alone ? editor.contentHeight + outdatedFlick.height - editor.height : 0)
        if (editor && !alone)
            outdatedFlick.contentY = Math.min(editor.contentY, Math.max(0, outdatedFlick.contentHeight - outdatedFlick.height))
        following = false
        bandTick++
    }
    // Brings the first sentence into view if none is.
    function reveal() {
        if (!showingOutdated || !visible) return
        Qt.callLater(() => {
            if (editor && !alone) {
                const all = editor.conflictAnchors
                if (all.length && !all.some(anchor => anchor.seen))
                    editor.contentY += all[0].top - editor.height / 3
            }
            settle()
        })
    }

    Rectangle {
        visible: !panel.onGround
        width: Style.hairline
        height: parent.height
        color: Style.line
    }
    RowLayout {
        id: top
        // The names of the tabs begin where the text below them does.
        x: panel.hasConflicts ? panel.gutter - 9 : 16
        width: parent.width - x - 12
        height: Style.bar
        spacing: panel.hasConflicts ? 1 : 4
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
                ? (panel.onGround ? Style.ground3 : Style.page3)
                : hovered ? (panel.onGround ? Style.ground2 : Style.page2) : Style.clear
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
                ? (panel.onGround ? Style.ground3 : Style.page3)
                : hovered ? (panel.onGround ? Style.ground2 : Style.page2) : Style.clear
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
            onPage: !panel.onGround
            text: qsTr("Close")
            onClicked: panel.closed()
        }
    }
    Rectangle {
        visible: !panel.onGround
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
            anchors.leftMargin: panel.onGround ? panel.gutter - 8 : 9
            anchors.rightMargin: 8
            topMargin: 8
            bottomMargin: 16
            onPage: !panel.onGround
            model: panel.links
            Accessible.name: qsTr("Linked from")
            onOpened: panel.opened()
        }
        Column {
            visible: panel.links.count === 0
            x: panel.onGround ? panel.gutter : 17
            y: 14
            width: parent.width - x - 17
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

    Repeater {
        model: panel.showingOutdated && panel.onGround ? panel.conflicts : []
        Fold {
            id: band
            required property var modelData
            required property int index
            objectName: "outdatedBand-" + index
            readonly property OutdatedCard card: cards.itemAt(index) as OutdatedCard
            readonly property var anchor: {
                void panel.bandTick
                return panel.anchorOf(modelData.id)
            }
            readonly property real begin: {
                void panel.bandTick
                return panel.editor ? panel.editor.mapToItem(panel, 0, 0).y : 0
            }
            readonly property real middleTo: {
                void panel.bandTick
                return card ? outdatedFlick.y + card.y + card.sentenceTop - outdatedFlick.contentY : 0
            }
            readonly property bool lit: Workspace.memory.activeConflictId === modelData.id
            function inside(y: real): real { return Math.max(Style.bar, Math.min(panel.height, y)) }
            width: panel.gutter - 3
            height: panel.height
            opacity: arrival.opacity
            from0: anchor ? inside(begin + anchor.top) : 0
            from1: anchor ? inside(begin + anchor.bottom) : 0
            to0: inside(middleTo)
            to1: card ? inside(middleTo + card.sentenceHeight) : 0
            colour: lit ? Style.hot2 : Style.hot
            back: lit ? Style.hot3 : Style.hot2
            visible: from1 - from0 > 2 && to1 - to0 > 2
        }
    }

    Flickable {
        id: outdatedFlick
        objectName: "outdatedList"
        ScrollWheel { view: outdatedFlick }
        visible: panel.showingOutdated
        // The strip of colour stands out of the text on the left.
        x: panel.gutter - 3
        y: Style.bar
        width: parent.width - x
        height: parent.height - y
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        activeFocusOnTab: true
        contentWidth: width
        opacity: arrival.opacity
        onHeightChanged: Qt.callLater(panel.settle)
        onContentYChanged: {
            if (panel.following) return
            if (panel.editor && !panel.alone) panel.editor.contentY = contentY
            panel.bandTick++
        }
        Accessible.role: Accessible.Pane
        Accessible.name: qsTr("Outdated")

        Repeater {
            id: cards
            model: panel.conflicts
            onItemAdded: Qt.callLater(panel.settle)
            OutdatedCard {}
        }
    }

    component Beside: Label {
        width: parent.width
        visible: !!text
        height: 22
        color: Style.ink3
    }

    component OutdatedCard: Column {
        id: card
        required property var modelData
        required property int index
        readonly property var other: modelData.otherSide
        readonly property var mine: modelData.thisSide
        readonly property var both: [mine.note, other.note]
        readonly property real sentenceTop: sentence.y
        readonly property real sentenceHeight: Math.min(3, sentence.count) * sentence.pitch
        readonly property bool lit: Workspace.memory.activeConflictId === modelData.id
        objectName: "outdatedCard-" + index
        x: 3
        width: outdatedFlick.width - x - 20
        onHeightChanged: Qt.callLater(panel.settle)
        onSentenceTopChanged: Qt.callLater(panel.settle)

        HoverHandler {
            onHoveredChanged: {
                if (hovered) Workspace.memory.activeConflictId = card.modelData.id
                else if (card.lit) Workspace.memory.activeConflictId = ""
            }
        }

        Row {
            width: parent.width
            height: 25
            spacing: 9
            NoteLink {
                id: name
                width: Math.min(implicitWidth, parent.width - when.implicitWidth - parent.spacing)
                text: card.other.title
                onClicked: {
                    if (Workspace.openAt(card.other.note, card.other.line, card.other.from, card.other.to, !Settings.sameTab))
                        panel.opened()
                }
            }
            Label {
                id: when
                height: name.height
                text: card.other.when
                font: Style.smallFont
                color: Style.ink2
            }
        }
        Beside { text: card.other.above }
        Streak {
            id: sentence
            width: parent.width
            plain: card.other.sentence
            marks: card.other.marks
            size: 14
            pitch: 22
            colour: card.lit ? Style.hot2 : Style.hot
        }
        Beside { text: card.other.below }
        Label {
            width: parent.width
            topPadding: 6
            bottomPadding: 8
            wrapMode: Text.Wrap
            textFormat: Text.StyledText
            lineHeight: 1.25
            color: Style.ink2
            function strong(value: string): string {
                return `<font color="${Style.ink}">${value.replace(/&/g, "&amp;").replace(/</g, "&lt;")}</font>`
            }
            text: {
                const c = card.modelData
                if (!c.orderKnown)
                    return qsTr("Order is unknown. Choose which note to update.")
                if (c.thisShort && c.otherShort)
                    return (c.thisIsOlder ? qsTr("Here %1, there %2. The other note is newer.")
                                          : qsTr("Here %1, there %2. This note is newer.")).arg(strong(c.thisShort)).arg(strong(c.otherShort))
                return c.thisIsOlder ? qsTr("The other note is newer.") : qsTr("This note is newer.")
            }
        }
        Flow {
            width: parent.width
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
                onClicked: Workspace.memory.decide(card.modelData.id, "update", card.modelData.older, card.both)
            }
            Button {
                objectName: "conflictUpdateHere-" + card.index
                visible: !card.modelData.orderKnown
                onGround: panel.onGround
                enabled: !Workspace.memory.busy
                text: card.modelData.otherShort
                    ? qsTr("Update here to %1").arg(card.modelData.otherShort)
                    : qsTr("Update this note")
                onClicked: Workspace.memory.decide(card.modelData.id, "update", card.modelData.thisSideKey, card.both)
            }
            Button {
                objectName: "conflictUpdateOther-" + card.index
                visible: !card.modelData.orderKnown
                onGround: panel.onGround
                enabled: !Workspace.memory.busy
                text: card.modelData.thisShort
                    ? qsTr("Update other to %1").arg(card.modelData.thisShort)
                    : qsTr("Update “%1”").arg(card.other.title)
                onClicked: Workspace.memory.decide(card.modelData.id, "update", card.modelData.otherSideKey, card.both)
            }
            Button {
                objectName: "conflictKeep-" + card.index
                onGround: panel.onGround
                enabled: !Workspace.memory.busy
                text: qsTr("Keep both")
                onClicked: Workspace.memory.decide(card.modelData.id, "keep", "", card.both)
            }
            Button {
                objectName: "conflictReject-" + card.index
                onGround: panel.onGround
                enabled: !Workspace.memory.busy
                text: qsTr("Not a contradiction")
                onClicked: Workspace.memory.decide(card.modelData.id, "reject", "", card.both)
            }
        }
    }
}
