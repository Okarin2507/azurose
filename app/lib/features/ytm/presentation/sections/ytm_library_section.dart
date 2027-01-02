/// The signed-in YouTube Music Library: Liked Songs plus the saved Playlists,
/// Albums and Artists sections (all four, D-31), or the signed-out prompt.
library;

import 'dart:math' as math;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose_ui/widgets/skeleton_box.dart';
import 'package:azurose_ui/widgets/state_message.dart';
import 'package:azurose/features/ytm/application/ytm_state.dart';
import 'package:azurose/features/ytm/presentation/sections/ytm_shelf_section.dart';
import 'package:azurose/features/ytm/presentation/widgets/ytm_error_view.dart';
import 'package:azurose/features/ytm/presentation/widgets/ytm_inline_error.dart';
import 'package:azurose/features/ytm/presentation/widgets/ytm_track_row.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:azurose_ui/widgets/azurose_progress.dart';
import 'package:material_ui/material_ui.dart';

/// The YouTube Music library tab body.
class YtmLibrarySection extends StatelessWidget {
  const YtmLibrarySection({
    required this.remote,
    required this.signedIn,
    required this.playingKey,
    required this.likedVideoIds,
    required this.onOpenAlbum,
    required this.onOpenArtist,
    required this.onOpenPlaylist,
    required this.onPlayTracks,
    required this.onPlayNext,
    required this.onAddToQueue,
    required this.onStartRadio,
    required this.onToggleLike,
    required this.onOpenInBrowser,
    required this.onSignIn,
    required this.onRetry,
    required this.onOpenSettings,
    super.key,
  });

