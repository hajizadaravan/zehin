// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import QtQuick

QtObject {
    readonly property var rows: [
        {group:qsTr("Markdown"),key:"markers",label:qsTr("Show markers"),hint:qsTr("For example, **bold** or # Heading"),
         kind:"segments",choices:[qsTr("On the current line"),qsTr("Always")],values:["cursor","always"]},
        {key:"closeBrackets",label:qsTr("Close brackets"),hint:qsTr("Insert the matching bracket as you type")},
        {group:qsTr("Writing"),key:"centerCursor",label:qsTr("Keep the current line centred"),hint:qsTr("The page moves as you write")},
        {key:"authorMarks",label:qsTr("Show who wrote a line"),hint:qsTr("Mark lines written by an agent in the margin")},
        {group:qsTr("Code blocks"),key:"lineNumbers",label:qsTr("Line numbers")},
        {key:"tabSize",label:qsTr("Tab key"),kind:"segments",choices:[qsTr("2 spaces"),qsTr("4 spaces")],values:[2,4]}
    ]
}
