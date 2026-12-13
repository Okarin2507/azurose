import 'package:flutter/painting.dart';

/// Typography tokens.
///
/// The app uses Roboto, bundled with this package as a subset
/// (Apache-2.0, see `fonts/roboto/LICENSE.txt`) at the two weights the
/// Material 3 type scale uses. Sizes, line heights and weights come from
/// `material_ui`'s Material 3 type scale: `ThemeData` picks it and
/// `MaterialApp` localizes it to the current script category. This file
/// carries the family and package so that both the bare `ThemeData` and the
/// localized theme resolve to the copy bundled here. Non-Latin scripts fall
/// back to the system fonts through fontconfig; the app's bundle rejects
/// bitmap fonts there (app/linux/azurose-fonts.conf), so the theme does not
/// list any fallback families (a family list costs PSS even for a Latin
/// library).
abstract final class AzuroseTypography {
  /// The font family this package declares in its `pubspec.yaml`.
  static const String family = 'Roboto';

  /// The package that bundles [family].
  static const String package = 'azurose_ui';

  /// The already-qualified family Flutter registers for the bundled subset.
  static const String assetFamily = 'packages/$package/$family';

  /// The bundled weights, and nothing else (§7.3 rule 7).
  ///
  /// The Material 3 type scale uses 400 for display, headline, title-large and
  /// body styles and 500 for title-medium/small and labels.
  static const List<FontWeight> weights = <FontWeight>[
    FontWeight.w400,
    FontWeight.w500,
  ];
}
