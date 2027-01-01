// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import QtQuick
import Zehin.App

QtObject {
    id: daily
    property string folder: Workspace.dailyFolder
    property string format: Workspace.dailyFormat
    readonly property string language: Settings.language
    property var preview: ({path:"", error:""})
    onFolderChanged: refresh()
    onFormatChanged: refresh()
    onLanguageChanged: refresh()
    Component.onCompleted: refresh()
    function refresh() {
        preview = Workspace.dailyPreview(folder, format)
    }
    function reload() {
        folder = Workspace.dailyFolder
        format = Workspace.dailyFormat
        refresh()
    }
    function save() {
        if (!preview.error && (folder !== Workspace.dailyFolder || format !== Workspace.dailyFormat))
            Workspace.setDaily(folder, format)
    }
    readonly property var rows: [
        {key:"dailyFolder", label:qsTr("Folder"), kind:"daily",
         hint:qsTr("Leave this empty to keep daily notes in the main folder.")},
        {key:"dailyFormat", label:qsTr("Date format"), kind:"daily",
         hint:qsTr("Use YYYY for the year, MM for the month and DD for the day. Put words in brackets, as in [Journal] YYYY-MM-DD."),
         keywords:"Moment.js YYYY/MM/YYYY-MM-DD"},
        {key:"dailyReset", label:qsTr("Today’s note"), kind:"action", action:qsTr("Use defaults"),
         keywords:"Obsidian"}
    ]
}
