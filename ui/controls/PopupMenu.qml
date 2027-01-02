// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Effects
import QtQuick.Layouts
import QtQuick.Shapes
import QtQuick.Templates as T

// The far end of a paper strip that starts at the place which was clicked and
// folds once on the way. The place has the colour of the strip while the menu
// is held by it.
T.Popup {
    id: menu

    property var model: []
    property int currentIndex: -1
    property int highlightedIndex: -1
    signal triggered(int index, var choice)
    // Measure before positioning the menu, and keep the model through the fade.
    property bool prepared: false

    property Item place
    // Where the pointer is inside the place, or -1 without one.
    property real at: -1
    readonly property Item held: visible && !leaving ? place : null
    property bool leaving: false
    // The list or page that carries the place. Scrolling it takes the menu away,
    // and so does a new size of the window.
    property Flickable carrier
    readonly property size space: T.Overlay.overlay ? Qt.size(T.Overlay.overlay.width, T.Overlay.overlay.height) : Qt.size(0, 0)
    onSpaceChanged: if (held) close()
    // The items get their places just before the first frame.
    onImplicitHeightChanged: if (held) join()
    // On top of the place, because there is no room below it.
    property bool over: false
    property real room: implicitHeight
    // Where the fold leaves the place, from the left edge of the menu, and how far it leans.
    property real from0
    property real from1
    property real lean
    property real unfolded: 1
    readonly property real lift: Style.moves ? (over ? 1 : -1) * Style.foldHeight * (1 - unfolded) : 0

    focus: true
    margins: Style.inset
    padding: Style.menuPadding
    // Include long names outside the viewport without making a button for every folder.
    FontMetrics { id: labels; font: Style.mediumFont }
    FontMetrics { id: keys; font: Style.keyFont }
    readonly property size extent: {
        if (!prepared) return Qt.size(0, 0)
        let widest = 0, total = 0
        for (let i = 0; i < model.length; ++i) {
            const row = model[i]
            if (row.separator) {
                total += Style.inset + Style.hairline
                continue
            }
            total += Style.field
            let w = Math.ceil(labels.advanceWidth(typeof row === "string" ? row : row.text ?? ""))
            if (row.icon) w += Style.menuGap + Style.smallIcon
            if (i === currentIndex || row.checked) w += Style.menuGap + Style.smallIcon
            else if (row.shortcut) w += Style.menuGap + Math.ceil(keys.advanceWidth(row.shortcut))
            widest = Math.max(widest, w)
        }
        return Qt.size(widest + 2 * Style.menuInset, total)
    }
    implicitWidth: Math.max(Style.menuWidth, extent.width + padding * 2)
    implicitHeight: extent.height + padding * 2
    height: Math.min(implicitHeight, room)
    closePolicy: T.Popup.CloseOnEscape | T.Popup.CloseOnPressOutside

    function hang(item: Item, pointer: real) {
        place = item
        at = pointer
        prepared = true
        join()
        open()
    }

    function join() {
        const space = T.Overlay.overlay
        let box = place.mapToItem(parent, 0, 0, place.width, place.height)
        carrier = null
        for (let item = place.parent; item; item = item.parent) {
            if (!item.clip)
                continue
            // Of a row that is half out of sight, only the visible part counts.
            const view = item.mapToItem(parent, 0, 0, item.width, item.height)
            const top = Math.max(box.top, view.top), left = Math.max(box.left, view.left)
            box = Qt.rect(left, top, Math.min(box.right, view.right) - left, Math.min(box.bottom, view.bottom) - top)
            carrier = carrier ?? item as Flickable
        }
        const frame = space.mapToItem(parent, Style.inset, Style.inset,
                                      space.width - 2 * Style.inset, space.height - 2 * Style.inset)
        const below = frame.bottom - box.bottom - Style.foldHeight
        const above = box.top - frame.top - Style.foldHeight
        over = implicitHeight > below && above > below
        room = Math.max(Style.field, over ? above : below)
        const last = frame.right - width
        const wanted = at >= 0 ? box.left + at - Style.menuReach : box.left <= last ? box.left : box.right - width
        const left = Math.round(Math.max(frame.left, Math.min(last, wanted)))
        x = left
        y = over ? box.top - Style.foldHeight - Math.min(implicitHeight, room) : box.bottom + Style.foldHeight
        from0 = Math.max(0, box.left - left)
        from1 = Math.max(from0, Math.min(width, box.right - left))
        // The strip leans towards the side where the menu goes on.
        lean = width - from1 >= Style.foldLean ? Style.foldLean : from0 >= Style.foldLean ? -Style.foldLean : 0
    }

    function move(step: int) {
        let index = highlightedIndex
        if (index < 0 && step < 0)
            index = 0
        for (let i = 0; i < model.length; ++i) {
            index = (index + step + model.length) % model.length
            if (!available(index))
                continue
            highlightedIndex = index
            scroll.positionViewAtIndex(index, ListView.Contain)
            return
        }
    }

    function available(index: int): bool {
        return index >= 0 && index < model.length && !model[index].separator && model[index].enabled !== false
    }

    function pick(index: int) {
        if (available(index)) {
            const choice = model[index]
            close()
            triggered(index, choice)
        }
    }

    onAboutToShow: {
        prepared = true
        leaving = false
        scroll.positionViewAtBeginning()
        highlightedIndex = currentIndex
    }
    onAboutToHide: leaving = true
    onClosed: prepared = false

    // The whole menu is there in the first frame and only settles into its place.
    enter: Transition {
        PropertyAction { property: "opacity"; value: 1 }
        NumberAnimation { target: menu; property: "unfolded"; from: 0; to: 1; duration: Style.menuTime; easing.type: Easing.OutQuint }
    }
    exit: Transition {
        NumberAnimation { property: "opacity"; from: 1; to: 0; duration: Style.fast }
    }

    Connections {
        target: menu.held ? menu.carrier : null
        function onContentXChanged() { menu.close() }
        function onContentYChanged() { menu.close() }
    }

    background: Item {
        // The shadow falls on what lies below the strip, not on the place it comes from.
        Item {
            x: -Style.shadowReach
            y: menu.over ? x : -Style.foldHeight
            width: parent.width + 2 * Style.shadowReach
            height: parent.height + Style.foldHeight + Style.shadowReach
            clip: true
            RectangularShadow {
                x: Style.shadowReach
                y: menu.lift - parent.y + Style.shadowOffset
                width: menu.width
                height: menu.height
                radius: Style.radius
                color: Style.shadow
                blur: Style.shadowBlur
            }
            RectangularShadow {
                x: Style.shadowReach
                y: menu.lift - parent.y + Style.hairline
                width: menu.width
                height: menu.height
                radius: Style.radius
                color: Style.edgeShadow
                blur: Style.gap
            }
        }
        Shape {
            id: fold
            visible: !!menu.place
            preferredRendererType: Shape.CurveRenderer
            readonly property real near: menu.over ? menu.height + Style.foldHeight : -Style.foldHeight
            readonly property real far: menu.over ? menu.height + menu.lift : menu.lift
            ShapePath {
                strokeWidth: -1
                fillColor: Style.link2
                PathPolyline {
                    path: [Qt.point(menu.from0, fold.near), Qt.point(menu.from1, fold.near),
                           Qt.point(menu.from1 + menu.lean, fold.far), Qt.point(menu.from0 + menu.lean, fold.far),
                           Qt.point(menu.from0, fold.near)]
                }
            }
        }
        Rectangle {
            y: menu.lift
            width: parent.width
            height: parent.height
            color: Style.link
            radius: Style.radius
            // Shadows need the graphics card.
            border.width: GraphicsInfo.api === GraphicsInfo.Software ? Style.hairline : 0
            border.color: Style.link2
        }
    }

    contentItem: ListView {
        id: scroll
        ScrollWheel { view: scroll }
        focus: true
        clip: true
        // Only now is the height limited to the room above or below the button.
        model: menu.visible ? menu.model : null
        currentIndex: -1
        keyNavigationEnabled: false
        cacheBuffer: 0
        reuseItems: true
        boundsBehavior: Flickable.StopAtBounds
        transform: Translate { y: menu.lift }
        Keys.onUpPressed: menu.move(-1)
        Keys.onDownPressed: menu.move(1)
        Keys.onReturnPressed: menu.pick(menu.highlightedIndex)
        Keys.onEnterPressed: menu.pick(menu.highlightedIndex)
        Keys.onSpacePressed: menu.pick(menu.highlightedIndex)

        delegate: Pressable {
            id: entry

            required property int index
            required property var modelData
            readonly property bool separator: !!modelData.separator
            readonly property bool selected: index === menu.currentIndex || !!modelData.checked
            readonly property bool lit: enabled && index === menu.highlightedIndex
            readonly property color danger: lit ? Style.bad : Style.badOnLink

            width: scroll.width
            implicitHeight: separator ? Style.inset + Style.hairline : Style.field
            horizontalPadding: Style.menuInset
            text: typeof modelData === "string" ? modelData : modelData.text ?? ""
            enabled: !separator && modelData.enabled !== false
            opacity: enabled || separator ? 1 : Style.disabledOpacity
            focusPolicy: Qt.NoFocus
            // A ListView can focus its first delegate even with key navigation off.
            Keys.forwardTo: [scroll]
            Accessible.role: separator ? Accessible.Separator : Accessible.MenuItem
            foreground: modelData.danger ? danger : Style.ink
            fill: lit ? Style.page : Style.clear
            corner: Style.smallRadius
            onHoveredChanged: {
                if (hovered && enabled)
                    menu.highlightedIndex = index
            }
            onClicked: menu.pick(index)

            Rectangle {
                anchors.verticalCenter: parent.verticalCenter
                width: parent.width
                height: Style.hairline
                color: Style.link2
                visible: entry.separator
            }

            contentItem: RowLayout {
                visible: !entry.separator
                spacing: Style.menuGap
                Icon {
                    name: entry.modelData.icon ?? ""
                    visible: name.length > 0
                    size: Style.smallIcon
                    color: entry.modelData.danger ? entry.danger : Style.ink2
                }
                Text {
                    Layout.fillWidth: true
                    elide: Text.ElideRight
                    text: entry.text
                    textFormat: Text.PlainText
                    color: entry.foreground
                    font: Style.mediumFont
                }
                Icon {
                    size: Style.smallIcon
                    name: "check"
                    visible: entry.selected
                }
                Text {
                    text: entry.modelData.shortcut ?? ""
                    visible: !entry.selected && text.length > 0
                    textFormat: Text.PlainText
                    color: Style.ink2
                    font: Style.keyFont
                }
            }
        }
    }
}
