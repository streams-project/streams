# UWP x64 project for the Xbox app (Direct2D 1.1 + DirectWrite + WIC + C++/WinRT).
#
# NOTE: This project has NOT been compiled on macOS (no MSVC / Windows SDK here).
# Build on Windows 10/11 with Visual Studio 2022 (C++ UWP workload, Windows SDK 10.0.19041+):
#   1. Produce `target/x86_64-pc-windows-msvc/native/bridge_c.lib` via cargo:
#        cargo build --locked --profile native -p bridge-c --target x86_64-pc-windows-msvc
#   2. Configure & build x64 UWP:
#        cmake -S apps/xbox/windows -B build-xbox -G "Visual Studio 17 2022" -A x64 \
#              -DCMAKE_SYSTEM_NAME=WindowsStore -DCMAKE_SYSTEM_VERSION=10.0
#        cmake --build build-xbox --config Release
cmake_minimum_required(VERSION 3.24)
project(streams_xbox LANGUAGES CXX)

if(NOT WIN32)
    message(FATAL_ERROR "apps/xbox/windows requires Windows with MSVC and the Windows SDK.")
endif()

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_CXX_EXTENSIONS OFF)

get_filename_component(REPO_ROOT "${CMAKE_CURRENT_SOURCE_DIR}/../../.." ABSOLUTE)
set(XBOX_ROOT "${REPO_ROOT}/apps/xbox")
set(CONTRACT_INC "${REPO_ROOT}/platform/contract/generated/types")
set(BRIDGE_INC "${REPO_ROOT}/platform/bridges/c")
set(BRIDGE_LIB "${REPO_ROOT}/target/x86_64-pc-windows-msvc/native/bridge_c.lib"
    CACHE FILEPATH "Path to the x64 static library built from platform/bridges/c")
set(XBOX_BOUND_SERVER "" CACHE STRING "Bound server URL compiled into the Xbox package")

# Read brand display name & background colour from brand.json and generate Package.appxmanifest.
file(READ "${REPO_ROOT}/brand.json" XBOX_BRAND_JSON)
string(JSON XBOX_BRAND_NAME GET "${XBOX_BRAND_JSON}" "name")
string(JSON XBOX_BRAND_BG GET "${XBOX_BRAND_JSON}" "colors" "background")
set(GENERATED_MANIFEST "${CMAKE_CURRENT_BINARY_DIR}/Package.appxmanifest")
configure_file(
    "${CMAKE_CURRENT_SOURCE_DIR}/Package.appxmanifest.in"
    "${GENERATED_MANIFEST}"
    @ONLY
)

# Generate brand_shape.h and all UWP/Xbox package logos + splash screens from brand.json.
find_package(Python3 REQUIRED COMPONENTS Interpreter)
set(BRAND_SHAPE_H "${CMAKE_CURRENT_BINARY_DIR}/brand_shape.h")
add_custom_command(
    OUTPUT "${BRAND_SHAPE_H}"
    COMMAND "${Python3_EXECUTABLE}" "${XBOX_ROOT}/shape.py" "${REPO_ROOT}/brand.json"
            > "${BRAND_SHAPE_H}"
    DEPENDS "${XBOX_ROOT}/shape.py" "${REPO_ROOT}/brand.json"
    COMMENT "Generating brand_shape.h from brand.json"
)

set(ASSETS_OUT "${CMAKE_CURRENT_BINARY_DIR}/Assets")
set(XBOX_PACKAGE_ASSETS
    "${ASSETS_OUT}/StoreLogo.scale-100.png"
    "${ASSETS_OUT}/StoreLogo.scale-125.png"
    "${ASSETS_OUT}/StoreLogo.scale-150.png"
    "${ASSETS_OUT}/StoreLogo.scale-200.png"
    "${ASSETS_OUT}/StoreLogo.scale-400.png"
    "${ASSETS_OUT}/Square44x44Logo.scale-100.png"
    "${ASSETS_OUT}/Square44x44Logo.scale-125.png"
    "${ASSETS_OUT}/Square44x44Logo.scale-150.png"
    "${ASSETS_OUT}/Square44x44Logo.scale-200.png"
    "${ASSETS_OUT}/Square44x44Logo.scale-400.png"
    "${ASSETS_OUT}/Square150x150Logo.scale-100.png"
    "${ASSETS_OUT}/Square150x150Logo.scale-125.png"
    "${ASSETS_OUT}/Square150x150Logo.scale-150.png"
    "${ASSETS_OUT}/Square150x150Logo.scale-200.png"
    "${ASSETS_OUT}/Square150x150Logo.scale-400.png"
    "${ASSETS_OUT}/Square310x310Logo.scale-100.png"
    "${ASSETS_OUT}/Square310x310Logo.scale-200.png"
    "${ASSETS_OUT}/Square310x310Logo.scale-400.png"
    "${ASSETS_OUT}/Wide310x150Logo.scale-100.png"
    "${ASSETS_OUT}/Wide310x150Logo.scale-125.png"
    "${ASSETS_OUT}/Wide310x150Logo.scale-150.png"
    "${ASSETS_OUT}/Wide310x150Logo.scale-200.png"
    "${ASSETS_OUT}/Wide310x150Logo.scale-400.png"
    "${ASSETS_OUT}/SplashScreen.scale-100.png"
    "${ASSETS_OUT}/SplashScreen.scale-125.png"
    "${ASSETS_OUT}/SplashScreen.scale-150.png"
    "${ASSETS_OUT}/SplashScreen.scale-200.png"
    "${ASSETS_OUT}/SplashScreen.scale-400.png"
)
add_custom_command(
    OUTPUT ${XBOX_PACKAGE_ASSETS}
    COMMAND "${Python3_EXECUTABLE}" "${XBOX_ROOT}/make_assets.py"
            "${REPO_ROOT}/brand.json" "${ASSETS_OUT}" --check
    DEPENDS "${XBOX_ROOT}/make_assets.py" "${XBOX_ROOT}/shape.py" "${REPO_ROOT}/brand.json"
    COMMENT "Generating UWP/Xbox package logos and splash screens from brand.json"
)

