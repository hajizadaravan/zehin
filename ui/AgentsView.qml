// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts
import Zehin.App

// What agents changed in this folder, newest first, grouped by day.
Item {
    id: page
    property real lag
    signal opened()

    readonly property ChangesModel model: Workspace.memory.changes
    readonly property bool wide: width >= 760
    readonly property int panelWidth: wide ? Math.max(340, Math.min(476, Math.round(width * 0.395))) : width
    readonly property int gutter: panelWidth > 420 ? 64 : 44
    readonly property int pad: wide ? 32 : 16
    // In a narrow window the change takes the place of the list.
    property bool reading: false
    readonly property bool hasFilter: model.agentFilter !== "" || model.noteFilter !== ""
    readonly property var agentItems: model.agentChoices
    readonly property var noteItems: model.noteChoices
    readonly property list<string> agentLabels: {
        const out = []
        for (let i = 0; i < agentItems.length; ++i)
            out.push(String(agentItems[i].label ?? ""))
        return out
    }
    readonly property list<string> noteLabels: {
        const out = []
        for (let i = 0; i < noteItems.length; ++i)
            out.push(String(noteItems[i].label ?? ""))
        return out
    }
    readonly property int agentIndex: choiceIndex(agentItems, model.agentFilter)
    readonly property int noteIndex: choiceIndex(noteItems, model.noteFilter)

    property int selectedIndex: -1
    property string selectedId: ""

    readonly property var selected: {
        void model.revision
        if (selectedIndex < 0 || selectedIndex >= model.count)
            return null
        return model.at(selectedIndex)
    }
    readonly property bool hasSelection: selected !== null && !!selected.changeId

    function choiceIndex(items: var, value: string): int {
        for (let i = 0; i < items.length; ++i)
            if (items[i].value === value) return i
        return 0
    }

    function syncSelection() {
        const n = model.count
        if (n <= 0) {
            selectedIndex = -1
            selectedId = ""
            return
        }
        if (selectedId) {
            for (let i = 0; i < n; ++i) {
                const it = model.at(i)
                if (it.changeId === selectedId) {
                    selectedIndex = i
                    return
                }
            }
        }
        selectedIndex = 0
        selectedId = String(model.at(0).changeId ?? "")
    }

    function selectRow(idx: int) {
        point(idx)
        reading = true
    }
    function point(idx: int) {
        if (idx < 0 || idx >= model.count)
            return
        selectedIndex = idx
        selectedId = String(model.at(idx).changeId ?? "")
        changesList.positionViewAtIndex(idx, ListView.Contain)
        detailFlick.contentY = 0
    }

    function openSelectedNote() {
        if (!hasSelection || !selected.note)
            return
        if (Workspace.openAt(selected.note, selected.firstLine, 0, 0, !Settings.sameTab))
            page.opened()
    }

    function maybeLoadMore() {
        if (!model.hasMore || model.loading)
            return
        if (changesList.contentHeight <= changesList.height
            || changesList.contentY + changesList.height >= changesList.contentHeight - 240)
            model.loadMore()
    }

    onVisibleChanged: {
        if (visible) {
            arrival.play(0, Style.pageTravel)
            model.reload()
            changesList.forceActiveFocus(Qt.TabFocusReason)
        }
    }

    Connections {
        target: page.model
        function onModelReset() {
            page.syncSelection()
        }
        function onRowsInserted() {
            if (page.selectedIndex < 0 && page.model.count > 0)
                page.syncSelection()
        }
    }

    Arrival { id: arrival }

    // The list on its sheet, with the filters above it.
    Item {
        id: sheet
        visible: page.wide || !page.reading
        x: page.lag
        width: (page.wide ? page.width - page.panelWidth : page.width) - x
        height: page.height

        Row {
            x: 10
            height: Style.top - 4
            spacing: 4
            Dropdown {
                objectName: "agentFilter"
                anchors.verticalCenter: parent.verticalCenter
                height: Style.control
                model: page.agentLabels
                currentIndex: page.agentIndex
                Accessible.name: qsTr("Filter by agent")
                onActivated: index => page.model.agentFilter = String(page.agentItems[index]?.value ?? "")
            }
            Dropdown {
                objectName: "noteFilter"
                anchors.verticalCenter: parent.verticalCenter
                height: Style.control
                model: page.noteLabels
                currentIndex: page.noteIndex
                Accessible.name: qsTr("Filter by note")
                onActivated: index => page.model.noteFilter = String(page.noteItems[index]?.value ?? "")
            }
            Button {
                objectName: "clearFilters"
                anchors.verticalCenter: parent.verticalCenter
                visible: page.hasFilter
                variant: "text"
                text: qsTr("Clear")
                onClicked: {
                    page.model.agentFilter = ""
                    page.model.noteFilter = ""
                }
            }
        }
        Rectangle { y: Style.top - 5; width: parent.width; height: Style.hairline; color: Style.line }

        ListView {
            id: changesList
            objectName: "changesList"
            ScrollWheel { view: changesList }
            y: Style.top - 4
            width: parent.width
            height: parent.height - y
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            cacheBuffer: 320
            highlightMoveDuration: 0
            currentIndex: page.selectedIndex
            model: page.model
            activeFocusOnTab: true
            opacity: arrival.opacity
            transform: arrival.shift
            Accessible.role: Accessible.List
            Accessible.name: qsTr("Agent changes")

            onContentYChanged: page.maybeLoadMore()

            Keys.onUpPressed: page.step(-1)
            Keys.onDownPressed: page.step(1)
            Keys.onReturnPressed: page.enter()
            Keys.onEnterPressed: page.enter()

            header: Column {
                width: changesList.width
                topPadding: page.wide ? 24 : 16
                Label {
                    x: page.pad
                    width: parent.width - x * 2
                    text: qsTr("Agents")
                    font: Style.type(26, 640, 112)
                }
                Label {
                    x: page.pad
                    width: parent.width - x * 2
                    topPadding: 5
                    wrapMode: Text.Wrap
                    color: Style.ink2
                    font: Style.type(14, 450, 100)
                    lineHeight: 1.3
                    text: page.model.count || page.model.loading || page.hasFilter
                        ? qsTr("What agents changed in your notes. Choose a change to read it or put it back.")
                        : qsTr("When an agent changes a note in this folder, each edit appears here.")
                }
                Column {
                    objectName: "agentsEmpty"
                    visible: page.hasFilter && !page.model.count && !page.model.loading
                    x: page.pad
                    topPadding: 26
                    Label { text: qsTr("No changes match these filters.") }
                }
            }

            section.property: "dayLabel"
            section.criteria: ViewSection.FullString
            section.delegate: Label {
                required property string section
                x: page.pad
                width: changesList.width - x * 2
                height: 48
                bottomPadding: 6
                verticalAlignment: Text.AlignBottom
                text: section
                font: Style.type(14, 620, 100)
            }

            delegate: ChangeRow {}

            footer: Item {
                width: changesList.width
                height: page.model.hasMore || page.model.loading ? 60 : 40
                Button {
                    objectName: "loadMoreChanges"
                    visible: page.model.hasMore
                    x: page.pad
                    anchors.verticalCenter: parent.verticalCenter
                    enabled: !page.model.loading
                    text: page.model.loading ? qsTr("Loading…") : qsTr("Show more")
                    onClicked: page.model.loadMore()
                }
                Label {
                    visible: !page.model.hasMore && page.model.loading
                    x: page.pad
                    anchors.verticalCenter: parent.verticalCenter
                    text: qsTr("Loading…")
                    color: Style.ink3
                }
            }
        }
    }

    Rectangle {
        id: ground
        visible: page.wide || page.reading
        x: page.wide ? page.width - page.panelWidth : page.lag
        width: page.width - x
        height: page.height
        color: Style.ground

        Label {
            visible: page.wide
            x: page.gutter
            height: Style.top - 4
            text: qsTr("What changed")
            font: Style.actionFont
        }
        Button {
            objectName: "backToChanges"
            visible: !page.wide
            x: page.pad - horizontalPadding
            y: 6
            variant: "text"
            iconName: "back"
            text: qsTr("All changes")
            onClicked: page.leave()
        }

        Fold {
            id: band
            objectName: "agentBand"
            readonly property Item row: changesList.currentItem
            readonly property real from: row ? changesList.y + row.y - changesList.contentY : 0
            readonly property real to: detailFlick.y + detail.y + detail.target - detailFlick.contentY
            function inside(y: real): real { return Math.max(Style.top - 4, Math.min(page.height, y)) }
            visible: page.wide && page.hasSelection && !!row && from1 - from0 > 2 && to1 - to0 > 2
            opacity: arrival.opacity
            width: page.gutter - 3
            height: parent.height
            from0: inside(from)
            from1: inside(from + (row ? row.height : 0))
            to0: inside(to)
            to1: inside(to + detail.targetHeight)
            colour: Style.src
            back: Style.src2
            hatched: page.hasSelection && page.selected.authorKind === "agent"
        }

        Flickable {
            id: detailFlick
            objectName: "changeDetailFlick"
            ScrollWheel { view: detailFlick }
            x: page.wide ? page.gutter - 3 : page.pad - 3
            y: Style.top - 4
            width: parent.width - x
            height: parent.height - y
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            activeFocusOnTab: true
            contentWidth: width
            contentHeight: Math.max(height, detail.y + detail.height + 24)
            opacity: arrival.opacity
            Accessible.role: Accessible.Pane
            Accessible.name: qsTr("Change details")
            Keys.onEscapePressed: page.leave()

            Column {
                id: detail
                objectName: "changeDetail"
                // Where the first changed words are, so that they stand beside the chosen row.
                property int made: 0
                readonly property HunkBlock first: made ? hunks.itemAt(0) as HunkBlock : null
                readonly property real target: first ? hunksCol.y + first.y + first.words.y : 0
                readonly property real targetHeight: first ? Math.min(3, first.words.count) * first.words.pitch : 0
                readonly property real wanted: band.from - detailFlick.y + ((band.row?.height ?? 0) - targetHeight) / 2 - target
                visible: page.hasSelection
                x: 3
                y: page.wide ? Math.round(Math.max(8, Math.min(wanted, detailFlick.height - height - 24))) : 12
                width: detailFlick.width - x - (page.wide ? 20 : 16)

                Row {
                    width: parent.width
                    height: 25
                    spacing: 9
                    NoteLink {
                        id: noteName
                        objectName: "detailNoteLink"
                        width: Math.min(implicitWidth, parent.width - when.width - who.width - parent.spacing * 2)
                        text: page.hasSelection ? page.selected.title : ""
                        onClicked: page.openSelectedNote()
                    }
                    Label {
                        id: when
                        height: noteName.height
                        text: page.hasSelection ? page.selected.when : ""
                        font: Style.smallFont
                        color: Style.ink2
                    }
                    Author {
                        id: who
                        height: noteName.height
                        kind: page.hasSelection ? page.selected.authorKind : ""
                        agent: page.hasSelection ? page.selected.agent : ""
                        name: page.hasSelection ? page.selected.displayAgent : ""
                    }
                }
                Label {
                    objectName: "detailAuthorMeta"
                    width: parent.width
                    height: 22
                    visible: !!text
                    color: Style.ink3
                    text: !page.hasSelection ? "" : [
                        page.selected.modelName,
                        page.selected.remote ? qsTr("from another computer") : "",
                        page.selected.undoOf ? qsTr("put back an earlier change") : ""
                    ].filter(part => part).join(" · ")
                }

                Column {
                    id: hunksCol
                    width: parent.width
                    topPadding: 4
                    spacing: 14
                    Repeater {
                        id: hunks
                        model: page.hasSelection ? page.selected.hunks : []
                        onItemAdded: detail.made++
                        HunkBlock { width: detail.width }
                    }
                    Label {
                        visible: page.hasSelection && !hunks.count
                        text: qsTr("No text lines changed.")
                        color: Style.ink3
                    }
                }

                Label {
                    objectName: "cannotPutBackReason"
                    visible: page.hasSelection && !page.selected.restorable
                    width: parent.width
                    topPadding: 12
                    wrapMode: Text.Wrap
                    lineHeight: 1.25
                    color: Style.ink2
                    text: !page.hasSelection ? "" : page.selected.reason
                        || qsTr("This change cannot be put back automatically. Edit the note by hand.")
                }
                Flow {
                    width: parent.width
                    topPadding: 14
                    spacing: 6
                    Button {
                        objectName: "putBackButton"
                        visible: page.hasSelection && page.selected.restorable
                        variant: "primary"
                        enabled: !Workspace.memory.busy
                        text: qsTr("Put back")
                        onClicked: Workspace.memory.restoreChange(page.selected.changeId, page.selected.note)
                    }
                    Button {
                        objectName: "openChangedNote"
                        onGround: true
                        text: qsTr("Open note")
                        onClicked: page.openSelectedNote()
                    }
                }
            }
        }
    }

    function step(by: int) {
        point(selectedIndex + by)
        if (selectedIndex >= model.count - 10) model.loadMore()
    }
    function enter() {
        if (!hasSelection) return
        reading = true
        detailFlick.forceActiveFocus(Qt.TabFocusReason)
    }
    function leave() {
        reading = false
        changesList.forceActiveFocus(Qt.TabFocusReason)
    }

    component Author: Row {
        id: author
        property string agent
        property string kind
        property string name
        spacing: 6
        AgentLogo {
            visible: author.kind === "agent" || author.kind === "through"
            anchors.verticalCenter: parent.verticalCenter
            agent: author.agent
        }
        Label {
            height: parent.height
            text: author.name
            font: Style.smallFont
            color: Style.ink2
        }
    }

    component ChangeRow: Pressable {
        id: row
        required property int index
        required property string changeId
        required property string title
        required property string snippet
        required property bool removed
        required property string agent
        required property string displayAgent
        required property string modelName
        required property string authorKind
        required property string clock
        required property bool restorable
        required property string undoOf

        readonly property bool selected: index === page.selectedIndex
        readonly property color quiet: selected ? Style.ink : Style.ink3
        objectName: "changeRow-" + index
        width: changesList.width
        height: page.wide ? 38 : 54
        leftInset: page.pad - 12
        // The sheet ends here, and the fold takes the strip on.
        rightInset: page.wide ? 0 : 4
        text: title
        focusPolicy: Qt.NoFocus
        Accessible.role: Accessible.ListItem
        Accessible.selected: selected
        Accessible.name: [clock, title, snippet, displayAgent, modelName, restorable ? "" : qsTr("cannot put back")]
            .filter(part => part).join(", ")
        fill: selected && page.wide ? Style.src : down ? Style.page3 : hovered ? Style.page2 : Style.clear
        background: Rectangle { color: row.fill }
        onClicked: page.selectRow(index)

        contentItem: Item {
            Label {
                id: time
                x: page.pad
                width: page.clockWidth
                height: page.wide ? parent.height : 30
                text: row.clock
                color: row.quiet
            }
            Label {
                id: note
                x: time.x + time.width + 14
                width: page.wide ? Math.round((parent.width - x) * 0.25) : parent.width - x - author.width - 30
                height: time.height
                text: row.title
                font: Style.type(13, 600, 100)
            }
            Label {
                x: page.wide ? note.x + note.width + 14 : note.x
                y: page.wide ? 0 : 25
                width: (page.wide ? author.x - 20 : parent.width - 16) - x
                height: page.wide ? parent.height : 22
                text: row.snippet
                font: row.removed ? page.struckFont : Style.bodyFont
                color: row.removed ? row.quiet : row.selected || !page.wide ? Style.ink : Style.ink2
            }
            Author {
                id: author
                x: parent.width - width - 16
                height: time.height
                kind: row.authorKind
                agent: row.agent
                name: row.undoOf ? qsTr("%1, put back").arg(row.displayAgent) : row.displayAgent
            }
        }
    }
    // Two digits of the hour, and what a twelve hour clock adds.
    readonly property int clockWidth: Math.max(44, Math.ceil(widest.width) + 2)
    TextMetrics {
        id: widest
        font: Style.bodyFont
        text: new Date(2000, 0, 1, 22, 58).toLocaleTimeString(Qt.locale(), Locale.ShortFormat)
    }
    readonly property font struckFont: Qt.font({family: Style.bodyFont.family, pixelSize: 13, strikeout: true,
                                                variableAxes: Style.bodyFont.variableAxes})

    component HunkBlock: Column {
        id: hunk
        required property var modelData
        readonly property string was: modelData.before
        readonly property string now: modelData.after
        readonly property Streak words: streak

        Label {
            visible: hunks.count > 1
            height: 20
            text: qsTr("Line %1").arg(hunk.modelData.line + 1)
            font: Style.smallFont
            color: Style.ink3
        }
        Label {
            visible: !!hunk.was && !!hunk.now
            width: parent.width
            bottomPadding: 3
            wrapMode: Text.Wrap
            elide: Text.ElideNone
            text: hunk.was
            font: page.struckFont
            lineHeightMode: Text.FixedHeight
            lineHeight: 21
            color: Style.ink3
        }
        // What was written, or struck through what was taken out.
        Streak {
            id: streak
            width: parent.width
            plain: hunk.now || hunk.was
            struck: !hunk.now
            size: 14
            pitch: 22
            colour: Style.src
            ink: Style.ink
        }
    }
}
