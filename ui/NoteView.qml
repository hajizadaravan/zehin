// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Templates as T
import Zehin.App
import Zehin.Editor

Item {
    id: view
    property alias editor: body
    property bool source
    property bool reading
    property alias held: toolbar.held
    // How far the left edge of the page looks away from where it is.
    property real lag
    // How far the window has opened, 0 to 1. The first note settles along with it.
    property real opened: 1
    readonly property real late: Math.pow(1 - opened, 4)
    signal fileActions(Item place)
    signal toggleReading()
    signal toggleLinks()
    signal toggleOutdated()
    property alias linksShown: toolbar.linksShown
    property alias outdatedShown: toolbar.outdatedShown
    property bool showConflictLeadOut: false

    // Another note comes from the side its tab is on, or up from below.
    property int tab: -1
    function arrive() {
        if (!body.note || opened === 0) return
        const now = Workspace.tabs.current
        const side = tab < 0 || now === tab ? 0 : now > tab ? 1 : -1
        arrival.play(side * Style.pageTravel, side ? 0 : Style.pageTravel)
    }
    Connections { target: Workspace.tabs; function onCurrentChanged() { view.tab = Workspace.tabs.current } }
    Arrival { id: arrival }

    function editTitle() {
        title.forceActiveFocus()
        title.selectAll()
    }
    // Renames the note if its title has been changed.
    function commitTitle(): bool {
        const path = title.original, name = title.text
        title.original = ""
        if (!path || name === title.before || Workspace.rename(path,name)) return true
        title.text = Workspace.tabs.title
        return false
    }
    Toolbar {
        id: toolbar
        objectName: "toolbar"
        visible: Settings.toolbar
        width: parent.width
        editor: body
        lag: view.lag
        onFileActions: place => view.fileActions(place)
        onToggleReading: view.toggleReading()
        onToggleLinks: view.toggleLinks()
        onToggleOutdated: view.toggleOutdated()
    }
    Rectangle {
        anchors.fill: parent
        anchors.topMargin: toolbar.visible ? toolbar.height : 0
        color: view.lag > 0 ? Style.clear : Style.page
        // Keep cached lines in local coordinates on the software renderer.
        layer.enabled: GraphicsInfo.api === GraphicsInfo.Software
        Editor {
            id: body
            objectName: "editor"
            anchors.fill: parent
            opacity: arrival.opacity * (1 - 0.7 * view.late * view.late)
            transform: Translate { x: arrival.x + body.drift; y: arrival.y + Style.pageTravel * view.late }
            // The text has its new place in the page. It gets there with the edge.
            readonly property real drift: view.lag ? view.lag + column(width - view.lag) - column(width) : 0
            function column(room: real): real {
                const side = room - Math.min(style.lineWidth, room - 32)
                return side / 2 + Math.min(10, (side - 32) / 2)
            }
            onNoteChanged: view.arrive()
            reading: view.reading
            onLinkClicked: (target, wiki) => Workspace.follow(target, wiki)
            onMenuWanted: point => {
                const box = grab(point)
                spot.x = box.x
                spot.y = box.y
                spot.width = box.width
                spot.height = box.height
                editing.hang(spot, Math.max(0, Math.min(box.width, point.x - box.x)))
            }
            onContentYChanged: editing.close()
            activeFocusOnTab: true
            Accessible.name: qsTr("Note text")
            showMarkers: view.source || Settings.markers === "always"
            closeBrackets: Settings.closeBrackets
            centerCursor: Settings.centerCursor
            lineNumbers: Settings.lineNumbers
            showAuthors: Settings.authorMarks
            showConflictLeadOut: view.showConflictLeadOut
            tabSize: Settings.tabSize
            onInspectAuthor: if (authorMarkFocus.visible) authorMarkFocus.forceActiveFocus(Qt.TabFocusReason)
            motion: Style.normal
            wheelDuration: Style.wheelDuration
            scrollSpeed: Style.scrollSpeed
            language: Qt.uiLanguage
            Keys.onPressed: event => {
                if (Settings.isEditorShortcut(event.key,event.modifiers)) event.accepted = true
            }
            vaultRoot: Workspace.folder
            headerHeight: title.y + title.height + 21
            style: EditorStyle {
                ink: Style.ink
                ink2: Style.ink2
                ink3: Style.ink3
                page: Style.page
                page2: Style.page2
                line: Style.line
                link2: Style.link2
                hot: Style.hot
                hot2: Style.hot2
                hotInk: Style.hotInk
                selection: Style.selection
                blue: Style.focus
                green: Style.green
                amber: Style.amber
                violet: Style.violet
                red: Style.bad
                classicMath: Settings.mathFace === "classic"
                textFamily: Settings.fontFamily === "mono" ? Style.codeFamily
                          : Settings.fontFamily === "system" ? Settings.systemFont() : Style.textFamily
                codeFamily: Style.codeFamily
                bodySize: Settings.bodySize
                lineHeight: Settings.lineHeight
                lineWidth: Settings.lineWidth
                paragraphGap: Settings.paragraphGap
                headingWidth: Settings.headings === "wide" ? 112 : Settings.headings === "normal" ? 100 : 88
                codeSize: Settings.codeSize
            }
            Component.onCompleted: Workspace.tabs.attach(body)
            // What the menu is about, behind the words.
            Rectangle {
                id: spot
                z: -1
                visible: editing.held !== null
                color: Style.link
                radius: Style.smallRadius
            }
            PopupMenu {
                id: editing
                objectName: "textMenu"
                readonly property bool locked: body.reading || !body.note || body.note.readOnly
                readonly property var actions: {
                    const cut = {text: qsTr("Cut"), shortcut: "Ctrl+X", enabled: body.selected, run: () => body.cut()}
                    const copy = {text: qsTr("Copy"), shortcut: "Ctrl+C", enabled: body.selected, run: () => body.copy()}
                    const paste = {text: qsTr("Paste"), shortcut: "Ctrl+V", run: () => body.paste()}
                    const all = {text: qsTr("Select all"), shortcut: "Ctrl+A", run: () => body.selectAll()}
                    const table = (text, change) => ({text: text, danger: change.startsWith("remove"), run: () => body.changeTable(change)})
                    return locked ? [copy, all] : !body.inTable ? [cut, copy, paste, all] : [
                        cut, copy, paste, all, {separator: true},
                        table(qsTr("Add row above"), "rowAbove"), table(qsTr("Add row below"), "rowBelow"),
                        table(qsTr("Add column left"), "columnLeft"), table(qsTr("Add column right"), "columnRight"),
                        {separator: true},
                        table(qsTr("Delete row"), "removeRow"), table(qsTr("Delete column"), "removeColumn")
                    ]
                }
                model: actions
                onTriggered: index => { actions[index].run(); body.forceActiveFocus() }
            }
            Item {
                width: Math.min(body.style.lineWidth,parent.width - 32)
                x: body.column(parent.width)
                height: body.headerHeight
                y: -body.contentY
                Label {
                    width: parent.width
                    y: 22
                    text: Workspace.tabs.path.split("/").join("  /  ")
                    font: Style.smallFont
                    color: Style.ink3
                }
                T.TextArea {
                    id: title
                    objectName: "noteTitle"
                    // The note whose title is being written, and its name until now.
                    property string original
                    property string before
                    y: 43
                    width: parent.width
                    height: Math.max(40,contentHeight + topPadding + bottomPadding)
                    topPadding: 3
                    bottomPadding: 3
                    wrapMode: TextEdit.Wrap
                    font: Style.type(30,640,body.style.headingWidth)
                    color: Style.ink
                    readOnly: view.reading || !Workspace.folder
                    Accessible.name: qsTr("Note title")
                    selectByMouse: true
                    selectionColor: Style.selection
                    selectedTextColor: Style.ink
                    focusPolicy: Qt.StrongFocus
                    verticalAlignment: TextInput.AlignVCenter
                    KeyNavigation.priority: KeyNavigation.BeforeItem
                    KeyNavigation.tab: body
                    Keys.onBacktabPressed: nextItemInFocusChain(false).forceActiveFocus(Qt.BacktabFocusReason)
                    text: Workspace.tabs.title
                    onTextChanged: {
                        // A name has one line, also when it is pasted.
                        if (!/[\r\n]/.test(text)) return
                        const at = cursorPosition
                        text = text.replace(/[\r\n]/g," ")
                        cursorPosition = at
                    }
                    onActiveFocusChanged: if (activeFocus) begin(); else view.commitTitle()
                    Keys.onReturnPressed: enter()
                    Keys.onEnterPressed: enter()
                    function begin() {
                        original = Workspace.tabs.path
                        before = Workspace.tabs.title
                        text = before
                    }
                    function enter() {
                        const name = text
                        if (view.commitTitle()) { body.forceActiveFocus(); return }
                        begin()
                        text = name
                        selectAll()
                    }
                    Keys.onEscapePressed: { text = before; body.forceActiveFocus() }
                    Connections {
                        target: Workspace.tabs
                        function onCurrentChanged() {
                            view.commitTitle()
                            if (title.activeFocus) title.begin()
                            else title.text = Workspace.tabs.title
                        }
                    }
                }
            }
            // Keyboard-reachable handle over the current line's author mark.
            Pressable {
                id: authorMarkFocus
                objectName: "authorMarkFocus"
                readonly property rect mark: body.cursorAuthorRect
                visible: body.showAuthors && body.cursorAuthorText !== "" && mark.width > 0 && mark.height > 0
                x: Math.max(0, Math.min(body.width - width, mark.x - 4))
                y: Math.max(0, Math.min(body.height - height, mark.y))
                width: Math.min(body.width, Math.max(14, mark.width + 8))
                height: Math.min(body.height, Math.max(18, mark.height))
                text: body.cursorAuthorText
                fill: Style.clear
                hoverEnabled: false
                Accessible.role: Accessible.StaticText
                Accessible.name: body.cursorAuthorText
                onClicked: body.forceActiveFocus()
                Keys.onEscapePressed: body.forceActiveFocus()
                Keys.onReturnPressed: body.forceActiveFocus()
                Keys.onEnterPressed: body.forceActiveFocus()
                contentItem: Item {}
            }
            Item {
                id: authorAnchor
                readonly property bool byFocus: authorMarkFocus.visible && authorMarkFocus.activeFocus
                readonly property string info: byFocus ? body.cursorAuthorText : body.hoveredAuthorText
                readonly property rect box: byFocus ? body.cursorAuthorRect : body.hoveredAuthorRect
                x: Math.max(0, Math.min(body.width - width, box.x))
                y: Math.max(0, Math.min(body.height - height, box.y))
                width: Math.max(6, box.width)
                height: Math.max(16, box.height)
                Tooltip {
                    id: authorTip
                    objectName: "authorTooltip"
                    // In the margin where it has the room, so that it covers no words.
                    readonly property bool beside: {
                        void authorAnchor.box
                        return authorAnchor.x >= width * 0.75 && authorAnchor.mapToItem(null, 0, 0).x >= width + 6 + Style.inset
                    }
                    readonly property bool placeAbove: authorAnchor.y > height + 10
                    visible: authorAnchor.info !== ""
                    delay: authorAnchor.byFocus ? 0 : 180
                    text: authorAnchor.info
                    agent: authorAnchor.byFocus ? body.cursorAuthorAgent : body.hoveredAuthorAgent
                    x: beside ? -width - 6 : Math.max(-authorAnchor.x + Style.inset, Math.min(body.width - authorAnchor.x - width - Style.inset, 0))
                    y: beside ? Math.round((authorAnchor.height - height) / 2) : placeAbove ? -height - 6 : authorAnchor.height + 6
                }
            }
            Label {
                visible: view.visible && !body.activeFocus && body.contentHeight < body.headerHeight + 110
                      && body.note !== null && body.note.displayWords === 0
                x: Math.max(16,(body.width - body.style.lineWidth) / 2 + 10)
                y: body.headerHeight - body.contentY + Settings.paragraphGap
                text: qsTr("Start writing…")
                font: Style.type(body.style.bodySize,450,100)
                color: Style.ink3
            }
        }
        T.ScrollBar {
            id: scroll
            anchors.right: parent.right
            height: parent.height
            width: Style.inset
            orientation: Qt.Vertical
            size: Math.min(1,body.height / body.contentHeight)
            position: body.contentY / body.contentHeight
            visible: size < 1
            hoverEnabled: true
            Accessible.name: qsTr("Scroll note")
            onPositionChanged: if (pressed) body.contentY = position * body.contentHeight
            // Thin until the pointer comes, so it does not stand beside the text.
            contentItem: Item {
                Rectangle {
                    readonly property bool wide: scroll.pressed || scroll.hovered
                    anchors.right: parent.right
                    anchors.rightMargin: wide ? 0 : Style.gap
                    width: wide ? parent.width : Style.scrollThin
                    height: parent.height
                    radius: Style.smallRadius
                    color: scroll.pressed ? Style.link3 : wide ? Style.link2 : Style.link
                    Behavior on width { NumberAnimation { duration: Style.toggleTime; easing.type: Style.curve } }
                    Behavior on anchors.rightMargin { NumberAnimation { duration: Style.toggleTime; easing.type: Style.curve } }
                }
            }
        }
    }
}
