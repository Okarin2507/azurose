/// The Stats overview's top lists (WP5.7): top artists and albums as cover cards,
/// top tracks as ranked rows, each with a "See all" into its tab.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/features/stats/application/stats_controller.dart';
import 'package:azurose/features/stats/presentation/widgets/ranked_track_row.dart';
import 'package:azurose/features/stats/presentation/widgets/stats_format.dart';
import 'package:azurose/features/stats/presentation/widgets/stats_panel.dart';
import 'package:azurose_ui/widgets/album_card.dart';
import 'package:material_ui/material_ui.dart';

/// The three top panels of the overview, stacked.
class TopListsSection extends StatelessWidget {
  const TopListsSection({
    required this.summary,
    required this.coverByTrackId,
    required this.onSeeAll,
    required this.onPlayTrack,
    super.key,
  });

  final RecapSummary summary;
  final Map<String, String?> coverByTrackId;

  /// Opens a full ranked tab (artists/tracks/albums).
  final ValueChanged<StatsTab> onSeeAll;
  final ValueChanged<String> onPlayTrack;

  @override
  Widget build(BuildContext context) {
    return LayoutBuilder(
      builder: (BuildContext context, BoxConstraints constraints) {
        final Widget artists = _TopArtistsPanel(
          summary: summary,
          coverByTrackId: coverByTrackId,
          onSeeAll: () => onSeeAll(StatsTab.artists),
        );
        final Widget tracks = _TopTracksPanel(
          summary: summary,
          coverByTrackId: coverByTrackId,
          onSeeAll: () => onSeeAll(StatsTab.tracks),
          onPlayTrack: onPlayTrack,
        );
        final Widget albums = _TopAlbumsPanel(
          summary: summary,
          coverByTrackId: coverByTrackId,
          onSeeAll: () => onSeeAll(StatsTab.albums),
        );
        if (constraints.maxWidth < 960) {
          return Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            mainAxisSize: MainAxisSize.min,
            children: <Widget>[
              artists,
              const SizedBox(height: 16),
              tracks,
              const SizedBox(height: 16),
              albums,
            ],
          );
        }
        return Row(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: <Widget>[
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                mainAxisSize: MainAxisSize.min,
                children: <Widget>[artists, const SizedBox(height: 16), albums],
              ),
            ),
            const SizedBox(width: 16),
            Expanded(child: tracks),
          ],
        );
      },
    );
  }
}

class _SeeAllRow extends StatelessWidget {
  const _SeeAllRow({required this.onSeeAll});

  final VoidCallback onSeeAll;

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    return Align(
      alignment: Alignment.centerRight,
      child: TextButton(onPressed: onSeeAll, child: Text(l10n.statsSeeAll)),
    );
  }
}

class _TopArtistsPanel extends StatelessWidget {
  const _TopArtistsPanel({
    required this.summary,
    required this.coverByTrackId,
    required this.onSeeAll,
  });

  final RecapSummary summary;
  final Map<String, String?> coverByTrackId;
  final VoidCallback onSeeAll;

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final String locale = Localizations.localeOf(context).languageCode;
    final List<RankedArtist> top = summary.topArtists.take(5).toList();
    return StatsPanel(
      title: l10n.statsTopArtists,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        mainAxisSize: MainAxisSize.min,
        children: <Widget>[
          Wrap(
            spacing: 12,
            runSpacing: 12,
            children: <Widget>[
              for (final RankedArtist artist in top)
                SizedBox(
                  width: 144,
                  height: 216,
                  child: AlbumCard(
                    title: artist.name,
                    subtitle: l10n.statsPlaysLine(
                      artist.plays,
                      statsListeningDuration(artist.ms, locale, l10n),
                    ),
                    coverPath: artist.sampleId == null
                        ? null
                        : coverByTrackId[artist.sampleId],
                    letter: artist.name.isEmpty
                        ? null
                        : artist.name[0].toUpperCase(),
                  ),
                ),
            ],
          ),
          _SeeAllRow(onSeeAll: onSeeAll),
        ],
      ),
    );
  }
}

class _TopTracksPanel extends StatelessWidget {
  const _TopTracksPanel({
    required this.summary,
    required this.coverByTrackId,
    required this.onSeeAll,
    required this.onPlayTrack,
  });

  final RecapSummary summary;
  final Map<String, String?> coverByTrackId;
  final VoidCallback onSeeAll;
  final ValueChanged<String> onPlayTrack;

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final bool desktop = MediaQuery.sizeOf(context).width >= 600;
    final Color hairline = Theme.of(context).colorScheme.outlineVariant
        .withValues(alpha: 0.45);
    final List<RankedTrack> top = summary.topTracks.take(5).toList();
    return StatsPanel(
      title: l10n.statsTopTracks,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        mainAxisSize: MainAxisSize.min,
        children: <Widget>[
          for (int i = 0; i < top.length; i++) ...<Widget>[
            if (desktop && i > 0) Divider(height: 1, color: hairline),
            RankedTrackRow(
              rank: i,
              track: top[i],
              coverPath: top[i].id == null ? null : coverByTrackId[top[i].id],
              onPlay: top[i].id == null ? null : () => onPlayTrack(top[i].id!),
            ),
          ],
          _SeeAllRow(onSeeAll: onSeeAll),
        ],
      ),
    );
  }
}

class _TopAlbumsPanel extends StatelessWidget {
  const _TopAlbumsPanel({
    required this.summary,
    required this.coverByTrackId,
    required this.onSeeAll,
  });

  final RecapSummary summary;
  final Map<String, String?> coverByTrackId;
  final VoidCallback onSeeAll;

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final String locale = Localizations.localeOf(context).languageCode;
    final List<RankedAlbum> top = summary.topAlbums.take(5).toList();
    return StatsPanel(
      title: l10n.statsTopAlbums,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        mainAxisSize: MainAxisSize.min,
        children: <Widget>[
          Wrap(
            spacing: 12,
            runSpacing: 12,
            children: <Widget>[
              for (final RankedAlbum album in top)
                SizedBox(
                  width: 144,
                  height: 216,
                  child: AlbumCard(
                    title: album.title,
                    subtitle: l10n.statsPlaysLine(
                      album.plays,
                      statsListeningDuration(album.ms, locale, l10n),
                    ),
                    coverPath: album.id == null
                        ? null
                        : coverByTrackId[album.id],
                    letter: album.title.isEmpty
                        ? null
                        : album.title[0].toUpperCase(),
                  ),
                ),
            ],
          ),
          _SeeAllRow(onSeeAll: onSeeAll),
        ],
      ),
    );
  }
}
