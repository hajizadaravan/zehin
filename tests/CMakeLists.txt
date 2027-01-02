# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

find_package(Qt6 6.12 REQUIRED COMPONENTS QuickTest Test)

qt_add_executable(tst_ui ui/quicktest.cpp)
target_link_libraries(tst_ui PRIVATE zehin_ui Qt6::QuickTest)
add_test(NAME controls COMMAND tst_ui -input "${CMAKE_CURRENT_SOURCE_DIR}/ui")

qt_add_executable(tst_fonts ui/tst_fonts.cpp)
target_link_libraries(tst_fonts PRIVATE zehin_ui Qt6::Test)
add_test(NAME fonts COMMAND tst_fonts)
set_tests_properties(controls fonts PROPERTIES ENVIRONMENT "QT_QPA_PLATFORM=offscreen")

add_test(NAME noColourOutsideStyle COMMAND "${CMAKE_COMMAND}"
    "-DUI_DIR=${PROJECT_SOURCE_DIR}/ui" -P "${CMAKE_CURRENT_SOURCE_DIR}/ui/noColourOutsideStyle.cmake")

qt_add_executable(gallery ui/gallery.cpp)
target_link_libraries(gallery PRIVATE zehin_ui)
qt_add_resources(gallery gallery_files PREFIX "/" FILES ui/Gallery.qml)

add_subdirectory(app)

function(editor_test name)
    qt_add_executable(tst_${name} editor/tst_${name}.cpp)
    target_link_libraries(tst_${name} PRIVATE zehin_editor Qt6::Test)
    add_test(NAME ${name} COMMAND tst_${name})
    set_tests_properties(${name} PROPERTIES ENVIRONMENT
        "QT_QPA_PLATFORM=offscreen;QT_QUICK_BACKEND=software;TMPDIR=${CMAKE_BINARY_DIR}")
endfunction()
editor_test(note)
editor_test(heights)
editor_test(layout)
editor_test(math)
editor_test(input)
editor_test(blocks)
editor_test(table)
editor_test(links)
editor_test(access)
editor_test(authors)

qt_add_executable(editor_probe editor/probe.cpp)
target_link_libraries(editor_probe PRIVATE zehin_editor Qt6::Test)

# Not a test: the numbers depend on the computer and the screen.
qt_add_executable(zehin-bench bench/bench.cpp)
target_link_libraries(zehin-bench PRIVATE zehin_app zehin_ui)

add_test(NAME commandLineVersion COMMAND zehin --version)
add_test(NAME commandLineHelp COMMAND zehin --help)
add_test(NAME commandLineMistake COMMAND zehin --no-such-option)
set_tests_properties(commandLineVersion PROPERTIES PASS_REGULAR_EXPRESSION "^zehin ${ZEHIN_VERSION}\n$" ENVIRONMENT "QT_QPA_PLATFORM=none")
set_tests_properties(commandLineHelp PROPERTIES PASS_REGULAR_EXPRESSION "Usage: zehin" ENVIRONMENT "QT_QPA_PLATFORM=none")
set_tests_properties(commandLineMistake PROPERTIES WILL_FAIL TRUE ENVIRONMENT "QT_QPA_PLATFORM=none")

if(NOT WIN32)
    target_compile_definitions(tst_note PRIVATE ZEHIN_PROGRAM="$<TARGET_FILE:zehin>")
    add_dependencies(tst_note zehin)
endif()
