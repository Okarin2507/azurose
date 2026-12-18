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
    final double horizontalPadding = availableWidth >= 600 ? 24 : 16;
    final double gridWidth = math.max(
      1,
      availableWidth - horizontalPadding * 2,
    );
    return AlbumGridMetrics._fromGrid(
      gridWidth,
      horizontalPadding,
      textScale: textScale,
    );
  }

  /// Metrics for a grid whose width is already inside its horizontal padding
  /// (for example a sliver grid in a padded detail page).
  factory AlbumGridMetrics.forGridWidth(
    double gridWidth, {
    double textScale = 1,
  }) => AlbumGridMetrics._fromGrid(
    math.max(1, gridWidth),
    0,
    textScale: textScale,
  );

  factory AlbumGridMetrics._fromGrid(
    double gridWidth,
    double horizontalPadding, {
    double textScale = 1,
  }) {
    const double spacing = 12;
    final int columns = _columnsFor(gridWidth);
    final double cardWidth = (gridWidth - spacing * (columns - 1)) / columns;
    return AlbumGridMetrics._(
      columns: columns,
      horizontalPadding: horizontalPadding,
      spacing: spacing,
      cardWidth: cardWidth,
      // AlbumCard: square cover + the 74 dp title/subtitle/quality block at
      // 100% text; scaled up so 200% text never overflows the card.
      cardHeight:
          cardWidth + 74 + ((textScale - 1).clamp(0.0, 3.0) * 52),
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
