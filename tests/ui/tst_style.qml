// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import QtQuick
import QtTest
import Zehin

TestCase {
    name: "Style"

    function cleanup() {
        Style.theme = "system"
        Style.palette = "ink"
        Style.animation = "full"
    }

    function luminance(c) {
        function linear(n) {
            return n <= 0.04045 ? n / 12.92 : Math.pow((n + 0.055) / 1.055, 2.4)
        }
        return 0.2126 * linear(c.r) + 0.7152 * linear(c.g) + 0.0722 * linear(c.b)
    }

    function test_everyTextColourIsReadable() {
        for (const theme of ["day", "night"]) {
            Style.theme = theme
            for (const palette of ["ink", "bloom", "grey", "contrast", "system"]) {
                Style.palette = palette
                for (const fg of ["ink", "ink2", "ink3", "bad"]) {
                    for (const bg of ["page", "ground"]) {
                        const a = luminance(Style[fg]) + 0.05
                        const b = luminance(Style[bg]) + 0.05
                        verify(Math.max(a / b, b / a) >= 4.5, [theme, palette, fg, bg].join(" "))
                    }
                }
            }
        }
    }

    function test_theSignsOfCalloutsStandOut() {
        for (const theme of ["day", "night"]) {
            Style.theme = theme
            for (const palette of ["ink", "contrast", "system"]) {
                Style.palette = palette
                for (const sign of ["focus", "green", "amber", "violet", "bad", "ink3"]) {
                    const a = luminance(Style[sign]) + 0.05
                    const b = luminance(Style.page2) + 0.05
                    verify(Math.max(a / b, b / a) >= 4, [theme, palette, sign].join(" "))
                }
            }
        }
    }

    Rectangle { id: sample; color: Style.page }
    Component { id: frame; WindowFrame { width: 1100; height: 700 } }

    function test_windowFrame() {
        const window = createTemporaryObject(frame, null)
        verify(window !== null)
        tryCompare(window.contentItem, "height", window.height)
        verify(window.flags & Qt.FramelessWindowHint)
        compare(window.pageItem.x, Style.sidebar)
        compare(window.pageItem.y, Style.top)
        compare(window.pageItem.height, window.height - Style.top - Style.foot)
        compare(window.headerItem.x, Style.sidebar)
        compare(window.headerItem.width, window.width - Style.sidebar - 3 * Style.windowButton - Style.windowButtonGap)
        window.windowButtons = "left"
        compare(window.headerItem.x, Style.sidebar + 3 * Style.windowButton + Style.inset)
        window.windowButtons = "close:minimize,maximize"
        compare(window.headerItem.x, Style.sidebar + Style.windowButton + Style.inset)
        compare(window.headerItem.x + window.headerItem.width, window.width - 2 * Style.windowButton - Style.windowButtonGap)
        window.windowButtons = "appmenu:close"
        compare(window.headerItem.width, window.width - Style.sidebar - Style.windowButton - Style.windowButtonGap)
        window.windowButtons = "hidden"
        compare(window.headerItem.width, window.width - Style.sidebar)
        window.sidebarVisible = false
        window.statusVisible = false
        compare(window.pageItem.width, window.width)
        compare(window.pageItem.height, window.height - Style.top)
    }

    function test_themeSwitchHasNoAnimation() {
        Style.theme = "day"
        compare(sample.color, "#ffffff")
        Style.theme = "night"
        compare(sample.color, "#181b1e")
        Style.palette = "system"
        compare(sample.color, "#1a1b26")
        Style.theme = "system"
        compare(Style.night, Qt.styleHints.colorScheme === Qt.ColorScheme.Dark)
    }

    TextMetrics { id: metrics; text: "Kinozal" }

    function test_variableFonts() {
        compare(Style.textFamily, "Archivo")
        compare(Style.codeFamily, "Martian Mono")
        metrics.font = Style.type(20, 640, 100)
        const normal = metrics.advanceWidth
        metrics.font = Style.headingFont
        verify(metrics.advanceWidth > normal)
    }

    function test_animation() {
        compare([Style.fast, Style.normal, Style.slow], [80, 200, 320])
        Style.animation = "short"
        compare(Style.normal, 100)
        Style.animation = "none"
        compare([Style.fast, Style.normal, Style.slow, Style.toggleTime, Style.menuTime], [0, 0, 0, 0, 0])
    }
}
