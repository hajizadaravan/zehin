# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

find_package(Qt6 6.12 REQUIRED COMPONENTS Network Concurrent)
qt_add_qml_module(zehin_app
    STATIC NO_PLUGIN URI Zehin.App
    DEPENDENCIES Zehin.Editor
    SOURCES settings.h settings.cpp workspace.h workspace.cpp links.cpp daily.cpp search.h search.cpp quickopen.h quickopen.cpp treemodel.h treemodel.cpp tabs.h tabs.cpp vault.h
        memorymodel.h memorymodel.cpp
        reason.h reason.cpp updates.h updates.cpp updatepackage.h updatepackage.cpp
        crash.h crash.cpp memory.h reports.h reports.cpp keyboard.h keyboard.cpp desktop.h desktop.cpp folderlock.h folderlock.cpp secondbrain.h secondbrain.cpp
)
target_compile_definitions(zehin_app PRIVATE ZEHIN_VERSION="${ZEHIN_VERSION}" ZEHIN_SOURCE="${PROJECT_HOMEPAGE_URL}"
    ZEHIN_REPORTS="${ZEHIN_REPORTS}")
qt_add_resources(zehin_app licenses PREFIX "/licenses" FILES crates.txt)
qt_add_resources(zehin_app math_notices PREFIX "/" FILES licenses/math.txt licenses/icons.txt)
if(COMMAND qt_add_translations)
    qt_add_translations(TARGETS zehin_app
        TS_FILES "${PROJECT_SOURCE_DIR}/i18n/zehin_az.ts"
        SOURCE_TARGETS zehin_app zehin_editor zehin_ui
        RESOURCE_PREFIX /i18n
        LUPDATE_OPTIONS -locations none
    )
else()
    message(WARNING "Qt Linguist tools were not found: the interface will be in English only.")
endif()
target_include_directories(zehin_app PUBLIC "${CMAKE_CURRENT_SOURCE_DIR}")
target_link_libraries(zehin_app PUBLIC zehin_editor Qt6::Network PRIVATE Qt6::Concurrent ${CMAKE_DL_LIBS})
if((WIN32 OR CMAKE_SYSTEM_NAME STREQUAL "Linux") AND CMAKE_SYSTEM_PROCESSOR MATCHES "^(x86_64|amd64|AMD64)$")
    find_package(OpenSSL 1.1.1 REQUIRED COMPONENTS Crypto)
    target_link_libraries(zehin_app PRIVATE OpenSSL::Crypto)
    qt_add_resources(zehin_app update_key PREFIX "/updates" BASE "${PROJECT_SOURCE_DIR}/packaging"
        FILES "${PROJECT_SOURCE_DIR}/packaging/zehin.pub")
endif()
if(WIN32)
    target_link_libraries(zehin_app PRIVATE hid)
elseif(CMAKE_SYSTEM_NAME STREQUAL "Linux")
    # Qt uses these itself, so they are always there.
    find_package(Qt6 6.12 REQUIRED COMPONENTS DBus)
    target_link_libraries(zehin_app PUBLIC Qt6::DBus)
    find_package(PkgConfig REQUIRED)
    pkg_check_modules(KEYBOARD REQUIRED IMPORTED_TARGET xkbcommon xkbcommon-x11 wayland-client)
    target_link_libraries(zehin_app PUBLIC PkgConfig::KEYBOARD)
endif()
target_link_libraries(zehin_ui PUBLIC zehin_app)
target_sources(zehin_ui INTERFACE "${CMAKE_CURRENT_SOURCE_DIR}/imports.cpp")

qt_add_executable(zehin WIN32 main.cpp)
if(WIN32)
    configure_file("${PROJECT_SOURCE_DIR}/packaging/windows/zehin.rc.in" zehin.rc @ONLY)
    target_sources(zehin PRIVATE "${CMAKE_CURRENT_BINARY_DIR}/zehin.rc")
    add_executable(launcher WIN32 "${PROJECT_SOURCE_DIR}/packaging/windows/launcher.cpp"
        "${CMAKE_CURRENT_BINARY_DIR}/zehin.rc")
    target_link_libraries(launcher PRIVATE shell32 shlwapi)
    # It has to run without the libraries in the folder of a version.
    set_target_properties(launcher PROPERTIES OUTPUT_NAME zehin-launcher AUTOMOC OFF
        RUNTIME_OUTPUT_DIRECTORY "${CMAKE_BINARY_DIR}" MSVC_RUNTIME_LIBRARY MultiThreaded)
endif()
target_link_libraries(zehin PRIVATE zehin_ui)
target_compile_definitions(zehin PRIVATE ZEHIN_VERSION="${ZEHIN_VERSION}")
if(MSVC)
    # tools/read-report.py finds the names of functions in it.
    target_link_options(zehin PRIVATE "/MAP:${CMAKE_BINARY_DIR}/zehin.map")
endif()
qt_add_resources(zehin appIcon PREFIX "/packaging" BASE "${PROJECT_SOURCE_DIR}/packaging/linux"
    FILES "${PROJECT_SOURCE_DIR}/packaging/linux/zehin.svg")

include(GNUInstallDirs)
install(TARGETS zehin RUNTIME DESTINATION "${CMAKE_INSTALL_BINDIR}")
install(FILES licenses/math.txt licenses/icons.txt "${PROJECT_SOURCE_DIR}/LICENSE" DESTINATION "${CMAKE_INSTALL_DATADIR}/licenses/zehin")
if(UNIX AND NOT APPLE)
    install(FILES "${PROJECT_SOURCE_DIR}/packaging/linux/zehin.desktop"
        DESTINATION "${CMAKE_INSTALL_DATADIR}/applications")
    install(FILES "${PROJECT_SOURCE_DIR}/packaging/linux/zehin.svg"
        DESTINATION "${CMAKE_INSTALL_DATADIR}/icons/hicolor/scalable/apps")
endif()
