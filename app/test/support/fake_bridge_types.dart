part of 'fake_bridge.dart';

/// One bridge call, in order, so a test can assert what a widget or notifier sent.
final class BridgeCall {
  const BridgeCall(this.name, [this.argument]);

  final String name;
  final Object? argument;

  @override
  String toString() => 'BridgeCall($name, $argument)';
}

/// The info [FakeBridge.init] returns; the pump harnesses also install it as
/// the `bridgeInfoProvider` override, like bootstrap does for the real one.
const BridgeInfo testBridgeInfo = BridgeInfo(
  appDir: '/tmp/azurose-test',
  backend: BridgeBackend.silent,
  reused: false,
);

/// Why the fake refused a playback command.
enum FakeBridgeErrorCode { nothingToPlay, invalidArgument }

/// The fake's stand-in for the bridge's stable error codes.
final class FakeBridgeError extends Error {
  FakeBridgeError(this.code, this.message);

  final FakeBridgeErrorCode code;
  final String message;

  @override
  String toString() => 'FakeBridgeError($code): $message';
}
