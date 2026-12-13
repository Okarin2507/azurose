import 'package:flutter/painting.dart';

/// Typography tokens.
///
/// The app uses Roboto, bundled with this package as a subset
/// (Apache-2.0, see `fonts/roboto/LICENSE.txt`) at the two weights the
/// Material 3 type scale uses. Sizes, line heights and weights come from
/// `material_ui`'s Material 3 type scale: `ThemeData` picks it and
/// `MaterialApp` localizes it to the current script category. This file
/// carries the family and package so that both the bare `ThemeData` and the
/// localized theme resolve to the copy bundled here, and names the system
/// outline families used for scripts the subset does not cover.
abstract final class AzuroseTypography {
  /// The font family this package declares in its `pubspec.yaml`.
  static const String family = 'Roboto';

  /// The package that bundles [family].
  static const String package = 'azurose_ui';

  /// The already-qualified family Flutter registers for the bundled subset.
  ///
  /// The theme passes this as `ThemeData.fontFamily` instead of the
  /// `family`/`package` pair. `ThemeData.package` prefixes *fallback* family
  /// names too (`packages/azurose_ui/Noto Sans Thai`), which no system font
  /// has; the plain fallback list below would then never resolve.
  static const String assetFamily = 'packages/$package/$family';

  /// System outline families tried before fontconfig's own fallback order.
  ///
  /// Fontconfig can list bitmap PCF fonts first for a script — Thai resolves
  /// to `Misc Fixed` by charset on CachyOS — and Skia paints those as blank
  /// glyphs. Naming the Noto outline families first keeps Thai, Arabic,
  /// Hebrew and CJK legible without bundling multi-megabyte fonts (§7.3 rule
  /// 7); a missing family is skipped, and unmatched scripts still reach the
  /// system fallback.
  static const List<String> fallbackFamilies = <String>[
    'Noto Sans Thai',
    'Noto Sans Thai Looped',
    'Noto Sans Arabic',
    'Noto Sans Hebrew',
    'Noto Sans CJK JP',
    'Noto Sans CJK KR',
    'Noto Sans CJK SC',
    'Noto Sans CJK TC',
    'Noto Sans',
    'DejaVu Sans',
  ];

  /// The bundled weights, and nothing else (§7.3 rule 7).
  ///
  /// The Material 3 type scale uses 400 for display, headline, title-large and
  /// body styles and 500 for title-medium/small and labels.
  static const List<FontWeight> weights = <FontWeight>[
    FontWeight.w400,
    FontWeight.w500,
  ];
}
