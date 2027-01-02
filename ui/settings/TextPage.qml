// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import QtQuick
import Zehin.App

QtObject {
    readonly property var rows: [
        {group:qsTr("Text"),key:"fontFamily",label:qsTr("Font"),kind:"segments",
         choices:[qsTr("Archivo"),qsTr("System"),qsTr("Monospace")],values:["archivo","system","mono"]},
        ...(Settings.mathFaces ? [{key:"mathFace",label:qsTr("Formulas"),kind:"segments",
          choices:["Zehin",qsTr("Classic")],values:["zehin","classic"]}] : []),
        {key:"bodySize",label:qsTr("Size"),kind:"slider",min:13,max:21},
        {key:"lineHeight",label:qsTr("Line height"),kind:"slider",min:1.4,max:1.95,step:0.05,unit:""},
        {key:"lineWidth",label:qsTr("Line width"),kind:"slider",min:500,max:800,step:10},
        {key:"paragraphGap",label:qsTr("Paragraph gap"),kind:"slider",min:0,max:16},
        {group:qsTr("Headings and code"),key:"headings",label:qsTr("Heading width"),kind:"segments",
         choices:[qsTr("Wide"),qsTr("Normal"),qsTr("Narrow")],values:["wide","normal","narrow"]},
        {key:"codeSize",label:qsTr("Code size"),kind:"slider",min:11,max:17,step:0.5}
    ]
}
