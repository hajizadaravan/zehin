// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import QtQuick
import "../icons.js" as Icons

Image {
    id: icon

    property string name
    property color color: Style.ink
    property int size: name === "logo" ? Style.logo : Style.icon

    source: name ? Icons.source(name, color, Style.hot) : ""
    sourceSize: Qt.size(size, size)
    width: size
    height: size
    fillMode: Image.PreserveAspectFit
    // A new colour takes a moment to draw. Until then the old one is better than a gap.
    retainWhileLoading: true
    Accessible.ignored: true
}
