// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts
import Zehin.App

Item {
    id: page
    property string section: "general"
    property string currentKey
    readonly property string previewKey: previewRow?.key ?? ""
    readonly property var previewRow: rows.find(row => row.key === currentKey) ?? rows[0]
    readonly property bool recording: capture.visible
    readonly property bool wide: width >= 760
    readonly property int panel: wide ? Math.min(462,Math.round(width * 0.385)) : 0
    property real lag
    // The place for the list of pages. It lies outside this page, and Qt may keep
    // the pointer from a child that is outside its parent.
    required property Item aside
    signal back()
    signal chooseFolder()
    signal restart()

    General { id: general }
    Appearance { id: appearance }
    TextPage { id: typography }
    EditorPage { id: editor }
    Files { id: files }
    DailyNotes { id: daily }
    Connections { target: Workspace; function onDailyChanged() { daily.reload() } }
    Timer {
        interval: 60000
        repeat: true
        running: page.visible && (page.section === "daily" || !!page.query)
        onTriggered: daily.refresh()
    }
    Shortcuts { id: shortcuts }
    About { id: about }
    readonly property var pages: [
        {key:"general",text:qsTr("General"),icon:"gear",rows:general.rows},
        {key:"appearance",text:qsTr("Appearance"),icon:"eye",rows:appearance.rows},
        {key:"text",text:qsTr("Text"),icon:"type",rows:typography.rows},
        {key:"editor",text:qsTr("Editor"),icon:"pen",rows:editor.rows},
        {key:"shortcuts",text:qsTr("Shortcuts"),icon:"keys",rows:shortcuts.rows},
        {key:"files",text:qsTr("Files"),icon:"folder",rows:files.rows},
        {key:"daily",text:qsTr("Daily notes"),icon:"cal",rows:daily.rows},
        {key:"about",text:qsTr("About"),icon:"info",rows:about.rows}
    ]
    readonly property var current: pages.find(p => p.key === section) ?? pages[0]
    readonly property string query: search.text.trim().toLowerCase()
    // Every change of a setting makes a new list. The controls on the page stay as
    // long as it says the same, so they can move to their new value.
    property var rows: []
    onFoundChanged: if (JSON.stringify(found) !== JSON.stringify(rows)) rows = found
    readonly property var found: {
        const result = []
        for (const p of pages) {
            if (!query && p.key !== section) continue
            for (const row of p.rows) {
                if (query && ![p.text,row.label,row.hint,row.group,row.sequence,row.keywords].join(" ").toLowerCase().includes(query)) continue
                result.push(Object.assign({},row,{page:p.key,group: query ? p.text : row.group}))
            }
        }
        return result
    }
    readonly property int place: pages.findIndex(p => p.key === section)
    property int before: 0
    onSectionChanged: {
        const now = pages.findIndex(p => p.key === section)
        arrival.play(0, now < before ? -Style.pageTravel : Style.pageTravel)
        before = now
        search.clear()
        currentKey = ""
        form.contentY = 0
    }
    onQueryChanged: {
        currentKey = ""
        form.contentY = 0
    }
    // The strip ties the chosen setting to what it changes in the preview. It is
    // one sheet, from behind the setting to behind the mark, and glides to the next.
    property Item chosen
    property Item tied
    property string list
    property bool loose
    property rect rowFrom
    property rect rowTo
    property rect markFrom
    property rect markTo
    property real way: 1
    readonly property real part: Style.moves && glide.running ? way : 1
    readonly property rect rowNow: between(rowFrom, rowTo)
    readonly property rect markNow: between(markFrom, markTo)
    function between(a: rect, b: rect): rect {
        return Qt.rect(a.x + (b.x - a.x) * part, a.y + (b.y - a.y) * part,
                       a.width + (b.width - a.width) * part, a.height + (b.height - a.height) * part)
    }
    function tie() {
        loose = false
        const shown = sample.item as Preview
        const hit = wide && visible ? shown?.marked() ?? null : null
        const rows = section + "\n" + query
        const glides = Style.moves && chosen !== tied && rows === list && strip.visible && hit
        const from = rowNow, mark = markNow
        list = rows
        tied = chosen
        if (glides) {
            rowFrom = from
            markFrom = mark
            way = 0
            glide.restart()
        }
        if (chosen) rowTo = chosen.mapToItem(fields, 0, 0, chosen.width, chosen.height)
        if (hit) markTo = hit.mapToItem(shown, 0, 0, hit.width, hit.height)
        strip.tied = !!hit && !!chosen
        strip.ensurePolished()
    }
    NumberAnimation {
        id: glide
        target: page
        property: "way"
        from: 0
        to: 1
        duration: Style.normal
        easing.type: Style.curve
    }
    // The rows and the preview have their places when the window is about to be drawn.
    Connections {
        target: page.loose ? page.Window.window : null
        function onAfterAnimating() { page.tie() }
    }
    onChosenChanged: loose = true
    onPreviewRowChanged: loose = true
    onWidthChanged: loose = true
    onHeightChanged: loose = true
    onVisibleChanged: {
        loose = true
        if (visible) {
            Workspace.readDaily()
            arrival.play(0, Style.pageTravel)
        } else daily.save()
    }
    Connections { target: Settings; function onChanged() { page.loose = true } }
    Arrival { id: arrival }

    readonly property Item here: query || !links.count ? null : links.itemAt(place)
    onHereChanged: if (visible) nav.go(here); else nav.rest(here)
    function focusSearch() { search.forceActiveFocus(); search.selectAll() }
    function record(command: string) {
        capture.command = command
        capture.error = ""
        capture.open()
        keyArea.forceActiveFocus()
    }
    function act(spec: var) {
        if (spec.kind === "key") record(spec.key)
        else if (spec.key === "folder") chooseFolder()
        else if (spec.key === "dailyReset") Workspace.resetDaily()
        else if (spec.key === "reset") reset.open()
        else if (spec.key === "version") Settings.showSource()
        else if (spec.key === "updates") Updates.replaced ? page.restart() : Updates.run()
        else if (spec.key === "qt") Qt.openUrlExternally("https://www.gnu.org/licenses/lgpl-3.0.html")
        else if (spec.key === "license") Qt.openUrlExternally("https://mozilla.org/MPL/2.0/")
        else if (spec.key === "crates") licenses.open()
        else if (spec.key === "reportExample") (example.createObject(page) as ReportSheet).open()
        else Qt.openUrlExternally("https://openfontlicense.org/open-font-license-official-text/")
    }
    Item {
        parent: page.aside
        visible: page.visible
        x: page.lag
        width: Style.sidebar
        height: page.aside.height
        Glide { id: nav }
        Column {
            width: parent.width
            Pressable {
                text: qsTr("Back to notes")
                width: parent.width
                height: Style.top
                leftPadding: 14
                fill: down ? Style.ground3 : hovered ? Style.ground2 : Style.clear
                onClicked: page.back()
                contentItem: Row {
                    spacing: 9
                    Icon { name: "back"; anchors.verticalCenter: parent.verticalCenter }
                    Label { text: qsTr("Back to notes"); height: parent.height; font: Style.actionFont }
                }
            }
            TextInputLine {
                id: search
                objectName: "settingsFilter"
                x: 10
                width: parent.width - 20
                placeholderText: qsTr("Search settings")
                Accessible.name: placeholderText
                onGround: true
                iconName: "search"
                Keys.onDownPressed: nextItemInFocusChain().forceActiveFocus(Qt.TabFocusReason)
            }
            Label { x: 16; height: 36; text: qsTr("Application"); font: Style.smallFont; color: Style.ink3 }
            Repeater {
                id: links
                model: page.pages
                Pressable {
                    id: link
                    required property var modelData
                    x: 8
                    width: Style.sidebar - 8
                    height: Style.row
                    highlighted: !page.query && page.section === modelData.key
                    corner: 0
                    leftPadding: 8
                    fill: highlighted ? nav.going ? Style.clear : Style.page : down ? Style.ground3 : hovered ? Style.ground2 : Style.clear
                    text: modelData.text
                    Accessible.selected: highlighted
                    onClicked: { search.clear(); page.section = modelData.key }
                    contentItem: Row {
                        spacing: 12
                        Icon { name: link.modelData.icon; anchors.verticalCenter: parent.verticalCenter }
                        Label { text: link.text; font: link.highlighted ? Style.actionFont : Style.bodyFont; height: parent.height }
                    }
                }
            }
        }
    }

    Row {
        x: 16
        height: 40
        spacing: 7
        Label { height: parent.height; text: qsTr("Settings"); color: Style.ink2 }
        Label { height: parent.height; text: "/"; color: Style.ink3 }
        Label { height: parent.height; text: page.query ? qsTr("Search") : page.current.text; font: Style.actionFont }
    }
    Rectangle { y: 39; height: 1; width: form.width; color: Style.line }
    Flickable {
        id: form
        y: 40
        width: parent.width - page.panel
        height: parent.height - y
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        contentWidth: width
        contentHeight: fields.implicitHeight + 80
        Rectangle {
            x: fields.x + page.rowNow.x
            y: page.rowNow.y
            width: page.rowNow.width
            height: page.rowNow.height
            visible: page.tied !== null
            opacity: arrival.opacity
            transform: arrival.shift
            color: Style.link
        }
        Column {
            id: fields
            opacity: arrival.opacity
            transform: arrival.shift
            x: form.width > 520 ? 28 : 8
            width: form.width - x
            topPadding: 24
            Label {
                x: 12
                width: parent.width - 30
                text: page.query ? qsTr("Search results") : page.current.text
                font: Style.type(26,640,112)
                bottomPadding: 4
            }
            Label { x: 12; visible: !page.rows.length; topPadding: 20; text: qsTr("No settings found"); color: Style.ink2 }
            Repeater {
                model: page.rows
                Column {
                    id: entry
                    required property var modelData
                    required property int index
                    width: fields.width
                    Label {
                        visible: !!text && (!page.query || !entry.index || page.rows[entry.index-1]?.group !== text)
                        x: 12
                        topPadding: 20
                        bottomPadding: 4
                        text: entry.modelData.group ?? ""
                        font: Style.type(14,620,100)
                    }
                    SettingRow {
                        id: setting
                        spec: entry.modelData
                        notes: daily
                        selected: spec.key === page.previewKey
                        onSelectedChanged: if (selected) page.chosen = setting
                        Component.onCompleted: if (selected) page.chosen = setting
                        onHeightChanged: page.loose = true
                        width: entry.width
                        onPreview: {
                            page.currentKey = spec.key
                            if (activeFocus) {
                                const top = entry.y + y
                                if (top < form.contentY) form.contentY = top
                                else if (top + height > form.contentY + form.height)
                                    form.contentY = top + height - form.height
                            }
                        }
                        onRequested: page.act(spec)
                    }
                }
            }
        }
    }
    Rectangle {
        visible: page.wide
        anchors.right: parent.right
        width: page.panel
        height: parent.height
        color: Style.ground
        clip: true
        Loader {
            id: sample
            objectName: "settingsPreview"
            onLoaded: page.loose = true
            onHeightChanged: page.loose = true
            opacity: arrival.opacity
            transform: arrival.shift
            x: 64; y: 16
            width: parent.width - x - 20
            active: page.visible && page.wide && !!page.previewRow
            sourceComponent: Preview { today: daily.preview; spec: page.previewRow ?? ({}); mark: page.markNow }
        }
    }
    Fold {
        id: strip
        objectName: "settingStrip"
        property bool tied
        visible: tied && from1 - from0 > 2
        opacity: arrival.opacity
        transform: arrival.shift
        x: form.width
        width: 64
        height: page.height
        from0: Math.max(form.y, form.y + page.rowNow.y - form.contentY)
        from1: Math.min(page.height, form.y + page.rowNow.y + page.rowNow.height - form.contentY)
        to0: sample.y + page.markNow.y
        to1: to0 + page.markNow.height
        Rectangle { id: lead; objectName: "settingStripEnd"; x: strip.width; width: Math.max(0, sample.x - strip.width + page.markNow.x); y: strip.to0; height: strip.to1 - strip.to0; color: strip.colour }
    }

    Prompt {
        id: reset
        heading: qsTr("Reset all settings?")
        message: qsTr("This also restores the original keyboard shortcuts.")
        acceptText: qsTr("Reset")
        onAccepted: { Settings.reset(); Workspace.resetDaily(); close() }
    }
    Sheet {
        id: capture
        property string command
        property string error
        width: 390
        contentItem: Column {
            id: keyArea
            spacing: 12
            transform: capture.lift
            Accessible.name: qsTr("Record shortcut")
            Keys.onShortcutOverride: event => event.accepted = true
            Keys.onPressed: event => {
                event.accepted = true
                if (event.key === Qt.Key_Escape) { capture.close(); return }
                if ([Qt.Key_Shift,Qt.Key_Control,Qt.Key_Meta,Qt.Key_Alt].includes(event.key)) return
                capture.error = Settings.assign(capture.command,Keyboard.named(event.key),event.modifiers)
                if (!capture.error) capture.close()
            }
            Label { text: qsTr("Press the new keys"); font: Style.headingFont }
            Label { text: capture.error || qsTr("Press Escape to cancel."); color: capture.error ? Style.bad : Style.ink2; width: parent.width; wrapMode: Text.Wrap }
            Button { text: qsTr("Cancel"); onClicked: capture.close() }
        }
    }
    Component {
        id: example
        ReportSheet { example: true; onClosed: destroy() }
    }
    Sheet {
        id: licenses
        width: Math.min(620,page.width)
        height: Math.min(580,page.height)
        contentItem: ColumnLayout {
            transform: licenses.lift
            Label { text: qsTr("Rust crates"); font: Style.headingFont }
            Flickable {
                Layout.fillWidth: true
                Layout.fillHeight: true
                clip: true
                contentHeight: licenseText.height
                Label { id: licenseText; width: parent.width; text: Settings.licenses; wrapMode: Text.Wrap; lineHeight: 1.5 }
            }
            Button { text: qsTr("Close"); onClicked: licenses.close() }
        }
    }
}
