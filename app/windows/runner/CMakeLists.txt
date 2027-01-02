cmake_minimum_required(VERSION 3.14)
project(runner LANGUAGES CXX)

# Define the application target. To change its name, change BINARY_NAME in the
# top-level CMakeLists.txt, not the value here, or `flutter run` will no longer
# work.
add_executable(${BINARY_NAME} WIN32
  "azurose_video_texture.cpp"
  "azurose_ytm_signin.cpp"
  "flutter_window.cpp"
  "main.cpp"
  "utils.cpp"
  "win32_window.cpp"
  "${FLUTTER_MANAGED_DIR}/generated_plugin_registrant.cc"
  "Runner.rc"
  "runner.exe.manifest"
)

# Apply the standard set of build settings. This can be removed for applications
# that need different build settings.
apply_standard_settings(${BINARY_NAME})

# Strip unreferenced functions/data and fold identical COMDATs in Release builds
# (mirrors Linux -ffunction-sections/-Wl,--gc-sections and iOS DEAD_CODE_STRIPPING).
if(MSVC)
  target_compile_options(${BINARY_NAME} PRIVATE $<$<CONFIG:Release>:/Gy /Gw>)
  target_link_options(${BINARY_NAME} PRIVATE $<$<CONFIG:Release>:/OPT:REF /OPT:ICF>)
endif()

# Add preprocessor definitions for the build version.
target_compile_definitions(${BINARY_NAME} PRIVATE "FLUTTER_VERSION=\"${FLUTTER_VERSION}\"")
target_compile_definitions(${BINARY_NAME} PRIVATE "FLUTTER_VERSION_MAJOR=${FLUTTER_VERSION_MAJOR}")
target_compile_definitions(${BINARY_NAME} PRIVATE "FLUTTER_VERSION_MINOR=${FLUTTER_VERSION_MINOR}")
target_compile_definitions(${BINARY_NAME} PRIVATE "FLUTTER_VERSION_PATCH=${FLUTTER_VERSION_PATCH}")
target_compile_definitions(${BINARY_NAME} PRIVATE "FLUTTER_VERSION_BUILD=${FLUTTER_VERSION_BUILD}")

# Disable Windows macros that collide with C++ standard library functions.
target_compile_definitions(${BINARY_NAME} PRIVATE "NOMINMAX")

# Add dependency libraries and include directories.
target_link_libraries(${BINARY_NAME} PRIVATE flutter flutter_wrapper_app)
target_link_libraries(${BINARY_NAME} PRIVATE "dwmapi.lib")
target_include_directories(${BINARY_NAME} PRIVATE "${CMAKE_SOURCE_DIR}")

# Optional Microsoft Edge WebView2 SDK for embedded YouTube Music sign-in (WP8.7 / D-34).
# CI populates `app/windows/.webview2-sdk` (or sets `AZUROSE_WEBVIEW2_SDK`) from the
# SHA-256-pinned `Microsoft.Web.WebView2` NuGet package. Local builds without the SDK
# still compile cleanly and fall back to cookies.txt / Cookie header import.
set(AZUROSE_WEBVIEW2_SDK_DIR "$ENV{AZUROSE_WEBVIEW2_SDK}")
if(NOT AZUROSE_WEBVIEW2_SDK_DIR)
  set(AZUROSE_WEBVIEW2_SDK_DIR "${CMAKE_CURRENT_SOURCE_DIR}/../.webview2-sdk")
endif()
if(EXISTS "${AZUROSE_WEBVIEW2_SDK_DIR}/build/native/include/WebView2.h"
   AND EXISTS "${AZUROSE_WEBVIEW2_SDK_DIR}/build/native/x64/WebView2Loader.dll.lib"
   AND EXISTS "${AZUROSE_WEBVIEW2_SDK_DIR}/build/native/x64/WebView2Loader.dll")
  message(STATUS "Azurose: enabling embedded WebView2 sign-in from ${AZUROSE_WEBVIEW2_SDK_DIR}")
  target_compile_definitions(${BINARY_NAME} PRIVATE "AZUROSE_HAS_WEBVIEW2=1")
  target_include_directories(${BINARY_NAME} PRIVATE
    "${AZUROSE_WEBVIEW2_SDK_DIR}/build/native/include")
  target_link_libraries(${BINARY_NAME} PRIVATE
    "${AZUROSE_WEBVIEW2_SDK_DIR}/build/native/x64/WebView2Loader.dll.lib")
  set(AZUROSE_WEBVIEW2_LOADER_DLL
    "${AZUROSE_WEBVIEW2_SDK_DIR}/build/native/x64/WebView2Loader.dll"
    PARENT_SCOPE)
else()
  message(STATUS "Azurose: WebView2 SDK not found at ${AZUROSE_WEBVIEW2_SDK_DIR}; embedded YTM sign-in disabled")
  target_compile_definitions(${BINARY_NAME} PRIVATE "AZUROSE_HAS_WEBVIEW2=0")
endif()

# Run the Flutter tool portions of the build. This must not be removed.
add_dependencies(${BINARY_NAME} flutter_assemble)
