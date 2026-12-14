/// The Stats ranked-list tabs (UX_SPEC §4.9): the full top-tracks / top-artists /
/// top-albums lists of the period on one filled `Card` panel.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/features/stats/application/stats_controller.dart';
import 'package:azurose/features/stats/presentation/widgets/ranked_album_row.dart';
import 'package:azurose/features/stats/presentation/widgets/ranked_artist_row.dart';
import 'package:azurose/features/stats/presentation/widgets/ranked_track_row.dart';
import 'package:material_ui/material_ui.dart';

/// The full ranked list for [tab] (tracks, artists or albums).
class RankingsSection extends StatelessWidget {
  const RankingsSection({
    required this.tab,
    required this.summary,
    required this.coverByTrackId,
    required this.onPlayTrack,
    super.key,
  });

  final StatsTab tab;
  final RecapSummary summary;
  final Map<String, String?> coverByTrackId;
  final ValueChanged<String> onPlayTrack;

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final TextTheme text = Theme.of(context).textTheme;
    final (String title, Widget body) = switch (tab) {
      StatsTab.tracks => (
        l10n.statsTopTracks,
        Column(
          mainAxisSize: MainAxisSize.min,
          children: <Widget>[
            for (int i = 0; i < summary.topTracks.length; i++)
              RankedTrackRow(
                rank: i,
                track: summary.topTracks[i],
                coverPath: summary.topTracks[i].id == null
                    ? null
                    : coverByTrackId[summary.topTracks[i].id],
                onPlay: summary.topTracks[i].id == null
                    ? null
                    : () => onPlayTrack(summary.topTracks[i].id!),
              ),
          ],
        ),
      ),
      StatsTab.artists => (
        l10n.statsTopArtists,
        Column(
          mainAxisSize: MainAxisSize.min,
          children: <Widget>[
            for (int i = 0; i < summary.topArtists.length; i++)
              RankedArtistRow(
                rank: i,
                artist: summary.topArtists[i],
                coverPath: summary.topArtists[i].sampleId == null
                    ? null
                    : coverByTrackId[summary.topArtists[i].sampleId],
              ),
          ],
        ),
      ),
      StatsTab.albums => (
        l10n.statsTopAlbums,
        Column(
          mainAxisSize: MainAxisSize.min,
          children: <Widget>[
            for (int i = 0; i < summary.topAlbums.length; i++)
              RankedAlbumRow(
                rank: i,
                album: summary.topAlbums[i],
                coverPath: summary.topAlbums[i].id == null
                    ? null
                    : coverByTrackId[summary.topAlbums[i].id],
              ),
          ],
        ),
      ),
      _ => (l10n.statsTopTracks, const SizedBox.shrink()),
    };
    return Card(
      margin: EdgeInsets.zero,
      child: Padding(
        padding: const EdgeInsets.all(16),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          mainAxisSize: MainAxisSize.min,
          children: <Widget>[
            Text(
              title,
              style: text.titleSmall?.copyWith(fontWeight: FontWeight.w600),
            ),
            const SizedBox(height: 12),
            body,
          ],
        ),
      ),
    );
  }
}
