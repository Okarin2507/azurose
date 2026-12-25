#
# Azurose iOS platform plugin (WP9.4–WP9.6): AVAudioEngine playback backend,
# Now Playing / Remote Command Center and security-scoped library roots.
#
Pod::Spec.new do |s|
  s.name             = 'azurose_platform'
  s.version          = '0.0.1'
  s.summary          = 'Azurose iOS platform plugin: AVAudioEngine, Now Playing and library roots.'
  s.description      = <<-DESC
Azurose iOS platform plugin: the AVAudioEngine playback backend, the
Now Playing / Remote Command Center integration and the security-scoped library
roots, all talking to the shared Rust engine over uniffi.
                       DESC
  s.homepage         = 'https://github.com/Okarin2507/azurose'
  s.license          = { :type => 'EUPL-1.2' }
  s.author           = { 'Okarin2507' => 'okarin2507@users.noreply.github.com' }
  s.source           = { :path => '.' }
  s.source_files     = 'Classes/**/*.swift'
  s.preserve_paths   = 'Classes/Generated/module.modulemap', 'Classes/Generated/azurose_bridgeFFI.h'
  s.dependency 'Flutter'
  # Link against the single rust_lib_azurose dynamic framework (which force-loads
  # libazurose_bridge.a once for both frb and uniffi); never statically link a second
  # copy of libazurose_bridge.a here.
  s.dependency 'rust_lib_azurose'
  s.platform         = :ios, '15.0'
  # Swift 5.9+ source; Xcode's SWIFT_VERSION setting only accepts language modes
  # (4.0/4.2/5.0/6.0), so this pod compiles in Swift 5 language mode.
  s.swift_version    = '5.0'
  s.frameworks       = 'AVFoundation', 'CoreMedia', 'CoreVideo', 'MediaPlayer', 'MediaToolbox', 'QuartzCore', 'UIKit', 'UniformTypeIdentifiers', 'WebKit'
  s.pod_target_xcconfig = {
    'DEFINES_MODULE' => 'YES',
    'SWIFT_INCLUDE_PATHS' => '$(inherited) $(PODS_TARGET_SRCROOT)/Classes/Generated',
  }
end
