// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import QtQuick

// A line of text with its conflicting sentence in yellow and differing words in black.
Text {
    id: label
    property string plain
    property int from: 0
    property int to: 0
    // Flat UTF-16 pairs: [from0, to0, from1, to1, ...]
    property var parts: []
    property bool highlighted: false
    property real lineSpacing: 1.5

    function escaped(s: string): string {
        return s.replace(/&/g, "&amp;")
                .replace(/</g, "&lt;")
                .replace(/>/g, "&gt;")
                .replace(/"/g, "&quot;")
    }

    textFormat: Text.RichText
    wrapMode: Text.Wrap
    font: Style.type(14, 450, 100)
    lineHeight: lineSpacing
    color: Style.ink
    Accessible.name: plain
    text: {
        const len = plain.length
        const a = Math.max(0, Math.min(len, from))
        const b = Math.max(a, Math.min(len, to))
        if (b <= a)
            return escaped(plain)
        const bg = highlighted ? Style.hot2 : Style.hot
        const fg = Style.hotInk
        let out = escaped(plain.slice(0, a))
        out += `<span style="background-color:${bg};color:${fg};">`
        let at = a
        const list = parts ?? []
        for (let i = 0; i + 1 < list.length; i += 2) {
            const p0 = Math.max(at, Math.min(b, list[i]))
            const p1 = Math.max(p0, Math.min(b, list[i + 1]))
            if (p1 <= p0) continue
            if (p0 > at) out += escaped(plain.slice(at, p0))
            out += `<span style="background-color:${fg};color:${bg};font-weight:600;">\u2009${escaped(plain.slice(p0, p1))}\u2009</span>`
            at = p1
        }
        if (at < b) out += escaped(plain.slice(at, b))
        out += "</span>"
        if (b < len) out += escaped(plain.slice(b))
        return out
    }
}
