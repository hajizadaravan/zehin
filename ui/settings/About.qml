// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import QtQuick
import Zehin.App

QtObject {
    readonly property string updateHint: {
        switch (Updates.state) {
        case Updates.Checking: return qsTr("Checking GitHub for a newer version…")
        case Updates.Empty: return qsTr("No releases are available yet.")
        case Updates.Current: return qsTr("Zehin is up to date.")
        case Updates.Available: return qsTr("Version %1 is available. You can keep writing while it installs.").arg(Updates.version)
        case Updates.Manual: return qsTr("Version %1 is available. This installation needs a manual update.").arg(Updates.version)
        case Updates.Downloading: return qsTr("Downloading version %1…").arg(Updates.version)
        case Updates.Installing: return qsTr("Verifying and installing version %1…").arg(Updates.version)
        case Updates.Installed: return qsTr("Version %1 is installed. Restart Zehin when you’re ready.").arg(Updates.version)
        case Updates.Changed: return qsTr("Zehin was updated while this window was open. Restart it to use the new version.")
        case Updates.Limited: return qsTr("GitHub has limited requests. Try again after %1.").arg(Updates.retryAt.toLocaleString(Qt.locale(), Locale.ShortFormat))
        case Updates.NetworkError: return qsTr("Could not get the update from GitHub. Try again later.")
        case Updates.Untrusted: return qsTr("The signature did not match. Zehin kept your current version.")
        case Updates.Incompatible: return qsTr("The new version could not run on this computer. Zehin kept your current version.")
        case Updates.Failed: return qsTr("Could not install the update. Check disk space and write permissions.")
        default: return qsTr("Checks GitHub without sending your notes.")
        }
    }
    readonly property bool busy: Updates.state === Updates.Checking || Updates.state === Updates.Downloading
                                 || Updates.state === Updates.Installing
    readonly property var rows: [
        {group:qsTr("Zehin"),key:"version",label:qsTr("Version %1").arg(Settings.version),
         hint:Settings.version.endsWith("-alpha") ? qsTr("Alpha release. Keep a backup of your notes.")
              : qsTr("A Markdown notebook for Linux and Windows"),kind:"action",action:qsTr("Source code")},
        {key:"license",label:qsTr("Mozilla Public License 2.0"),kind:"action",action:qsTr("Read license")},
        {group:qsTr("Updates"),key:"updates",label:qsTr("Zehin updates"),keywords:qsTr("Check for updates"),hint:updateHint,kind:"action",
         disabled:busy,action:Updates.replaced ? qsTr("Restart Zehin") : busy ? qsTr("Please wait…")
             : Updates.state === Updates.Available ? qsTr("Install update")
             : Updates.state === Updates.Manual ? qsTr("View release") : qsTr("Check for updates")},
        {key:"automaticUpdates",label:qsTr("Automatic updates"),disabled:!Updates.supported,
         hint:Updates.supported ? qsTr("Check once a day and install signed updates for the next launch.")
                                : qsTr("This copy is updated the same way it was installed.")},
    ].concat(Reports.supported ? [
        {group:qsTr("Error reports"),key:"errorReports",label:qsTr("Send error reports without asking"),
         hint:qsTr("After a crash, Zehin sends the error and a few facts about your system. Your notes and their names are never in it.")},
        {key:"reportExample",label:qsTr("What a report contains"),kind:"action",action:qsTr("Show an example")}
    ] : [], [
        {group:qsTr("Libraries and fonts"),key:"qt",label:qsTr("Qt"),hint:qsTr("GNU Lesser General Public License 3.0"),kind:"action",action:qsTr("Read license")},
        {key:"crates",label:qsTr("Rust crates"),kind:"action",action:qsTr("View licenses")},
        {key:"archivo",label:qsTr("Archivo"),hint:qsTr("SIL Open Font License 1.1"),kind:"action",action:qsTr("Read license")},
        {key:"martian",label:qsTr("Martian Mono"),hint:qsTr("SIL Open Font License 1.1"),kind:"action",action:qsTr("Read license")}
    ])
}
