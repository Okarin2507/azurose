/// YouTube Music artist detail (`/ytm/artist/:browseId`): circular header,
/// Top Songs with Play / Radio / overflow menus, and Albums / Singles shelves.
library;

import 'dart:async';

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/features/ytm/application/ytm_detail_controller.dart';
import 'package:azurose/features/ytm/application/ytm_state.dart';
import 'package:azurose/features/ytm/presentation/sections/ytm_artist_header_section.dart';
import 'package:azurose/features/ytm/presentation/sections/ytm_shelf_section.dart';
import 'package:azurose/features/ytm/presentation/widgets/ytm_detail_scaffold.dart';
import 'package:azurose/features/ytm/ytm.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';

/// One artist's page.
class YtmArtistDetailPage extends ConsumerWidget {
  const YtmArtistDetailPage({required this.browseId, this.name, super.key});

  final String browseId;
  final String? name;

  void _openAlbum(BuildContext context, YtmAlbumCard album) => context.go(
    YtmRoutes.collection(
      album.browseId,
      kind: YtmCollectionKind.album,
      title: album.title,
    ),
  );

  void _openArtist(BuildContext context, YtmArtistCard artist) =>
      context.go(YtmRoutes.artist(artist.browseId, name: artist.name));

  void _openPlaylist(BuildContext context, YtmPlaylistCard playlist) =>
      context.go(
        YtmRoutes.collection(
          playlist.browseId,
          kind: YtmCollectionKind.playlist,
          title: playlist.title,
        ),
      );

  Widget _albumShelf({
    required BuildContext context,
    required String title,
    required List<YtmAlbumCard> albums,
    required YtmDetailController detail,
    required bool Function() isMounted,
  }) => YtmShelfSection(
    shelf: YtmShelf(
      title: title,
      items: <YtmShelfItem>[
        for (final YtmAlbumCard album in albums)
          YtmShelfItem(kind: YtmShelfItemKind.album, album: album),
      ],
    ),
    onOpenAlbum: (YtmAlbumCard a) => _openAlbum(context, a),
    onOpenArtist: (YtmArtistCard a) => _openArtist(context, a),
    onOpenPlaylist: (YtmPlaylistCard p) => _openPlaylist(context, p),
    onPlayTracks: (List<YtmTrack> tracks, int index, String s) {
      if (tracks.isNotEmpty) {
        unawaited(
          handleYtmAction(
            context,
            () => detail.playTracks(tracks, startIndex: index, sourceTitle: s),
            isMounted: isMounted,
          ),
        );
      }
    },
  );

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final YtmRemote<YtmArtistDetail>? remote = ref.watch(
      ytmDetailControllerProvider.select(
        (YtmDetailState s) => s.artists[browseId],
      ),
    );
    final YtmArtistDetail? artist = remote?.value;
    final String title = artist != null && artist.name.trim().isNotEmpty
        ? artist.name
        : (name?.trim().isNotEmpty == true ? name! : l10n.ytmTitle);
    return YtmDetailScaffold<YtmArtistDetail>(
      requestKey: browseId,
      title: title,
      remote: remote,
      onRequest: (YtmDetailController d) => d.openArtist(browseId),
      onRetry: (YtmDetailController d) => d.openArtist(browseId, refresh: true),
      builder:
          (
            BuildContext context,
            AppLocalizations l10n,
            YtmDetailController detail,
            YtmArtistDetail artist,
            String? playingKey,
            bool signedIn,
            Set<String> likedIds,
            bool Function() isMounted,
          ) {
            final List<YtmTrack> songs = artist.songs;
            final String sourceTitle = artist.name.trim().isEmpty
                ? l10n.ytmTitle
                : artist.name;
            return SingleChildScrollView(
              padding: const EdgeInsets.fromLTRB(16, 8, 16, 24),
              child: Align(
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
                                handleYtmAction(
                                  context,
                                  () => detail.playTracks(
                                    songs,
                                    startIndex: 0,
                                    sourceTitle: sourceTitle,
                                  ),
                                  isMounted: isMounted,
                                ),
                              ),
                              icon: const Icon(AzuroseIcons.playArrow),
                              label: Text(l10n.playerPlay),
                            ),
                            FilledButton.tonalIcon(
                              onPressed: () => unawaited(
                                handleYtmAction(
                                  context,
                                  () => detail.playTracks(
                                    List<YtmTrack>.of(songs)..shuffle(),
                                    startIndex: 0,
                                    sourceTitle: sourceTitle,
                                  ),
                                  isMounted: isMounted,
                                ),
                              ),
                              icon: const Icon(AzuroseIcons.shuffle),
                              label: Text(l10n.playerShuffle),
                            ),
                            OutlinedButton.icon(
                              onPressed: () => unawaited(
                                handleYtmAction(
                                  context,
                                  () => detail.startRadio(songs.first),
                                  isMounted: isMounted,
                                ),
                              ),
                              icon: const Icon(AzuroseIcons.musicNote2),
                              label: Text(l10n.ytmStartRadio),
                            ),
                          ],
                        ),
                        const SizedBox(height: 8),
                        for (int i = 0; i < songs.length; i++)
                          buildYtmDetailTrackRow(
                            context: context,
                            detail: detail,
                            tracks: songs,
                            index: i,
                            sourceTitle: sourceTitle,
                            signedIn: signedIn,
                            likedIds: likedIds,
                            playingKey: playingKey,
                            isMounted: isMounted,
                          ),
                        const SizedBox(height: 12),
                      ],
                      if (artist.albums.isNotEmpty)
                        _albumShelf(
                          context: context,
                          title: l10n.ytmAlbums,
                          albums: artist.albums,
                          detail: detail,
                          isMounted: isMounted,
                        ),
                      if (artist.singles.isNotEmpty)
                        _albumShelf(
                          context: context,
                          title: l10n.ytmSingles,
                          albums: artist.singles,
                          detail: detail,
                          isMounted: isMounted,
                        ),
                    ],
                  ),
                ),
              ),
            );
          },
    );
  }
}
