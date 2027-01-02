# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

set_source_files_properties(Style.qml PROPERTIES QT_QML_SINGLETON_TYPE TRUE)
qt_add_qml_module(zehin_ui
    STATIC
    NO_PLUGIN
    URI Zehin
    SOURCES fonts.h wheel.h
    QML_FILES
        Style.qml
        WindowFrame.qml
        Main.qml
        Welcome.qml
        AgentCard.qml
        FirstDay.qml
        ShelfView.qml
        TrashView.qml
        DraftsView.qml
        MemoryView.qml
        AgentsView.qml
        Sidebar.qml
        FolderTree.qml
        Hits.qml
        LinksPanel.qml
        GoTo.qml
        TabStrip.qml
        Toolbar.qml
        NoteView.qml
        StatusBar.qml
        ReportSheet.qml
        settings/General.qml
        settings/Appearance.qml
        settings/TextPage.qml
        settings/EditorPage.qml
        settings/Files.qml
        settings/HiddenFolders.qml
        settings/DailyNotes.qml
        settings/About.qml
        settings/Shortcuts.qml
        settings/SettingRow.qml
        settings/SettingsView.qml
        settings/Preview.qml
        settings/KeyboardPicture.qml
        settings/Swatches.qml
        controls/ScrollWheel.qml
        controls/Label.qml
        controls/Marked.qml
        controls/Streak.qml
        controls/NoteLink.qml
        controls/Logo.qml
        controls/Fold.qml
        controls/Hatch.qml
        controls/AgentLogo.qml
        controls/Glide.qml
        controls/Tie.qml
        controls/Arrival.qml
        controls/Sheet.qml
        controls/Prompt.qml
        icons.js
        agents.js
        controls/FocusRing.qml
        controls/Pressable.qml
        controls/Icon.qml
        controls/IconButton.qml
        controls/Button.qml
        controls/Toggle.qml
        controls/Segmented.qml
        controls/ValueSlider.qml
        controls/Dropdown.qml
        controls/PopupMenu.qml
        controls/Tooltip.qml
        controls/Toast.qml
        controls/Banner.qml
        controls/TextInputLine.qml
    RESOURCES
        fonts/Archivo.ttf
        fonts/Archivo-OFL.txt
        fonts/MartianMono.ttf
        fonts/MartianMono-OFL.txt
)
target_include_directories(zehin_ui PRIVATE "${CMAKE_CURRENT_SOURCE_DIR}")
target_link_libraries(zehin_ui PUBLIC Qt6::Quick PRIVATE Qt6::QuickShapes Qt6::QuickTemplates2 Qt6::Svg)
