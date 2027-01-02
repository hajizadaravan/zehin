# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

function(app_test name)
    qt_add_executable(tst_${name} tst_${name}.cpp)
    target_link_libraries(tst_${name} PRIVATE zehin_app zehin_ui Qt6::Test)
    add_test(NAME ${name} COMMAND tst_${name})
    set(base "${CMAKE_CURRENT_BINARY_DIR}/${name}")
    set_tests_properties(${name} PROPERTIES ENVIRONMENT
        "QT_QPA_PLATFORM=offscreen;TMPDIR=${CMAKE_BINARY_DIR};XDG_CONFIG_HOME=${base}/config;XDG_STATE_HOME=${base}/state;XDG_DATA_HOME=${base}/data;HOME=${base}/home;USERPROFILE=${base}/home;T3CODE_HOME=${base}/t3;CLAUDE_CONFIG_DIR=${base}/claude;CODEX_HOME=${base}/codex")
endfunction()

app_test(tree)
app_test(tabs)
app_test(session)
add_dependencies(tst_session zehin)
target_compile_definitions(tst_session PRIVATE ZEHIN_APP="$<TARGET_FILE:zehin>")
app_test(windowflow)
set_tests_properties(controls DIRECTORY "${PROJECT_SOURCE_DIR}/tests" PROPERTIES ENVIRONMENT
    "QT_QPA_PLATFORM=offscreen;TMPDIR=${CMAKE_BINARY_DIR};XDG_CONFIG_HOME=${CMAKE_CURRENT_BINARY_DIR}/qml/config;XDG_STATE_HOME=${CMAKE_CURRENT_BINARY_DIR}/qml/state")
app_test(motion)
app_test(outside)
app_test(follow)
app_test(quickopen)
app_test(search)
app_test(page)
app_test(find)
app_test(settings)
app_test(keyboard)
app_test(updates)
app_test(reports)
app_test(firstday)
app_test(hidden)
target_compile_definitions(tst_reports PRIVATE ZEHIN_VERSION="${ZEHIN_VERSION}")
target_compile_definitions(tst_settings PRIVATE ZEHIN_TRANSLATION="${PROJECT_SOURCE_DIR}/i18n/zehin_az.ts")
if(COMMAND qt_add_translations)
    target_compile_definitions(tst_settings PRIVATE ZEHIN_TRANSLATED)
endif()
