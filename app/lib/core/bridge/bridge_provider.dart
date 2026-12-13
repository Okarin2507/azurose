/// The one bridge instance the app talks to.
///
/// Overridden in `main.dart` with the frb implementation, and in tests with a fake. Keeping the
/// provider here (not in `app/`) lets the `application/` layer reach the bridge without importing
/// the composition root.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

/// Throws unless `main.dart` (or a test) overrides it: the app never constructs the bridge in a
/// provider, because bootstrap must await `Bridge.init` before the first frame.
final Provider<Bridge> bridgeProvider = Provider<Bridge>(
  (Ref ref) => throw UnimplementedError(
    'bridgeProvider must be overridden at bootstrap',
  ),
  name: 'bridge',
);
