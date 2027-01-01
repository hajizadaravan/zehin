// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import QtQuick
import QtTest
import Zehin
import Zehin.App

TestCase {
    name: "Banners"
    Component { id: app; Main {} }
    function test_noWarningWithoutAFolder() {
        const frame = createTemporaryObject(app, null)
        compare(findChild(frame, "problem").text, "")
        compare(Workspace.deleted.length, 0)
    }
}
