import 'package:flutter/painting.dart';

/// The Material 3 shape scale, as corner radii, in logical pixels.
///
/// `material_ui` components already use their own token shapes, so nothing in
/// this package rewrites them. These tokens exist for the custom widgets §3.6
/// allows (cover image, synced lyrics view, PEQ graph, stats charts, recap
/// story, desktop title bar, mini-player window) so they round like the
/// surrounding Material surfaces instead of picking a radius per call site.
///
/// For a non-rounded expressive shape, use the official
/// `MaterialShapes` catalogue (`MaterialShapes.cookie9Sided` and friends) from
/// `material_ui` with an `MaterialShapeBorder`; never draw one by hand.
///
/// Values are the Material 3 shape-scale tokens (m3.material.io, "Shape
/// scale").
abstract final class AzuroseShapes {
  /// Extra-small corners: menus, snackbars.
  static const double extraSmall = 4;

  /// Small corners: chips, small cards.
  static const double small = 8;

  /// Medium corners: cards, list containers.
  static const double medium = 12;

  /// Large corners: navigation drawers, large containers.
  static const double large = 16;

  /// Extra-large corners: dialogs, sheets, FABs.
  static const double extraLarge = 28;

  /// [extraSmall] as a [BorderRadius], for `ClipRRect` and `BorderRadius` APIs.
  static const BorderRadius borderExtraSmall = BorderRadius.all(
    Radius.circular(extraSmall),
  );

  /// [small] as a [BorderRadius].
  static const BorderRadius borderSmall = BorderRadius.all(
    Radius.circular(small),
  );

  /// [medium] as a [BorderRadius].
  static const BorderRadius borderMedium = BorderRadius.all(
    Radius.circular(medium),
  );

  /// [large] as a [BorderRadius].
  static const BorderRadius borderLarge = BorderRadius.all(
    Radius.circular(large),
  );

  /// [extraLarge] as a [BorderRadius].
  static const BorderRadius borderExtraLarge = BorderRadius.all(
    Radius.circular(extraLarge),
  );
}
