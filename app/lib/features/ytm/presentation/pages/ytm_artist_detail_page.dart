/// YouTube Music artist detail (`/ytm/artist/:browseId`): circular header,
/// Top Songs with Play / Radio / overflow menus, and Albums / Singles shelves.
library;

import 'dart:async';

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/platform/feature_flags.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:azurose/features/settings/settings.dart';
import 'package:azurose/features/ytm/application/ytm_detail_controller.dart';
import 'package:azurose/features/ytm/application/ytm_state.dart';
import 'package:azurose/features/ytm/presentation/sections/ytm_artist_header_section.dart';
import 'package:azurose/features/ytm/presentation/sections/ytm_shelf_section.dart';
import 'package:azurose/features/ytm/presentation/widgets/ytm_disabled_state.dart';
import 'package:azurose/features/ytm/presentation/widgets/ytm_error_view.dart';
import 'package:azurose/features/ytm/presentation/widgets/ytm_track_row.dart';
import 'package:azurose/features/ytm/ytm.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';

/// One artist's page.
class YtmArtistDetailPage extends ConsumerStatefulWidget {
  const YtmArtistDetailPage({required this.browseId, this.name, super.key});

  final String browseId;
  final String? name;

  @override
  ConsumerState<YtmArtistDetailPage> createState() =>
      _YtmArtistDetailPageState();
}

class _YtmArtistDetailPageState extends ConsumerState<YtmArtistDetailPage> {
  bool _requested = false;

  YtmDetailController get _detail =>
      ref.read(ytmDetailControllerProvider.notifier);

  @override
  void initState() {
    super.initState();
    _request();
  }

  @override
  void didUpdateWidget(covariant YtmArtistDetailPage oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (oldWidget.browseId != widget.browseId) {
      _requested = false;
      _request();
    }
  }

