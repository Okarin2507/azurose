/// Stats' public surface: its routes and entry widgets only.
library;

import 'package:azurose/core/bridge/models/stats_models.dart';

export 'package:azurose/features/stats/presentation/pages/stats_page.dart';
export 'package:azurose/features/stats/presentation/pages/recap_not_found_page.dart';
export 'package:azurose/features/stats/presentation/pages/recap_page.dart';

/// Stats' routes (UX_SPEC §3.1 S14/S15).
abstract final class StatsRoutes {
  /// Listening statistics.
  static const String stats = '/stats';

  /// The recap story for [period] (a fullscreen dialog page, §4.9).
  /// `fromDue` marks a story opened from the due card, which changes the seen rule.
  static String recapFor(RecapPeriod period, {bool fromDue = false}) =>
      '/stats/recap/${period.routeSegment}${fromDue ? '?fromDue=1' : ''}';
}
