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
/// * component appearance: every override below goes through the official
///   `ThemeData` component theme and colour-scheme roles, so the surfaces stay
///   tonal instead of falling back to harsh default borders and shadows,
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
  final BorderRadius fieldRadius = BorderRadius.circular(12);
  return ThemeData(
    colorScheme: colorScheme,
    // The asset-qualified family; non-Latin scripts reach the system fonts through fontconfig.
    fontFamily: AzuroseTypography.assetFamily,
    // Titles sit beside the back button on every platform, as in the Compose 1.0.1 app (UX_SPEC
    // §2.6b); Flutter would centre them on iOS.
    appBarTheme: const AppBarTheme(centerTitle: false),
    iconButtonTheme: const IconButtonThemeData(variant: expressive),
    filledButtonTheme: const FilledButtonThemeData(variant: expressive),
    elevatedButtonTheme: const ElevatedButtonThemeData(variant: expressive),
    outlinedButtonTheme: const OutlinedButtonThemeData(variant: expressive),
    extensions: const <ThemeExtension<dynamic>>[AzuroseMotion.expressive],
    searchBarTheme: SearchBarThemeData(
      elevation: const WidgetStatePropertyAll<double>(0),
      backgroundColor: WidgetStatePropertyAll<Color>(
        colorScheme.surfaceContainerHigh,
      ),
      surfaceTintColor: const WidgetStatePropertyAll<Color>(Colors.transparent),
      shape: const WidgetStatePropertyAll<OutlinedBorder>(StadiumBorder()),
      side: WidgetStateProperty.resolveWith<BorderSide?>((
        Set<WidgetState> states,
      ) {
        if (states.contains(WidgetState.focused)) {
          return BorderSide(color: colorScheme.primary, width: 1.5);
        }
        if (states.contains(WidgetState.hovered)) {
          return BorderSide(color: colorScheme.outlineVariant);
        }
        return BorderSide.none;
      }),
      hintStyle: WidgetStatePropertyAll<TextStyle?>(
        TextStyle(color: colorScheme.onSurfaceVariant),
      ),
    ),
    sliderTheme: SliderThemeData(
      // Touch-friendly 48 dp hit target by default (§3.6); desktop compact
      // controls (player bar seek & volume) apply zero-padding locally.
      trackHeight: 4,
      activeTrackColor: colorScheme.primary,
      inactiveTrackColor: colorScheme.surfaceContainerHighest,
      thumbColor: colorScheme.primary,
      overlayColor: colorScheme.primary.withValues(alpha: 0.12),
      thumbShape: const RoundSliderThumbShape(
        enabledThumbRadius: 7,
        elevation: 0,
        pressedElevation: 0,
      ),
    ),
    inputDecorationTheme: InputDecorationThemeData(
      filled: true,
      fillColor: colorScheme.surfaceContainerHigh,
      contentPadding: const EdgeInsets.symmetric(horizontal: 12, vertical: 12),
      border: OutlineInputBorder(
        borderRadius: fieldRadius,
        borderSide: BorderSide.none,
      ),
      enabledBorder: OutlineInputBorder(
        borderRadius: fieldRadius,
        borderSide: BorderSide.none,
      ),
      focusedBorder: OutlineInputBorder(
        borderRadius: fieldRadius,
        borderSide: BorderSide(color: colorScheme.primary, width: 1.5),
      ),
      errorBorder: OutlineInputBorder(
        borderRadius: fieldRadius,
        borderSide: BorderSide(color: colorScheme.error),
      ),
      focusedErrorBorder: OutlineInputBorder(
        borderRadius: fieldRadius,
        borderSide: BorderSide(color: colorScheme.error, width: 1.5),
      ),
    ),
    cardTheme: CardThemeData(
      color: colorScheme.surfaceContainerLow,
      elevation: 0,
      surfaceTintColor: Colors.transparent,
      shape: RoundedRectangleBorder(borderRadius: fieldRadius),
    ),
    chipTheme: ChipThemeData(
      backgroundColor: colorScheme.surfaceContainerLow,
      selectedColor: colorScheme.secondaryContainer,
      surfaceTintColor: Colors.transparent,
      elevation: 0,
      side: WidgetStateBorderSide.resolveWith((Set<WidgetState> states) {
        if (states.contains(WidgetState.selected)) {
          return BorderSide.none;
        }
        if (states.contains(WidgetState.disabled)) {
          return BorderSide(
            color: colorScheme.outlineVariant.withValues(alpha: 0.38),
          );
        }
        return BorderSide(color: colorScheme.outlineVariant);
      }),
    ),
    navigationRailTheme: NavigationRailThemeData(
      backgroundColor: colorScheme.surfaceContainerLow,
      indicatorColor: colorScheme.secondaryContainer,
    ),
    navigationBarTheme: NavigationBarThemeData(
      backgroundColor: colorScheme.surfaceContainer,
      indicatorColor: colorScheme.secondaryContainer,
      surfaceTintColor: Colors.transparent,
    ),
    tabBarTheme: TabBarThemeData(
      dividerColor: colorScheme.outlineVariant.withValues(alpha: 0.45),
      labelColor: colorScheme.primary,
      unselectedLabelColor: colorScheme.onSurfaceVariant,
    ),
    scrollbarTheme: const ScrollbarThemeData(
      radius: Radius.circular(999),
      minThumbLength: 40,
    ),
  );
}