  void _request() {
    if (_requested || !ref.read(ytmEnabledProvider)) {
      return;
    }
    _requested = true;
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted) {
        unawaited(
          ref
              .read(ytmDetailControllerProvider.notifier)
              .openArtist(widget.browseId),
        );
      }
    });
  }

  void _back() {
    if (context.canPop()) {
      context.pop();
    } else {
      context.go(YtmRoutes.ytm);
    }
  }

  Future<void> _handleAction(Future<YtmErrorKind?> Function() action) async {
    final YtmErrorKind? failure = await action();
    if (!mounted || failure == null) {
      return;
    }
    final AppLocalizations l10n = AppLocalizations.of(context);
    final String message = switch (failure) {
      YtmErrorKind.notSignedIn ||
      YtmErrorKind.authExpired ||
      YtmErrorKind.offline ||
      YtmErrorKind.disabled => ytmErrorTitle(l10n, failure),
      _ => l10n.ytmActionFailed,
    };
    ScaffoldMessenger.of(context)
        .showSnackBar(SnackBar(content: Text(message)));
  }

  void _openAlbum(YtmAlbumCard album) => context.go(
    YtmRoutes.collection(
      album.browseId,
      kind: YtmCollectionKind.album,
      title: album.title,
    ),
  );

  void _openArtist(YtmArtistCard artist) =>
      context.go(YtmRoutes.artist(artist.browseId, name: artist.name));

  void _openPlaylist(YtmPlaylistCard playlist) => context.go(
    YtmRoutes.collection(
      playlist.browseId,
      kind: YtmCollectionKind.playlist,
      title: playlist.title,
    ),
  );

  Future<void> _signIn() async {
    await showYtmSignInDialog(context);
  }

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    ref.listen<int>(
      projectionProvider.select((ProjectionState s) => s.ytmAuth.authEpoch),
      (int? previous, int next) {
        if (previous != null && previous != next) {
          _requested = false;
          _request();
        }
      },
    );
    final bool enabled = ref.watch(ytmEnabledProvider);
    final YtmRemote<YtmArtistDetail>? remote = ref.watch(
      ytmDetailControllerProvider.select(
        (YtmDetailState s) => s.artists[widget.browseId],
      ),
    );
    final YtmArtistDetail? artist = remote?.value;
    final String? playingKey = ref.watch(
      projectionProvider.select(
        (ProjectionState s) => s.snapshot?.playback.current?.key,
      ),
    );
    final bool signedIn = ref.watch(
      projectionProvider.select((ProjectionState s) => s.ytmAuth.signedIn),
    );
    final Set<String> likedIds = ref.watch(
      ytmDetailControllerProvider.select((YtmDetailState s) => s.likedVideoIds),
    );
    if (enabled && !_requested) {
      _requested = true;
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (mounted) {
          unawaited(_detail.openArtist(widget.browseId));
        }
      });
    }
    final String title = artist != null && artist.name.trim().isNotEmpty
        ? artist.name
        : (widget.name?.trim().isNotEmpty == true
              ? widget.name!
              : l10n.ytmTitle);
    return Scaffold(
      appBar: AppBar(
        leading: IconButton(
          icon: const Icon(AzuroseIcons.arrowBack),
          tooltip: l10n.backTo(l10n.navYtMusic),
          onPressed: _back,
        ),
        title: Text(title, maxLines: 1, overflow: TextOverflow.ellipsis),
      ),
      body: !enabled
          ? YtmDisabledState(
              onOpenSettings: () => context.go(SettingsRoutes.group('online')),
            )
          : _body(
              context,
              l10n,
              remote,
              artist,
              playingKey,
              signedIn,
              likedIds,
            ),
    );
  }

  Widget _body(
    BuildContext context,
    AppLocalizations l10n,
    YtmRemote<YtmArtistDetail>? remote,
    YtmArtistDetail? artist,
    String? playingKey,
    bool signedIn,
    Set<String> likedIds,
  ) {
    if (artist == null) {
      if (remote?.error != null) {
        return YtmErrorView(
          kind: remote!.error!,
          onRetry: () =>
              unawaited(_detail.openArtist(widget.browseId, refresh: true)),
          onSignIn: () => unawaited(_signIn()),
          onOpenSettings: () => context.go(SettingsRoutes.group('online')),
        );
      }
      return const Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: <Widget>[
          LinearProgressIndicator(),
          SizedBox(height: 24),
          Center(child: CircularProgressIndicator()),
        ],
      );
    }
    final List<YtmTrack> songs = artist.songs;
    final String sourceTitle = artist.name.trim().isEmpty
        ? l10n.ytmTitle
        : artist.name;
    return ListView(
      scrollCacheExtent: const ScrollCacheExtent.pixels(640),
      padding: const EdgeInsets.fromLTRB(16, 8, 16, 24),
      children: <Widget>[
        Align(
          alignment: Alignment.topCenter,
          child: ConstrainedBox(
            constraints: const BoxConstraints(maxWidth: 1080),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: <Widget>[
                YtmArtistHeaderSection(
                  name: artist.name.isEmpty ? sourceTitle : artist.name,
                  description: artist.description,
                  subscribers: artist.subscribers,
                  artworkUrl: artist.thumbnailUrl,
                ),
                const SizedBox(height: 16),
                if (songs.isNotEmpty) ...<Widget>[
                  Text(
                    l10n.ytmTopSongs,
                    style: Theme.of(context).textTheme.titleMedium,
                  ),
                  const SizedBox(height: 8),
                  Wrap(
                    spacing: 8,
                    runSpacing: 8,
                    children: <Widget>[
                      FilledButton.icon(
                        onPressed: () => unawaited(
                          _handleAction(
                            () => _detail.playTracks(
                              songs,
                              startIndex: 0,
                              sourceTitle: sourceTitle,
                            ),
                          ),
                        ),
                        icon: const Icon(AzuroseIcons.playArrow),
                        label: Text(l10n.playerPlay),
                      ),
                      FilledButton.tonalIcon(
                        onPressed: () => unawaited(
                          _handleAction(
                            () => _detail.playTracks(
                              List<YtmTrack>.of(songs)..shuffle(),
                              startIndex: 0,
                              sourceTitle: sourceTitle,
                            ),
                          ),
                        ),
                        icon: const Icon(AzuroseIcons.shuffle),
                        label: Text(l10n.playerShuffle),
                      ),
                      OutlinedButton.icon(
                        onPressed: () => unawaited(
                          _handleAction(() => _detail.startRadio(songs.first)),
                        ),
                        icon: const Icon(AzuroseIcons.musicNote),
                        label: Text(l10n.ytmStartRadio),
                      ),
                    ],
                  ),
                  const SizedBox(height: 8),
                  for (int i = 0; i < songs.length; i++)
                    YtmTrackRow(
                      track: songs[i],
                      signedIn: signedIn,
                      isLiked: likedIds.contains(songs[i].videoId),
                      isPlaying: playingKey == songs[i].key,
                      onPlay: () => unawaited(
                        _handleAction(
                          () => _detail.playTracks(
                            songs,
                            startIndex: i,
                            sourceTitle: sourceTitle,
                          ),
                        ),
                      ),
                      onPlayNext: () => unawaited(
                        _handleAction(() => _detail.playNext(songs[i])),
                      ),
                      onAddToQueue: () => unawaited(
                        _handleAction(() => _detail.addToQueue(songs[i])),
                      ),
                      onStartRadio: () => unawaited(
                        _handleAction(() => _detail.startRadio(songs[i])),
                      ),
                      onToggleLike: () => unawaited(
                        _handleAction(() => _detail.toggleLike(songs[i])),
                      ),
                      onOpenInBrowser: () => unawaited(
                        _handleAction(() => _detail.openInBrowser(songs[i])),
                      ),
                    ),
                  const SizedBox(height: 12),
                ],
                if (artist.albums.isNotEmpty)
                  YtmShelfSection(
                    shelf: YtmShelf(
                      title: l10n.ytmAlbums,
                      items: <YtmShelfItem>[
                        for (final YtmAlbumCard album in artist.albums)
                          YtmShelfItem(
                            kind: YtmShelfItemKind.album,
                            album: album,
                          ),
                      ],
                    ),
                    onOpenAlbum: _openAlbum,
                    onOpenArtist: _openArtist,
                    onOpenPlaylist: _openPlaylist,
                    onPlayTracks: (List<YtmTrack> tracks, int index, String s) {
                      if (tracks.isNotEmpty) {
                        unawaited(
                          _handleAction(
                            () => _detail.playTracks(
                              tracks,
                              startIndex: index,
                              sourceTitle: s,
                            ),
                          ),
                        );
                      }
                    },
                  ),
                if (artist.singles.isNotEmpty)
                  YtmShelfSection(
                    shelf: YtmShelf(
                      title: l10n.ytmSingles,
                      items: <YtmShelfItem>[
                        for (final YtmAlbumCard album in artist.singles)
                          YtmShelfItem(
                            kind: YtmShelfItemKind.album,
                            album: album,
                          ),
                      ],
                    ),
                    onOpenAlbum: _openAlbum,
                    onOpenArtist: _openArtist,
                    onOpenPlaylist: _openPlaylist,
                    onPlayTracks: (List<YtmTrack> tracks, int index, String s) {
                      if (tracks.isNotEmpty) {
                        unawaited(
                          _handleAction(
                            () => _detail.playTracks(
                              tracks,
                              startIndex: index,
                              sourceTitle: s,
                            ),
                          ),
                        );
                      }
                    },
                  ),
              ],
            ),
          ),
        ),
      ],
    );
  }
}
