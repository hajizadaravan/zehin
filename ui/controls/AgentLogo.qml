// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import QtQuick
import "../agents.js" as Agents
import "../icons.js" as Icons

// The logo of an agent in the colour of the text beside it. One without a logo here
// carries the hatch its lines have in the margin of a note.
Image {
    property string agent
    property color color: Style.ink2
    property int size: 14

    source: Agents.known(agent) ? Agents.source(agent, color) : Icons.source("hatch", color, color)
    sourceSize: Qt.size(size, size)
    width: size
    height: size
    fillMode: Image.PreserveAspectFit
    retainWhileLoading: true
    Accessible.ignored: true
}
