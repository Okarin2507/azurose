/// The app-side face of the Rust bridge: one barrel over the domain files.
///
/// This is the only place outside `core/bridge/frb_bridge.dart` that knows what the projection
/// store (O-05) and the widgets consume; it holds plain immutable models and interfaces, never a
/// generated `src/rust` type (§3.8 Dart rule 1). The frb implementation maps DTOs here, and tests
/// implement the same interface with a fake.
library;

export 'package:azurose/core/bridge/api/bridge_api.dart';
export 'package:azurose/core/bridge/api/bridge_error_format.dart';
export 'package:azurose/core/bridge/models/bridge_models.dart';
export 'package:azurose/core/bridge/api/bridge_settings_api.dart';
export 'package:azurose/core/bridge/api/bridge_stats_api.dart';
export 'package:azurose/core/bridge/api/bridge_ytm_api.dart';
export 'package:azurose/core/bridge/models/bridge_ytm_models.dart';
export 'package:azurose/core/bridge/models/bridge_platform.dart';
export 'package:azurose/core/bridge/models/collections_models.dart';
export 'package:azurose/core/bridge/models/event_models.dart';
export 'package:azurose/core/bridge/models/library_models.dart';
export 'package:azurose/core/bridge/models/lyrics_models.dart';
export 'package:azurose/core/bridge/models/online_models.dart';
export 'package:azurose/core/bridge/models/settings_models.dart';
export 'package:azurose/core/bridge/models/stats_models.dart';
export 'package:azurose/core/bridge/models/tag_models.dart';
export 'package:azurose/core/bridge/models/track_scope.dart';
