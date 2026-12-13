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
  /// Only the scripts whose fontconfig charset query returns a bitmap PCF font are listed.
  /// On this machine `fc-match ':charset=0e01'` (Thai) resolves to `7x13.pcf.gz` and
  /// `:charset=0600` (Arabic) to `10x20.pcf.gz`; Skia paints those as blank glyphs. Naming the
  /// outline Noto family first fixes both. CJK (wqy-zenhei), Hebrew (DejaVu Sans) and
  /// Vietnamese (the bundled Roboto subset) already resolve to outline fonts, so they are
  /// deliberately not listed: every extra family is mapped into PSS even for a Latin library.
  static const List<String> fallbackFamilies = <String>[
    'Noto Sans Thai',
    'Noto Sans Arabic',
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
