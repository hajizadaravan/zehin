// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import QtQuick

// A row and what it stands for in the picture beside it. The strip between them
// is one sheet, so both ends glide to the next pair together.
QtObject {
    id: tie
    readonly property rect row: between(rowFrom, rowTo)
    readonly property rect mark: between(markFrom, markTo)
    property rect rowFrom
    property rect rowTo
    property rect markFrom
    property rect markTo
    property real way: 1
    readonly property real part: Style.moves && run.running ? way : 1

    function between(a: rect, b: rect): rect {
        return Qt.rect(a.x + (b.x - a.x) * part, a.y + (b.y - a.y) * part,
                       a.width + (b.width - a.width) * part, a.height + (b.height - a.height) * part)
    }
    function glide() {
        const from = row, seen = mark
        rowFrom = from
        markFrom = seen
        way = 0
        run.restart()
    }
    readonly property NumberAnimation run: NumberAnimation {
        target: tie
        property: "way"
        from: 0
        to: 1
        duration: Style.normal
        easing.type: Style.curve
    }
}
