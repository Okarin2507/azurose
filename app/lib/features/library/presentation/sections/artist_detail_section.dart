/// Artist detail (S4, UX_SPEC §4.3): header with picture, Play/Shuffle over
/// the artist scope, the "Most played" list and the albums grid.
///
/// Shared by the Artists tab's list-detail pane and the pushed artist route:
/// both key it by the folded artist key. The header picture prefers the live
/// `ArtistPictureChanged` event over the `artistPicture` query (GAP-B3), and
/// falls back to the letter tile. Playback uses `TrackScope.artist(key)` in
/// natural order (`sort: null`) — never a Dart-built track list.
library;

import 'dart:async';

import 'package:azurose/core/actions/action_targets.dart';
import 'package:azurose/core/actions/artist_actions.dart';
import 'package:azurose/core/actions/catalogue_commands.dart';
import 'package:azurose/core/actions/catalogue_key_shortcuts.dart';
import 'package:azurose/core/actions/confirm_dialog.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/bridge/api/bridge_provider.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:azurose/core/util/format.dart';
import 'package:azurose_ui/widgets/state_message.dart';
import 'package:azurose/features/library/application/albums_controller.dart';
import 'package:azurose/features/library/application/artist_detail_controller.dart';
import 'package:azurose/features/library/application/artist_picture_controller.dart';
import 'package:azurose/features/library/application/library_playback_controller.dart';
import 'package:azurose/features/library/library.dart';
import 'package:azurose/features/library/presentation/widgets/album_entry.dart';
import 'package:azurose/features/library/presentation/widgets/album_grid_metrics.dart';
import 'package:azurose/features/library/presentation/widgets/artist_detail_header.dart';
import 'package:azurose/features/library/presentation/widgets/artist_track_row.dart';
import 'package:azurose/features/settings/settings.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:azurose_ui/widgets/action_menu.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';

/// One artist's detail blocks, keyed by [artistKey].
class ArtistDetailSection extends ConsumerStatefulWidget {
  const ArtistDetailSection({required this.artistKey, this.summary, super.key});

  /// The folded `ArtistSummary.key`, already decoded by the router.
  final String artistKey;

  /// The master-list row, when opened from the list (name/counts at once).
  final ArtistSummary? summary;

  @override
  ConsumerState<ArtistDetailSection> createState() =>
      _ArtistDetailSectionState();
}

class _ArtistDetailSectionState extends ConsumerState<ArtistDetailSection> {
  /// One menu controller per track/album key, reused across rebuilds.
  final Map<String, ActionMenuController> _menuControllers =
      <String, ActionMenuController>{};
  final ActionMenuController _headerMenuController = ActionMenuController();

  bool _showAll = false;

  ActionMenuController _menuControllerFor(String key) =>
      _menuControllers.putIfAbsent(key, ActionMenuController.new);

  String get artistKey => widget.artistKey;

  /// Opens the image picker (or the typed-path fallback) and sends the chosen file as the
  /// artist picture (GAP-B3, WP5.6).
  Future<void> _changePicture(String name) async {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final ArtistPictureCommands commands = ref.read(
      artistPictureCommandsProvider,
    );
    String? path;
    try {
      path = await commands.pickPictureFile();
    } on PickerUnavailable {
      if (!mounted) {
        return;
      }
      path = await SettingsTextEntryDialog.show(
        context,
        title: l10n.pickerTypeImagePath,
        label: l10n.pickerImagePathLabel,
        confirmLabel: l10n.commonSave,
      );
    }
    if (path == null || !mounted) {
      return;
    }
    await commands.changePicture(artistKey: artistKey, imagePath: path);
  }

  void _play({bool shuffle = false, int? start, LibrarySort? sort}) => ref
      .read(libraryPlaybackProvider)
      .playScope(
        TrackScope.artist(artistKey),
        sort: sort,
        start: start,
        shuffle: shuffle ? true : null,
      )
      .ignore();

  /// One album card of the discography grid.
  Widget _albumEntry(BuildContext context, AlbumsState albums, int index) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final CatalogueCommands commands = ref.read(catalogueCommandsProvider);
    final AlbumSummary album = albums.albums[index];
    Future<void> removeFromLibrary() async {
      final bool confirmed = await showConfirmDialog(
        context,
        title: l10n.confirmRemoveAlbumsTitle(1),
        body: l10n.confirmRemoveAlbumsBody,
        confirmLabel: l10n.commonRemove,
        cancelLabel: l10n.commonCancel,
        destructive: true,
      );
      if (!confirmed || !mounted) {
        return;
      }
      await commands.deleteAlbums(<({String name, String artist})>[
        (name: album.name, artist: album.artist),
      ]);
    }

