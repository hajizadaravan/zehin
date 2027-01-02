// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Dialogs
import Zehin.App

// Questions about a new second brain, and beside them the folder that the answers
// make. Then the agents of this computer, and beside them what the chosen one does.
// Nobody has to answer, and nothing is written before the last button is pressed.
Item {
    id: page
    // The open folder gets its places here. Without one, a folder is made.
    property string folder
    readonly property bool fresh: !folder
    property real lag
    signal back()
    signal made(string folder, string note, string advice)

    readonly property bool wide: width >= 760
    readonly property int panel: wide ? Math.min(462,Math.round(width * 0.385)) : 0

    property url parentFolder: Workspace.documents
    readonly property string path: fresh ? brain.place(parentFolder, where.text) : folder
    property var agents: ({})
    readonly property var wish: ({folder: path, new: fresh, name: called.text, projects: projects.values, rules: rules.values})
    property var offer: ({spots: [], agents: []})
    property string fault
    // A folder that has everything already begins with the agents.
    property bool asks: true
    property bool second
    readonly property var wanted: (offer.agents.map(a => a.name).concat("other")).filter(name => agents[name])
    // An answer belongs into a note that is not there yet.
    function makes(role: string): bool {
        return fresh || offer.spots.some(s => s.role === role && s.new)
    }
    // What typing changes is asked once, after the last of it.
    onWishChanged: if (fresh) Qt.callLater(look)
    Component.onCompleted: {
        look()
        asks = fresh || !!fault || makes("about") || makes("rules")
        second = !asks
    }
    function look() {
        if (!path) {
            fault = qsTr("Enter a folder name.")
            return
        }
        const answer = brain.offer(wish)
        fault = answer.error ?? ""
        if (fault) return
        const first = !offer.other
        offer = answer
        if (!first) return
        const on = {other: answer.here && !answer.agents.some(a => a.on)}
        for (const agent of answer.agents) on[agent.name] = agent.on
        agents = on
    }
    function turn(name: string, on: bool) {
        agents = Object.assign({}, agents, {[name]: on})
    }
    function title(agent: string): string {
        return found(agent)?.title ?? qsTr("Another agent")
    }
    function found(agent: string): var {
        return offer.agents.find(a => a.name === agent)
    }
    // Without this step the agent never calls Zehin.
    function advice(agent: string): string {
        return agent === "codex" ? qsTr("Open /hooks once in Codex and approve the commands of Zehin.")
             : agent === "grok" ? qsTr("Grok asks once in every folder whether you trust it. Zehin is called where you do.") : ""
    }
    function accept() {
        fault = ""
        brain.accept(Object.assign({agents: wanted}, wish))
    }
    SecondBrain {
        id: brain
        onMade: (folder, note) => page.made(folder, note,
            page.wanted.filter(a => page.found(a)?.on === false).map(page.advice).filter(Boolean).join(" "))
        onFailed: reason => page.fault = reason
    }
    FolderDialog {
        id: picker
        title: qsTr("Choose where to create the folder")
        currentFolder: page.parentFolder
        onAccepted: page.parentFolder = selectedFolder
    }

    // The question being answered, and what it makes.
    property Ask chosen
    property Ask tied
    property bool loose
    readonly property Tie pair: Tie {}
    function tie() {
        loose = false
        const mark = wide && visible ? picture.marked(chosen?.key ?? "") : Qt.rect(0,0,0,0)
        if (Style.moves && tied && tied !== chosen && tied.visible && strip.visible && mark.height) pair.glide()
        tied = chosen
        if (chosen) pair.rowTo = chosen.mapToItem(fields, 0, 0, chosen.width, chosen.height)
        if (mark.height) pair.markTo = mark
        strip.tied = mark.height > 0 && !!chosen
        strip.ensurePolished()
    }
    Connections {
        target: page.loose ? page.Window.window : null
        function onAfterAnimating() { page.tie() }
    }
    onChosenChanged: loose = true
    onOfferChanged: loose = true
    onAgentsChanged: loose = true
    onWidthChanged: loose = true
    onHeightChanged: loose = true
    onVisibleChanged: {
        loose = true
        if (!visible) return
        arrival.play(0, Style.pageTravel)
        start()
    }
    function start() {
        const first = second ? people.itemAt(0) : makes("about") ? called : makes("rules") ? rules.first() : where
        if (first) first.forceActiveFocus(Qt.TabFocusReason)
    }
    function turnPage(next: bool) {
        second = next
        form.contentY = 0
        loose = true
        arrival.play(next ? Style.pageTravel : -Style.pageTravel, 0)
        start()
    }
    Arrival { id: arrival }

    component Ask: FocusScope {
        id: row
        required property string key
        readonly property bool selected: page.chosen === row
        width: fields.width
        onActiveFocusChanged: if (activeFocus) {
            page.chosen = row
            page.show(row)
        }
        onHeightChanged: {
            page.loose = true
            if (activeFocus) page.show(row)
        }
    }
    function show(row: Item) {
        const top = row.mapToItem(fields, 0, 0).y, bottom = top + row.height
        if (bottom > form.contentY + form.height) form.contentY = bottom - form.height
        if (top < form.contentY) form.contentY = top
    }
    component Question: Ask {
        id: question
        property string label
        property string hint
        property bool wrong: false
        readonly property bool stacked: width < 520
        default property alias answers: body.data
        implicitHeight: stacked ? labels.height + body.height + 32 : Math.max(labels.height, body.height) + 24
        Column {
            id: labels
            x: 12
            y: 12
            width: question.stacked ? question.width - 40 : question.width - body.width - 64
            spacing: 2
            Label {
                width: parent.width
                text: question.label
                wrapMode: Text.Wrap
                font: Style.type(14,500,100)
                lineHeightMode: Text.FixedHeight
                lineHeight: 20
            }
            Label {
                width: parent.width
                visible: !!text
                text: question.hint
                wrapMode: Text.Wrap
                font: Style.smallFont
                lineHeightMode: Text.FixedHeight
                lineHeight: 17
                color: question.wrong ? Style.bad : question.selected ? Style.ink : Style.ink3
            }
        }
        Column {
            id: body
            x: question.stacked ? 12 : question.width - width - 28
            y: question.stacked ? labels.height + 18 : 12
            width: question.stacked ? question.width - 40 : Math.min(400, Math.round((question.width - 40) * 0.56))
            spacing: 4
        }
    }
    // One answer to a line. A new line appears under the last one.
    component Lines: Column {
        id: lines
        property string name
        property string label
        property string example
        property bool onHighlight
        property list<string> values
        function first(): Item { return inputs.itemAt(0) }
        width: parent?.width ?? 0
        spacing: 4
        function edit(index: int, text: string) {
            written.setProperty(index, "line", text)
            const last = written.count - 1
            if (index === last && text && last < 11) written.append({line: ""})
            else if (last && index === last - 1 && !text) written.remove(last)
            const all = []
            for (let i = 0; i < written.count; ++i) {
                const line = written.get(i).line.trim()
                if (line) all.push(line)
            }
            values = all
        }
        ListModel { id: written; ListElement { line: "" } }
        Repeater {
            id: inputs
            model: written
            TextInputLine {
                required property int index
                objectName: lines.name + index
                width: lines.width
                onHighlight: lines.onHighlight
                placeholderText: index ? "" : lines.example
                Accessible.name: lines.label
                onTextEdited: lines.edit(index, text)
                onAccepted: nextItemInFocusChain().forceActiveFocus(Qt.TabFocusReason)
            }
        }
    }
    // Name, what Zehin can do there, and the switch. Choosing a row turns nothing on.
    component AgentRow: Ask {
        id: line
        required property string modelData
        readonly property var agent: page.found(modelData)
        readonly property string fault: agent?.fault ?? ""
        readonly property int accounts: agent?.accounts ?? 0
        key: "agent"
        activeFocusOnTab: false
        implicitHeight: head.height + (below.active ? below.height + 20 : 0)
        Keys.onDownPressed: event => page.step(line, 1, event)
        Keys.onUpPressed: event => page.step(line, -1, event)
        Item {
            id: head
            width: parent.width
            height: 44
            HoverHandler { id: pointer }
            TapHandler { onTapped: line.forceActiveFocus(Qt.MouseFocusReason) }
            Rectangle { anchors.fill: parent; visible: pointer.hovered && !line.selected; color: Style.page2 }
            AgentLogo { x: 12; anchors.verticalCenter: parent.verticalCenter; visible: !!line.agent; agent: line.modelData; size: 16; color: Style.ink }
            Label { x: 38; width: about.x - x - 12; height: parent.height; text: page.title(line.modelData); font: Style.type(14,500,100) }
            Label {
                id: about
                objectName: "about-" + line.modelData
                x: Math.round(Math.max(150, line.width * 0.36))
                width: toggle.x - x - 16
                height: parent.height
                font: Style.smallFont
                color: line.fault ? Style.bad : line.selected ? Style.ink : Style.ink3
                text: line.fault ? qsTr("Its settings cannot be read")
                    : !line.agent ? qsTr("Only by instruction")
                    : line.agent.untried ? qsTr("Not tried yet")
                    : line.accounts > 1 ? qsTr("Works by itself, in %1 accounts").arg(line.accounts) : qsTr("Works by itself")
            }
            Toggle {
                id: toggle
                objectName: "agent-" + line.modelData
                focus: true
                x: line.width - width - 28
                anchors.verticalCenter: parent.verticalCenter
                text: page.title(line.modelData)
                Accessible.description: about.text
                onHighlight: line.selected
                opacity: line.fault ? Style.disabledOpacity : 1
                checkable: !line.fault
                checked: page.agents[line.modelData] === true
                onToggled: page.turn(line.modelData, checked)
            }
        }
        Loader {
            id: below
            active: !page.wide && line.selected
            x: 12
            y: head.height + 4
            width: line.width - 40
            sourceComponent: AgentCard {
                agent: line.agent
                on: page.agents[line.modelData] === true
                sentence: page.offer.other ?? ""
                onHighlight: true
                onCopy: brain.copy(page.offer.other)
            }
        }
    }
    function step(row: Item, by: int, event: KeyEvent) {
        for (let i = 0; i < people.count; ++i) {
            if (people.itemAt(i) !== row) continue
            const next = people.itemAt(i + by)
            if (next) next.forceActiveFocus(Qt.TabFocusReason)
            else event.accepted = false
            return
        }
    }

    Flickable {
        id: form
        ScrollWheel { view: form }
        objectName: "firstDayForm"
        width: parent.width - page.panel
        height: parent.height - bar.height
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        contentWidth: width
        contentHeight: fields.implicitHeight + 24
        Rectangle {
            x: fields.x + page.pair.row.x
            y: page.pair.row.y
            width: page.pair.row.width
            height: page.pair.row.height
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
                width: parent.width - 40
                text: page.second ? qsTr("Which agents may use these notes?")
                    : page.fresh ? qsTr("Set up a second brain") : qsTr("Second brain in this folder")
                wrapMode: Text.Wrap
                font: Style.type(26,640,112)
            }
            Label {
                x: 12
                width: Math.min(parent.width - 40, Style.lineWidth)
                topPadding: 6
                bottomPadding: 16
                text: page.second ? page.offer.flatpak ? qsTr("Agents cannot reach Zehin inside Flatpak. The download for Linux can do this.")
                        : qsTr("One that is on can read every note in this folder and write down what you decide.")
                          + (page.offer.elsewhere ? " " + qsTr("Your agents use %1 now. They would use this folder instead.").arg(page.offer.elsewhere) : "")
                    : page.fresh ? qsTr("A folder with places for your projects, knowledge and rules, which your agents can read too. Answer what you like and leave the rest empty.")
                                 : qsTr("Your notes stay where they are. Only what is missing is added.")
                wrapMode: Text.Wrap
                lineHeight: 1.35
                color: Style.ink2
            }
            Question {
                id: about
                key: "about"
                visible: !page.second && page.makes("about")
                label: qsTr("What should agents call you?")
                TextInputLine { id: called; objectName: "called"; focus: true; width: parent.width; onHighlight: about.selected; Accessible.name: qsTr("What should agents call you?"); maximumLength: 80; onAccepted: nextItemInFocusChain().forceActiveFocus(Qt.TabFocusReason) }
            }
            Question {
                id: working
                key: "projects"
                visible: !page.second && page.fresh
                label: qsTr("What are you working on now?")
                hint: qsTr("Each one gets its own folder. An exam or a trip counts too.")
                Lines { id: projects; name: "project"; label: working.label; example: qsTr("Website for the cinema"); onHighlight: working.selected }
            }
            Question {
                id: forbidden
                key: "rules"
                visible: !page.second && page.makes("rules")
                label: qsTr("Which rules must agents keep?")
                hint: qsTr("They see these in every session, before they do anything.")
                Lines { id: rules; name: "rule"; label: forbidden.label; example: qsTr("Never send an e-mail without asking me"); onHighlight: forbidden.selected }
            }
            Question {
                id: kept
                key: "folder"
                visible: !page.second && page.fresh
                label: qsTr("Where should it be?")
                wrong: !!page.fault
                hint: page.fault || page.path
                TextInputLine { id: where; objectName: "where"; width: parent.width; text: qsTr("Second brain"); onHighlight: kept.selected; Accessible.name: qsTr("Folder name"); onAccepted: if (next.enabled) next.click() }
                Button { text: qsTr("Choose another place…"); iconName: "folder"; onHighlight: kept.selected; onClicked: picker.open() }
            }
            Repeater {
                id: people
                model: !page.second || page.offer.flatpak ? [] : page.offer.agents.map(a => a.name).concat("other")
                AgentRow {}
            }
        }
    }
    Item {
        id: bar
        width: form.width
        height: 56
        anchors.bottom: parent.bottom
        Rectangle { width: parent.width; height: 1; color: Style.line }
        Label {
            x: fields.x + 12
            width: buttons.x - x - 16
            height: parent.height
            readonly property string fault: page.second || !page.fresh ? page.fault : ""
            text: fault || (page.asks ? qsTr("%1 of 2").arg(page.second ? 2 : 1) : "")
            color: fault ? Style.bad : Style.ink3
            font: Style.smallFont
            wrapMode: Text.Wrap
        }
        Row {
            id: buttons
            anchors.right: parent.right
            anchors.rightMargin: 28
            anchors.verticalCenter: parent.verticalCenter
            spacing: Style.labelGap
            Button { objectName: "stepBack"; text: qsTr("Back"); onClicked: if (page.second && page.asks) page.turnPage(false); else page.back() }
            Button {
                id: next
                objectName: "next"
                visible: !page.second
                variant: "primary"
                enabled: !page.fault && !!page.path
                text: qsTr("Next")
                onClicked: page.turnPage(true)
            }
            Button {
                objectName: "create"
                visible: page.second
                variant: "primary"
                enabled: !brain.busy && !!page.path
                text: brain.busy ? qsTr("Just a moment…") : page.fresh ? qsTr("Create") : qsTr("Save")
                onClicked: page.accept()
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
        Column {
            id: picture
            opacity: arrival.opacity
            transform: arrival.shift
            x: 64
            y: 16
            width: parent.width - x - 20
            spacing: 12
            readonly property AgentRow row: page.second ? page.chosen as AgentRow : null
            // The place of everything this question makes.
            function marked(key: string): rect {
                if (key === "agent") return heading.mapToItem(picture, 0, 0, heading.width, heading.height)
                if (key === "folder") return root.mapToItem(picture, 0, 0, root.width, root.height)
                const roles = key === "projects" ? ["projects","project"] : [key]
                let top = -1, bottom = -1, x = 0
                for (let i = 0; i < rows.count; ++i) {
                    const row = rows.itemAt(i) as Spot
                    if (!row || !roles.includes(row.modelData.role)) continue
                    const at = row.mapToItem(picture, 0, 0)
                    if (top < 0) { top = at.y; x = at.x }
                    bottom = at.y + row.height
                }
                return top < 0 ? Qt.rect(0,0,0,0) : Qt.rect(x, top, rows.itemAt(0).width, bottom - top)
            }
            Label { x: 12; text: page.second ? qsTr("What it does with your notes") : qsTr("Your folder"); font: Style.actionFont }
            Item { width: 1; height: 8 }
            Rectangle {
                id: card
                visible: !page.second || !!picture.row
                width: parent.width
                height: Math.min(content.implicitHeight + 32, page.height - y - 32 - (note.visible ? note.height + 12 : 0))
                color: Style.page
                Rectangle {
                    x: page.pair.mark.x
                    y: page.pair.mark.y - card.y
                    width: page.pair.mark.width
                    height: page.pair.mark.height
                    visible: strip.tied
                    color: Style.link
                }
                Flickable {
                    id: details
                    ScrollWheel { view: details }
                    anchors.fill: parent
                    anchors.topMargin: 16
                    anchors.bottomMargin: 16
                    clip: contentHeight > height
                    interactive: clip
                    boundsBehavior: Flickable.StopAtBounds
                    contentWidth: width
                    contentHeight: content.implicitHeight
                    onContentYChanged: page.loose = true
                    Column {
                        id: content
                        x: 18
                        width: parent.width - 2 * x
                        Label { id: heading; visible: page.second; width: parent.width; height: 28; leftPadding: 6; text: picture.row ? page.title(picture.row.modelData) : ""; font: Style.actionFont }
                        AgentCard {
                            visible: page.second
                            x: 6
                            width: parent.width - 12
                            topPadding: 14
                            agent: picture.row?.agent
                            on: page.agents[picture.row?.modelData ?? ""] === true
                            sentence: page.offer.other ?? ""
                            onCopy: brain.copy(page.offer.other)
                        }
                        Spot { id: root; visible: !page.second; modelData: ({role: "root", path: page.path || where.text, new: true}) }
                        Repeater {
                            id: rows
                            model: page.offer.spots
                            Spot { visible: !page.second }
                        }
                    }
                }
            }
            Label {
                id: note
                visible: !page.second
                x: 12
                width: parent.width - 24
                wrapMode: Text.Wrap
                lineHeight: 1.35
                text: page.fresh ? qsTr("Ordinary folders and text files. Rename, move or delete them whenever you like.")
                                 : qsTr("Nothing you have is moved or changed.")
                color: Style.ink2
            }
        }
    }
    component Spot: Item {
        id: spot
        required property var modelData
        readonly property string role: modelData.role
        objectName: "spot-" + role
        readonly property bool file: ["about","rules","tasks","guide"].includes(role)
        readonly property int depth: role === "root" ? 0 : role === "project" ? 2 : 1
        width: parent?.width ?? 0
        height: 27
        Icon { x: 6 + 16 * spot.depth; anchors.verticalCenter: parent.verticalCenter; name: spot.file ? "note" : "folder"; size: 15; color: spot.modelData.new ? Style.ink : Style.ink3 }
        Label {
            id: name
            x: 29 + 16 * spot.depth
            height: parent.height
            width: Math.min(implicitWidth, parent.width - x - 6)
            text: {
                const parts = spot.modelData.path.split("/")
                const last = spot.role === "project" ? parts[parts.length - 2] : parts.pop()
                return spot.file && last.endsWith(".md") ? last.slice(0,-3) : last
            }
            font: spot.file ? Style.bodyFont : Style.actionFont
            color: spot.modelData.new ? Style.ink : Style.ink3
        }
        Label {
            anchors.right: parent.right
            anchors.rightMargin: 6
            height: parent.height
            width: Math.max(0, parent.width - name.x - name.width - 18)
            horizontalAlignment: Text.AlignRight
            font: Style.smallFont
            color: page.chosen?.key === spot.role ? Style.ink : Style.ink3
            text: !spot.modelData.new ? qsTr("already here") : ({
                guide: qsTr("what each place is for"),
                about: called.text.trim() || qsTr("who you are"),
                rules: rules.values.length === 1 ? qsTr("1 rule") : rules.values.length ? qsTr("%1 rules").arg(rules.values.length) : qsTr("what agents must keep to"),
                tasks: qsTr("what you have to do"),
                projects: qsTr("everything with an end"),
                knowledge: qsTr("what stays useful"),
                people: qsTr("a note for each person"),
                daily: qsTr("what was done, by day"),
                inbox: qsTr("no place yet"),
                templates: qsTr("forms to copy"),
                archive: qsTr("finished projects")
            })[spot.role] ?? ""
        }
    }
    Fold {
        id: strip
        objectName: "firstDayStrip"
        property bool tied
        visible: tied && page.wide && from1 - from0 > 2
        opacity: arrival.opacity
        transform: arrival.shift
        x: form.width
        width: 64
        height: page.height
        from0: Math.max(0, page.pair.row.y - form.contentY)
        from1: Math.min(form.height, page.pair.row.y + page.pair.row.height - form.contentY)
        to0: picture.y + page.pair.mark.y
        to1: to0 + page.pair.mark.height
        Rectangle { x: strip.width; width: page.pair.mark.x; y: strip.to0; height: strip.to1 - strip.to0; color: strip.colour }
    }
}
