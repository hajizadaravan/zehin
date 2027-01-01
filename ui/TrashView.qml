// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import QtQuick
import QtQuick.Layouts
import Zehin.App

ShelfView {
    id: trash
    signal restored()
    title: qsTr("Trash")
    heading: qsTr("Deleted notes")
    summary: count ? qsTr("Items stay here until you empty the trash.") : qsTr("The trash is empty.")
    model: Workspace.deleted
    describe: row => qsTr("%1 · Deleted %2").arg(row.path).arg(row.date)
    read: row => Workspace.preview(row.id)
    onVisibleChanged: if (visible) {
        Workspace.reloadTrash()
        start()
    }
    onAccepted: if (Workspace.restore(item.id)) restored()
    onRemoved: confirm(false)

    function confirm(all: bool) {
        erase.ids = all ? Workspace.deleted.map(row => row.id) : [item.id]
        erase.heading = all ? qsTr("Empty trash?") : qsTr("Delete “%1” forever?").arg(item.name)
        erase.message = all ? qsTr("Everything in the trash will be permanently deleted. This cannot be undone.")
                            : qsTr("This cannot be undone.")
        erase.open()
    }
    tools: [
        Button {
            objectName: "emptyTrash"
            Layout.rightMargin: 12
            text: qsTr("Empty trash")
            enabled: trash.count > 0
            variant: "text"
            iconName: "trash"
            onClicked: trash.confirm(true)
        },
        Prompt {
            id: erase
            objectName: "erasePrompt"
            property list<string> ids
            destructive: true
            acceptText: qsTr("Delete forever")
            onAccepted: { Workspace.erase(ids); close() }
        }
    ]
    Button { text: qsTr("Restore"); variant: "primary"; onClicked: trash.accepted() }
    Button { text: qsTr("Delete forever"); variant: "danger"; onHighlight: true; onClicked: trash.confirm(false) }
}
