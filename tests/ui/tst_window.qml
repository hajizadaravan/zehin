// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import QtQuick
import QtTest
import Zehin
import Zehin.App

TestCase {
    name: "Window"
    Component { id: app; Main {} }
    function test_emptyWorkspace() {
        const frame = createTemporaryObject(app, null)
        verify(frame !== null)
        compare(Workspace.tabs.current, -1)
        compare(Workspace.tree.count, 0)
    }
}
