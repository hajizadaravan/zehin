// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts
import Zehin.App

ListView {
    id: tree
    ScrollWheel { view: tree }
    objectName: "folderTree"
    readonly property bool inNewTab: !Settings.sameTab
    property bool active: true
    signal selected()
    // The row a menu hangs from.
    property Item held
    signal fileActions(string path, Item place, real at)
    signal rename(string path)
    signal trashRequested(string path)

    function activate(path: string) {
        if (Workspace.tree.isFolder(path)) Workspace.tree.toggle(path)
        else if (path && Workspace.tabs.open(path,inNewTab)) tree.selected()
    }
    function openFirst() {
        for (let i=0;i<count;++i) {
            const path = Workspace.tree.pathAt(i)
            if (!Workspace.tree.isFolder(path)) { activate(path); return }
        }
    }
    // The row under the keyboard, while the list is being replaced.
    property string place
    property int placeRow: -1
    function keep() {
        placeRow = currentIndex
        place = Workspace.tree.pathAt(currentIndex)
    }
    // The open note, and whether its folder still has to unfold.
    property string note
    property bool hidden
    function follow() {
        if (note === Workspace.tabs.path) return
        note = Workspace.tabs.path
        const row = Workspace.tree.indexOf(note)
        hidden = row < 0
        if (row >= 0) currentIndex = row
    }
    function stay() {
        const path = hidden || !place ? note : place
        const row = Workspace.tree.indexOf(path)
        hidden = false
        currentIndex = row >= 0 ? row : Math.min(Math.max(placeRow,0),count - 1)
    }
    // The white row belongs to the open note. It glides from note to note, or comes
    // out of the page when the last one cannot be seen.
    property string marked
    function mark() {
        const path = active ? Workspace.tabs.path : ""
        const row = path ? rowOf(path) : null
        const from = sheet.target
        if (!Window.window?.visible) sheet.rest(row)
        else if (path === marked) {
            if (!sheet.going) sheet.rest(row)
            else if (row) sheet.target = row
        } else if (!row) {
            Qt.callLater(forget)
            return
        } else if (from && from.visible) sheet.go(row)
        else sheet.leave(Qt.rect(width, row.y, 0, row.height), row)
        marked = path
    }
    onActiveChanged: mark()
    // Its folder may still be about to open.
    function forget() {
        const target = active ? Workspace.tabs.path : ""
        if (marked === target) return
        marked = target
        sheet.rest(null)
    }
    Glide {
        id: sheet
        z: -1
        topLeftRadius: Style.radius
        bottomLeftRadius: Style.radius
    }

    // Opening a folder uncovers its rows: the ones below slide away from them, and
    // back over them when it closes. The list itself has its new form at once.
    property int folder: -1
    property int inside
    property real reach
    property real edge
    property real way: 1
    readonly property real ahead: Style.moves && slide.running ? 1 - way : 0
    function unfold(first: int, last: int, opens: bool) {
        folder = -1
        if (!Style.moves || first === 0) return
        let height = 0
        for (let i = first; i <= last && height < tree.height; ++i)
            height += Workspace.tree.isFolder(Workspace.tree.pathAt(i)) ? Style.row : Style.row - Style.gap
        reach = opens ? -height : height
        inside = opens ? last - first + 1 : 0
        folder = first - 1
        const row = itemAtIndex(folder)
        if (!row) { folder = -1; return }
        edge = row.y + row.height
        way = 0
        slide.restart()
    }
    NumberAnimation {
        id: slide
        target: tree
        property: "way"
        from: 0
        to: 1
        duration: Style.normal
        easing.type: Style.curve
    }
    // Rows that are gone stay until the ones below have covered them.
    remove: Transition { enabled: Style.moves; PauseAnimation { duration: Style.normal } }

    function rowOf(path: string): Item {
        forceLayout()
        return itemAtIndex(Workspace.tree.indexOf(path))
    }
    function menu() {
        if (currentItem) fileActions(Workspace.tree.pathAt(currentIndex),currentItem,(currentItem as Pressable).leftPadding + Style.menuReach)
    }
    model: Workspace.tree
    clip: true
    cacheBuffer: 0
    reuseItems: true
    boundsBehavior: Flickable.StopAtBounds
    highlightMoveDuration: 0
    highlightMoveVelocity: -1
    activeFocusOnTab: true
    Accessible.role: Accessible.Tree
    Accessible.name: qsTr("Notes and folders")
    Keys.onReturnPressed: activate(Workspace.tree.pathAt(currentIndex))
    Keys.onEnterPressed: activate(Workspace.tree.pathAt(currentIndex))
    Keys.onSpacePressed: activate(Workspace.tree.pathAt(currentIndex))
    Keys.onPressed: event => {
        const path = Workspace.tree.pathAt(currentIndex)
        if (!path) return
        if (event.key === Qt.Key_F2) rename(path)
        else if (event.key === Qt.Key_Delete) trashRequested(path)
        else if (event.key === Qt.Key_Menu || (event.key === Qt.Key_F10 && event.modifiers & Qt.ShiftModifier)) menu()
        else if (event.key === Qt.Key_Right && Workspace.tree.isFolder(path)) {
            if (!Workspace.tree.expanded(path)) Workspace.tree.toggle(path)
            else incrementCurrentIndex()
        } else if (event.key === Qt.Key_Left) {
            if (Workspace.tree.isFolder(path) && Workspace.tree.expanded(path)) Workspace.tree.toggle(path)
            else if (path.includes("/")) currentIndex = Workspace.tree.indexOf(path.slice(0,path.lastIndexOf("/")))
        } else return
        event.accepted = true
    }
    Connections { target: Workspace.tabs; function onCurrentChanged() { tree.follow(); tree.mark() } }
    Connections {
        target: Workspace.tree
        function onModelAboutToBeReset() { tree.keep() }
        function onRowsAboutToBeInserted() { tree.keep() }
        function onRowsAboutToBeRemoved(parent: var, first: int, last: int) { tree.keep(); tree.unfold(first, last, false) }
        function onRowsInserted(parent: var, first: int, last: int) { tree.unfold(first, last, true) }
        function onRebuilt() { tree.stay(); tree.mark() }
    }
    Label {
        visible: tree.count === 0
        x: 8
        y: 10
        width: parent.width - 16
        color: Style.ink3
        text: qsTr("No notes yet")
    }
    delegate: Pressable {
        id: row
        required property int index
        required property string path
        required property string name
        required property bool isFolder
        required property bool expanded
        required property int depth
        required property int childCount
        required property bool apart
        required property bool outdated
        readonly property bool selected: tree.active && path === Workspace.tabs.path
        // Rows under the edge are uncovered or covered as it passes.
        readonly property bool moving: tree.ahead > 0 && tree.folder >= 0
        readonly property bool below: moving && index > tree.folder + tree.inside
        readonly property bool under: moving && (index < 0 || (index > tree.folder && !below))
        readonly property real seen: tree.edge + (tree.inside ? tree.reach * (tree.ahead - 1) : tree.reach * tree.ahead) - y
        opacity: under ? Math.max(0, Math.min(1, seen / height * 2.5 - 1.5)) : 1
        transform: Translate { y: row.below ? tree.reach * tree.ahead : 0 }
        width: tree.width
        height: isFolder ? Style.row : Style.row - Style.gap
        text: name
        focusPolicy: Qt.NoFocus
        leftPadding: (isFolder ? 4 : 23) + 14 * Math.max(0,depth - (isFolder ? 0 : 1))
        rightPadding: 12
        Accessible.role: Accessible.TreeItem
        Accessible.expanded: expanded
        Accessible.description: [apart ? qsTr("Hidden from agents") : "", outdated ? qsTr("Has outdated sentence") : ""].filter(s => s).join(" · ")
        Accessible.selected: selected
        foreground: selected || hovered || tree.held === row ? Style.ink : Style.ink2
        fill: tree.held === row ? Style.link : selected ? sheet.going && sheet.target === row ? Style.clear : Style.page : down ? Style.ground3 : hovered ? Style.ground2 : Style.clear
        background: Rectangle { color: row.fill; topLeftRadius: Style.radius; bottomLeftRadius: Style.radius }
        contentItem: RowLayout {
            spacing: 5
            Icon {
                visible: row.isFolder
                readonly property bool turning: row.moving && row.index === tree.folder
                name: row.expanded && !turning ? "down" : "chev"
                rotation: turning ? 90 * (tree.inside ? 1 - tree.ahead : tree.ahead) : 0
                size: Style.chevron
                color: Style.ink3
            }
            Label {
                Layout.fillWidth: true
                text: row.name
                color: row.foreground
                font: row.isFolder ? Style.buttonFont : row.selected ? Style.type(13,600,100) : Style.bodyFont
            }
            Icon { objectName: "apart"; visible: row.apart; name: "hide"; size: Style.smallIcon; color: Style.ink3 }
            Rectangle {
                objectName: "outdatedDot"
                visible: !row.isFolder && row.outdated
                Layout.preferredWidth: 8
                Layout.preferredHeight: 8
                color: Style.hot
            }
            Label {
                visible: row.isFolder
                text: String(row.childCount)
                font: Style.smallFont
                color: Style.ink3
            }
        }
        FocusRing { anchors.margins: 0; visible: tree.activeFocus && row.ListView.isCurrentItem }
        onClicked: {
            const target = path
            tree.currentIndex = index
            tree.forceActiveFocus()
            tree.activate(target)
            if (Workspace.tree.isFolder(target)) tree.currentIndex = Workspace.tree.indexOf(target)
        }
        TapHandler {
            acceptedButtons: Qt.RightButton
            onPressedChanged: if (pressed) tree.fileActions(row.path,row,point.position.x)
        }
        Pressable.Hint { text: row.path; wanted: row.hovered && row.contentItem.implicitWidth > row.availableWidth }
    }
}
