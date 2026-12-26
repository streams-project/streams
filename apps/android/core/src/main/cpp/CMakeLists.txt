cmake_minimum_required(VERSION 3.22)
project(streamscore C)
if(ANDROID_ABI STREQUAL "armeabi-v7a")
  set(CORE_TARGET armv7-linux-androideabi)
else()
  set(CORE_TARGET aarch64-linux-android)
endif()
add_library(bridge_c STATIC IMPORTED)
set_target_properties(bridge_c PROPERTIES IMPORTED_LOCATION ${CORE_FOLDER}/${CORE_TARGET}/native/libbridge_c.a)
add_library(streamscore SHARED bridge.c)
target_include_directories(streamscore PRIVATE ${CMAKE_CURRENT_SOURCE_DIR}/../../../../../../platform/bridges/c)
target_link_options(streamscore PRIVATE "-Wl,-z,max-page-size=16384")
target_link_libraries(streamscore bridge_c log dl m)
# Android 15 devices can run with 16 KB memory pages, and Google Play refuses an app whose native
# libraries are not aligned to them. NDK r27 still links for 4 KB pages by default, so the Pixel 8
# warned that this library was not 16 KB compatible (finding F13, 2026-12-04). Aligned to 16 KB,
# it loads on both page sizes.
target_link_options(streamscore PRIVATE "-Wl,-z,max-page-size=16384")