add_executable(streams_xbox WIN32
    "${BRAND_SHAPE_H}"
    # Core C boundary
    "${XBOX_ROOT}/host/core_host.cpp"
    # Protobuf wire reader & schema-table codec
    "${XBOX_ROOT}/wire/proto_reader.cpp"
    "${XBOX_ROOT}/wire/proto_codec.cpp"
    # Platform-free app controller and native core wire bridge
    "${XBOX_ROOT}/app/app.cpp"
    "${XBOX_ROOT}/app/sound.cpp"
    "${XBOX_ROOT}/app/core_wire_bridge.cpp"
    # Remote input grammar, tokens, state machines, and contract reading
    "${XBOX_ROOT}/surfaces/remote/remote.cpp"
    "${XBOX_ROOT}/surfaces/remote/paint.cpp"
    "${XBOX_ROOT}/surfaces/remote/place.cpp"
    "${XBOX_ROOT}/surfaces/remote/keys.cpp"
    "${XBOX_ROOT}/surfaces/remote/days.cpp"
    "${XBOX_ROOT}/surfaces/remote/door.cpp"
    "${XBOX_ROOT}/surfaces/remote/gate.cpp"
    "${XBOX_ROOT}/surfaces/remote/title.cpp"
    "${XBOX_ROOT}/surfaces/remote/search.cpp"
    "${XBOX_ROOT}/surfaces/remote/notifications.cpp"
    "${XBOX_ROOT}/surfaces/remote/settings.cpp"
    "${XBOX_ROOT}/surfaces/remote/help.cpp"
    "${XBOX_ROOT}/surfaces/remote/watch.cpp"
    "${XBOX_ROOT}/surfaces/remote/reading.cpp"
    # Platform-free scene command layer
    "${XBOX_ROOT}/scene/icons.cpp"
    "${XBOX_ROOT}/scene/scene.cpp"
    "${XBOX_ROOT}/scene/parts.cpp"
    "${XBOX_ROOT}/scene/door_scene.cpp"
    "${XBOX_ROOT}/scene/gate_scene.cpp"
    "${XBOX_ROOT}/scene/browse_scene.cpp"
    "${XBOX_ROOT}/scene/title_scene.cpp"
    "${XBOX_ROOT}/scene/episodes_scene.cpp"
    "${XBOX_ROOT}/scene/search_scene.cpp"
    "${XBOX_ROOT}/scene/notifications_scene.cpp"
    "${XBOX_ROOT}/scene/settings_scene.cpp"
    "${XBOX_ROOT}/scene/help_scene.cpp"
    "${XBOX_ROOT}/scene/watch_scene.cpp"
    "${XBOX_ROOT}/scene/status_scene.cpp"
    # Windows UWP painter, input, ports, audio, and entry point
    "${CMAKE_CURRENT_SOURCE_DIR}/d2d_painter.cpp"
    "${CMAKE_CURRENT_SOURCE_DIR}/input.cpp"
    "${CMAKE_CURRENT_SOURCE_DIR}/ports.cpp"
    "${CMAKE_CURRENT_SOURCE_DIR}/media_source.cpp"
    "${CMAKE_CURRENT_SOURCE_DIR}/sound_xaudio.cpp"
    "${CMAKE_CURRENT_SOURCE_DIR}/app.cpp"
    "${GENERATED_MANIFEST}"
    "${XBOX_ROOT}/assets/inter.ttf"
    ${XBOX_PACKAGE_ASSETS}
)

set_source_files_properties("${XBOX_ROOT}/assets/inter.ttf" ${XBOX_PACKAGE_ASSETS} PROPERTIES
    VS_DEPLOYMENT_CONTENT 1
    VS_DEPLOYMENT_LOCATION "Assets"
)

target_include_directories(streams_xbox PRIVATE
    "${CMAKE_CURRENT_BINARY_DIR}"
    "${BRIDGE_INC}"
    "${CONTRACT_INC}"
    "${XBOX_ROOT}/wire"
)

target_compile_definitions(streams_xbox PRIVATE
    NOMINMAX
    WIN32_LEAN_AND_MEAN
    XBOX_BOUND_SERVER="${XBOX_BOUND_SERVER}"
)

# CMake's CMAKE_CXX_STANDARD=20 enables /std:c++20 standard coroutines natively (legacy /await
# is deprecated and conflicts with /std:c++20 on MSVC 2022).
target_compile_options(streams_xbox PRIVATE /W4 /bigobj)

target_link_libraries(streams_xbox PRIVATE
    "${BRIDGE_LIB}"
    d3d11.lib
    d2d1.lib
    dwrite.lib
    dxgi.lib
    ole32.lib
    windowscodecs.lib
    xaudio2.lib
    windowsapp.lib
    bcrypt.lib
    userenv.lib
    ws2_32.lib
)
