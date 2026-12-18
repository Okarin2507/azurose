/// Feature flags shared by the shell and features (WP6.5 shell slot wiring).
///
/// `ytmEnabledProvider` is the single switch the compact bar checks for slot 4
/// (YT Music replacing Stats, D-30) and the Library compact header checks for
/// its Stats action button. P10 (`WP10.2c`) replaces this constant provider
/// with the engine's `YtmEnabled` setting / compile-time feature gate; until
/// then it stays false and costs no settings read at startup.
library;

import 'package:flutter_riverpod/flutter_riverpod.dart';

/// Whether YouTube Music occupies the compact bar's 4th destination.
final Provider<bool> ytmEnabledProvider = Provider<bool>(
  (Ref ref) => false,
  name: 'ytmEnabled',
);
