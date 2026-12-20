/// Responsive geometry for the Library album grids (legacy iced 1.0's
/// `compute_grid_layout`: 7 columns at 1920 px down to 2 at compact widths,
/// 12 dp gaps, square covers with a fixed text block below).
library;

import 'dart:math' as math;

import 'package:flutter/widgets.dart' show EdgeInsets;

/// Column count, spacing and card size for one available width.
class AlbumGridMetrics {
  const AlbumGridMetrics._({
    required this.columns,
    required this.horizontalPadding,
    required this.spacing,
    required this.cardWidth,
    required this.cardHeight,
  });

  /// Metrics for a page section whose full width includes its horizontal
  /// padding.
  factory AlbumGridMetrics.forWidth(
    double availableWidth, {
    double textScale = 1,
  }) {
    final bool compact = availableWidth < 600;
    final double horizontalPadding = availableWidth >= 600 ? 24 : 16;
    final double gridWidth = math.max(
      1,
      availableWidth - horizontalPadding * 2,
    );
    return AlbumGridMetrics._fromGrid(
      gridWidth,
      horizontalPadding,
      compact: compact,
      textScale: textScale,
    );
  }

  /// Metrics for a grid whose width is already inside its horizontal padding
  /// (for example a sliver grid in a padded detail page).
  factory AlbumGridMetrics.forGridWidth(
    double gridWidth, {
    double textScale = 1,
    bool compact = false,
  }) => AlbumGridMetrics._fromGrid(
    math.max(1, gridWidth),
    0,
    compact: compact,
    textScale: textScale,
  );

  factory AlbumGridMetrics._fromGrid(
    double gridWidth,
    double horizontalPadding, {
    required bool compact,
    double textScale = 1,
  }) {
    const double spacing = 12;
    final int columns = _columnsFor(gridWidth);
    final double cardWidth = (gridWidth - spacing * (columns - 1)) / columns;
    // Wide iced 1.0.0: square cover + the 70 dp title/subtitle block.
    // Compact Compose 1.0.1: 2-line title + artist + meta need 94 dp, and
    // scale so 200% text never overflows the card.
    final double baseText = compact ? 94 : 70;
    final double scaledText = compact ? 74 : 52;
    return AlbumGridMetrics._(
      columns: columns,
      horizontalPadding: horizontalPadding,
      spacing: spacing,
      cardWidth: cardWidth,
      cardHeight:
          cardWidth + baseText + ((textScale - 1).clamp(0.0, 3.0) * scaledText),
    );
  }

  final int columns;
  final double horizontalPadding;
  final double spacing;
  final double cardWidth;
  final double cardHeight;

  /// Padding for a full-page grid.
  EdgeInsets get gridPadding =>
      EdgeInsets.fromLTRB(horizontalPadding, 16, horizontalPadding, 24);

  static int _columnsFor(double width) {
    if (width >= 1512) {
      return 7;
    }
    if (width >= 1256) {
      return 6;
    }
    if (width >= 1000) {
      return 5;
    }
    if (width >= 744) {
      return 4;
    }
    if (width >= 488) {
      return 3;
    }
    return 2;
  }
}
