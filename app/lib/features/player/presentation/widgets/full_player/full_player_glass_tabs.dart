/// The wide full player's translucent glass tab card (WP5.19b).
///
/// Feature-private: the wide and stacked layouts import it directly;
/// it is not part of the player barrel. A shaped `Material` (not a
/// decorated box) so the rows' ink and selected-tile colours paint on
/// it instead of hiding underneath.
library;

import 'package:azurose/features/player/presentation/widgets/full_player/full_player_tabs.dart';
import 'package:material_ui/material_ui.dart';

/// The glass card holding the shared "Up next | Lyrics" tabs.
///
/// When [onDarkBackdrop] is true (blurred artwork scrim on desktop), the card
/// renders inside a dark-contrast theme derived from the current accent seed
/// so queue rows and synced lyrics remain crisp in both light and dark modes,
/// matching the legacy iced glass panel.
class FullPlayerGlassTabs extends StatelessWidget {
  const FullPlayerGlassTabs({this.onDarkBackdrop = false, super.key});

  final bool onDarkBackdrop;

  static Color? _cachedDarkSeed;
  static ColorScheme? _cachedDarkScheme;

  static ColorScheme _darkSchemeFor(Color seed) {
    if (_cachedDarkSeed != seed || _cachedDarkScheme == null) {
      _cachedDarkSeed = seed;
      _cachedDarkScheme = ColorScheme.fromSeed(
        seedColor: seed,
        brightness: Brightness.dark,
      );
    }
    return _cachedDarkScheme!;
  }

  @override
  Widget build(BuildContext context) {
    final ThemeData base = Theme.of(context);
    final ColorScheme scheme = base.colorScheme;
    if (onDarkBackdrop) {
      final ColorScheme darkScheme = base.brightness == Brightness.dark
          ? scheme
          : _darkSchemeFor(scheme.primary);
      final Color glassFill = Color.alphaBlend(
        darkScheme.primary.withValues(alpha: 0.12),
        darkScheme.surfaceContainerLow,
      ).withValues(alpha: 0.80);
      return Theme(
        data: base.copyWith(
          colorScheme: darkScheme,
          textTheme: Typography.material2021().white.merge(
            base.textTheme.apply(
              bodyColor: darkScheme.onSurface,
              displayColor: darkScheme.onSurface,
            ),
          ),
          tabBarTheme: base.tabBarTheme.copyWith(
            labelColor: darkScheme.onSurface,
            unselectedLabelColor: darkScheme.onSurfaceVariant,
            indicatorColor: darkScheme.primary,
            dividerColor: Colors.white.withValues(alpha: 0.14),
          ),
        ),
        child: Material(
          color: glassFill,
          shape: RoundedRectangleBorder(
            side: BorderSide(color: Colors.white.withValues(alpha: 0.14)),
            borderRadius: BorderRadius.circular(18),
          ),
          clipBehavior: Clip.antiAlias,
          child: const FullPlayerTabs(),
        ),
      );
    }
    return Material(
      color: scheme.surfaceContainerHigh.withValues(alpha: 0.82),
      shape: RoundedRectangleBorder(
        side: BorderSide(color: scheme.outlineVariant.withValues(alpha: 0.65)),
        borderRadius: BorderRadius.circular(18),
      ),
      clipBehavior: Clip.antiAlias,
      child: const FullPlayerTabs(),
    );
  }
}
