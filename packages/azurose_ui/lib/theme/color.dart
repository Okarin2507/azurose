import 'package:material_ui/material_ui.dart';

/// Builds the app colour scheme from a seed colour.
///
/// The seed is the Rust `scheme_seed()` value: the cover accent when
/// `AccentFromCover` is on and the cover has a usable hue, otherwise the
/// default accent. The scheme variant stays [DynamicSchemeVariant.tonalSpot]
/// for continuity with Azurose 1.0 (§3.6 "Colour").
ColorScheme buildColorScheme({
  required Color seed,
  required Brightness brightness,
}) {
  return ColorScheme.fromSeed(
    seedColor: seed,
    brightness: brightness,
    dynamicSchemeVariant: DynamicSchemeVariant.tonalSpot,
  );
}

/// The Material 3 state-layer opacities.
///
/// Components in `material_ui` already paint their own state layers, so these
/// tokens are only for custom widgets (§3.6 allows custom widgets where
/// Material has no component): apply them to the scheme role that belongs to
/// the surface the widget sits on, never to a hand-picked colour.
///
/// Values come from the Material 3 state-layer tokens (m3.material.io, "State
/// layers").
abstract final class AzuroseStateLayers {
  /// Opacity of the state layer while a pointer hovers.
  static const double hover = 0.08;

  /// Opacity of the state layer while the element has focus.
  static const double focus = 0.10;

  /// Opacity of the state layer while the element is pressed.
  static const double pressed = 0.10;

  /// Opacity of the state layer while the element is dragged.
  static const double dragged = 0.16;

  /// Opacity of disabled content on a surface.
  static const double disabledContent = 0.38;

  /// Opacity of a disabled container.
  static const double disabledContainer = 0.12;
}
