/// One ranked album row (WP5.7); delegates layout to [RankedStatsRow].
/// Display-only: the ranked album carries a sample track id, not the album key its page needs.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/features/stats/presentation/widgets/ranked_stats_row.dart';
import 'package:flutter/widgets.dart';

/// A top-album row.
class RankedAlbumRow extends StatelessWidget {
  const RankedAlbumRow({
    required this.rank,
    required this.album,
    this.coverPath,
    super.key,
  });

  /// Zero-based rank in its list.
  final int rank;
  final RankedAlbum album;
  final String? coverPath;

  @override
  Widget build(BuildContext context) => RankedStatsRow(
    rank: rank,
    title: album.title,
    subtitle: album.artist,
    plays: album.plays,
    ms: album.ms,
    coverPath: coverPath,
  );
}
