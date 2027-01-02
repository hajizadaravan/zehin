// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

pragma Singleton
import QtQuick

QtObject {
    id: style

    property string theme: "system"
    property string palette: "ink"
    property real scrollSpeed: 1
    property bool smoothScrolling: true
    // Scrolling has a switch of its own, so turning animations off leaves it alone.
    readonly property int wheelDuration: smoothScrolling ? 200 : 0
    property string animation: "full"
    readonly property var hints: Qt.styleHints
    readonly property bool night: theme === "system" ? style.hints.colorScheme === Qt.ColorScheme.Dark
                                                     : theme === "night"
    readonly property bool contrast: palette === "contrast"
    readonly property bool systemPalette: palette === "system"

    function shade(day: color, dark: color): color {
        return night ? dark : day
    }

    function sample(dark: bool, part: string): color {
        if (part === "page") return dark ? "#181b1e" : "#ffffff"
        if (part === "ink") return dark ? "#eceff1" : "#11161a"
        if (part === "ground") return dark ? "#0d0f11" : "#dfe4e8"
        return dark ? "#f4d02a" : "#ffdf3d"
    }
    readonly property var swatches: [
        ["#ffdf3d","#b5e5f8","#c6cfd6"], ["#ffb8d0","#bfe9c6","#c6cfd6"],
        ["#ffdf3d","#c9d2d8","#c6cfd6"], ["#ffe500","#8edcff","#b4bfc8"],
        ["#f2c37b","#c1d3fa","#c5cdd5"]
    ]

    readonly property color ground: systemPalette ? shade("#d2d4de", "#13141c")
                                                 : shade("#dfe4e8", contrast ? "#101214" : "#0d0f11")
    readonly property color ground2: systemPalette ? shade("#c5c8d5", "#24283b") : shade("#d2d9de", "#1f2327")
    readonly property color ground3: systemPalette ? shade("#b4b8c9", "#343a55") : shade("#c2cbd2", "#2f353b")
    readonly property color page: shade("#ffffff", contrast ? "#000000" : systemPalette ? "#1a1b26" : "#181b1e")
    readonly property color page2: shade("#f0f3f5", systemPalette ? "#22253a" : "#212529")
    readonly property color page3: shade("#e2e7eb", systemPalette ? "#2f3450" : "#2d3338")
    readonly property color line: contrast ? shade("#a9b4bc", "#4d565e")
                                           : shade("#dde2e6", systemPalette ? "#292e42" : "#2a2f34")
    readonly property color ink: contrast ? shade("#000000", "#ffffff")
        : systemPalette ? shade("#1f2335", "#cdd6f9") : shade("#11161a", "#eceff1")
    readonly property color ink2: contrast ? shade("#1f272d", "#e1e6ea")
        : systemPalette ? shade("#414868", "#a9b1d6") : shade("#404a53", "#b7c0c7")
    readonly property color ink3: contrast ? shade("#38434c", "#c5cdd3")
        : systemPalette ? shade("#4a5276", "#8f98c0") : shade("#59646e", "#96a1aa")

    readonly property color hot: contrast ? "#ffe500" : palette === "bloom" ? shade("#ffb8d0", "#f79fbd")
        : systemPalette ? shade("#f2c37b", "#e6b56d") : shade("#ffdf3d", "#f4d02a")
    readonly property color hot2: contrast ? "#e0b800" : palette === "bloom" ? shade("#f5779f", "#d2698d")
        : systemPalette ? shade("#dc9c3e", "#bd8c47") : shade("#efb700", "#c79c00")
    readonly property color hot3: contrast ? "#a88a00" : palette === "bloom" ? shade("#dc5480", "#a84a6c")
        : systemPalette ? shade("#b97e29", "#93692f") : shade("#d79f00", "#9c7a00")
    readonly property color hotInk: systemPalette ? shade("#1f2335", "#16161e") : "#11161a"
    readonly property color src: contrast ? shade("#8edcff", "#004f70")
        : palette === "bloom" ? shade("#bfe9c6", "#1b4c2b") : palette === "grey" ? shade("#c9d2d8", "#2a3035")
        : systemPalette ? shade("#c1d3fa", "#24386a") : shade("#b5e5f8", "#0f4a61")
    readonly property color src2: contrast ? shade("#3fb7ec", "#006a96")
        : palette === "bloom" ? shade("#74c98a", "#28673c") : palette === "grey" ? shade("#a9b5be", "#3d464d")
        : systemPalette ? shade("#86abf3", "#33508f") : shade("#62c3e8", "#14647f")
    readonly property color src3: contrast ? shade("#0083bd", "#1fa4d9")
        : palette === "bloom" ? shade("#4aa866", "#469c60") : palette === "grey" ? shade("#8795a0", "#59646d")
        : systemPalette ? shade("#5a86dd", "#5678c9") : shade("#36a5d0", "#2391b8")
    readonly property color link: contrast ? shade("#b4bfc8", "#38434c")
                                           : shade("#c6cfd6", systemPalette ? "#323850" : "#343b41")
    readonly property color link2: contrast ? shade("#8c9aa5", "#53606b")
                                            : shade("#a7b3bd", systemPalette ? "#444c6b" : "#454e56")
    readonly property color link3: contrast ? shade("#667581", "#74838f")
                                            : shade("#8b99a5", systemPalette ? "#59638a" : "#5c6771")
    readonly property color bad: shade("#b8004c", "#ff8ab4")
    // On a menu, which has the colour of `link`.
    readonly property color badOnLink: shade("#9c0041", "#ff8ab4")
    readonly property color focus: shade("#0079ad", "#5cc4ec")
    readonly property color green: shade("#1a7f4b", "#6fd096")
    readonly property color amber: shade("#8f6000", "#dfab4a")
    readonly property color violet: shade("#6b4fc4", "#b6a5f3")
    readonly property color selection: shade("#a4dcf3", "#14647f")
    readonly property color closeFill: "#c4004f"
    readonly property color closeDown: "#9c003f"
    readonly property color closeInk: "#ffffff"
    readonly property color shadow: shade("#3311161a", "#99000000")
    readonly property color edgeShadow: shade("#2411161a", "#80000000")
    readonly property color veil: shade("#5711161a", "#8c000000")
    readonly property color clear: "transparent"
    readonly property real disabledOpacity: 0.45

    property int sidebar: 236
    property int row: 30
    readonly property int linksPanel: 292
    readonly property int top: 44
    readonly property int bar: 40
    readonly property int foot: 36
    readonly property int gap: 2
    readonly property int radius: 3
    readonly property int focusWidth: 2
    readonly property int hairline: 1
    readonly property int smallRadius: 2
    readonly property int control: 28
    readonly property int field: 30
    readonly property int icon: 18
    readonly property int smallIcon: 16
    readonly property int chevron: 14
    readonly property int logo: 26
    readonly property int brandInset: 13
    readonly property int brandGap: 9
    readonly property int windowButtonGap: 12
    readonly property int windowButton: 42
    readonly property int resizeEdge: 5
    readonly property int inset: 8
    readonly property int buttonPadding: 11
    readonly property int labelGap: 6
    readonly property int segmentPadding: 10
    readonly property int toggleWidth: 36
    readonly property int toggleHeight: 20
    readonly property int toggleKnob: 14
    readonly property int toggleReach: 16
    readonly property int sliderWidth: 168
    readonly property int sliderHeight: 24
    readonly property int thumbWidth: 12
    readonly property int thumbHeight: 18
    readonly property int thumbReach: 22
    readonly property int needleWidth: 4
    readonly property int trackHeight: 4
    readonly property int valueWidth: 52
    readonly property int inputWidth: 180
    readonly property int dropdownWidth: 310
    readonly property int menuWidth: 212
    readonly property int menuPadding: 4
    readonly property int menuInset: 9
    readonly property int menuGap: 10
    readonly property int shadowOffset: night ? 14 : 12
    readonly property int shadowBlur: night ? 36 : 32
    readonly property int shadowReach: 64
    // The fold between a menu and the place it hangs from.
    readonly property int foldHeight: 10
    readonly property int foldLean: 10
    // How far the pointer stands inside the left edge of the menu, over the icons.
    readonly property int menuReach: 22
    readonly property int toastBottom: 52
    readonly property int toastPadding: 14
    readonly property int toastHeight: 38
    readonly property int toastTravel: 12
    readonly property int sheetTravel: 14
    readonly property int pageTravel: 14
    readonly property real shortcutOpacity: 0.72
    readonly property real tipSize: 12.5
    readonly property int tipGap: 7
    readonly property int tipHeight: 26
    readonly property int windowWidth: 1440
    readonly property int windowHeight: 900
    readonly property int scrollThin: 4
    readonly property int minimumWidth: 640
    readonly property int minimumHeight: 400

    // Everything that moves asks this first, so turning animations off also
    // ends the ones that are under way.
    readonly property bool moves: animation !== "none"

    // The icons on both sides of a title bar that is written as "close:minimize,maximize".
    function buttonSides(layout: string): var {
        const written = {right: ":minimize,maximize,close", left: "close,minimize,maximize:", hidden: ":"}[layout] ?? layout
        const icons = {minimize: "wmin", maximize: "wmax", close: "wx"}
        const [left, right] = written.split(":").map(side => side.split(",").map(name => icons[name]).filter(name => name))
        return [left, right ?? []]
    }

    function blend(from: color, to: color, part: real): color {
        return Qt.rgba(from.r + (to.r - from.r) * part, from.g + (to.g - from.g) * part,
                       from.b + (to.b - from.b) * part, from.a + (to.a - from.a) * part)
    }

    function duration(ms: int): int {
        return animation === "none" ? 0 : animation === "short" ? ms / 2 : ms
    }

    // Things leave at once and take their time to arrive.
    readonly property int curve: Easing.OutQuart
    readonly property int fast: duration(80)
    readonly property int normal: duration(200)
    readonly property int slow: duration(320)
    readonly property int menuTime: duration(140)
    readonly property int toggleTime: duration(120)
    readonly property int tooltipDelay: 420
    readonly property int toastTimeout: 2800
    readonly property int actionTimeout: 7000

    readonly property string textFamily: Fonts.text
    readonly property string codeFamily: Fonts.code
    readonly property int bodySize: 16
    readonly property real lineHeight: 1.65
    readonly property int lineWidth: 620
    readonly property int paragraphGap: 6
    readonly property real codeSize: 13.5

    function type(size: int, weight: int, width: int): font {
        return Qt.font({ family: textFamily, pixelSize: size, weight: weight,
                         variableAxes: { "wght": weight, "wdth": width },
                         features: { "tnum": 1 }, hintingPreference: Font.PreferNoHinting })
    }

    readonly property font bodyFont: type(13, 450, 100)
    readonly property font mediumFont: type(13, 500, 100)
    readonly property font buttonFont: type(13, 550, 100)
    readonly property font actionFont: type(13, 640, 100)
    readonly property font smallFont: type(12, 450, 100)
    readonly property font keyFont: type(11, 500, 100)
    readonly property font folderFont: type(15, 640, 108)
    readonly property font headingFont: type(20, 640, 112)
    readonly property font titleFont: {
        const title = type(30, 640, 112)
        title.letterSpacing = -0.012 * title.pixelSize
        return title
    }
}
