# The Flutter tooling requires that developers have CMake 3.10 or later
# installed. You should not increase this version, as doing so will cause
# the plugin to fail to compile for some customers of the plugin.
cmake_minimum_required(VERSION 3.10)
cmake_policy(SET CMP0079 NEW)

# Project-level configuration.
set(PROJECT_NAME "rust_lib_azurose")
project(${PROJECT_NAME} LANGUAGES CXX)

# Azurose: release builds use the workspace's `release-ffi` profile (panic = "unwind"
# across the FFI boundary, plan D-11). Cargokit passes it through as `--profile`, so the
# artifacts land in `target/<triple>/release-ffi/` instead of `release/`.
set(CARGOKIT_CARGO_PROFILE "release-ffi")

# Cargokit's build tool is Dart and looks for `dart` on PATH unless FLUTTER_ROOT is set. Flutter
# knows its own SDK only inside linux/flutter; read its generated config so the custom command
# below can pass the concrete Dart executable on (no personal paths in this file).
# `REALPATH` matters: this file is configured through Flutter's `.plugin_symlinks`, and a literal
# `..` would be collapsed before the symlink is followed.
if(NOT FLUTTER_ROOT)
  get_filename_component(_azurose_plugin_dir "${CMAKE_CURRENT_SOURCE_DIR}" REALPATH)
  include("${_azurose_plugin_dir}/../../linux/flutter/ephemeral/generated_config.cmake")
endif()

include("../cargokit/cmake/cargokit.cmake")
# The crate lives in the workspace, not next to the app: app/rust_builder/linux -> repo root.
apply_cargokit(${PROJECT_NAME} ../../../crates/azurose-bridge azurose_bridge "")
target_link_libraries(${BINARY_NAME} PRIVATE "${${PROJECT_NAME}_cargokit_lib}")

# List of absolute paths to libraries that should be bundled with the plugin.
# This list could contain prebuilt libraries, or libraries created by an
# external build triggered from this build file.
set(rust_lib_azurose_bundled_libraries
  "${${PROJECT_NAME}_cargokit_lib}"
  PARENT_SCOPE
)
