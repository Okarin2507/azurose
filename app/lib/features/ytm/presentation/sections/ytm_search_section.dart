/// YouTube Music search results: the All / Songs / Albums / Artists / Playlists
/// filter chips, the per-scope result lists, states and continuation footer.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose_ui/widgets/state_message.dart';
import 'package:azurose/features/ytm/application/ytm_state.dart';
import 'package:azurose/features/ytm/presentation/widgets/ytm_card_tile.dart';
import 'package:azurose/features/ytm/presentation/widgets/ytm_error_view.dart';
import 'package:azurose/features/ytm/presentation/widgets/ytm_inline_error.dart';
import 'package:azurose/features/ytm/presentation/widgets/ytm_track_row.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:azurose_ui/widgets/azurose_progress.dart';
import 'package:material_ui/material_ui.dart';

/// The search view body (shown while the search field is non-empty).
class YtmSearchSection extends StatelessWidget {
  const YtmSearchSection({
    required this.search,
    required this.signedIn,
    required this.playingKey,
    required this.likedVideoIds,
    required this.onScopeChanged,
    required this.onRetry,
    required this.onLoadMore,
    required this.onSignIn,
    required this.onOpenAlbum,
    required this.onOpenArtist,
    required this.onOpenPlaylist,
    required this.onPlayTracks,
    required this.onPlayNext,
    required this.onAddToQueue,
    required this.onStartRadio,
    required this.onToggleLike,
    required this.onOpenInBrowser,
    super.key,
  });

  final YtmSearchState search;
  final bool signedIn;
  final String? playingKey;
  final Set<String> likedVideoIds;
  final ValueChanged<YtmSearchScope> onScopeChanged;
  final VoidCallback onRetry;
  final VoidCallback onLoadMore;
  final VoidCallback onSignIn;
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

