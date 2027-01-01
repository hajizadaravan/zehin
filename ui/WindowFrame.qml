// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

pragma ComponentBehavior: Bound
import QtQuick

Window {
    id: frame

    // "right", "left", "hidden", or which ones on both sides: "close:minimize,maximize".
    property string windowButtons: "right"
    readonly property var sides: Style.buttonSides(windowButtons)
    property string folderName: title
    property bool showBrand: true
    property bool sidebarVisible: true
    property bool statusVisible: true
    // The sidebar slides out from the left edge and pushes the page. The page has
    // its new size at once, so the text is laid out only one time. `lag` is how far
    // its left edge still looks away from where it is.
    property real drawer: sidebarVisible ? 1 : 0
    Behavior on drawer {
        enabled: frame.visible
        NumberAnimation { duration: Style.slow; easing.type: Style.curve }
    }
    readonly property real shown: Style.moves ? drawer : sidebarVisible ? 1 : 0
    readonly property bool sliding: shown !== (sidebarVisible ? 1 : 0)
    readonly property real lag: Style.sidebar * (shown - (sidebarVisible ? 1 : 0))
    readonly property real headerLag: (Style.sidebar - Style.top) * (shown - (sidebarVisible ? 1 : 0))
    readonly property alias sidebarItem: sidebarArea
    // Everything left of the page, up to the top of the window.
    readonly property alias asideItem: aside
    readonly property alias headerItem: header
    readonly property alias pageItem: page
    readonly property alias statusItem: status
    readonly property alias brandItem: brand

    width: Style.windowWidth
    height: Style.windowHeight
    minimumWidth: Style.minimumWidth
    minimumHeight: Style.minimumHeight
    visible: true
    flags: Qt.Window | Qt.FramelessWindowHint
    title: qsTr("Zehin")
    color: Style.ground

    function toggleMaximized() {
        if (visibility === Window.Maximized)
            showNormal()
        else
            showMaximized()
    }

    MouseArea {
        width: parent.width
        height: Style.top
        onPressed: frame.startSystemMove()
        onDoubleClicked: frame.toggleMaximized()
    }

    Item {
        id: brand
        visible: frame.showBrand
        width: frame.sidebarVisible ? Style.sidebar : Style.top
        height: Style.top
        Icon {
            id: mark
            anchors.verticalCenter: parent.verticalCenter
            x: frame.sidebarVisible ? Style.brandInset : (brand.width - width) / 2
            name: "logo"
        }
        Text {
            anchors.left: mark.right
            anchors.leftMargin: Style.brandGap
            anchors.right: parent.right
            anchors.rightMargin: Style.inset
            height: parent.height
            verticalAlignment: Text.AlignVCenter
            elide: Text.ElideRight
            visible: frame.sidebarVisible
            text: frame.folderName
            textFormat: Text.PlainText
            font: Style.folderFont
            color: Style.ink
        }
    }

    Item {
        id: sidebarArea
        anchors.top: brand.bottom
        anchors.bottom: parent.bottom
        visible: frame.sidebarVisible
        width: visible ? Style.sidebar : 0
    }

    Item {
        id: header
        height: Style.top
        anchors.left: brand.right
        anchors.right: parent.right
        anchors.leftMargin: frame.headerLag + (frame.sides[0].length ? frame.sides[0].length * Style.windowButton + Style.inset : 0)
        anchors.rightMargin: frame.sides[1].length ? frame.sides[1].length * Style.windowButton + Style.windowButtonGap : 0
    }

    component WindowButton: Pressable {
        id: button
        required property string modelData
        implicitWidth: Style.windowButton
        implicitHeight: Style.top
        corner: 0
        text: modelData === "wmin" ? qsTr("Minimize") : modelData === "wx" ? qsTr("Close")
            : frame.visibility === Window.Maximized ? qsTr("Restore") : qsTr("Maximize")
        onClicked: modelData === "wmin" ? frame.showMinimized() : modelData === "wx" ? frame.close() : frame.toggleMaximized()
        fill: !over ? Style.clear : modelData === "wx" ? (down ? Style.closeDown : Style.closeFill)
            : down ? Style.ground3 : Style.ground2
        foreground: over ? (modelData === "wx" ? Style.closeInk : Style.ink) : Style.ink2
        contentItem: Item {
            Icon {
                anchors.centerIn: parent
                name: button.modelData === "wmax" && frame.visibility === Window.Maximized ? "wrestore" : button.modelData
                color: button.foreground
            }
        }
    }
    Row {
        id: before
        objectName: "windowButtonsLeft"
        x: brand.width + frame.headerLag
        Repeater { model: frame.sides[0]; WindowButton {} }
    }
    Row {
        id: buttons
        objectName: "windowButtons"
        x: frame.width - frame.sides[1].length * Style.windowButton
        Repeater { model: frame.sides[1]; WindowButton {} }
    }

    Item {
        id: page
        anchors.left: sidebarArea.right
        anchors.top: header.bottom
        anchors.right: parent.right
        anchors.bottom: status.top
        Rectangle {
            x: frame.lag
            width: parent.width - x
            height: parent.height
            color: Style.page
        }
    }

    Item {
        id: aside
        width: Style.sidebar
        height: parent.height
    }

    Item {
        id: status
        anchors.left: sidebarArea.right
        anchors.leftMargin: frame.lag
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        visible: frame.statusVisible
        height: visible ? Style.foot : 0
    }

    Repeater {
        model: [Qt.LeftEdge, Qt.RightEdge, Qt.TopEdge, Qt.BottomEdge,
                Qt.TopEdge | Qt.LeftEdge, Qt.TopEdge | Qt.RightEdge,
                Qt.BottomEdge | Qt.LeftEdge, Qt.BottomEdge | Qt.RightEdge]
        MouseArea {
            required property int modelData
            readonly property bool horizontal: !!(modelData & (Qt.LeftEdge | Qt.RightEdge))
            readonly property bool vertical: !!(modelData & (Qt.TopEdge | Qt.BottomEdge))

            visible: frame.visibility === Window.Windowed
            x: modelData & Qt.RightEdge ? frame.width - width : 0
            y: modelData & Qt.BottomEdge ? frame.height - height : 0
            width: horizontal ? Style.resizeEdge : frame.width
            height: vertical ? Style.resizeEdge : frame.height
            cursorShape: !horizontal ? Qt.SizeVerCursor : !vertical ? Qt.SizeHorCursor
                : modelData === (Qt.LeftEdge | Qt.TopEdge) || modelData === (Qt.RightEdge | Qt.BottomEdge)
                    ? Qt.SizeFDiagCursor : Qt.SizeBDiagCursor
            onPressed: frame.startSystemResize(modelData)
        }
    }
}
