import 'package:material_ui/material_ui.dart';

/// Builds the app colour scheme from a seed colour.
///
/// The seed is the Rust `scheme_seed()` value: the cover accent when
/// `AccentFromCover` is on and the cover has a usable hue, otherwise the
/// default accent. [variant] defaults to [DynamicSchemeVariant.tonalSpot], the
/// variant the 1.0 apps used; WP4.5's O-14 evidence renders the same seed with
/// [DynamicSchemeVariant.vibrant] and [DynamicSchemeVariant.expressive] in its
/// goldens.
///
/// State layers stay on the official component defaults. Custom widgets take
/// their shapes from [MaterialShapes] (§3.6 rule 4); there is no local shape or
/// opacity table.
ColorScheme buildColorScheme({
  required Color seed,
  required Brightness brightness,
  DynamicSchemeVariant variant = DynamicSchemeVariant.tonalSpot,
}) {
  return ColorScheme.fromSeed(
    seedColor: seed,
    brightness: brightness,
    dynamicSchemeVariant: variant,
  );
}
