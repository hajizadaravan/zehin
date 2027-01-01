// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

pragma ComponentBehavior: Bound
import QtQuick
import Zehin.App

// The keyboard in use, with the keys of a shortcut held down.
Item {
    id: board
    objectName: "keyboardPicture"
    property string shortcut
    readonly property bool narrow: width < 330
    readonly property int gap: narrow ? 2 : 3
    readonly property int tall: 26
    readonly property int low: 18
    // Keys move when the layout changes.
    readonly property var held: Keyboard.letters ? Keyboard.pressed(shortcut) : []
    // Every row is 15 letters wide, as on a real keyboard.
    readonly property var caps: {
        const mac = Keyboard.apple
        const letters = (first, count) => Array.from({length: count}, (_, i) => [String(first + i), "", 1])
        const functions = Array.from({length: 12}, (_, i) => ["f" + (i + 1), "F" + (i + 1), 12.5 / 12])
        const rows = [
            [["esc", mac ? "esc" : "Esc", 1.5], ...functions, mac ? ["", "", 1] : ["delete", "Del", 1]],
            [["41", "", 1], ...letters(2, 12), ["backspace", mac ? "delete" : "@back", 2]],
            [["tab", mac ? "tab" : "Tab", 1.5], ...letters(16, 12), ["43", "", 1.5]],
            [["", mac ? "caps" : "Caps", 1.75], ...letters(30, 11), ["enter", mac ? "return" : "Enter", 2.25]],
            [["shift", mac ? "shift" : "Shift", 2.25], ...letters(44, 10), ["", mac ? "shift" : "Shift", 2.75]],
            mac ? [["", "fn", 1], ["ctrl", "@control", 1], ["alt", "@option", 1.25], ["meta", "@command", 1.25],
                   ["space", "", 5], ["", "@command", 1.25], ["", "@option", 1.25]]
                : [["ctrl", "Ctrl", 1.5], ["meta", "Win", 1.25], ["alt", "Alt", 1.25],
                   ["space", "", 5.25], ["", "Alt", 1.25], ["", "Ctrl", 1.5]]
        ]
        const result = []
        const unit = (width + gap) / 15
        const add = (id, text, from, size, y, height) => {
            const x = Math.round(from * unit)
            result.push({id, text, x, y, width: Math.round((from + size) * unit) - gap - x, height})
        }
        let y = 0
        for (const row of rows) {
            const height = row === rows[0] ? low : tall
            let from = 0
            for (const [id, text, size] of row) {
                add(id, text, from, size, y, height)
                from += size
            }
            y += height + gap
        }
        y -= tall + gap
        const half = (tall - 2) / 2
        add("left", "@back", 12, 1, y + half + 2, half)
        add("up", "@up", 13, 1, y, half)
        add("down", "@dn", 13, 1, y + half + 2, half)
        add("right", "@fwd", 14, 1, y + half + 2, half)
        return result
    }
    implicitHeight: low + 5 * (tall + gap)
    Accessible.ignored: true
    Component.onCompleted: Keyboard.refresh()

    Repeater {
        model: board.caps
        Rectangle {
            id: cap
            required property var modelData
            readonly property var letter: Keyboard.letters[modelData.id]
            readonly property bool held: modelData.id && board.held.includes(modelData.id)
            readonly property color ink: held ? Style.page : Style.ink
            x: modelData.x
            y: modelData.y
            width: modelData.width
            height: modelData.height
            radius: Style.smallRadius
            color: held ? Style.ink : Style.page
            Behavior on color { ColorAnimation { duration: Style.normal; easing.type: Style.curve } }
            // Keys with two alphabets carry one letter in each corner.
            readonly property string latin: letter?.latin ?? ""
            readonly property int edge: board.narrow ? 2 : 4
            Label {
                visible: !!cap.latin
                x: cap.edge; y: 1
                text: cap.latin
                font: Style.type(board.narrow ? 8 : 10, 500, 100)
                color: cap.ink
            }
            Label {
                visible: !!text
                x: cap.latin ? parent.width - width - cap.edge : (parent.width - width) / 2
                y: cap.latin ? parent.height - height - 1 : (parent.height - height) / 2
                text: cap.letter?.text ?? (cap.modelData.text.startsWith("@") ? "" : cap.modelData.text)
                font: Style.type(board.narrow ? cap.letter && !cap.latin ? 10 : 8 : cap.letter && !cap.latin ? 11 : 10, 500, 100)
                color: cap.latin && !cap.held ? Style.ink2 : cap.ink
            }
            Icon {
                anchors.centerIn: parent
                visible: !!name
                name: cap.modelData.text.startsWith("@") ? cap.modelData.text.slice(1) : ""
                size: cap.height < 16 ? 10 : 12
                color: cap.ink
            }
        }
    }
}
