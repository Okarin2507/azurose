/// Theme, shell and tick-mode bridge models split from `bridge_models.dart`.
library;

/// The colour-scheme preference stored in the settings.
enum ColorSchemePreference { system, dark, light }

/// The theme inputs read once at bootstrap, and the live theme's start state.
final class ThemeSetup {
  const ThemeSetup({
    required this.seed,
    required this.accentFromCover,
    required this.colorScheme,
  });

  /// `0xRRGGBB`: the cover accent when usable, otherwise the default accent.
  final int seed;
  final bool accentFromCover;
  final ColorSchemePreference colorScheme;

  @override
  bool operator ==(Object other) =>
      identical(this, other) ||
      other is ThemeSetup &&
          seed == other.seed &&
          accentFromCover == other.accentFromCover &&
          colorScheme == other.colorScheme;

  @override
  int get hashCode => Object.hash(seed, accentFromCover, colorScheme);
}

/// The live colour preferences, re-read when settings are saved.
final class ColorPreferences {
  const ColorPreferences({
    required this.accentFromCover,
    required this.colorScheme,
  });

  final bool accentFromCover;
  final ColorSchemePreference colorScheme;
}

/// The shell's slice of the settings: the two switches the shell itself reads.
///
/// The full settings model belongs to the settings feature (WP5.5); the shell
/// only needs whether the desktop title bar's window buttons show and whether
/// the large rail starts extended (`SidebarVisible`, UX-D2).
final class ShellSettings {
  const ShellSettings({
    required this.showTitlebar,
    required this.sidebarVisible,
  });

  /// `ShowTitlebar`: when off, only the title bar's window buttons hide; the
  /// drag region and the search field stay (UX_SPEC §4.1, coordinator
  /// confirmation in the WP5.1 review).
  final bool showTitlebar;

  /// `SidebarVisible`: the Large rail's extended state (UX-D2).
  final bool sidebarVisible;
}

/// How often the engine emits position ticks (plan §3.2, tick throttling).
enum TickMode { active, unfocused, paused }
