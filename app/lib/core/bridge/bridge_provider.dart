/// The one bridge instance the app talks to, and the info its `init` returned.
///
/// Overridden in `main.dart` with the frb implementation, and in tests with a fake. Keeping the
/// providers here (not in `app/`) lets the `application/` layer reach the bridge without importing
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

/// What `Bridge.init` produced (the app directory), retained at bootstrap so
/// error details can name the library file (§8.1 S2). Null when no override
/// was installed (most tests), so callers must tolerate its absence.
final Provider<BridgeInfo?> bridgeInfoProvider = Provider<BridgeInfo?>(
  (Ref ref) => null,
  name: 'bridgeInfo',
);
