/// One search hit row, by kind (UX_SPEC §4.5): builds the right tile with
/// its subtitle and wires play / queue / play-next / open to the layout's
/// callbacks. The tiles themselves live in their own widget files; this
/// switch keeps the results section about groups and states.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/util/format.dart';
import 'package:azurose/features/search/application/search_controller.dart';
import 'package:azurose/features/search/presentation/widgets/search_album_tile.dart';
import 'package:azurose/features/search/presentation/widgets/search_artist_tile.dart';
import 'package:azurose/features/search/presentation/widgets/search_playlist_tile.dart';
import 'package:azurose/features/search/presentation/widgets/search_track_tile.dart';
import 'package:azurose_ui/widgets/action_menu.dart';
import 'package:flutter/widgets.dart';

/// The tile for one [SearchHitRef].
class SearchHitTile extends StatelessWidget {
  const SearchHitTile({
    required this.hit,
    required this.isSelected,
    required this.focusNode,
    required this.menuController,
    required this.onActivate,
    required this.onOpen,
    required this.onGoToArtist,
    required this.onTrackTap,
    this.isPlaying = false,
    super.key,
  });

  final SearchHitRef hit;
  final bool isSelected;

  /// Track hits only: the playing glyph (§4.2).
  final bool isPlaying;
  final FocusNode focusNode;
  final ActionMenuController menuController;

  /// Play / queue / play-next for this hit (§9.3).
  final void Function(SearchActivation mode) onActivate;

  /// Opens the hit's detail (album, artist, playlist).
  final VoidCallback onOpen;

  /// "Go to artist" from a track or album row.
  final void Function(String artistKey) onGoToArtist;

  /// Single-click behaviour for a track hit (Compact plays; Expanded
  /// selects, a fast second click plays — the layout decides, §7.1).
  final VoidCallback onTrackTap;

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    void play() => onActivate(SearchActivation.play);
    void queue() => onActivate(SearchActivation.queue);
    void next() => onActivate(SearchActivation.playNext);
    switch (hit.kind) {
      case SearchHitKind.track:
        final TrackRow track = hit.track!;
        final String? artistKey = track.artistKey;
        final String quality = formatTrackQuality(
          codec: track.codec,
          bitsPerSample: track.bitsPerSample,
          sampleRate: track.sampleRate,
        );
        final bool wide = MediaQuery.sizeOf(context).width >= 600;
        return SearchTrackTile(
          track: track,
          subtitle: <String>[
            track.artist,
            if (track.album.isNotEmpty) track.album,
            if (wide && quality.isNotEmpty) quality,
          ].join(' · '),
          durationLabel: formatDuration(track.durationS),
          playingLabel: l10n.trackPlaying,
          focusNode: focusNode,
          menuController: menuController,
          isSelected: isSelected,
          isPlaying: isPlaying,
          onTap: onTrackTap,
          onPlay: play,
          onQueue: queue,
          onPlayNext: next,
          onGoToArtist: artistKey == null
              ? null
              : () => onGoToArtist(artistKey),
        );
      case SearchHitKind.album:
        final AlbumSummary album = hit.album!;
        final String? artistKey = album.artistKey;
        return SearchAlbumTile(
          album: album,
          subtitle: <String>[
            album.artist,
            if (album.year > 0) '${album.year}',
            l10n.albumTrackCount(album.trackCount),
          ].join(' · '),
          focusNode: focusNode,
          menuController: menuController,
          isSelected: isSelected,
          onOpen: onOpen,
          onPlay: play,
          onQueue: queue,
          onPlayNext: next,
          onGoToArtist: artistKey == null
              ? null
              : () => onGoToArtist(artistKey),
        );
      case SearchHitKind.artist:
        final ArtistSummary artist = hit.artist!;
        return SearchArtistTile(
          artist: artist,
          subtitle: l10n.artistAlbumCount(artist.albumCount),
          focusNode: focusNode,
          menuController: menuController,
          isSelected: isSelected,
          onOpen: onOpen,
          onPlay: play,
          onQueue: queue,
          onPlayNext: next,
        );
      case SearchHitKind.playlist:
        final PlaylistHit playlist = hit.playlist!;
        return SearchPlaylistTile(
          playlist: playlist,
          subtitle: playlist.trackCount == null
              ? null
              : l10n.albumTrackCount(playlist.trackCount!),
          focusNode: focusNode,
          menuController: menuController,
          isSelected: isSelected,
          onOpen: onOpen,
          onPlay: play,
          onQueue: queue,
          onPlayNext: next,
        );
    }
  }
}