    return CatalogueKeyShortcuts(
      onPlayNext: () => unawaited(
        commands.insertPlayNextAlbum(
          album.key,
          confirmation: l10n.snackPlaysNext(album.trackCount),
        ),
      ),
      onAddToQueue: () => unawaited(
        commands.addAlbumToQueue(
          album.key,
          confirmation: l10n.snackAddedToQueue(album.trackCount),
        ),
      ),
      onRemove: () => unawaited(removeFromLibrary()),
      child: AlbumEntry(
        album: album,
        grid: true,
        cardSubtitle: album.year > 0
            ? l10n.albumCardSubtitle(album.artist, album.year)
            : album.artist,
        listSubtitle: album.artist,
        durationLabel: formatDuration(album.durationS),
        onOpen: () => context.go(LibraryRoutes.album(album.key)),
        onPlay: () =>
            ref.read(libraryPlaybackProvider).playAlbum(album.key).ignore(),
        onToggleSelected: () {},
        onPlayNext: () => unawaited(
          commands.insertPlayNextAlbum(
            album.key,
            confirmation: l10n.snackPlaysNext(album.trackCount),
          ),
        ),
        onAddToQueue: () => unawaited(
          commands.addAlbumToQueue(
            album.key,
            confirmation: l10n.snackAddedToQueue(album.trackCount),
          ),
        ),
        artistKey: artistKey,
        menuController: _menuControllerFor(album.key),
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final AsyncValue<AlbumsState> albums = ref.watch(
      artistAlbumsProvider(artistKey),
    );
    final AsyncValue<ArtistTracksState> tracks = ref.watch(
      _showAll
          ? artistTracksProvider(artistKey)
          : artistMostPlayedProvider(artistKey),
    );
    if (albums.hasError || tracks.hasError) {
      return StateMessage(
        icon: AzuroseIcons.close,
        title: l10n.libraryLoadError,
        body: l10n.libraryLoadErrorBody,
        actionLabel: l10n.libraryRetry,
        detail: (albums.error ?? tracks.error) == null
            ? null
            : formatBridgeError(
                albums.error ?? tracks.error!,
                libraryPath: libraryPathFor(ref.watch(bridgeInfoProvider)),
              ),
        copyDetailLabel: l10n.commonCopyDetails,
        onAction: () {
          ref.read(artistAlbumsProvider(artistKey).notifier).refresh().ignore();
          // Refresh the track list actually showing: the expanded provider
          // while _showAll, the top-five provider otherwise.
          if (_showAll) {
            ref
                .read(artistTracksProvider(artistKey).notifier)
                .refresh()
                .ignore();
          } else {
            ref
                .read(artistMostPlayedProvider(artistKey).notifier)
                .refresh()
                .ignore();
          }
        },
      );
    }
    final AlbumsState? albumState = albums.value;
    final ArtistTracksState? trackState = tracks.value;
    final int generation = ref.watch(libraryGenerationProvider);
    final bool settled =
        generation != 0 &&
        albumState != null &&
        trackState != null &&
        albumState.generation == generation &&
        trackState.generation == generation;
    if (settled &&
        albumState.total == 0 &&
        trackState.total == 0 &&
        widget.summary == null) {
      return StateMessage(
        icon: AzuroseIcons.person,
        title: l10n.artistNotFound,
        actionLabel: l10n.backTo(l10n.libraryArtistsTab),
        onAction: () => context.go(LibraryRoutes.libraryTab('artists')),
      );
    }
    if (albumState == null || trackState == null) {
      // Cached rows show at once when the master list supplied them; otherwise
      // the first page is in flight and the pane stays blank (no spinner, §8.2).
      if (widget.summary == null) {
        return const SizedBox.expand();
      }
    }
    final String name =
        widget.summary?.name ??
        (albumState != null && albumState.albums.isNotEmpty
            ? albumState.albums.first.artist
            : trackState != null && trackState.tracks.isNotEmpty
            ? trackState.tracks.first.artist
            : '');
    final int albumCount = widget.summary?.albumCount ?? albumState?.total ?? 0;
    final int trackCount = widget.summary?.trackCount ?? trackState?.total ?? 0;
    final ArtistPicture? picture = ref
        .watch(artistPictureProvider(artistKey))
        .value;
    final ArtistPictureChanged? live = ref.watch(
      projectionProvider.select((ProjectionState s) => s.artistPictureChanged),
    );
    final String? picturePath = live != null && live.artistKey == artistKey
        ? live.path
        : picture?.path;
    final String? playingKey = ref.watch(
      projectionProvider.select(
        (ProjectionState s) => s.snapshot?.playback.current?.key,
      ),
    );
    final TextTheme text = Theme.of(context).textTheme;
    final ColorScheme scheme = Theme.of(context).colorScheme;
    final TextStyle? sectionStyle = text.titleSmall?.copyWith(
      color: scheme.onSurfaceVariant,
    );
    return Align(
      alignment: Alignment.topCenter,
      child: ConstrainedBox(
        constraints: const BoxConstraints(maxWidth: 960),
        child: LayoutBuilder(
          builder: (BuildContext context, BoxConstraints constraints) {
            final double horizontalPadding = constraints.maxWidth >= 600
                ? 24
                : 16;
            final AlbumGridMetrics metrics = AlbumGridMetrics.forGridWidth(
              constraints.maxWidth - horizontalPadding * 2,
              textScale: MediaQuery.textScalerOf(context).scale(14) / 14,
              compact: constraints.maxWidth < 600,
            );
            return NotificationListener<ScrollNotification>(
              onNotification: (ScrollNotification notification) {
                if (notification.metrics.extentAfter < 600) {
                  ref
                      .read(artistAlbumsProvider(artistKey).notifier)
                      .loadMore()
                      .ignore();
                }
                return false;
              },
              child: CustomScrollView(
                scrollCacheExtent: const ScrollCacheExtent.pixels(640),
                slivers: <Widget>[
                  SliverPadding(
                    padding: EdgeInsets.fromLTRB(
                      horizontalPadding,
                      16,
                      horizontalPadding,
                      0,
                    ),
                    sliver: SliverToBoxAdapter(
                      child: Column(
                        crossAxisAlignment: CrossAxisAlignment.stretch,
                        children: <Widget>[
                          ArtistDetailHeader(
                            name: name,
                            albumCount: albumCount,
                            trackCount: trackCount,
                            picturePath: picturePath,
                            playEnabled: trackCount > 0,
                            onPlay: () => _play(),
                            onShuffle: () => _play(shuffle: true),
                            onChangePicture: () =>
                                _changePicture(name).ignore(),
                            onRefreshPicture: () => ref
                                .read(artistPictureCommandsProvider)
                                .refreshPicture(
                                  artistKey: artistKey,
                                  artistName: name,
                                )
                                .ignore(),
                            menu: ActionMenuButton(
                              controller: _headerMenuController,
                              tooltip: l10n.actionMoreOptions,
                              sectionsBuilder: () => ArtistActions.menu(
                                ref.read(catalogueCommandsProvider),
                                l10n,
                                ArtistTarget(
                                  name: name,
                                  artistKey: artistKey,
                                  trackCount: trackCount,
                                  onChangePicture: () =>
                                      _changePicture(name).ignore(),
                                ),
                                includePlayback: false,
                              ),
                            ),
                          ),
                          const SizedBox(height: 16),
                          Text(l10n.artistMostPlayed, style: sectionStyle),
                        ],
                      ),
                    ),
                  ),
                  if (trackState != null)
                    SliverList.builder(
                      itemCount: trackState.tracks.length,
                      itemBuilder: (BuildContext context, int index) => Padding(
                        padding: EdgeInsets.symmetric(
                          horizontal: horizontalPadding,
                        ),
                        child: ArtistTrackRow(
                          track: trackState.tracks[index],
                          index: index,
                          isPlaying: playingKey == trackState.tracks[index].key,
                          onPlay: () =>
                              _play(start: index, sort: LibrarySort.playsDesc),
                          menuController: _menuControllerFor(
                            trackState.tracks[index].key,
                          ),
                        ),
                      ),
                    ),
                  if (trackState != null && trackState.total > 5)
                    SliverToBoxAdapter(
                      child: Padding(
                        padding: EdgeInsets.only(left: horizontalPadding),
                        child: Align(
                          alignment: Alignment.centerLeft,
                          child: TextButton(
                            onPressed: () =>
                                setState(() => _showAll = !_showAll),
                            child: Text(
                              _showAll
                                  ? l10n.artistShowLess
                                  : l10n.artistShowAll,
                            ),
                          ),
                        ),
                      ),
                    ),
                  SliverPadding(
                    padding: EdgeInsets.fromLTRB(
                      horizontalPadding,
                      16,
                      horizontalPadding,
                      8,
                    ),
                    sliver: SliverToBoxAdapter(
                      child: Text(l10n.libraryAlbumsTab, style: sectionStyle),
                    ),
                  ),
                  if (albumState != null && albumState.albums.isEmpty)
                    SliverToBoxAdapter(
                      child: Padding(
                        padding: EdgeInsets.symmetric(
                          horizontal: horizontalPadding,
                        ),
                        child: Text(l10n.artistNoAlbums),
                      ),
                    )
                  else if (albumState != null)
                    SliverPadding(
                      padding: EdgeInsets.fromLTRB(
                        horizontalPadding,
                        0,
                        horizontalPadding,
                        24,
                      ),
                      sliver: SliverGrid.builder(
                        gridDelegate: SliverGridDelegateWithFixedCrossAxisCount(
                          crossAxisCount: metrics.columns,
                          mainAxisSpacing: metrics.spacing,
                          crossAxisSpacing: metrics.spacing,
                          mainAxisExtent: metrics.cardHeight,
                        ),
                        itemCount: albumState.albums.length,
                        itemBuilder: (BuildContext context, int index) =>
                            _albumEntry(context, albumState, index),
                      ),
                    ),
                ],
              ),
            );
          },
        ),
      ),
    );
  }
}
