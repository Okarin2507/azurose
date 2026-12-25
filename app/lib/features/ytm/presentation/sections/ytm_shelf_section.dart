/// One titled YouTube Music shelf: a horizontal row on compact widths and the
/// legacy iced 1.0 layout on desktop (tracks in a 2–3 column compact tile
/// grid, albums/artists/playlists in a responsive card grid; D-30).
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/util/format.dart';
import 'package:azurose/features/ytm/presentation/widgets/ytm_artwork.dart';
import 'package:azurose/features/ytm/presentation/widgets/ytm_shelf_card.dart';
import 'package:material_ui/material_ui.dart';

/// A shelf of tracks, albums, artists or playlists.
class YtmShelfSection extends StatelessWidget {
  const YtmShelfSection({
    required this.shelf,
    required this.onOpenAlbum,
    required this.onOpenArtist,
    required this.onOpenPlaylist,
    required this.onPlayTracks,
    super.key,
  });

  final YtmShelf shelf;
  final ValueChanged<YtmAlbumCard> onOpenAlbum;
  final ValueChanged<YtmArtistCard> onOpenArtist;
  final ValueChanged<YtmPlaylistCard> onOpenPlaylist;

  /// Plays the shelf's tracks starting at [index] (only track items use this).
  final void Function(List<YtmTrack> tracks, int index, String sourceTitle)
  onPlayTracks;

  static const double _compactCardWidth = 156;
  static const double _gridCardWidth = 176;
  static const double _gap = 12;
  static const double _maxCardWidth = 240;

  @override
  Widget build(BuildContext context) {
    if (shelf.items.isEmpty) {
      return const SizedBox.shrink();
    }
    final TextTheme text = Theme.of(context).textTheme;
    final List<YtmTrack> tracks = <YtmTrack>[];
    final List<YtmShelfItem> cardItems = <YtmShelfItem>[];
    for (final YtmShelfItem item in shelf.items) {
      if (item.kind == YtmShelfItemKind.track) {
        final YtmTrack? track = item.track;
        if (track != null) {
          tracks.add(track);
        }
      } else {
        cardItems.add(item);
      }
    }
    final bool compact = MediaQuery.sizeOf(context).width < 600;
    final double gutter = compact ? 16 : 24;
    final String sourceTitle = shelf.title.trim();

    Widget card(YtmShelfItem item, double width) {
      switch (item.kind) {
        case YtmShelfItemKind.track:
          final YtmTrack? track = item.track;
          if (track == null) {
            return const SizedBox.shrink();
          }
          return YtmShelfCard(
            width: width,
            artworkUrl: track.artworkUrl,
            title: track.title,
            subtitle: track.artist,
            onTap: () {
              final int index = tracks.indexOf(track);
              onPlayTracks(
                tracks,
                index < 0 ? 0 : index,
                sourceTitle.isEmpty ? track.artist : sourceTitle,
              );
            },
          );
        case YtmShelfItemKind.album:
          final YtmAlbumCard? album = item.album;
          if (album == null) {
            return const SizedBox.shrink();
          }
          final String? year = album.year;
          final String subtitle = <String>[
            album.artist,
            if (year != null && year.isNotEmpty) year,
          ].where((String part) => part.isNotEmpty).join(' · ');
          return YtmShelfCard(
            width: width,
            artworkUrl: album.artworkUrl,
            title: album.title,
            subtitle: subtitle,
            onTap: () => onOpenAlbum(album),
          );
        case YtmShelfItemKind.artist:
          final YtmArtistCard? artist = item.artist;
          if (artist == null) {
            return const SizedBox.shrink();
          }
          return YtmShelfCard(
            width: width,
            artworkUrl: artist.artworkUrl,
            title: artist.name,
            subtitle: artist.subtitle,
            round: true,
            onTap: () => onOpenArtist(artist),
          );
        case YtmShelfItemKind.playlist:
          final YtmPlaylistCard? playlist = item.playlist;
          if (playlist == null) {
            return const SizedBox.shrink();
          }
          return YtmShelfCard(
            width: width,
            artworkUrl: playlist.artworkUrl,
            title: playlist.title,
            subtitle: playlist.subtitle,
            onTap: () => onOpenPlaylist(playlist),
          );
      }
    }

    return Padding(
      padding: const EdgeInsets.only(bottom: 12),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: <Widget>[
          if (sourceTitle.isNotEmpty)
            Padding(
              padding: EdgeInsets.fromLTRB(gutter, 10, gutter, 8),
              child: Text(
                shelf.title,
                maxLines: 2,
                overflow: TextOverflow.ellipsis,
                style: text.titleMedium?.copyWith(fontWeight: FontWeight.w600),
              ),
            ),
          LayoutBuilder(
            builder: (BuildContext context, BoxConstraints constraints) {
              final double width = constraints.maxWidth;
              if (width < 600) {
                final TextScaler scaler = MediaQuery.textScalerOf(context);
                double lineHeight(TextStyle? style, double fallback) {
                  final double size = style?.fontSize ?? fallback;
                  return scaler.scale(size) * (style?.height ?? 1.3);
                }

                // The horizontal shelf is lazy (ListView.builder): give it a
                // height that still fits two title lines and one subtitle line
                // at the current text scale.
                final double cardHeight =
                    _compactCardWidth +
                    20 +
                    lineHeight(text.titleSmall, 14) * 2 +
                    lineHeight(text.bodySmall, 12) +
                    4;
                return SizedBox(
                  height: cardHeight,
                  child: ListView.separated(
                    scrollDirection: Axis.horizontal,
                    scrollCacheExtent: const ScrollCacheExtent.pixels(256),
                    padding: EdgeInsets.symmetric(horizontal: gutter),
                    itemCount: shelf.items.length,
                    separatorBuilder: (BuildContext context, int index) =>
                        const SizedBox(width: _gap),
                    itemBuilder: (BuildContext context, int index) =>
                        card(shelf.items[index], _compactCardWidth),
                  ),
                );
              }
              final int cardCols =
                  (((width - gutter * 2) + _gap) / (_gridCardWidth + _gap))
                      .floor()
                      .clamp(2, 7);
              final double cardWidth =
                  ((width - gutter * 2 - _gap * (cardCols - 1)) / cardCols)
                      .clamp(_gridCardWidth, _maxCardWidth);
              final int trackCols = width >= 1400
                  ? 3
                  : width >= 920
                  ? 2
                  : 1;
              final double trackTileWidth =
                  ((width - gutter * 2 - _gap * (trackCols - 1)) / trackCols)
                      .floorToDouble();
              return Padding(
                padding: EdgeInsets.symmetric(horizontal: gutter),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: <Widget>[
                    if (tracks.isNotEmpty)
                      Wrap(
                        spacing: _gap,
                        runSpacing: 6,
                        children: <Widget>[
                          for (int i = 0; i < tracks.length; i++)
                            _DesktopTrackTile(
                              width: trackTileWidth,
                              track: tracks[i],
                              onTap: () => onPlayTracks(
                                tracks,
                                i,
                                sourceTitle.isEmpty
                                    ? tracks[i].artist
                                    : sourceTitle,
                              ),
                            ),
                        ],
                      ),
                    if (tracks.isNotEmpty && cardItems.isNotEmpty)
                      const SizedBox(height: 12),
                    if (cardItems.isNotEmpty)
                      Wrap(
                        spacing: _gap,
                        runSpacing: _gap,
                        children: <Widget>[
                          for (final YtmShelfItem item in cardItems)
                            card(item, cardWidth),
                        ],
                      ),
                  ],
                ),
              );
            },
          ),
        ],
      ),
    );
  }
}

