// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import QtQuick

QtObject {
    readonly property var rows: [
        {group: qsTr("Opening"), key:"startup", label:qsTr("On startup"), kind:"drop",
         choices:[qsTr("Last open tabs"),qsTr("Empty note")], values:["tabs","empty"]},
        {key:"sameTab",label:qsTr("Open a note in"),kind:"segments",
         choices:[qsTr("New tab"),qsTr("Same tab")], values:[false,true]},
        {group:qsTr("Language"), key:"language",label:qsTr("Interface language"),kind:"drop",
         choices:[qsTr("System"),qsTr("English"),qsTr("Azerbaijani")],values:["system","en","az"]},
        {group:qsTr("Preferences"),key:"reset",label:qsTr("Reset all settings"),kind:"action",action:qsTr("Reset…"),
         hint:qsTr("Restore the original settings and shortcuts. Your notes stay as they are.")}
    ]
}
