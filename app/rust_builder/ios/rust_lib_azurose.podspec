#
# Cargokit build hook for the iOS Runner (WP9.3, plan §3.1 principle 3).
#
# `build_pod.sh` compiles crates/azurose-bridge for the active Xcode platform/archs with
# the repo-pinned toolchain and the `release-ffi` profile, then lipos the static library
# into `libazurose_bridge.a`. `-force_load` keeps BOTH binding faces in the single
# Runner binary: frb symbols for Dart and uniffi symbols for Swift. Loading two copies
# of the bridge would mean two engine singletons, which §3.1 forbids.
#
Pod::Spec.new do |s|
  s.name             = 'rust_lib_azurose'
  s.version          = '0.0.1'
  s.summary          = 'Builds crates/azurose-bridge for the Azurose Flutter app (Cargokit).'
  s.description      = <<-DESC
Builds the azurose-bridge static library for iOS with Cargokit and links both the frb
and uniffi bindings into the Flutter Runner binary.
                       DESC
  s.homepage         = 'https://github.com/Okarin2507/azurose'
  s.license          = { :type => 'EUPL-1.2' }
  s.author           = { 'Azurose' => 'https://github.com/Okarin2507/azurose' }

  # The Swift marker class forces CocoaPods to build a framework we can link the
  # static library into; the Rust sources live in the workspace crate, not here.
  s.source           = { :path => '.' }
  s.source_files     = 'Classes/**/*'
  s.dependency 'Flutter'
  s.platform         = :ios, '15.0'

  s.swift_version = '5.0'

  s.script_phase = {
    :name => 'Build Rust library',
    # First argument is the crate directory relative to $PODS_TARGET_SRCROOT
    # (app/rust_builder/ios -> repo root); second is the Cargo package/library name.
    # CARGOKIT_CARGO_PROFILE selects the workspace `release-ffi` profile (D-11).
    :script => 'CARGOKIT_CARGO_PROFILE=release-ffi sh "$PODS_TARGET_SRCROOT/../cargokit/build_pod.sh" ../../../crates/azurose-bridge azurose_bridge',
    :execution_position => :before_compile,
    :input_files => ['${BUILT_PRODUCTS_DIR}/cargokit_phony'],
    # Let Xcode know the static library referenced in -force_load below is
    # created by this build step. build_pod.sh writes it to
    # $PODS_CONFIGURATION_BUILD_DIR/$PRODUCT_NAME/libazurose_bridge.a.
    :output_files => ["${PODS_CONFIGURATION_BUILD_DIR}/${PRODUCT_NAME}/libazurose_bridge.a"],
  }

  s.pod_target_xcconfig = {
    'DEFINES_MODULE' => 'YES',
    # Flutter.framework does not contain a i386 slice.
    'EXCLUDED_ARCHS[sdk=iphonesimulator*]' => 'i386',
    # Both faces (frb for Dart, uniffi for Swift) must be linked into the one
    # Runner binary, even though nothing in this pod references them at compile time.
    'OTHER_LDFLAGS' => '-force_load ${PODS_CONFIGURATION_BUILD_DIR}/${PRODUCT_NAME}/libazurose_bridge.a',
  }
end
