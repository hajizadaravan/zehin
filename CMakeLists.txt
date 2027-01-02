# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

cmake_minimum_required(VERSION 3.24)
# main . big update . year and month . build number, which grows with every install and starts at 1 each month
project(Zehin VERSION 0.1.2701.93 HOMEPAGE_URL "https://github.com/hajizadaravan/zehin" LANGUAGES CXX)
# alpha, beta, or empty for a stable version
set(ZEHIN_STAGE alpha)
string(JOIN "-" ZEHIN_VERSION ${PROJECT_VERSION} ${ZEHIN_STAGE})

# Only the downloads are built with the address in packaging/reports.txt. Without
# one the app neither writes down a crash nor asks about it.
set(ZEHIN_REPORTS "" CACHE STRING "Where error reports are sent")

if(NOT CMAKE_BUILD_TYPE AND NOT CMAKE_CONFIGURATION_TYPES)
    set(CMAKE_BUILD_TYPE Release CACHE STRING "Release, Debug or RelWithDebInfo" FORCE)
endif()

if(MSVC)
    add_compile_options(/utf-8 /bigobj)
endif()
set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_CXX_EXTENSIONS OFF)

find_package(Qt6 6.12 REQUIRED COMPONENTS Quick QuickShapes QuickTemplates2 Svg Concurrent
    OPTIONAL_COMPONENTS LinguistTools)
qt_standard_project_setup(REQUIRES 6.12)
set(QT_QML_OUTPUT_DIRECTORY "${CMAKE_BINARY_DIR}")

add_subdirectory(editor)
add_subdirectory(ui)
add_subdirectory(app)

include(CTest)
if(BUILD_TESTING)
    add_subdirectory(tests)
endif()
