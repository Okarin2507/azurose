/// The cover image, with a placeholder and an error state (WP5.0).
///
/// Material has no image component that decodes a cover at the size it is
/// drawn, so this is one of the custom widgets §3.6 allows. It only composes
/// scheme roles, the `TextTheme` and the bundled Material Symbols; it paints no
/// component and imitates nothing.
///
/// Covers arrive from the Rust cover cache as a file path (§8 of the plan).
/// The image is decoded at `cacheWidth`/`cacheHeight` = laid-out size × device
/// pixel ratio (§7.3), never at the source resolution: a 3000×3000 cover would
/// otherwise cost tens of megabytes in the image cache.
library;

import 'dart:io';

import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:material_ui/material_ui.dart';

/// A cover image sized by its parent.
class CoverImage extends StatelessWidget {
  const CoverImage({
    this.path,
    this.letter,
    this.semanticLabel,
    this.placeholderIcon = AzuroseIcons.album,
    this.fit = BoxFit.cover,
    super.key,
  });

  /// The cover cache path, or null for a cover-less album or track.
  final String? path;

  /// The fallback letter tile (the album name's first letter), per UX_SPEC
  /// §4.2: a cover-less album shows an album-name letter tile.
  final String? letter;

  /// The accessibility label; null draws the cover as decorative.
  final String? semanticLabel;

  /// The glyph of the generic placeholder when there is no letter tile.
  final IconData placeholderIcon;

  final BoxFit fit;

  /// Decode buckets for the long edge; a resize within one bucket reuses the
  /// same image, and the bucket list caps the decoded size.
  static const List<int> _decodeBuckets = <int>[
    64,
    128,
    256,
    384,
    512,
    768,
    1024,
  ];

  @override
  Widget build(BuildContext context) {
    final Widget image = LayoutBuilder(
      builder: (BuildContext context, BoxConstraints constraints) {
        final String? file = path;
        if (file == null || file.isEmpty) {
          return _Placeholder(letter: letter, icon: placeholderIcon);
        }
        final double dpr = MediaQuery.devicePixelRatioOf(context);
        // One edge only: decode by the longer side and let BoxFit.cover crop
        // the other, so the aspect ratio is preserved and a resize step within
        // the same bucket does not re-decode.
        final double width = constraints.hasBoundedWidth
            ? constraints.maxWidth
            : 48;
        final double height = constraints.hasBoundedHeight
            ? constraints.maxHeight
            : width;
        final double target = (width > height ? width : height) * dpr;
        final int cacheWidth = _decodeBuckets.firstWhere(
          (int bucket) => bucket >= target,
          orElse: () => _decodeBuckets.last,
        );
        return Image.file(
          File(file),
          fit: fit,
          cacheWidth: cacheWidth,
          filterQuality: FilterQuality.low,
          errorBuilder: (
            BuildContext context,
            Object error,
            StackTrace? stackTrace,
          ) => _Placeholder(letter: letter, icon: placeholderIcon),
        );
      },
    );
    final String? label = semanticLabel;
    if (label == null) {
      return ExcludeSemantics(child: image);
    }
    return Semantics(image: true, label: label, child: image);
  }
}

class _Placeholder extends StatelessWidget {
  const _Placeholder({required this.letter, required this.icon});

  final String? letter;
  final IconData icon;

  @override
  Widget build(BuildContext context) {
    final ColorScheme scheme = Theme.of(context).colorScheme;
    final TextTheme text = Theme.of(context).textTheme;
    final String? tile = letter;
    final String glyph = tile == null || tile.trim().isEmpty
        ? ''
        : String.fromCharCode(tile.trim().runes.first).toUpperCase();
    return ColoredBox(
      color: scheme.surfaceContainerHighest,
      child: Center(
        child: glyph.isEmpty
            ? Icon(icon, color: scheme.onSurfaceVariant)
            : Text(
                glyph,
                style: text.headlineSmall?.copyWith(
                  color: scheme.onSurfaceVariant,
                ),
              ),
      ),
    );
  }
}
