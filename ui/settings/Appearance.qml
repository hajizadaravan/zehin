// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import QtQuick
import Zehin.App

QtObject {
    id: page
    // How fast things moved before animations were turned off.
    property string speed: "full"
    function remember() { if (Settings.animation !== "none") speed = Settings.animation }
    Component.onCompleted: remember()
    property Connections memory: Connections {
        target: Settings
        function onChanged() { page.remember() }
    }
    readonly property var rows: [
        {group:qsTr("Colours"),key:"theme", label:qsTr("Day and night"), kind:"theme",
         choices:[qsTr("Day"),qsTr("Night"),qsTr("System")],values:["day","night","system"]},
        {key:"palette", label:qsTr("Palette"),kind:"palette",
         choices:[qsTr("Ink"),qsTr("Bloom"),qsTr("Grey"),qsTr("High contrast"),qsTr("System")],
         values:["ink","bloom","grey","contrast","system"]},
        {group:qsTr("Motion"),key:"animation",label:qsTr("Animations"),hint:qsTr("Things slide and fade as they open, close and change"),
         off:"none",on:() => page.speed},
        {key:"animationSpeed",setting:"animation",label:qsTr("Speed"),kind:"segments",
         choices:[qsTr("Normal"),qsTr("Fast")],values:["full","short"]},
        {group:qsTr("Scrolling"),key:"smoothScrolling",label:qsTr("Smooth scrolling")},
        {key:"scrollSpeed",label:qsTr("Scroll speed"),kind:"slider",min:0.5,max:3,step:0.1,unit:"×"},
        {group:qsTr("Window"),key:"density",label:qsTr("Row spacing"),hint:qsTr("In the folder tree"),kind:"segments",
         choices:[qsTr("Compact"),qsTr("Normal"),qsTr("Airy")],values:[26,30,35]},
        {key:"sidebarWidth",label:qsTr("Sidebar width"),kind:"slider",min:200,max:300},
        {key:"toolbar",label:qsTr("Toolbar"),hint:qsTr("Formatting and note actions")},
        {key:"statusBar",label:qsTr("Status bar"),hint:qsTr("Word count, reading time and file path")},
        {key:"titleButtons",label:qsTr("Window buttons"),hint:qsTr("System puts them where your other windows have them"),kind:"segments",
         choices:[qsTr("System"),qsTr("Right"),qsTr("Left"),qsTr("Hidden")],values:["system","right","left","hidden"]}
    ]
}
