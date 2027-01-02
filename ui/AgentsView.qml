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
    readonly property bool wide: width >= 720
    readonly property int gutterWidth: wide ? 44 : 0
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
    property Item selectedRowItem: null
    property int bandTick: 0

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
            bandTick++
            return
        }
        if (selectedId) {
            for (let i = 0; i < n; ++i) {
                const it = model.at(i)
                if (it.changeId === selectedId) {
                    selectedIndex = i
                    bandTick++
                    return
                }
            }
        }
        selectedIndex = 0
        selectedId = String(model.at(0).changeId ?? "")
        bandTick++
    }

    function selectRow(idx: int) {
        if (idx < 0 || idx >= model.count)
            return
        selectedIndex = idx
        selectedId = String(model.at(idx).changeId ?? "")
        changesList.positionViewAtIndex(idx, ListView.Contain)
        detailFlick.contentY = 0
        bandTick++
    }

    function openSelectedNote() {
        if (!hasSelection || !selected.note)
            return
        const line = selected.firstLine > 0 ? selected.firstLine : 1
        if (Workspace.openAt(selected.note, line, 0, 0, !Settings.sameTab))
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
            Qt.callLater(() => { page.bandTick++ })
        }
    }
    onWidthChanged: bandTick++
    onHeightChanged: bandTick++
    onWideChanged: Qt.callLater(() => { page.bandTick++ })

    Connections {
        target: page.model
        function onModelReset() {
            page.syncSelection()
            Qt.callLater(() => { page.bandTick++ })
        }
        function onRowsInserted() {
            if (page.selectedIndex < 0 && page.model.count > 0)
                page.syncSelection()
            Qt.callLater(() => { page.bandTick++ })
        }
        function onChanged() {
            Qt.callLater(() => { page.bandTick++ })
        }
    }

    Arrival { id: arrival }

    RowLayout {
        width: parent.width
        height: Style.top - 4
        Label {
            Layout.leftMargin: 16 + page.lag
            Layout.fillWidth: true
            text: qsTr("Agents")
            font: Style.actionFont
        }
    }
    Rectangle { x: page.lag; y: Style.top - 5; width: parent.width - x; height: Style.hairline; color: Style.line }

    Item {
        id: contentArea
        x: page.lag
        y: Style.top - 4
        width: parent.width - x
        height: parent.height - y
        opacity: arrival.opacity
        transform: arrival.shift

        readonly property int listWidth: page.wide
            ? Math.min(720, Math.max(360, Math.round((width - page.gutterWidth) * 0.58)))
            : width
        readonly property int listHeight: page.wide
            ? height
            : Math.max(132, Math.round(height * 0.42))

        // Left (wide) or top (narrow) pane: header, filters, day-grouped change list.
        Rectangle {
            id: listPane
            x: 0
            y: 0
            width: contentArea.listWidth
            height: contentArea.listHeight
            color: Style.page

            Column {
                id: listHeader
                readonly property int pad: page.wide ? 32 : 16
                x: pad
                y: page.wide ? 22 : 8
                width: parent.width - pad * 2
                spacing: page.wide ? 8 : 4

                Label {
                    visible: page.wide
                    width: parent.width
                    text: qsTr("Agents")
                    font: Style.type(26, 640, 112)
                }
                Label {
                    visible: page.wide
                    width: parent.width
                    wrapMode: Text.Wrap
                    color: Style.ink2
                    font: Style.type(14, 450, 100)
                    lineHeight: 1.4
                    text: qsTr("What agents changed in your notes. Choose a change to inspect it or put it back.")
                }

                Flow {
                    id: filterBar
                    width: parent.width
                    topPadding: page.wide ? 4 : 0
                    spacing: 8

                    Dropdown {
                        id: agentFilterBox
                        objectName: "agentFilter"
                        model: page.agentLabels
                        currentIndex: page.agentIndex
                        Accessible.name: qsTr("Filter by agent")
                        onActivated: idx => {
                            if (idx >= 0 && idx < page.agentItems.length)
                                page.model.agentFilter = String(page.agentItems[idx].value ?? "")
                        }
                    }
                    Dropdown {
                        id: noteFilterBox
                        objectName: "noteFilter"
                        model: page.noteLabels
                        currentIndex: page.noteIndex
                        Accessible.name: qsTr("Filter by note")
                        onActivated: idx => {
                            if (idx >= 0 && idx < page.noteItems.length)
                                page.model.noteFilter = String(page.noteItems[idx].value ?? "")
                        }
                    }
                    Button {
                        objectName: "clearFilters"
                        visible: page.hasFilter
                        variant: "text"
                        text: qsTr("Clear")
                        onClicked: {
                            page.model.agentFilter = ""
                            page.model.noteFilter = ""
                        }
                    }
                }
            }

            ListView {
                id: changesList
                objectName: "changesList"
                ScrollWheel { view: changesList }
                x: 0
                y: listHeader.y + listHeader.implicitHeight + (page.wide ? 12 : 8)
                width: parent.width
                height: Math.max(0, parent.height - y)
                clip: true
                boundsBehavior: Flickable.StopAtBounds
                cacheBuffer: 320
                currentIndex: page.selectedIndex
                model: page.model
                activeFocusOnTab: true
                Accessible.role: Accessible.List
                Accessible.name: qsTr("Agent changes")

                onContentYChanged: {
                    page.bandTick++
                    page.maybeLoadMore()
                }
                onHeightChanged: page.bandTick++

                Keys.onUpPressed: {
                    if (page.selectedIndex > 0)
                        page.selectRow(page.selectedIndex - 1)
                }
                Keys.onDownPressed: {
                    if (page.selectedIndex + 1 < page.model.count) {
                        page.selectRow(page.selectedIndex + 1)
                        if (page.selectedIndex >= page.model.count - 10)
                            page.model.loadMore()
                    }
                }
                Keys.onReturnPressed: {
                    if (page.hasSelection)
                        detailFlick.forceActiveFocus(Qt.TabFocusReason)
                }

                section.property: "dayLabel"
                section.criteria: ViewSection.FullString
                section.delegate: Item {
                    required property string section
                    width: changesList.width
                    height: 34
                    Label {
                        x: page.wide ? 32 : 16
                        anchors.bottom: parent.bottom
                        anchors.bottomMargin: 4
                        text: parent.section
                        font: Style.type(13, 640, 100)
                        color: Style.ink
                    }
                }

                delegate: ChangeRow {}

                footer: Item {
                    width: changesList.width
                    height: page.model.hasMore || page.model.loading ? 52 : 16
                    Button {
                        objectName: "loadMoreChanges"
                        visible: page.model.hasMore
                        x: page.wide ? 32 : 16
                        anchors.verticalCenter: parent.verticalCenter
                        enabled: !page.model.loading
                        text: page.model.loading ? qsTr("Loading…") : qsTr("Load more")
                        onClicked: page.model.loadMore()
                    }
                    Label {
                        visible: !page.model.hasMore && page.model.loading
                        x: page.wide ? 32 : 16
                        anchors.verticalCenter: parent.verticalCenter
                        text: qsTr("Loading…")
                        font: Style.smallFont
                        color: Style.ink3
                    }
                }
            }

            // Empty state when no changes match or history is empty.
            Column {
                objectName: "agentsEmpty"
                visible: page.model.count === 0 && !page.model.loading
                x: page.wide ? 32 : 16
                y: changesList.y + 16
                width: parent.width - x * 2
                spacing: 8
                Label {
                    width: parent.width
                    wrapMode: Text.Wrap
                    font: Style.bodyFont
                    color: Style.ink2
                    text: page.hasFilter
                        ? qsTr("No changes match these filters.")
                        : qsTr("When an agent changes a note in this folder, each edit appears here.")
                }
                Button {
                    visible: page.hasFilter
                    variant: "text"
                    text: qsTr("Clear filters")
                    onClicked: {
                        page.model.agentFilter = ""
                        page.model.noteFilter = ""
                    }
                }
            }
        }

        // Narrow separator between list and detail panes.
        Rectangle {
            visible: !page.wide
            x: 0
            y: contentArea.listHeight
            width: parent.width
            height: Style.hairline
            color: Style.line
        }

        // Center gutter in wide mode: folded blue band from selected row to changed text.
        Rectangle {
            id: gutter
            visible: page.wide
            x: contentArea.listWidth
            y: 0
            width: page.gutterWidth
            height: parent.height
            color: Style.ground

            Fold {
                id: agentBand
                objectName: "agentBand"
                readonly property Item rowItem: page.selectedRowItem
                readonly property Item targetItem: {
                    void page.bandTick
                    if (hunksRepeater.count <= 0) return null
                    const first = hunksRepeater.itemAt(0) as HunkBlock
                    return first ? first.anchorItem : null
                }
                readonly property var fromRange: {
                    void page.bandTick
                    if (!rowItem) return { y0: 0, y1: 0 }
                    const top = rowItem.mapToItem(gutter, 0, 0).y
                    const bot = rowItem.mapToItem(gutter, 0, rowItem.height).y
                    const clipTop = changesList.mapToItem(gutter, 0, 0).y
                    const clipBot = changesList.mapToItem(gutter, 0, changesList.height).y
                    return { y0: Math.max(clipTop, top), y1: Math.min(clipBot, bot) }
                }
                readonly property var toRange: {
                    void page.bandTick
                    if (!targetItem) return { y0: 0, y1: 0 }
                    const top = targetItem.mapToItem(gutter, 0, 0).y
                    const h = Math.min(targetItem.height, 44)
                    const clipTop = detailFlick.mapToItem(gutter, 0, 0).y
                    const clipBot = detailFlick.mapToItem(gutter, 0, detailFlick.height).y
                    return { y0: Math.max(clipTop, top), y1: Math.min(clipBot, top + h) }
                }
                anchors.fill: parent
                from0: fromRange.y0
                from1: fromRange.y1
                to0: toRange.y0
                to1: toRange.y1
                colour: Style.src
                back: Style.src2
                visible: page.wide && page.hasSelection && from1 - from0 > 4 && to1 - to0 > 4
            }
        }

        // Right (wide) or bottom (narrow) pane: before/after diff and Put back / reason.
        Rectangle {
            id: detailPane
            objectName: "changeDetail"
            x: page.wide ? contentArea.listWidth + page.gutterWidth : 0
            y: page.wide ? 0 : contentArea.listHeight + Style.hairline
            width: page.wide ? parent.width - x : parent.width
            height: page.wide ? parent.height : parent.height - y
            color: Style.ground

            Label {
                id: detailHeading
                visible: page.wide
                x: 0
                y: 16
                text: qsTr("What changed")
                font: Style.type(12, 620, 100)
                color: Style.ink2
            }

            Flickable {
                id: detailFlick
                objectName: "changeDetailFlick"
                ScrollWheel { view: detailFlick }
                x: 0
                y: page.wide ? detailHeading.y + detailHeading.implicitHeight + 10 : 0
                width: parent.width
                height: Math.max(0, parent.height - y)
                clip: true
                boundsBehavior: Flickable.StopAtBounds
                activeFocusOnTab: true
                contentWidth: width
                contentHeight: detailBody.implicitHeight + (page.wide ? 32 : 16)
                Accessible.role: Accessible.Pane
                Accessible.name: qsTr("Change details")

                onContentYChanged: page.bandTick++
                onHeightChanged: page.bandTick++

                Column {
                    id: detailBody
                    x: page.wide ? 0 : 16
                    y: page.wide ? 8 : 8
                    width: Math.max(120, detailFlick.width - (page.wide ? 20 : 32))
                    spacing: page.wide ? 10 : 6
                    visible: page.hasSelection
                    onImplicitHeightChanged: page.bandTick++

                    Flow {
                        id: detailMetaFlow
                        width: parent.width
                        spacing: 8
                        onHeightChanged: page.bandTick++

                        Pressable {
                            id: detailNoteBtn
                            objectName: "detailNoteLink"
                            implicitHeight: 22
                            leftPadding: 0
                            rightPadding: 0
                            fill: Style.clear
                            text: page.hasSelection ? String(page.selected.title ?? "") : ""
                            Accessible.name: qsTr("Open %1").arg(text)
                            onClicked: page.openSelectedNote()
                            contentItem: Item {
                                implicitWidth: noteLinkLbl.implicitWidth
                                implicitHeight: noteLinkLbl.implicitHeight
                                Label {
                                    id: noteLinkLbl
                                    anchors.verticalCenter: parent.verticalCenter
                                    text: detailNoteBtn.text
                                    font: Style.type(15, 640, 100)
                                    color: Style.ink
                                }
                                Rectangle {
                                    visible: detailNoteBtn.hovered
                                    anchors.left: parent.left
                                    anchors.right: parent.right
                                    anchors.bottom: parent.bottom
                                    height: Style.hairline
                                    color: Style.ink
                                }
                            }
                        }
                        Label {
                            visible: !!text
                            text: page.hasSelection ? String(page.selected.when ?? "") : ""
                            font: Style.smallFont
                            color: Style.ink3
                            height: 22
                            verticalAlignment: Text.AlignVCenter
                        }
                    }

                    Label {
                        objectName: "detailAuthorMeta"
                        width: parent.width
                        wrapMode: Text.Wrap
                        font: Style.smallFont
                        color: Style.ink2
                        onHeightChanged: page.bandTick++
                        text: {
                            if (!page.hasSelection) return ""
                            const parts = []
                            const who = String(page.selected.displayAgent ?? "")
                            if (who) parts.push(who)
                            const mod = String(page.selected.modelName ?? "")
                            if (mod) parts.push(mod)
                            if (page.selected.remote) parts.push(qsTr("from another computer"))
                            if (page.selected.undoOf) parts.push(qsTr("put back an earlier change"))
                            return parts.join(" · ")
                        }
                    }

                    Column {
                        id: hunksCol
                        width: parent.width
                        spacing: page.wide ? 12 : 6
                        onYChanged: page.bandTick++
                        onHeightChanged: page.bandTick++

                        Repeater {
                            id: hunksRepeater
                            model: page.hasSelection ? (page.selected.hunks ?? []) : []
                            onCountChanged: Qt.callLater(() => { page.bandTick++ })
                            onItemAdded: Qt.callLater(() => { page.bandTick++ })
                            HunkBlock {
                                width: detailBody.width
                                Component.onCompleted: Qt.callLater(() => { page.bandTick++ })
                                onYChanged: page.bandTick++
                                onImplicitHeightChanged: page.bandTick++
                            }
                        }

                        Label {
                            visible: page.hasSelection && (!page.selected.hunks || page.selected.hunks.length === 0)
                            width: parent.width
                            wrapMode: Text.Wrap
                            text: qsTr("No text lines changed.")
                            font: Style.bodyFont
                            color: Style.ink3
                        }
                    }

                    // Actions when restorable, or plain-words reason when not restorable.
                    Column {
                        width: parent.width
                        topPadding: 6
                        spacing: 8

                        Label {
                            objectName: "cannotPutBackReason"
                            visible: page.hasSelection && !page.selected.restorable
                            width: parent.width
                            wrapMode: Text.Wrap
                            font: Style.bodyFont
                            lineHeight: 1.4
                            color: Style.ink2
                            text: page.hasSelection
                                ? (String(page.selected.reason ?? "")
                                   || qsTr("This change cannot be put back automatically. Edit the note by hand."))
                                : ""
                        }

                        Flow {
                            width: parent.width
                            spacing: 8

                            Button {
                                objectName: "putBackButton"
                                visible: page.hasSelection && !!page.selected.restorable
                                variant: "primary"
                                enabled: !Workspace.memory.busy
                                text: qsTr("Put back")
                                onClicked: Workspace.memory.restoreChange(
                                    String(page.selected.changeId ?? ""),
                                    String(page.selected.note ?? ""))
                            }
                            Button {
                                objectName: "openChangedNote"
                                visible: page.hasSelection && !!page.selected.note
                                onGround: true
                                text: qsTr("Open note")
                                onClicked: page.openSelectedNote()
                            }
                        }
                    }
                }
            }
        }
    }

    component ChangeRow: Pressable {
        id: row
        required property int index
        required property string changeId
        required property string title
        required property string folder
        required property string displayAgent
        required property string modelName
        required property string authorKind
        required property string clock
        required property bool restorable
        required property string undoOf

        readonly property bool selected: index === page.selectedIndex
        objectName: "changeRow-" + index
        width: changesList.width
        implicitHeight: Math.max(Style.row + 8, rowLayout.implicitHeight + 12)
        height: implicitHeight
        leftPadding: page.wide ? 32 : 16
        rightPadding: 16
        text: title
        Accessible.role: Accessible.ListItem
        Accessible.selected: selected
        Accessible.name: {
            const parts = [clock, title, displayAgent]
            if (modelName) parts.push(modelName)
            if (!restorable) parts.push(qsTr("cannot put back"))
            return parts.filter(Boolean).join(", ")
        }
        fill: selected ? Style.src : down ? Style.page3 : hovered ? Style.page2 : Style.clear
        background: Rectangle {
            color: row.fill
            x: page.wide ? 20 : 8
            width: page.wide ? row.width - 20 : row.width - 16
            height: row.height
            topLeftRadius: Style.radius
            bottomLeftRadius: Style.radius
            topRightRadius: page.wide ? 0 : Style.radius
            bottomRightRadius: page.wide ? 0 : Style.radius
        }
        onClicked: page.selectRow(index)
        Component.onCompleted: if (selected) { page.selectedRowItem = row; Qt.callLater(() => { page.bandTick++ }) }
        Component.onDestruction: if (page.selectedRowItem === row) { page.selectedRowItem = null; page.bandTick++ }
        onYChanged: if (selected) page.bandTick++
        onHeightChanged: if (selected) page.bandTick++
        onSelectedChanged: {
            if (selected) { page.selectedRowItem = row; Qt.callLater(() => { page.bandTick++ }) }
            else if (page.selectedRowItem === row) { page.selectedRowItem = null; page.bandTick++ }
        }

        contentItem: RowLayout {
            id: rowLayout
            spacing: 10

            Label {
                Layout.preferredWidth: 46
                Layout.alignment: Qt.AlignVCenter
                text: row.clock
                font: Style.smallFont
                color: row.selected ? Style.ink : Style.ink3
            }

            Rectangle {
                Layout.preferredWidth: 3
                Layout.preferredHeight: 16
                Layout.alignment: Qt.AlignVCenter
                radius: 1
                color: row.authorKind === "agent" ? Style.src3
                     : row.authorKind === "through" ? Style.link3
                     : Style.clear
            }

            Column {
                Layout.fillWidth: true
                Layout.minimumWidth: 80
                spacing: 1

                Label {
                    width: parent.width
                    text: row.title
                    font: Style.type(13, row.selected ? 640 : 580, 100)
                    color: Style.ink
                }
                Label {
                    width: parent.width
                    text: {
                        const bits = [row.displayAgent]
                        if (row.modelName) bits.push(row.modelName)
                        if (row.folder) bits.push(row.folder)
                        return bits.filter(Boolean).join(" · ")
                    }
                    font: Style.smallFont
                    color: row.selected ? Style.ink2 : Style.ink3
                }
            }

            Label {
                visible: !!row.undoOf || !row.restorable
                Layout.alignment: Qt.AlignVCenter
                text: row.undoOf ? qsTr("put back") : qsTr("cannot put back")
                font: Style.smallFont
                color: row.selected ? Style.ink2 : Style.ink3
            }
        }
    }

    component HunkBlock: Column {
        id: hunk
        required property var modelData
        readonly property string beforeText: String(modelData.before ?? "")
        readonly property string afterText: String(modelData.after ?? "")
        readonly property int lineNumber: Number(modelData.line ?? 0)
        readonly property Item anchorItem: afterText !== "" ? afterBox : beforeBox
        spacing: 5

        Label {
            visible: hunk.lineNumber > 0
            text: qsTr("Line %1").arg(hunk.lineNumber)
            font: Style.smallFont
            color: Style.ink3
        }

        Column {
            visible: hunk.beforeText !== ""
            width: parent.width
            spacing: 2
            onYChanged: page.bandTick++
            onHeightChanged: page.bandTick++

            Label {
                text: qsTr("Before")
                font: Style.type(11, 600, 100)
                color: Style.ink3
            }
            Rectangle {
                id: beforeBox
                width: parent.width
                implicitHeight: beforeLbl.implicitHeight + 12
                height: implicitHeight
                color: Style.page
                radius: Style.smallRadius
                onYChanged: page.bandTick++
                onHeightChanged: page.bandTick++

                Rectangle {
                    x: 0
                    y: 0
                    width: 3
                    height: parent.height
                    color: Style.bad
                }
                Label {
                    id: beforeLbl
                    x: 11
                    y: 6
                    width: parent.width - 19
                    wrapMode: Text.Wrap
                    elide: Text.ElideNone
                    text: hunk.beforeText
                    font: Style.bodyFont
                    lineHeight: 1.45
                    color: Style.ink2
                }
            }
        }

        Column {
            visible: hunk.afterText !== ""
            width: parent.width
            spacing: 2
            onYChanged: page.bandTick++
            onHeightChanged: page.bandTick++

            Label {
                text: qsTr("After")
                font: Style.type(11, 600, 100)
                color: Style.ink3
            }
            Rectangle {
                id: afterBox
                width: parent.width
                implicitHeight: afterLbl.implicitHeight + 12
                height: implicitHeight
                color: Style.src
                topLeftRadius: page.wide ? 0 : Style.smallRadius
                bottomLeftRadius: page.wide ? 0 : Style.smallRadius
                topRightRadius: Style.smallRadius
                bottomRightRadius: Style.smallRadius
                onYChanged: page.bandTick++
                onHeightChanged: page.bandTick++

                Rectangle {
                    visible: !page.wide
                    x: 0
                    y: 0
                    width: 3
                    height: parent.height
                    color: Style.src3
                }
                Label {
                    id: afterLbl
                    x: page.wide ? 8 : 11
                    y: 6
                    width: parent.width - x - 8
                    wrapMode: Text.Wrap
                    elide: Text.ElideNone
                    text: hunk.afterText
                    font: Style.bodyFont
                    lineHeight: 1.45
                    color: Style.ink
                }
            }
        }
    }
}
