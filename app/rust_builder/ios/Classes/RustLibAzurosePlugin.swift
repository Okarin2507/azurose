import Flutter

/// Minimal Flutter plugin entry point for the Rust bridge (WP9.3).
///
/// The Rust static library (`libazurose_bridge.a`) is built by Cargokit's
/// `build_pod.sh` script phase and force-loaded into this CocoaPod's framework
/// by `rust_lib_azurose.podspec`. There is no method channel here: the frb and
/// uniffi symbols call into the same Rust engine directly, so registering this
/// class is only what the Flutter tool needs to include the plugin pod.
public class RustLibAzurosePlugin: NSObject, FlutterPlugin {
  public static func register(with registrar: FlutterPluginRegistrar) {
    // No channel to register. The Rust engine is initialized from Dart
    // (`RustLib.init()`) or Swift (`engine_init` / `engine_register_backend`).
  }
}
