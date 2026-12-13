/// Search's public surface: its routes and entry widgets only.
library;

export 'package:azurose/features/search/presentation/pages/search_page.dart';

/// Search's route (UX_SPEC §2.3, §3.1 S8).
abstract final class SearchRoutes {
  /// The global search destination.
  static const String search = '/search';
}
