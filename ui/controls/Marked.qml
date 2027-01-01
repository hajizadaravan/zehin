// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import QtQuick

// Text in which the letters somebody looked for stand out. The font fixes its
// own weight, so bold would change nothing here.
Label {
    id: label
    property string plain
    // from, to, from, to, in the units of a string
    property var marks: []
    property color strong: Style.ink

    function escaped(s: string): string {
        return s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;")
    }
    textFormat: Text.StyledText
    Accessible.name: plain
    text: {
        let result = "", at = 0
        for (let i = 0; i + 1 < marks.length; i += 2) {
            result += escaped(plain.slice(at, marks[i])) + `<u><font color="${strong}">`
                    + escaped(plain.slice(marks[i], marks[i + 1])) + "</font></u>"
            at = marks[i + 1]
        }
        return result + escaped(plain.slice(at))
    }
}
