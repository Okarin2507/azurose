/// Album detail (S3, UX_SPEC §3.1, §7.1 Album).
///
/// P4 owns the route, the back rule, a minimal track list and album playback; P5 adds the artwork
/// header, the selection bar and the album menu. The page is dumb (§3.8 Dart rule 2): it reads
/// the track notifier, calls Library's play controller and nothing below it.
library;

import 'dart:async';

import 'package:azurose/core/actions/action_targets.dart';
import 'package:azurose/core/actions/catalogue_commands.dart';
import 'package:azurose/core/actions/track_actions.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:azurose/core/util/format.dart';
import 'package:azurose/core/util/state_message.dart';
import 'package:azurose/features/library/application/album_tracks_controller.dart';
import 'package:azurose/features/library/application/library_playback_controller.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:azurose_ui/widgets/action_menu.dart';
import 'package:azurose_ui/widgets/track_row.dart' as ui;
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';

/// The album detail route, keyed by the album's percent-encoded opaque key.
class AlbumDetailPage extends ConsumerStatefulWidget {
  const AlbumDetailPage({required this.albumKey, super.key});

  /// The opaque `AlbumSummary.key`, already decoded exactly once by go_router.
  final String albumKey;

  /// Prefetch the next page when this many pixels of list remain below the viewport.
  static const double _loadMoreThreshold = 600;

  @override
  ConsumerState<AlbumDetailPage> createState() => _AlbumDetailPageState();
}

class _AlbumDetailPageState extends ConsumerState<AlbumDetailPage> {
  /// One menu controller per track, so an `itemBuilder` rebuild never reallocates it.
  final Map<String, ActionMenuController> _menuControllers =
      <String, ActionMenuController>{};

  ActionMenuController _menuControllerFor(String trackKey) =>
      _menuControllers.putIfAbsent(trackKey, ActionMenuController.new);

  String get albumKey => widget.albumKey;

  void _play({int? start}) {
    ref
        .read(libraryPlaybackProvider)
        .playAlbum(albumKey, start: start)
        .ignore();
  }

  @override
  void dispose() {
    _menuControllers.clear();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final AsyncValue<AlbumTracksState> tracks = ref.watch(
      albumTracksProvider(albumKey),
    );
    final String? playingKey = ref.watch(
      projectionProvider.select(
        (ProjectionState s) => s.snapshot?.playback.current?.key,
      ),
    );
    final List<TrackRow>? rows = tracks.value?.tracks;
    final bool hasTracks = rows?.isNotEmpty ?? false;
    // UX_SPEC §4.3 S3: the app bar names the album once its rows arrive. The page knows no album
    // summary (the route carries only the opaque key), so the first row's album tag is the name;
    // until then (and for an empty album) the parent's name is the honest fallback.
    final String albumName = rows == null || rows.isEmpty
        ? l10n.libraryAlbumsTab
        : rows.first.album;
    return Scaffold(
      appBar: AppBar(
        leading: IconButton(
          icon: const Icon(AzuroseIcons.arrowBack),
          // UX_SPEC §2.3: one back template, labelled with the parent's name.
          tooltip: l10n.backTo(l10n.navLibrary),
          onPressed: () =>
              context.canPop() ? context.pop() : context.go('/library'),
        ),
        title: Text(
          albumName.isEmpty ? l10n.libraryAlbumsTab : albumName,
          maxLines: 1,
          overflow: TextOverflow.ellipsis,
        ),
        actions: <Widget>[
          // UX_SPEC §4.3: Play is a FilledButton. An IconButton.filled in AppBar.actions takes
          // the bar's action foreground (onSurfaceVariant) instead of onPrimary, which made the
          // glyph nearly invisible on the dark scheme; the real button keeps its own tokens.
          FilledButton.icon(
            onPressed: hasTracks ? () => _play() : null,
            icon: const Icon(AzuroseIcons.playArrow),
            label: Text(l10n.playerPlay),
          ),
          const SizedBox(width: 8),
        ],
      ),
      body: tracks.when(
        // A library generation bump keeps the list while the new page loads.
        skipLoadingOnReload: true,
        loading: () => const SizedBox.expand(),
        error: (Object error, StackTrace stack) => StateMessage(
          icon: AzuroseIcons.close,
          title: l10n.libraryLoadError,
          secondaryLabel: l10n.libraryRetry,
          onSecondary: () => ref
              .read(albumTracksProvider(albumKey).notifier)
              .refresh()
              .ignore(),
        ),
        data: (AlbumTracksState state) {
          if (state.tracks.isEmpty) {
            final int generation = ref.watch(libraryGenerationProvider);
            // Same "not loaded yet" rule as the grid: a page from generation 0, or an old page
            // kept while the current generation reloads, is not an empty album.
            if (generation == 0 || state.generation != generation) {
              return const SizedBox.expand();
            }
            return StateMessage(
              icon: AzuroseIcons.album,
              title: l10n.albumEmpty,
            );
          }
          return NotificationListener<ScrollNotification>(
            onNotification: (ScrollNotification notification) {
              if (notification.metrics.extentAfter <
                  AlbumDetailPage._loadMoreThreshold) {
                ref
                    .read(albumTracksProvider(albumKey).notifier)
                    .loadMore()
                    .ignore();
              }
              return false;
            },
            child: ListView.builder(
              itemCount: state.tracks.length,
              itemBuilder: (BuildContext context, int index) {
                final TrackRow track = state.tracks[index];
                final CatalogueCommands commands = ref.read(
                  catalogueCommandsProvider,
                );
                final TrackTarget target = TrackTarget(
                  trackKey: track.key,
                  title: track.title,
                  albumKey: albumKey,
                  albumStart: index,
                );
                final ActionMenuController menuController = _menuControllerFor(
                  track.key,
                );
                return ui.TrackRow(
                  title: track.title,
                  subtitle: track.artist,
                  number: track.trackNumber > 0 ? track.trackNumber : null,
                  durationLabel: formatDuration(track.durationS),
                  isPlaying: playingKey == track.key,
                  playingSemanticLabel: l10n.trackPlaying,
                  onTap: () => _play(start: index),
                  onPlay: () => _play(start: index),
                  onPlayNext: () => unawaited(
                    commands.playNext(<String>[
                      track.key,
                    ], confirmation: l10n.snackPlaysNext(1)),
                  ),
                  onAddToQueue: () => unawaited(
                    commands.addToQueue(<String>[
                      track.key,
                    ], confirmation: l10n.snackAddedToQueue(1)),
                  ),
                  menuController: menuController,
                  menu: ActionMenuButton(
                    controller: menuController,
                    tooltip: l10n.actionMoreOptions,
                    sections: TrackActions.menu(commands, l10n, target),
                  ),
                );
              },
            ),
          );
        },
      ),
    );
  }
}
