cmake_minimum_required(VERSION 3.16)
project(crossdrop C)

set(CMAKE_C_STANDARD 11)
set(CMAKE_C_STANDARD_REQUIRED ON)

add_executable(crossdrop WIN32 native/main.c native/app.rc)

if(WIN32)
    target_link_libraries(crossdrop PRIVATE ws2_32 shell32 gdi32 user32 dwmapi ole32 uuid)
    target_compile_definitions(crossdrop PRIVATE _CRT_SECURE_NO_WARNINGS WIN32_LEAN_AND_MEAN)
    if(MINGW)
        target_compile_options(crossdrop PRIVATE -O2 -Wall -Wextra -Wno-format-truncation)
        target_link_options(crossdrop PRIVATE -s -static-libgcc -mwindows "-specs=${CMAKE_SOURCE_DIR}/native/nomanifest.spec")
    endif()
endif()
