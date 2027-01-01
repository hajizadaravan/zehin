# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

file(GLOB_RECURSE sources "${UI_DIR}/*.qml")
foreach(source IN LISTS sources)
    if(NOT source STREQUAL "${UI_DIR}/Style.qml")
        file(READ "${source}" contents)
        if(contents MATCHES "#[a-fA-F0-9][a-fA-F0-9][a-fA-F0-9]")
            message(FATAL_ERROR "Move the colour in ${source} to Style.qml")
        endif()
    endif()
endforeach()
