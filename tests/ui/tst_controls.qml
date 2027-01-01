// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

import QtQuick
import QtTest
import Zehin

Item {
    id: scene
    width: 640
    height: 480

    Column {
        x: 20
        y: 20
        Item { id: start }
        IconButton { id: icon; name: "plus"; text: "New" }
        Button { id: button; text: "Save" }
        Toggle { id: toggle }
        Segmented { id: segments; model: ["Day", "Night"] }
        ValueSlider { id: slider; from: 1.4; to: 1.95; stepSize: 0.05 }
        Dropdown { id: dropdown; model: ["Archivo", "System"] }
        TextInputLine { id: field }
        Banner { id: banner; text: "Folder moved"; action: "Retry"; secondaryAction: "Close" }
    }

    PopupMenu {
        id: menu
        x: 260
        y: 40
        model: [{ text: "Rename" }, { separator: true }, { text: "Move", enabled: false }, { text: "Trash" }]
    }

    Dropdown {
        id: recent
        x: 20
        anchors.bottom: parent.bottom
        model: ["Notes", "A project with a very long name · Şəki, Azərbaycan"]
    }
    Component { id: withTip; IconButton { x: 280; y: 300; name: "plus"; text: "New note" } }
    Toast { id: toast }
    SignalSpy { id: clicks; target: icon; signalName: "clicked" }
    SignalSpy { id: saves; target: button; signalName: "clicked" }
    SignalSpy { id: accepts; target: field; signalName: "accepted" }
    SignalSpy { id: actions; target: banner; signalName: "triggered" }
    SignalSpy { id: picks; target: menu; signalName: "triggered" }

    TestCase {
        name: "Controls"
        when: windowShown

        function init() {
            Style.animation = "none"
            start.forceActiveFocus()
        }

        function tabTo(control) {
            keyClick(Qt.Key_Tab)
            verify(control.activeFocus)
            const ring = findChild(control, "focusRing")
            verify(ring.visible)
            compare(ring.border.width, 2)
            compare(ring.border.color, Style.focus)
        }

        function test_controlsWorkFromTheKeyboard() {
            tabTo(icon)
            keyClick(Qt.Key_Space)
            keyClick(Qt.Key_Return)
            compare(clicks.count, 2)
            tabTo(button)
            keyClick(Qt.Key_Space)
            keyClick(Qt.Key_Enter)
            compare(saves.count, 2)
            tabTo(toggle)
            keyClick(Qt.Key_Space)
            verify(toggle.checked)
            keyClick(Qt.Key_Return)
            verify(!toggle.checked)
            tabTo(segments.itemAt(0))
            tabTo(segments.itemAt(1))
            keyClick(Qt.Key_Space)
            compare(segments.currentIndex, 1)
            keyClick(Qt.Key_Left)
            compare(segments.currentIndex, 0)
            keyClick(Qt.Key_Return)
            compare(segments.currentIndex, 0)
            keyClick(Qt.Key_Tab)
            tabTo(slider)
            tabTo(dropdown)
            keyClick(Qt.Key_Space)
            tryVerify(() => dropdown.popup.opened)
            compare(dropdown.popup.y, dropdown.height + Style.foldHeight)
            keyClick(Qt.Key_Down)
            keyClick(Qt.Key_Return)
            compare(dropdown.currentIndex, 1)
            tryVerify(() => !dropdown.popup.visible)
            tabTo(field)
            field.text = "ə ı ö ğ ş ç İ 👩‍🚀 e\u0301"
            keyClick(Qt.Key_Space)
            keyClick(Qt.Key_Return)
            compare(accepts.count, 1)
            compare(field.text, "ə ı ö ğ ş ç İ 👩‍🚀 e\u0301 ")
            keyClick(Qt.Key_Tab)
            keyClick(Qt.Key_Return)
            keyClick(Qt.Key_Tab)
            keyClick(Qt.Key_Space)
            compare(actions.count, 2)
            compare(actions.signalArguments[0][0], 0)
            compare(actions.signalArguments[1][0], 1)
        }

        function test_dropdownFitsLongLabelsAndOpensAbove() {
            mouseClick(recent)
            tryCompare(recent.popup, "opened", true)
            verify(recent.popup.implicitWidth > Style.menuWidth)
            compare(recent.popup.y + recent.popup.height, -Style.foldHeight)
            keyClick(Qt.Key_Down)
            keyClick(Qt.Key_Space)
            compare(recent.currentIndex, 1)
            tryCompare(recent.popup, "visible", false)
        }

        function test_tooltipWaitsOnFirstHoverAndFadesOnExit() {
            Style.animation = "full"
            mouseMove(scene, 580, 440)
            const control = createTemporaryObject(withTip, scene)
            verify(!findChild(control, "buttonTip"))
            mouseMove(control)
            const tip = findChild(control, "buttonTip")
            verify(tip)
            compare(tip.parent, control)
            compare(tip.text, control.text)
            verify(!tip.visible)
            tryCompare(tip, "opened", true)
            control.shortcutText = "Ctrl+N"
            compare(tip.shortcutText, "Ctrl+N")
            mouseMove(scene, 580, 440)
            verify(tip.visible)
            tryCompare(tip, "visible", false)
        }

        function test_toastDoesNotTakeFocus() {
            field.forceActiveFocus()
            toast.timeout = 100
            toast.show("Saved", "Undo")
            tryCompare(toast, "opened", true)
            verify(field.activeFocus)
            toast.show("Saved again")
            compare(toast.action, "")
            tryCompare(toast, "visible", false)
            verify(field.activeFocus)
        }

        function test_sliderStepsAndClamps() {
            slider.value = 0
            compare(slider.value, slider.from)
            slider.forceActiveFocus()
            keyClick(Qt.Key_Right)
            fuzzyCompare(slider.value, 1.45, 0.00001)
            keyClick(Qt.Key_Left)
            keyClick(Qt.Key_Left)
            compare(slider.value, slider.from)
            slider.value = 5
            keyClick(Qt.Key_Right)
            compare(slider.value, slider.to)
            mouseClick(slider, 78, 12)
            fuzzyCompare(slider.value, 1.65, 0.00001)
        }

        function test_menuClosesOnEscapeAndOutsideClick() {
            menu.open()
            tryCompare(menu, "opened", true)
            keyClick(Qt.Key_Escape)
            tryCompare(menu, "visible", false)
            menu.open()
            tryCompare(menu, "opened", true)
            mouseClick(scene, 560, 210)
            tryCompare(menu, "visible", false)
            compare(picks.count, 0)
        }

        function test_menuSkipsUnavailableItems() {
            menu.open()
            tryCompare(menu, "opened", true)
            keyClick(Qt.Key_Down)
            keyClick(Qt.Key_Down)
            keyClick(Qt.Key_Return)
            tryCompare(menu, "visible", false)
            compare(picks.count, 1)
            compare(picks.signalArguments[0][0], 3)
        }
    }
}
