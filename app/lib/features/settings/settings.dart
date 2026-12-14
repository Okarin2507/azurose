/// Settings' public surface: its routes and entry widgets only.
library;

export 'package:azurose/features/settings/presentation/pages/settings_page.dart';
export 'package:azurose/features/settings/presentation/widgets/settings_text_entry_dialog.dart';

/// Settings' routes (UX_SPEC §2.3, §3.1 S13).
abstract final class SettingsRoutes {
  /// The settings index.
  static const String settings = '/settings';

  /// One settings group; `group` is the group's ARB key segment.
  static String group(String group) => '/settings/$group';
}
