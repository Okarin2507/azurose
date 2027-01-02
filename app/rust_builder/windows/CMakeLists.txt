cmake_minimum_required(VERSION 3.14)
set(PROJECT_NAME "rust_lib_azurose")
project(${PROJECT_NAME} LANGUAGES CXX)

# Azurose: release builds use the workspace's `release-ffi` profile (panic = "unwind"
# across the FFI boundary, plan D-11). Cargokit passes it through as `--profile`, so the
# artifacts land in `target/<triple>/release-ffi/` instead of `release/`.
set(CARGOKIT_CARGO_PROFILE "release-ffi")

# Cargokit's `run_build_tool.cmd` resolves Dart under `%FLUTTER_ROOT%`. Flutter generates
# `FLUTTER_ROOT` inside `windows/flutter/ephemeral/generated_config.cmake` in the `flutter`
# subdirectory scope; read it here when the parent scope does not carry it.
if(NOT FLUTTER_ROOT AND EXISTS "${CMAKE_SOURCE_DIR}/flutter/ephemeral/generated_config.cmake")
  include("${CMAKE_SOURCE_DIR}/flutter/ephemeral/generated_config.cmake")
endif()

include("../cargokit/cmake/cargokit.cmake")
# Resolve the crate path from `${CMAKE_SOURCE_DIR}` (`app/windows`) rather than traversing
# `..` out of `.plugin_symlinks`: Win32 normalises `..` lexically before reparse points.
get_filename_component(_azurose_bridge_dir
  "${CMAKE_SOURCE_DIR}/../../crates/azurose-bridge" ABSOLUTE)
apply_cargokit(${PROJECT_NAME} "${_azurose_bridge_dir}" azurose_bridge "")

# List of absolute paths to libraries that should be bundled with the plugin.
set(rust_lib_azurose_bundled_libraries
  "${${PROJECT_NAME}_cargokit_lib}"
  PARENT_SCOPE
)
