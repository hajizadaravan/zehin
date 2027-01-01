// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import QtQuick
import QtTest
import Zehin

// A button never takes the colour of what it lies on, whatever the pointer does.
Item {
    id: root
    width: 600
    height: 400

    Button { id: button; text: "Button" }
    Dropdown { id: box; y: 50; model: ["One", "Two"] }
    Banner { id: banner; y: 100; width: 500; text: "Text"; action: "First"; secondaryAction: "Second" }

    TestCase {
        name: "States"
        when: windowShown

        function cleanup() { Style.theme = "system"; Style.palette = "ink" }

        function light(c: color): real {
            const part = v => v <= 0.03928 ? v / 12.92 : Math.pow((v + 0.055) / 1.055, 2.4)
            return 0.2126 * part(c.r) + 0.7152 * part(c.g) + 0.0722 * part(c.b)
        }
        function apart(item: Item, ground: color, what: string) {
            const a = light(item.fill), b = light(ground)
            const ratio = (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05)
            verify(ratio > 1.05, `${what}, ${Style.theme}, ${Style.palette}: ${ratio.toFixed(2)}`)
        }
        function states(item: Item, ground: color, what: string) {
            for (const [over, down, state] of [[false, false, "at rest"], [true, false, "under the pointer"], [true, true, "pressed"]]) {
                item.over = over
                item.down = down
                apart(item, ground, what + " " + state)
            }
            item.over = item.down = false
        }
        function answers(item: Item): var {
            const found = []
            for (const child of item.children) {
                if (child.variant !== undefined && child.visible) found.push(child)
                else found.push(...answers(child))
            }
            return found
        }

        function test_nothingVanishes_data() {
            const rows = []
            for (const theme of ["day", "night"])
                for (const palette of ["ink", "bloom", "grey", "contrast", "system"])
                    rows.push({tag: theme + " " + palette, theme, palette})
            return rows
        }
        function test_nothingVanishes(data) {
            Style.theme = data.theme
            Style.palette = data.palette
            for (const variant of ["default", "primary", "danger"]) {
                button.variant = variant
                button.onHighlight = false
                states(button, Style.page, variant)
                button.onHighlight = true
                states(button, Style.link, variant + " on a lit row")
            }
            button.variant = "default"

            box.onHighlight = true
            states(box, Style.link, "list on a lit row")
            box.popup.hang(box, -1)
            apart(box, Style.link, "open list on a lit row")
            box.popup.close()
            tryCompare(box.popup, "visible", false)

            for (const neutral of [false, true]) {
                banner.neutral = neutral
                const found = answers(banner)
                compare(found.length, 2)
                for (const answer of found) states(answer, banner.color, answer.text + " on a banner")
            }
        }
    }
}
