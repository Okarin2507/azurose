import 'package:azurose_ui/theme/color.dart';
import 'package:azurose_ui/theme/motion.dart';
import 'package:azurose_ui/theme/typography.dart';
import 'package:material_ui/material_ui.dart';

/// Builds the Azurose theme (§3.6) for one seed colour and brightness.
///
/// [seed] is the Rust `scheme_seed()` accent; [brightness] follows the user's
/// `ColorScheme` setting (System/Dark/Light). [variant] defaults to
/// [DynamicSchemeVariant.tonalSpot]; the O-14 evidence in `app/test/goldens/`
/// compares it with `vibrant` and `expressive` from the same seed without
/// changing the app's path. Everything else comes from `material_ui`:
///
/// * the Material 3 Expressive [StyleVariant], applied to every component that
///   has one in the pinned version (icon, filled, elevated and outlined
///   buttons),
/// * the Tonal Spot scheme from [ColorScheme.fromSeed],
/// * the Material 3 type scale with the bundled Roboto: the family is selected
///   here and the size/weight geometry comes from the localized theme that
///   `MaterialApp` installs from `Typography.material2021`,
/// * the official spring tokens, exposed as [AzuroseMotion],
/// * component shapes, motion and state layers: untouched, so they stay on the
///   library's official tokens (§3.6 rule 4),
/// * visual density: the library default, which is compact on desktop and
///   standard on mobile (§3.6 "Desktop specifics").
///
/// There is no `useMaterial3` switch and no component kit: the app grows by
/// composing the official widgets.
ThemeData buildTheme({
  required Color seed,
  required Brightness brightness,
  DynamicSchemeVariant variant = DynamicSchemeVariant.tonalSpot,
}) {
  final ColorScheme colorScheme = buildColorScheme(
    seed: seed,
    brightness: brightness,
    variant: variant,
  );
  const StyleVariant expressive = StyleVariant.material3Expressive;
  return ThemeData(
    colorScheme: colorScheme,
    // The asset-qualified family plus an explicit system fallback list; see
    // AzuroseTypography.assetFamily for why `package:` is not used here.
    fontFamily: AzuroseTypography.assetFamily,
    fontFamilyFallback: AzuroseTypography.fallbackFamilies,
    iconButtonTheme: const IconButtonThemeData(variant: expressive),
    filledButtonTheme: const FilledButtonThemeData(variant: expressive),
    elevatedButtonTheme: const ElevatedButtonThemeData(variant: expressive),
    outlinedButtonTheme: const OutlinedButtonThemeData(variant: expressive),
    extensions: const <ThemeExtension<dynamic>>[AzuroseMotion.expressive],
  );
}
