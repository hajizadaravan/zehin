// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import QtQuick

// The sheet that marks what is chosen, on its way from one item to the next.
// It is there only while it moves: at rest the chosen item draws itself.
Rectangle {
    id: glide
    property Item source
    property Item target
    readonly property bool going: Style.moves && run.running
    property real way: 1
    property rect start
    // Where the sheet may show, in the coordinates of its parent.
    property rect bounds: Qt.rect(0, 0, parent?.width ?? 0, parent?.height ?? 0)

    function place(item: Item): rect {
        const box = item.mapToItem(parent, 0, 0, item.width, item.height)
        const left = Math.max(bounds.left, box.left), top = Math.max(bounds.top, box.top)
        return Qt.rect(left, top, Math.max(0, Math.min(bounds.right, box.right) - left),
                       Math.max(0, Math.min(bounds.bottom, box.bottom) - top))
    }
    // Sets off from wherever the sheet is now.
    function go(item: Item) {
        if (item === target) return
        if (item && target) leave(going ? Qt.rect(x, y, width, height) : place(target), item)
        else rest(item)
    }
    function leave(from: rect, item: Item) {
        source = target
        target = item
        if (!Style.moves) return
        start = from
        way = 0
        follow()
        run.restart()
    }
    function rest(item: Item) {
        run.stop()
        source = null
        target = item
    }
    // The item can move too, so its place is looked up in every frame.
    function follow() {
        if (!target) return
        const end = place(target)
        x = start.x + (end.x - start.x) * way
        y = start.y + (end.y - start.y) * way
        width = start.width + (end.width - start.width) * way
        height = start.height + (end.height - start.height) * way
    }
    onWayChanged: follow()
    visible: going
    color: Style.page

    NumberAnimation {
        id: run
        target: glide
        property: "way"
        from: 0
        to: 1
        duration: Style.normal
        easing.type: Style.curve
    }
}
