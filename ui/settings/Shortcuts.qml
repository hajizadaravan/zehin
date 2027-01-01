// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import QtQuick
import Zehin.App

QtObject {
    readonly property var rows: Settings.commands.map(command => ({
        group: command.id === "filter" ? qsTr("Navigation")
             : command.id === "sidebar" ? qsTr("Appearance")
             : command.id === "newNote" ? qsTr("Writing") : "",
        key: command.id, label: command.name, kind: "key", sequence: command.key
    }))
}
