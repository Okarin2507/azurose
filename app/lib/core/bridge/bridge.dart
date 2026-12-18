/// The app-side face of the Rust bridge: one barrel over the domain files.
///
/// This is the only place outside `core/bridge/frb_bridge.dart` that knows what the projection
/// store (O-05) and the widgets consume; it holds plain immutable models and interfaces, never a
/// generated `src/rust` type (§3.8 Dart rule 1). The frb implementation maps DTOs here, and tests
/// implement the same interface with a fake.
library;

export 'package:azurose/core/bridge/bridge_api.dart';
export 'package:azurose/core/bridge/bridge_error_format.dart';
export 'package:azurose/core/bridge/bridge_models.dart';
export 'package:azurose/core/bridge/bridge_settings_api.dart';
export 'package:azurose/core/bridge/bridge_stats_api.dart';
export 'package:azurose/core/bridge/bridge_ytm_api.dart';
export 'package:azurose/core/bridge/bridge_ytm_models.dart';
export 'package:azurose/core/bridge/bridge_platform.dart';
export 'package:azurose/core/bridge/collections_models.dart';
export 'package:azurose/core/bridge/event_models.dart';
export 'package:azurose/core/bridge/library_models.dart';
export 'package:azurose/core/bridge/lyrics_models.dart';
export 'package:azurose/core/bridge/online_models.dart';
export 'package:azurose/core/bridge/settings_models.dart';
export 'package:azurose/core/bridge/stats_models.dart';
export 'package:azurose/core/bridge/tag_models.dart';
export 'package:azurose/core/bridge/track_scope.dart';