/// Compact horizontal track tile matching legacy iced `shelf_track_tile`.
class _DesktopTrackTile extends StatelessWidget {
  const _DesktopTrackTile({
    required this.width,
    required this.track,
    required this.onTap,
  });

  final double width;
  final YtmTrack track;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final ColorScheme scheme = Theme.of(context).colorScheme;
    final TextTheme text = Theme.of(context).textTheme;
    final String subtitle = track.album.trim().isEmpty
        ? track.artist
        : '${track.artist} · ${track.album}';
    return ConstrainedBox(
      constraints: BoxConstraints(
        minWidth: width,
        maxWidth: width,
        minHeight: 58,
      ),
      child: Material(
        color: scheme.surfaceContainerLow,
        borderRadius: BorderRadius.circular(10),
        clipBehavior: Clip.antiAlias,
        child: InkWell(
          onTap: onTap,
          child: Padding(
            padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 8),
            child: Row(
              children: <Widget>[
                ClipRRect(
                  borderRadius: BorderRadius.circular(6),
                  child: YtmArtwork(
                    url: track.artworkUrl,
                    size: 42,
                    semanticLabel: track.title,
                  ),
                ),
                const SizedBox(width: 10),
                Expanded(
                  child: Column(
                    mainAxisAlignment: MainAxisAlignment.center,
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: <Widget>[
                      Text(
                        track.title,
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                        style: text.bodyMedium?.copyWith(
                          fontWeight: FontWeight.w600,
                          color: scheme.onSurface,
                        ),
                      ),
                      if (subtitle.trim().isNotEmpty)
                        Text(
                          subtitle,
                          maxLines: 1,
                          overflow: TextOverflow.ellipsis,
                          style: text.bodySmall?.copyWith(
                            color: scheme.onSurfaceVariant,
                          ),
                        ),
                    ],
                  ),
                ),
                if (track.durationS > 0) ...<Widget>[
                  const SizedBox(width: 8),
                  Text(
                    formatDuration(track.durationS),
                    style: text.labelSmall?.copyWith(
                      color: scheme.onSurfaceVariant,
                      fontFeatures: const <FontFeature>[
                        FontFeature.tabularFigures(),
                      ],
                    ),
                  ),
                ],
              ],
            ),
          ),
        ),
      ),
    );
  }
}
