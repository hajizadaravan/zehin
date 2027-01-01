// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import QtQuick
import Zehin.App

QtObject {
    readonly property var rows: [
        {group:qsTr("Zehin"),key:"version",label:qsTr("Version %1").arg(Settings.version),
         hint:qsTr("A Markdown notebook for Linux and Windows"),kind:"action",action:qsTr("Source code")},
        {key:"license",label:qsTr("Mozilla Public License 2.0"),kind:"action",action:qsTr("Read license")},
        {group:qsTr("Libraries and fonts"),key:"qt",label:qsTr("Qt"),hint:qsTr("GNU Lesser General Public License 3.0"),kind:"action",action:qsTr("Read license")},
        {key:"crates",label:qsTr("Rust crates"),kind:"action",action:qsTr("View licenses")},
        {key:"archivo",label:qsTr("Archivo"),hint:qsTr("SIL Open Font License 1.1"),kind:"action",action:qsTr("Read license")},
        {key:"martian",label:qsTr("Martian Mono"),hint:qsTr("SIL Open Font License 1.1"),kind:"action",action:qsTr("Read license")}
    ]
}
