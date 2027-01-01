// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import QtQuick
import Zehin.App

ShelfView {
    id: drafts
    signal opened()
    signal finished()
    title: qsTr("Unsaved text")
    heading: qsTr("Text without a note")
    summary: count ? qsTr("Zehin closed before this text was saved, and its note was deleted or replaced.")
                   : qsTr("Everything has been dealt with.")
    model: Workspace.drafts
    onVisibleChanged: if (visible) start()
    onAccepted: if (Workspace.saveDraft(index)) opened()
    onRemoved: if (Workspace.trashDraft(index)) {
        if (count) start()
        else finished()
    }
    Button { text: qsTr("Save as a note"); variant: "primary"; onClicked: drafts.accepted() }
    Button { text: qsTr("Move to trash"); variant: "danger"; onHighlight: true; onClicked: drafts.removed() }
}
