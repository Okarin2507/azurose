/// One ranked artist row (WP5.7); delegates layout to [RankedStatsRow].
/// Display-only: the ranked artist carries no engine artist key to open.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/features/stats/presentation/widgets/ranked_stats_row.dart';
import 'package:flutter/widgets.dart';

/// A top-artist row.
class RankedArtistRow extends StatelessWidget {
  const RankedArtistRow({
    required this.rank,
    required this.artist,
    this.coverPath,
    super.key,
  });

  /// Zero-based rank in its list.
  final int rank;
  final RankedArtist artist;
  final String? coverPath;

  @override
  Widget build(BuildContext context) => RankedStatsRow(
    rank: rank,
    title: artist.name,
    plays: artist.plays,
    ms: artist.ms,
    coverPath: coverPath,
  );
}
