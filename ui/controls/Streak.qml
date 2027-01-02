// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

pragma ComponentBehavior: Bound
import QtQuick

// Words on a strip of colour, row by row, and the ones that differ on black.
Item {
    id: streak
    property string plain
    // from, to, from, to, in the units of a string
    property var marks: []
    property int size: 16
    property int pitch: 26
    property color colour: Style.hot
    property color ink: Style.hotInk
    property bool struck: false
    // The first row goes on to the right edge, where a fold takes over.
    property bool lead: false
    readonly property int edge: 3
    // A narrow space on each side of a black word, so that it keeps off its neighbours.
    readonly property string room: "\u202f"
    readonly property string shown: {
        let out = "", at = 0
        for (let i = 0; i + 1 < marks.length; i += 2) {
            out += plain.slice(at, marks[i]) + room + plain.slice(marks[i], marks[i + 1]) + room
            at = marks[i + 1]
        }
        return out + plain.slice(at)
    }
    readonly property int count: Math.max(1, Math.round(words.contentHeight / pitch))

    implicitHeight: count * pitch
    height: implicitHeight
    Accessible.role: Accessible.StaticText
    Accessible.name: plain

    readonly property var rows: {
        void words.width
        void words.contentHeight
        // The words arrive in the field a moment after they change here.
        return words.length < shown.length ? [] : between(0, shown.length)
    }
    readonly property var badges: {
        const all = []
        for (let i = 0; rows.length && i + 1 < marks.length; i += 2)
            all.push(...between(marks[i] + i, marks[i + 1] + i + 2))
        return all
    }

    function between(from: int, to: int): var {
        const all = []
        let row = null
        for (let i = from; i <= to; ++i) {
            const at = words.positionToRectangle(i)
            const k = Math.round((at.y + at.height) / pitch) - 1
            if (!row || row.k !== k) {
                if (i === to && row) break
                row = {k: k, left: at.x, right: at.x}
                all.push(row)
            }
            row.left = Math.min(row.left, at.x)
            row.right = Math.max(row.right, at.x)
        }
        return all.filter(row => row.right > row.left)
    }
    function escaped(s: string): string {
        return s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/\n/g, "<br>")
    }

    Repeater {
        model: streak.rows
        Rectangle {
            required property var modelData
            required property int index
            x: modelData.left - streak.edge
            y: modelData.k * streak.pitch
            width: (streak.lead && index === 0 ? streak.width : modelData.right + streak.edge) - x
            height: streak.pitch
            color: streak.colour
        }
    }
    Repeater {
        model: streak.badges
        Rectangle {
            required property var modelData
            x: modelData.left
            y: modelData.k * streak.pitch + 3
            width: modelData.right - x
            height: streak.pitch - 6
            radius: Style.smallRadius
            color: streak.ink
        }
    }
    FontMetrics { id: metrics; font: words.font }
    TextEdit {
        id: words
        // A row is as high as the pitch, with the letters at its foot.
        y: -Math.round((streak.pitch - metrics.height) / 2)
        width: streak.width
        enabled: false
        readOnly: true
        activeFocusOnPress: false
        textFormat: TextEdit.RichText
        wrapMode: TextEdit.Wrap
        font: {
            const face = Style.type(streak.size, 450, 100)
            face.strikeout = streak.struck
            return face
        }
        color: streak.ink
        Accessible.ignored: true
        text: {
            let out = "", at = 0
            for (let i = 0; i + 1 < streak.marks.length; i += 2) {
                const from = streak.marks[i] + i, to = streak.marks[i + 1] + i + 2
                out += streak.escaped(streak.shown.slice(at, from)) + `<span style="color:${streak.colour}">`
                     + streak.escaped(streak.shown.slice(from, to)) + "</span>"
                at = to
            }
            return `<p style="margin:0;white-space:pre-wrap;line-height:${streak.pitch}px">${out}${streak.escaped(streak.shown.slice(at))}</p>`
        }
    }
}
