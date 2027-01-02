# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

find_program(CARGO cargo REQUIRED)
set(ffi "${PROJECT_SOURCE_DIR}/crates/ffi")
set(archive "${CMAKE_BINARY_DIR}/cargo/release/${CMAKE_STATIC_LIBRARY_PREFIX}zehin_ffi${CMAKE_STATIC_LIBRARY_SUFFIX}")
configure_file("${ffi}/zehin.h" "${CMAKE_BINARY_DIR}/zehin.h" COPYONLY)
file(GLOB_RECURSE core_sources CONFIGURE_DEPENDS "${PROJECT_SOURCE_DIR}/crates/*/src/*.rs"
    "${PROJECT_SOURCE_DIR}/vendor/*/src/*.rs")
add_custom_command(OUTPUT "${archive}"
    COMMAND "${CARGO}" build --release --target-dir "${CMAKE_BINARY_DIR}/cargo" -p zehin-ffi -j 6
    WORKING_DIRECTORY "${PROJECT_SOURCE_DIR}"
    DEPENDS ${core_sources} "${PROJECT_SOURCE_DIR}/Cargo.lock" "${PROJECT_SOURCE_DIR}/Cargo.toml"
            "${ffi}/Cargo.toml" "${PROJECT_SOURCE_DIR}/crates/core/Cargo.toml"
            "${PROJECT_SOURCE_DIR}/crates/memory/Cargo.toml" "${PROJECT_SOURCE_DIR}/crates/agent/Cargo.toml" "${PROJECT_SOURCE_DIR}/crates/math/Cargo.toml"
    VERBATIM)
add_custom_target(zehin_rust DEPENDS "${archive}")

qt_add_qml_module(zehin_editor
    STATIC NO_PLUGIN URI Zehin.Editor
    SOURCES note.h note.cpp
        editorstyle.h editor.h editor.cpp editor_input.cpp editor_blocks.cpp editor_table.cpp editor_a11y.cpp heights.h heights.cpp linelayout.h linelayout.cpp
        callout.h callout.cpp formula.h formula.cpp
)
add_dependencies(zehin_editor zehin_rust)
target_include_directories(zehin_editor PUBLIC "${CMAKE_CURRENT_SOURCE_DIR}" "${CMAKE_BINARY_DIR}")
target_link_libraries(zehin_editor PUBLIC Qt6::Quick PRIVATE Qt6::Concurrent Qt6::Svg "${archive}" ${CMAKE_DL_LIBS})
if(WIN32)
    target_link_libraries(zehin_editor PRIVATE advapi32 bcrypt ntdll userenv ws2_32 shell32 ole32)
endif()
file(GLOB math_fonts CONFIGURE_DEPENDS "${CMAKE_CURRENT_SOURCE_DIR}/fonts/*.ttf")
qt_add_resources(zehin_editor math_fonts PREFIX "/math" BASE "${CMAKE_CURRENT_SOURCE_DIR}/fonts"
    FILES ${math_fonts})
