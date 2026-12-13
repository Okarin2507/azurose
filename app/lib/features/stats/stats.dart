/// Stats' public surface: its routes and entry widgets only.
library;

export 'package:azurose/features/stats/presentation/pages/stats_page.dart';

/// Stats' routes (UX_SPEC §3.1 S14/S15).
abstract final class StatsRoutes {
  /// Listening statistics.
  static const String stats = '/stats';
}