  final YtmRemote<YtmLibrary> remote;
  final bool signedIn;
  final String? playingKey;
  final Set<String> likedVideoIds;
  final ValueChanged<YtmAlbumCard> onOpenAlbum;
  final ValueChanged<YtmArtistCard> onOpenArtist;
  final ValueChanged<YtmPlaylistCard> onOpenPlaylist;
  final void Function(List<YtmTrack> tracks, int index, String sourceTitle)
  onPlayTracks;
  final ValueChanged<YtmTrack> onPlayNext;
  final ValueChanged<YtmTrack> onAddToQueue;
  final ValueChanged<YtmTrack> onStartRadio;
  final ValueChanged<YtmTrack> onToggleLike;
  final ValueChanged<YtmTrack> onOpenInBrowser;
  final VoidCallback onSignIn;
  final VoidCallback onRetry;
  final VoidCallback onOpenSettings;

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    if (!signedIn) {
      return StateMessage(
        icon: AzuroseIcons.person,
        title: l10n.ytmLibrarySignedOutTitle,
        body: l10n.ytmLibrarySignedOutBody,
        actionLabel: l10n.ytmSignIn,
        onAction: onSignIn,
      );
    }
    final YtmLibrary? library = remote.value;
    if (library == null) {
      if (remote.error != null) {
        return YtmErrorView(
          kind: remote.error!,
          onRetry: onRetry,
          onSignIn: onSignIn,
          onOpenSettings: onOpenSettings,
        );
      }
      return SingleChildScrollView(
        padding: const EdgeInsets.all(16),
        child: Align(
          alignment: Alignment.topCenter,
          child: ConstrainedBox(
            constraints: const BoxConstraints(maxWidth: 1440),
            child: const SkeletonPulseScope(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: <Widget>[
                  AzuroseLinearProgress(),
                  SizedBox(height: 16),
                  SkeletonBox(height: 56),
                  SizedBox(height: 12),
                  SkeletonBox(height: 56),
                  SizedBox(height: 12),
                  SkeletonBox(height: 56),
                  SizedBox(height: 12),
                  SkeletonBox(height: 56),
                ],
              ),
            ),
          ),
        ),
      );
    }
    final TextTheme text = Theme.of(context).textTheme;
    final List<YtmTrack> tracks = library.likedSongs;
    return LayoutBuilder(
      builder: (BuildContext _, BoxConstraints constraints) {
        final EdgeInsets pad = EdgeInsets.symmetric(
          horizontal: math.max(0.0, (constraints.maxWidth - 1440) / 2),
        );
        return CustomScrollView(
          scrollCacheExtent: const ScrollCacheExtent.pixels(640),
          slivers: <Widget>[
            SliverPadding(
              padding: pad,
              sliver: SliverToBoxAdapter(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: <Widget>[
                    if (remote.loading)
                      const Padding(
                        padding: EdgeInsets.symmetric(
                          horizontal: 16,
                          vertical: 4,
                        ),
                        child: AzuroseLinearProgress(),
                      ),
                    if (remote.error != null)
                      YtmInlineError(
                        kind: remote.error!,
                        onRetry: onRetry,
                        onSignIn: onSignIn,
                      ),
                    Padding(
                      padding: const EdgeInsets.fromLTRB(16, 12, 16, 8),
                      child: Text(l10n.ytmLikedSongs, style: text.titleMedium),
                    ),
                    if (tracks.isEmpty)
                      Padding(
                        padding: const EdgeInsets.fromLTRB(16, 0, 16, 12),
                        child: Text(
                          l10n.ytmLikedEmpty,
                          style: text.bodyMedium?.copyWith(
                            color: Theme.of(
                              context,
                            ).colorScheme.onSurfaceVariant,
                          ),
                        ),
                      )
                    else
                      Padding(
                        padding: const EdgeInsets.fromLTRB(16, 0, 16, 8),
                        child: Wrap(
                          spacing: 8,
                          runSpacing: 8,
                          children: <Widget>[
                            FilledButton.icon(
                              onPressed: () =>
                                  onPlayTracks(tracks, 0, l10n.ytmLikedSongs),
                              icon: const Icon(AzuroseIcons.playArrow),
                              label: Text(l10n.playerPlay),
                            ),
                            FilledButton.tonalIcon(
                              onPressed: () => onPlayTracks(
                                List<YtmTrack>.of(tracks)..shuffle(),
                                0,
                                l10n.ytmLikedSongs,
                              ),
                              icon: const Icon(AzuroseIcons.shuffle),
                              label: Text(l10n.playerShuffle),
                            ),
                          ],
                        ),
                      ),
                  ],
                ),
              ),
            ),
            if (tracks.isNotEmpty)
              SliverPadding(
                padding: pad,
                sliver: SliverList.builder(
                  addAutomaticKeepAlives: false,
                  itemCount: tracks.length,
                  itemBuilder: (BuildContext _, int i) {
                    final YtmTrack track = tracks[i];
                    return YtmTrackRow(
                      track: track,
                      signedIn: signedIn,
                      isLiked: likedVideoIds.contains(track.videoId),
                      isPlaying: playingKey == track.key,
                      onPlay: () => onPlayTracks(tracks, i, l10n.ytmLikedSongs),
                      onPlayNext: () => onPlayNext(track),
                      onAddToQueue: () => onAddToQueue(track),
                      onStartRadio: () => onStartRadio(track),
                      onToggleLike: () => onToggleLike(track),
                      onOpenInBrowser: () => onOpenInBrowser(track),
                    );
                  },
                ),
              ),
            SliverPadding(
              padding: pad,
              sliver: SliverToBoxAdapter(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: <Widget>[
                    if (library.playlists.isEmpty)
                      _EmptySection(
                        title: l10n.ytmSavedPlaylists,
                        body: l10n.ytmSavedPlaylistsEmpty,
                      )
                    else
                      YtmShelfSection(
                        shelf: YtmShelf(
                          title: l10n.ytmSavedPlaylists,
                          items: <YtmShelfItem>[
                            for (final YtmPlaylistCard playlist
                                in library.playlists)
                              YtmShelfItem(
                                kind: YtmShelfItemKind.playlist,
                                playlist: playlist,
                              ),
                          ],
                        ),
                        onOpenAlbum: onOpenAlbum,
                        onOpenArtist: onOpenArtist,
                        onOpenPlaylist: onOpenPlaylist,
                        onPlayTracks: onPlayTracks,
                      ),
                    if (library.albums.isEmpty)
                      _EmptySection(
                        title: l10n.ytmSavedAlbums,
                        body: l10n.ytmSavedAlbumsEmpty,
                      )
                    else
                      YtmShelfSection(
                        shelf: YtmShelf(
                          title: l10n.ytmSavedAlbums,
                          items: <YtmShelfItem>[
                            for (final YtmAlbumCard album in library.albums)
                              YtmShelfItem(
                                kind: YtmShelfItemKind.album,
                                album: album,
                              ),
                          ],
                        ),
                        onOpenAlbum: onOpenAlbum,
                        onOpenArtist: onOpenArtist,
                        onOpenPlaylist: onOpenPlaylist,
                        onPlayTracks: onPlayTracks,
                      ),
                    if (library.artists.isEmpty)
                      _EmptySection(
                        title: l10n.ytmSavedArtists,
                        body: l10n.ytmSavedArtistsEmpty,
                      )
                    else
                      YtmShelfSection(
                        shelf: YtmShelf(
                          title: l10n.ytmSavedArtists,
                          items: <YtmShelfItem>[
                            for (final YtmArtistCard artist in library.artists)
                              YtmShelfItem(
                                kind: YtmShelfItemKind.artist,
                                artist: artist,
                              ),
                          ],
                        ),
                        onOpenAlbum: onOpenAlbum,
                        onOpenArtist: onOpenArtist,
                        onOpenPlaylist: onOpenPlaylist,
                        onPlayTracks: onPlayTracks,
                      ),
                    const SizedBox(height: 24),
                  ],
                ),
              ),
            ),
          ],
        );
      },
    );
  }
}

class _EmptySection extends StatelessWidget {
  const _EmptySection({required this.title, required this.body});

  final String title;
  final String body;

  @override
  Widget build(BuildContext context) {
    final TextTheme text = Theme.of(context).textTheme;
    return Padding(
      padding: const EdgeInsets.fromLTRB(16, 12, 16, 12),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: <Widget>[
          Text(title, style: text.titleMedium),
          const SizedBox(height: 4),
          Text(
            body,
            style: text.bodyMedium?.copyWith(
              color: Theme.of(context).colorScheme.onSurfaceVariant,
            ),
          ),
        ],
      ),
    );
  }
}