  String _scopeLabel(AppLocalizations l10n, YtmSearchScope scope) =>
      switch (scope) {
        YtmSearchScope.all => l10n.ytmSearchFilterAll,
        YtmSearchScope.songs => l10n.ytmSearchFilterSongs,
        YtmSearchScope.albums => l10n.ytmSearchFilterAlbums,
        YtmSearchScope.artists => l10n.ytmSearchFilterArtists,
        YtmSearchScope.playlists => l10n.ytmSearchFilterPlaylists,
      };

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final YtmSearchResults? results = search.results;
    final Widget body;
    if (results == null) {
      if (search.error != null) {
        body = YtmErrorView(
          kind: search.error!,
          onRetry: onRetry,
          onSignIn: onSignIn,
        );
      } else {
        body = Padding(
          padding: const EdgeInsets.all(24),
          child: Column(
            children: <Widget>[
              const AzuroseLinearProgress(),
              const SizedBox(height: 12),
              Text(
                l10n.ytmSearching,
                style: Theme.of(context).textTheme.bodyMedium,
              ),
            ],
          ),
        );
      }
    } else if (_isEmpty(results, search.scope)) {
      body = StateMessage(
        icon: AzuroseIcons.search,
        title: l10n.ytmEmptySearch(search.submitted),
      );
    } else {
      body = Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: <Widget>[
          if (search.scope == YtmSearchScope.all) ...<Widget>[
            if (results.tracks.isNotEmpty) ...<Widget>[
              _heading(context, l10n.ytmSearchFilterSongs),
              _tracks(results.tracks),
            ],
            if (results.albums.isNotEmpty) ...<Widget>[
              _heading(context, l10n.ytmSearchFilterAlbums),
              _albums(results.albums),
            ],
            if (results.artists.isNotEmpty) ...<Widget>[
              _heading(context, l10n.ytmSearchFilterArtists),
              _artists(results.artists),
            ],
            if (results.playlists.isNotEmpty) ...<Widget>[
              _heading(context, l10n.ytmSearchFilterPlaylists),
              _playlists(results.playlists),
            ],
          ] else
            switch (search.scope) {
              YtmSearchScope.songs => _tracks(results.tracks),
              YtmSearchScope.albums => _albums(results.albums),
              YtmSearchScope.artists => _artists(results.artists),
              YtmSearchScope.playlists => _playlists(results.playlists),
              YtmSearchScope.all => const SizedBox.shrink(),
            },
          if (search.error != null)
            YtmInlineError(
              kind: search.error!,
              onRetry: search.hasMore ? onLoadMore : onRetry,
              onSignIn: onSignIn,
            ),
          if (search.loadingMore)
            const Padding(
              padding: EdgeInsets.all(12),
              child: AzuroseLinearProgress(),
            )
          else if (search.hasMore)
            Padding(
              padding: const EdgeInsets.fromLTRB(16, 8, 16, 24),
              child: Center(
                child: FilledButton.tonal(
                  onPressed: onLoadMore,
                  child: Text(l10n.ytmLoadMore),
                ),
              ),
            ),
        ],
      );
    }
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: <Widget>[
        SingleChildScrollView(
          scrollDirection: Axis.horizontal,
          padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 8),
          child: Row(
            children: <Widget>[
              for (final YtmSearchScope scope in YtmSearchScope.values)
                Padding(
                  padding: const EdgeInsets.only(right: 8),
                  child: FilterChip(
                    label: Text(_scopeLabel(l10n, scope)),
                    selected: search.scope == scope,
                    onSelected: (bool selected) {
                      if (selected) {
                        onScopeChanged(scope);
                      }
                    },
                  ),
                ),
            ],
          ),
        ),
        Align(
          alignment: Alignment.topCenter,
          child: ConstrainedBox(
            constraints: const BoxConstraints(maxWidth: 960),
            child: body,
          ),
        ),
      ],
    );
  }

  bool _isEmpty(YtmSearchResults results, YtmSearchScope scope) =>
      switch (scope) {
        YtmSearchScope.all =>
          results.tracks.isEmpty &&
              results.albums.isEmpty &&
              results.artists.isEmpty &&
              results.playlists.isEmpty,
        YtmSearchScope.songs => results.tracks.isEmpty,
        YtmSearchScope.albums => results.albums.isEmpty,
        YtmSearchScope.artists => results.artists.isEmpty,
        YtmSearchScope.playlists => results.playlists.isEmpty,
      };

  Widget _heading(BuildContext context, String title) => Padding(
    padding: const EdgeInsets.fromLTRB(16, 12, 16, 4),
    child: Text(title, style: Theme.of(context).textTheme.titleMedium),
  );

  Widget _tracks(List<YtmTrack> tracks) => Column(
    children: <Widget>[
      for (int i = 0; i < tracks.length; i++)
        YtmTrackRow(
          track: tracks[i],
          signedIn: signedIn,
          isLiked: likedVideoIds.contains(tracks[i].videoId),
          isPlaying: playingKey == tracks[i].key,
          onPlay: () => onPlayTracks(
            tracks,
            i,
            search.submitted.isEmpty ? tracks[i].artist : search.submitted,
          ),
          onPlayNext: () => onPlayNext(tracks[i]),
          onAddToQueue: () => onAddToQueue(tracks[i]),
          onStartRadio: () => onStartRadio(tracks[i]),
          onToggleLike: () => onToggleLike(tracks[i]),
          onOpenInBrowser: () => onOpenInBrowser(tracks[i]),
        ),
    ],
  );

  Widget _albums(List<YtmAlbumCard> albums) => Column(
    children: <Widget>[
      for (final YtmAlbumCard album in albums)
        YtmCardTile(
          artworkUrl: album.artworkUrl,
          title: album.title,
          subtitle: <String>[
            album.artist,
            if (album.year != null && album.year!.isNotEmpty) album.year!,
          ].where((String part) => part.isNotEmpty).join(' · '),
          onTap: () => onOpenAlbum(album),
        ),
    ],
  );

  Widget _artists(List<YtmArtistCard> artists) => Column(
    children: <Widget>[
      for (final YtmArtistCard artist in artists)
        YtmCardTile(
          artworkUrl: artist.artworkUrl,
          title: artist.name,
          subtitle: artist.subtitle,
          round: true,
          onTap: () => onOpenArtist(artist),
        ),
    ],
  );

  Widget _playlists(List<YtmPlaylistCard> playlists) => Column(
    children: <Widget>[
      for (final YtmPlaylistCard playlist in playlists)
        YtmCardTile(
          artworkUrl: playlist.artworkUrl,
          title: playlist.title,
          subtitle: playlist.subtitle,
          onTap: () => onOpenPlaylist(playlist),
        ),
    ],
  );
}
