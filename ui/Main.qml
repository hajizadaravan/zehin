// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Dialogs
import Zehin.App

WindowFrame {
    id: window
    visible: false
    showBrand: false
    folderName: Workspace.folderName
    property string mode: "notes"
    onModeChanged: {
        if (mode === "settings") {
            preferences.active = true
            hidden = false
        }
        Workspace.tabs.attach(mode === "notes" ? view.editor : null)
        if (mode !== "notes") view.editor.note = null
    }
    readonly property bool confirmDeletion: Settings.askBeforeDeleting
    readonly property bool side: Settings.sidebarShown
    // The list of notes slides out when it is hidden. Settings leave at once.
    property bool hidden: false
    readonly property bool hiding: sliding && hidden
    onSideChanged: hidden = !side
    // A note is written, read, or shown as the Markdown it is.
    property bool source: false
    property bool reading: false
    // The links to the note stand beside it.
    property bool linked: false
    onSourceChanged: if (source) reading = false
    onReadingChanged: if (reading) source = false
    readonly property bool hasFolder: Workspace.folder !== ""
    readonly property bool hasNotes: hasFolder || Workspace.tabs.count > 0
    readonly property bool writing: mode === "notes" && Workspace.tabs.note !== null
    sidebarVisible: mode === "settings" || (hasFolder && side)
    statusVisible: hasNotes && Settings.statusBar
    windowButtons: Settings.titleButtons === "system" ? Desktop.windowButtons : Settings.titleButtons
    Binding { target: Updates; property: "automatic"; value: Settings.automaticUpdates }
    Connections {
        target: Updates
        function onChanged() {
            if (Updates.state === Updates.Installed && window.mode !== "settings" && !notice.visible)
                notice.show(qsTr("Zehin %1 is installed.").arg(Updates.version),qsTr("Restart"))
        }
    }
    function restart() {
        Updates.restarting = true
        close()
    }
    Binding { target: Style; property: "scrollSpeed"; value: Settings.scrollSpeed }
    Binding { target: Style; property: "smoothScrolling"; value: Settings.smoothScrolling }
    Binding { target: Style; property: "animation"; value: Settings.animation }
    Binding { target: Style; property: "row"; value: Settings.density }
    Binding { target: Style; property: "sidebar"; value: Settings.sidebarWidth }
    title: writing ? qsTr("%1 — Zehin").arg(Workspace.tabs.title) : qsTr("Zehin")

    // When the window first appears, the logo folds itself open and the page settles.
    property bool drawn: false
    property real opening: 0
    readonly property real opened: Style.moves ? opening : 1
    NumberAnimation {
        id: unfold
        target: window
        property: "opening"
        to: 1
        duration: Style.duration(520)
    }
    Connections {
        target: window.drawn ? null : window
        function onFrameSwapped() {
            window.drawn = true
            unfold.start()
        }
    }

    // Other colours come up through a picture of the window as it was.
    property bool dressing: false
    function dress() {
        if (dressing || (Style.theme === Settings.theme && Style.palette === Settings.palette)) return
        const scale = Screen.devicePixelRatio
        dressing = drawn && Style.moves && past.GraphicsInfo.api !== GraphicsInfo.Software
            && contentItem.grabToImage(result => { dressing = false; wear(result.url) },
                                       Qt.size(width * scale, height * scale))
        if (!dressing) wear("")
    }
    function wear(picture: url) {
        past.color = Style.ground
        before.source = picture
        Style.theme = Settings.theme
        Style.palette = Settings.palette
        if (picture.toString()) fade.restart()
        else fade.complete()
    }
    Component.onCompleted: dress()
    Connections { target: Settings; function onChanged() { window.dress() } }
    Rectangle {
        id: past
        z: 1
        visible: Style.moves && fade.running
        width: window.width
        height: window.height
        Image { id: before; anchors.fill: parent; cache: false }
        SequentialAnimation {
            id: fade
            NumberAnimation { target: past; property: "opacity"; from: 1; to: 0; duration: Style.normal }
            ScriptAction { script: before.source = "" }
        }
    }

    function showNotes() {
        mode = "notes"
        if (Workspace.tabs.note) view.editor.forceActiveFocus()
    }
    function chooseFolder() { picker.creating = false; picker.open() }
    function showSettings(section: string) {
        preferences.active = true
        const page = preferences.item as SettingsView
        page.section = section
        mode = "settings"
        page.focusSearch()
    }
    function setUp() {
        beginning.active = true
        mode = "setup"
    }
    function toggleTheme() { Settings.theme = Style.night ? "day" : "night" }
    readonly property Item held: actions.held ?? destinations.held
    // The list of notes is made anew when something in the folder changes. A menu
    // that hangs from one of its rows then has to find the row again.
    property PopupMenu loose
    function catchMenu() {
        if (!loose) return
        const row = sidebar.rowOf(loose === actions ? actions.path : destinations.path)
        if (row) loose.hang(row, loose.at)
        else loose.close()
        loose = null
    }
    Connections {
        target: Workspace.tree
        function onModelAboutToBeReset() {
            const menu = actions.held ? actions : destinations
            if (!menu.held || !sidebar.holds(menu.held)) return
            menu.carrier = null
            window.loose = menu
        }
        function onRebuilt() { Qt.callLater(window.catchMenu) }
    }
    function filesMenu(path: string, place: Item, at: real) {
        actions.agents = Workspace.agentsAsk()
        actions.path = path
        actions.hang(place, at)
    }
    function rename(path: string) {
        const name = path.split("/").pop()
        const value = Workspace.tree.isFolder(path) ? name : name.slice(0, -3)
        const dialog = edit.createObject(window.contentItem, {path, value}) as Prompt
        dialog.open()
    }
    function hide(path: string, yes: bool) {
        const name = path.split("/").pop()
        if (!Workspace.hide(path, yes)) notice.show(Workspace.error)
        else if (!yes) notice.show(qsTr("Agents can find “%1” again.").arg(name))
        else if (Workspace.agentsNeed(path)) notice.show(qsTr("“%1” is hidden. Agents no longer get the rules or the note about you in it.").arg(name))
        else notice.show(qsTr("“%1” is hidden. An agent that opens a file itself can still read it.").arg(name))
    }
    function move(path: string) {
        destinations.path = path
        destinations.hang(actions.place, actions.at)
    }
    function remove(path: string) {
        if (!confirmDeletion) Workspace.trash(path)
        else {
            const dialog = removePrompt.createObject(window.contentItem, {path}) as Prompt
            dialog.open()
        }
    }
    Component {
        id: removePrompt
        Prompt {
            objectName: "removePrompt"
            required property string path
            heading: qsTr("Move “%1” to trash?").arg(path.split("/").pop())
            message: qsTr("You can restore it from the trash.")
            acceptText: qsTr("Move to trash")
            destructive: true
            onAccepted: { Workspace.trash(path); close() }
            onClosed: destroy()
        }
    }

    onClosing: close => {
        close.accepted = view.commitTitle() && Workspace.finish()
        if (close.accepted) return
        Updates.restarting = false
        showNotes()
    }
    onActiveChanged: {
        if (hasNotes) {
            if (active) Workspace.refresh()
            else Workspace.finish()
        }
    }
    Connections {
        target: Workspace
        function onActivated() {
            if (window.visibility === Window.Minimized) window.showNormal()
            window.raise()
            window.requestActivate()
        }
        function onToast(text: string, action: string) { notice.show(text,action) }
        function onUndoGone() { if (notice.action !== qsTr("Restart")) notice.action = "" }
        function onShowDrafts() { window.mode = "drafts" }
        function onChooseFolder() { window.chooseFolder() }
        function onFolderChanged() { window.showNotes(); beginning.active = false }
        function onEditTitle() { window.reading = false; window.showNotes(); Qt.callLater(view.editTitle) }
        function onStartWriting() { window.reading = false; window.showNotes() }
    }

    FolderDialog {
        id: picker
        property bool creating
        currentFolder: Workspace.documents
        title: creating ? qsTr("Choose where to create the folder") : qsTr("Open a folder")
        onAccepted: {
            if (creating) {
                const dialog = create.createObject(window.contentItem, {value: qsTr("New folder")}) as Prompt
                dialog.open()
            } else Workspace.openFolder(selectedFolder)
        }
    }
    Component {
        id: create
        Prompt {
            heading: qsTr("Create a folder")
            acceptText: qsTr("Create")
            editing: true
            onAccepted: name => {
                if (Workspace.createFolder(picker.selectedFolder,name)) close()
                else message = Workspace.error
            }
            onClosed: destroy()
        }
    }
    Connections {
        target: Workspace.memory
        function onActiveChanged() {
            if (!Workspace.memory.active && (window.mode === "memory" || window.mode === "agents"))
                window.showNotes()
        }
    }
    Sidebar {
        id: sidebar
        anchors.top: parent.top
        height: parent.height
        width: Style.sidebar
        x: Style.sidebar * (window.shown - 1)
        visible: window.mode !== "settings" && (window.sidebarVisible || window.hiding)
        page: window.mode
        onSettings: window.showSettings("general")
        onTrash: window.mode = "trash"
        onMemory: window.mode = "memory"
        onAgents: window.mode = "agents"
        onHideSidebar: Settings.sidebarShown = false
        onChooseFolder: window.chooseFolder()
        held: window.held
        moving: window.sliding
        opened: window.opened
        onFileActions: (path, place, at) => window.filesMenu(path, place, at)
        onRename: path => window.rename(path)
        onRemove: path => window.remove(path)
        onSelected: window.showNotes()
    }
    IconButton {
        visible: !window.sidebarVisible
        width: Style.top
        height: Style.top
        text: window.hasFolder ? qsTr("Show sidebar") : qsTr("Open a folder")
        name: "logo"
        size: Style.logo
        foreground: window.hiding ? Style.clear : Style.ink
        onClicked: window.hasFolder ? Settings.sidebarShown = true : window.chooseFolder()
    }
    // The logo stays while the rest of the sidebar slides away under it.
    Rectangle {
        visible: window.mode !== "settings" && window.sliding && (window.sidebarVisible || window.hidden)
        width: logo.x + logo.width
        height: Style.top
        color: Style.ground
        Icon {
            id: logo
            x: (Style.top - width) / 2 + (13 - (Style.top - width) / 2) * window.shown
            y: (Style.top - height) / 2
            name: "logo"
        }
    }
    TabStrip {
        parent: window.headerItem
        anchors.fill: parent
        visible: window.hasNotes || window.mode === "settings"
        page: window.mode
        onSelected: window.showNotes()
    }
    // The folder is restored between loading the window and showing it.
    Loader {
        parent: window.pageItem
        anchors.centerIn: parent
        active: window.visible && !window.hasNotes
        visible: window.mode === "notes"
        sourceComponent: Welcome {
            objectName: "welcome"
            lag: window.lag
            opened: window.opened
            onOpenFolder: window.chooseFolder()
            onCreateFolder: { picker.creating = true; picker.open() }
            onSetUp: window.setUp()
        }
    }
    // It keeps the answers while somebody looks at something else.
    Loader {
        id: beginning
        parent: window.pageItem
        anchors.fill: parent
        visible: window.mode === "setup"
        active: false
        sourceComponent: FirstDay {
            objectName: "firstDay"
            lag: window.lag
            folder: Workspace.folder
            onBack: window.showNotes()
            onMade: (folder, note, advice) => {
                if (Workspace.folder === folder) Workspace.refresh()
                else if (!Workspace.openRecent(folder)) {
                    notice.show(Workspace.error)
                    return
                }
                if (note) Workspace.tabs.open(note)
                window.showNotes()
                beginning.active = false
                if (advice) notice.show(advice)
            }
        }
    }
    Loader {
        parent: window.pageItem
        anchors.fill: parent
        // Show the shelf once it can take focus and play its arrival.
        onLoaded: (item as Item).visible = true
        sourceComponent: window.mode === "trash" ? trash
            : window.mode === "drafts" ? drafts
            : window.mode === "memory" ? memoryPage
            : window.mode === "agents" ? agentsPage : null
    }
    Component {
        id: memoryPage
        MemoryView {
            objectName: "memoryView"
            visible: false
            lag: window.lag
            onOpened: window.showNotes()
        }
    }
    Component {
        id: agentsPage
        AgentsView {
            objectName: "agentsView"
            visible: false
            lag: window.lag
            onOpened: window.showNotes()
        }
    }
    Component {
        id: trash
        TrashView {
            visible: false
            lag: window.lag
            onRestored: window.showNotes()
        }
    }
    Component {
        id: drafts
        DraftsView {
            objectName: "drafts"
            visible: false
            lag: window.lag
            onOpened: window.showNotes()
            onFinished: window.showNotes()
        }
    }
    // News comes out from under the tabs and pushes the note down.
    Arrival { id: fall }
    Item {
        parent: window.pageItem
        x: window.lag
        width: parent.width - x
        height: warning.height
        clip: fall.left > 0
        Banner {
            id: warning
            objectName: "problem"
            y: fall.y
            width: parent.width
            visible: text !== "" && window.mode === "notes"
            onVisibleChanged: if (window.mode === "notes") fall.play(0, visible ? -height : height)
            text: Workspace.banner.text ?? ""
            action: Workspace.banner.action ?? ""
            secondaryAction: Workspace.banner.secondary ?? ""
            error: !["encoding","drafts","removed"].includes(Workspace.banner.kind)
            onTriggered: index => Workspace.resolve(index)
        }
    }
    // It stands under the note from the first frame, so the text never moves and
    // the keyboard stays where it is.
    Banner {
        id: question
        objectName: "errorQuestion"
        parent: window.pageItem
        anchors.bottom: parent.bottom
        width: parent.width
        visible: Reports.state === Reports.Asking && window.mode === "notes"
        neutral: true
        text: qsTr("Zehin closed because of an error last time. Shall we send a report?")
        action: qsTr("Show the report")
        secondaryAction: qsTr("No")
        onTriggered: index => {
            if (index === 0) (report.createObject(window.contentItem) as ReportSheet).open()
            else Reports.decline()
        }
    }
    Component {
        id: report
        ReportSheet {
            objectName: "reportSheet"
            onClosed: { Reports.decline(); destroy() }
        }
    }
    Connections {
        target: Reports
        function onChanged() { if (Reports.state === Reports.Sent) notice.show(qsTr("The report was sent.")) }
    }
    NoteView {
        id: view
        parent: window.pageItem
        anchors.fill: parent
        anchors.topMargin: warning.visible ? warning.height : 0
        anchors.bottomMargin: question.visible ? question.height : 0
        visible: window.writing
        source: window.source
        reading: window.reading
        held: window.held
        lag: window.lag
        opened: window.opened
        transform: Translate { y: fall.y }
        onFileActions: place => window.filesMenu(Workspace.tabs.path,place,-1)
        onToggleReading: window.reading = !window.reading
        anchors.rightMargin: links.visible && !links.alone ? links.width : 0
        linksShown: links.visible && !links.showingOutdated
        outdatedShown: links.visible && links.showingOutdated
        showConflictLeadOut: links.visible && links.showingOutdated && !links.alone
        onToggleLinks: {
            if (window.linked && !links.showingOutdated) window.linked = false
            else { links.tab = "links"; window.linked = true }
        }
        onToggleOutdated: {
            if (window.linked && links.showingOutdated) window.linked = false
            else { links.openOutdated(); window.linked = true }
        }
    }
    LinksPanel {
        id: links
        objectName: "linksPanel"
        parent: window.pageItem
        editor: view.editor
        // The page may be made after it. Alone, the panel covers the note.
        z: 1
        readonly property int desiredWidth: showingOutdated ? Math.min(392, Math.max(Style.linksPanel, Math.round(parent.width * 0.34))) : Style.linksPanel
        // In a narrow window there is room for one of them.
        alone: showingOutdated ? parent.width < 780 : parent.width < 2 * desiredWidth
        anchors.right: parent.right
        y: view.y
        width: Math.min(alone && showingOutdated ? Math.max(desiredWidth, 380) : desiredWidth, parent.width)
        height: view.height
        visible: window.linked && view.visible
        onOpened: {
            if (alone) window.linked = false
            window.showNotes()
        }
        onClosed: { window.linked = false; view.editor.forceActiveFocus() }
    }
    GoTo { id: goTo; objectName: "goTo"; onChosen: window.showNotes() }
    Column {
        parent: window.pageItem
        anchors.centerIn: parent
        visible: window.hasFolder && window.mode === "notes" && !window.writing
        onVisibleChanged: if (visible) empty.play(0, Style.pageTravel)
        opacity: empty.opacity
        transform: Translate { x: window.lag / 2; y: empty.y }
        Arrival { id: empty }
        spacing: 14
        Label { text: qsTr("No open notes"); font: Style.headingFont }
        Button {
            variant: "primary"
            text: qsTr("New note")
            iconName: "plus"
            onClicked: Workspace.newNote()
        }
    }
    // The largest page of all, and on most days nobody opens it.
    Loader {
        id: preferences
        parent: window.pageItem
        anchors.fill: parent
        visible: window.mode === "settings"
        active: false
        sourceComponent: SettingsView {
            objectName: "settingsView"
            aside: window.asideItem
            lag: window.lag
            onBack: window.showNotes()
            onChooseFolder: window.chooseFolder()
            onRestart: window.restart()
            onSetUp: window.setUp()
        }
    }
    StatusBar {
        parent: window.statusItem
        anchors.fill: parent
        source: window.source
        writing: window.writing
        onToggleSource: window.source = !window.source
        onShortcuts: window.showSettings("shortcuts")
        onToggleTheme: window.toggleTheme()
    }

    Toast { id: notice; objectName: "notice"; onTriggered: action === qsTr("Restart") ? window.restart() : Workspace.acceptOffer() }
    Component {
        id: edit
        Prompt {
            required property string path
            editing: true
            heading: qsTr("Rename")
            acceptText: qsTr("Rename")
            onAccepted: name => {
                if (Workspace.rename(path,name)) close()
                else message = Workspace.error
            }
            onClosed: destroy()
        }
    }
    PopupMenu {
        id: actions
        objectName: "fileActions"
        property string path
        property bool agents
        readonly property bool folder: Workspace.tree.isFolder(path)
        readonly property bool apart: Workspace.tree.hidden.includes(path)
        // In a hidden folder everything is hidden already.
        readonly property bool hides: folder && (apart || agents && !Workspace.tree.isHidden(path))
        model: [
            {text: folder ? qsTr("New note") : qsTr("Open in new tab"), icon: folder ? "plus" : "note"},
            {text: qsTr("Rename"), icon: "pen", shortcut: "F2"},
            {text: qsTr("Move to folder…"), icon: "folder"},
            {text: qsTr("Copy path"), icon: "copy"},
            ...(hides ? [{text: apart ? qsTr("Show to agents") : qsTr("Hide from agents"), icon: apart ? "eye" : "hide", hides: true}] : []),
            {separator: true},
            {text: qsTr("Move to trash"), icon: "trash", danger: true}
        ]
        onTriggered: (index, choice) => {
            if (choice.hides) { window.hide(path, !apart); return }
            if (choice.danger) { window.remove(path); return }
            switch(index) {
            case 0:
                if (folder) Workspace.createNote(path)
                else { Workspace.tabs.open(path); window.showNotes() }
                break
            case 1: window.rename(path); break
            case 2: window.move(path); break
            case 3: Workspace.copyPath(path); break
            }
        }
    }
    PopupMenu {
        id: destinations
        objectName: "destinations"
        property string path
        model: prepared ? [""].concat(Array.from(Workspace.tree.directories).filter(
            dir => dir !== path && !dir.startsWith(path + "/"))).map(
            dir => ({text: dir || Workspace.folderName, icon: "folder", dir})) : []
        onTriggered: (index, choice) => Workspace.move(path, choice.dir)
    }

    // A key that writes another letter here still answers to its own.
    component Command: Shortcut {
        property string keys
        sequences: Keyboard.letters ? Keyboard.sequences(keys) : []
        // Windows reports such a key under both names, so it finds two of them.
        onActivatedAmbiguously: activated()
    }
    Command { keys: Settings.shortcuts.newNote; enabled: window.hasFolder; onActivated: Workspace.newNote() }
    Command { keys: Settings.shortcuts.settings; onActivated: window.mode === "settings" ? window.showNotes() : window.showSettings("general") }
    Command { keys: Settings.shortcuts.bold; enabled: view.editor.activeFocus; onActivated: view.editor.format("bold") }
    Command { keys: Settings.shortcuts.italic; enabled: view.editor.activeFocus; onActivated: view.editor.format("italic") }
    Command { keys: Settings.shortcuts.task; enabled: view.editor.activeFocus; onActivated: view.editor.toggleTask() }
    Command { keys: Settings.shortcuts.undo; enabled: view.editor.activeFocus; onActivated: view.editor.undo() }
    Command { keys: Settings.shortcuts.redo; enabled: view.editor.activeFocus; onActivated: view.editor.redo() }
    Shortcut { sequence: "Escape"; enabled: window.mode !== "notes"; onActivated: window.showNotes() }
    Command { keys: Settings.shortcuts.closeTab; onActivated: window.mode === "notes" ? Workspace.tabs.close(Workspace.tabs.current) : window.showNotes() }
    Command { keys: Settings.shortcuts.reopen; onActivated: { Workspace.tabs.reopen(); window.showNotes() } }
    Command { keys: Settings.shortcuts.nextTab; enabled: Workspace.tabs.count > 0; onActivated: {
        Workspace.tabs.current = (Workspace.tabs.current + 1) % Workspace.tabs.count
        window.showNotes()
    } }
    Command { keys: Settings.shortcuts.sidebar; enabled: window.hasFolder; onActivated: Settings.sidebarShown = !window.side }
    Command { keys: Settings.shortcuts.theme; onActivated: window.toggleTheme() }
    Command { keys: Settings.shortcuts.reading; enabled: window.writing; onActivated: window.reading = !window.reading }
    Command { keys: Settings.shortcuts.back; onActivated: { Workspace.tabs.back(); window.showNotes() } }
    Command { keys: Settings.shortcuts.forward; onActivated: { Workspace.tabs.forward(); window.showNotes() } }
    Command { keys: Settings.shortcuts.openFolder; onActivated: window.chooseFolder() }
    Command { keys: Settings.shortcuts.filter; enabled: window.hasFolder; onActivated: {
        window.showNotes()
        Settings.sidebarShown = true
        sidebar.focusSearch()
    } }
    Command { keys: Settings.shortcuts.quickOpen; enabled: window.hasFolder; onActivated: goTo.opened ? goTo.close() : goTo.open() }
    Command { keys: Settings.shortcuts.daily; enabled: window.hasFolder; onActivated: if (Workspace.openDaily()) window.showNotes() }
    Command { keys: Settings.shortcuts.links; enabled: window.hasFolder && window.writing; onActivated: window.linked = !window.linked }
}
