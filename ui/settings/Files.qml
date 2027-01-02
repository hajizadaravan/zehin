// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import QtQuick
import Zehin.App

QtObject {
    readonly property var rows: [
        {group:qsTr("Location"),key:"folder",label:qsTr("Notes folder"),hint:Workspace.folder || qsTr("No folder open"),
         kind:"action",action:qsTr("Choose folder…")},
        {key:"beside",label:qsTr("New notes"),kind:"drop",choices:[qsTr("Beside the open note"),qsTr("In the main folder")],values:[true,false]},
        {group:qsTr("Second brain"),key:"places",label:qsTr("Places and agents"),disabled:!Workspace.folder,
         hint:qsTr("Choose which agents may read this folder. They get a note about you and one with your rules."),
         kind:"action",action:qsTr("Set up…")},
        {key:"hidden",label:qsTr("Hidden from agents"),disabled:!Workspace.folder,
         hint:Workspace.tree.hidden.join(", ") || qsTr("Agents can find every folder."),
         kind:"action",action:qsTr("Choose folders…")},
        {key:"agentReview",setting:"reviewEnabled",memory:true,label:qsTr("Let agents report contradictions"),
         disabled:!Workspace.memory.active,
         hint:Workspace.memory.active
             ? qsTr("Agents may flag sentences that disagree with another note. Key comparisons stay on.")
             : qsTr("Turn on a second brain for this folder to change this setting.")},
        {group:qsTr("Outside changes"),key:"takeOutsideChanges",label:qsTr("Take outside changes"),
         hint:qsTr("Update open notes when another app edits them. Zehin also checks before saving.")},
        {group:qsTr("Deleting"),key:"askBeforeDeleting",label:qsTr("Ask before deleting"),hint:qsTr("Confirm before moving a note or folder to the trash.")}
    ]
}
