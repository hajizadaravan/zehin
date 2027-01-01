// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import QtQuick
import QtTest
import Zehin
import Zehin.App

TestCase {
    name: "Settings"
    when: windowShown
    Component { id: app; Main { visible: true; mode: "settings" } }
    function test_searchFindsASetting() {
        const frame = createTemporaryObject(app, null)
        const page = findChild(frame, "settingsView")
        const input = findChild(frame, "settingsFilter")
        input.text = "brackets"
        tryCompare(page, "previewKey", "closeBrackets")
    }
    function test_previewShowsTheHoveredSetting() {
        const frame = createTemporaryObject(app, null)
        const page = findChild(frame, "settingsView")
        page.section = "text"
        waitForRendering(page)
        const row = findChild(page, "setting-lineHeight")
        verify(row !== null)
        mouseMove(row, 12, 15)
        tryCompare(page, "previewKey", "lineHeight")
    }
}
