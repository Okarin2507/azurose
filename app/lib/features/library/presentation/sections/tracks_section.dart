/// The Tracks tab (UX_SPEC §4.2 S2c): every track as a row — cover, title
/// with artist (and album/quality on wider windows), duration — with filter,
/// chips, sort, Play/Shuffle over the shown tracks, and desktop multi-select.
///
/// A single click selects the row, a double click (or Enter) plays the shown
/// list from that row through `TrackScope.all()` with the toolbar's sort and
/// filter: Rust resolves the list, Dart only sends the row index.
library;

import 'dart:async';

import 'package:azurose/core/actions/action_targets.dart';
import 'package:azurose/core/actions/catalogue_commands.dart';
import 'package:azurose/core/actions/catalogue_key_shortcuts.dart';
import 'package:azurose/core/actions/track_actions.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/bridge/bridge_provider.dart';
import 'package:azurose/core/platform/capabilities.dart';
import 'package:azurose/core/platform/ios_track_support.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:azurose/core/state/transient_back_controller.dart';
import 'package:azurose/core/util/format.dart';
import 'package:azurose/core/util/state_message.dart';
import 'package:azurose/features/library/application/library_playback_controller.dart';
import 'package:azurose/features/library/application/library_selection_controller.dart';
import 'package:azurose/features/library/application/tracks_controller.dart';
import 'package:azurose/features/library/library.dart';
import 'package:azurose/features/playlists/playlists.dart';
import 'package:azurose/features/tag_editor/tag_editor.dart';
import 'package:azurose/features/library/presentation/widgets/add_music.dart';
import 'package:azurose/features/library/presentation/widgets/library_empty_state.dart';
import 'package:azurose/features/library/presentation/widgets/track_quality.dart';
import 'package:azurose/features/library/presentation/sections/tracks_selection_bar_section.dart';
import 'package:azurose/features/library/presentation/sections/tracks_toolbar_section.dart';
import 'package:azurose/features/library/presentation/widgets/selection_shortcuts.dart';
import 'package:azurose_ui/adaptive/window_size_class.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:azurose_ui/widgets/action_menu.dart';
import 'package:azurose_ui/widgets/track_row.dart' as ui;
import 'package:flutter/services.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';

/// The paged track list.
class TracksSection extends ConsumerStatefulWidget {
  const TracksSection({super.key});

  /// Prefetch the next page when this many pixels of list remain below.
  static const double _loadMoreThreshold = 600;

  /// Two taps on one row within this window play it (double-click, §4.2).
  static const Duration _doubleTapWindow = Duration(milliseconds: 400);

  @override
  ConsumerState<TracksSection> createState() => _TracksSectionState();
}

class _TracksSectionState extends ConsumerState<TracksSection> {
  late final TransientBackController _back;
  final ScrollController _scrollController = ScrollController();
  late final TextEditingController _filterController;
  final Map<String, ActionMenuController> _menuControllers =
      <String, ActionMenuController>{};

  LibrarySelection _selection = const LibrarySelection();
  int? _lastTapIndex;
  DateTime? _lastTapAt;

  ActionMenuController _menuControllerFor(String trackKey) =>
      _menuControllers.putIfAbsent(trackKey, ActionMenuController.new);

  @override
  void initState() {
    super.initState();
    _back = ref.read(transientBackProvider);
    // Seeded synchronously from the notifier (which outlives this State
    // across tab switches), so the clear icon is right on the first frame.
    _filterController = TextEditingController(
      text: ref.read(tracksProvider.notifier).filter.text ?? '',
    );
  }

  @override
  void dispose() {
    _back.unregister(this);
    _scrollController.dispose();
    _filterController.dispose();
    _menuControllers.clear();
    super.dispose();
  }

  void _clearSelection() {
    setState(() => _selection = _selection.cleared());
  }

  /// Selection mode is a §2.3 transient layer on compact/Android.
  void _syncBackLayer() {
    final TransientBackController back = _back;
    if (_selection.isNotEmpty) {
      back.register(this, () {
        if (!mounted) {
          return false;
        }
        _clearSelection();
        return true;
      });
    } else {
      back.unregister(this);
    }
  }

  /// The Tracks toolbar (also kept above the no-matches state, so typing
  /// never loses the filter field's focus).
  Widget _toolbarSection(TracksState state) => TracksToolbarSection(
    state: state,
    filterController: _filterController,
    onQueryChanged: () => setState(() => _selection = _selection.cleared()),
  );

  void _setFilter(TrackFilter filter) {
    setState(() => _selection = _selection.cleared());
    ref.read(tracksProvider.notifier).setQuery(filter: filter);
  }

  void _playFrom(TracksState state, int index) => ref
      .read(libraryPlaybackProvider)
      .playScope(
        const TrackScope.all(),
        sort: state.sort,
        filter: state.filter,
        start: index,
      )
      .ignore();

  void _onRowTap(int index) {
    final HardwareKeyboard keyboard = HardwareKeyboard.instance;
    final DateTime now = DateTime.now();
    final bool isDoubleTap =
        _lastTapIndex == index &&
        _lastTapAt != null &&
        now.difference(_lastTapAt!) < TracksSection._doubleTapWindow;
    _lastTapIndex = index;
    _lastTapAt = now;
    if (isDoubleTap && !keyboard.isControlPressed && !keyboard.isShiftPressed) {
      final TracksState? state = ref.read(tracksProvider).value;
      if (state != null) {
        _playFrom(state, index);
      }
      return;
    }
    // Touch/compact multi-select (UX-D11, UX_SPEC §5.1 T3c): after the
    // long-press enters selection mode, further taps toggle rows instead of
    // replacing the selection; desktop keeps click-selects-one.
    final PlatformCapabilities caps = ref.read(capabilitiesProvider);
    final List<TrackRow>? rows = ref.read(tracksProvider).value?.tracks;
    final bool touchSelection =
        MediaQuery.sizeOf(context).width < 600 || !caps.isDesktop;
    setState(() {
      _selection = keyboard.isShiftPressed
          ? _selection.rangeTo(
              index,
              isSelectable: rows == null
                  ? null
                  : (int i) =>
                        i >= rows.length ||
                        !isIosUnsupportedTrack(caps, rows[i]),
            )
          : keyboard.isControlPressed
          ? _selection.toggled(index)
          : (touchSelection && _selection.isNotEmpty)
          ? _selection.toggled(index)
          : _selection.selectOnly(index);
    });
  }

  Widget _row(
    BuildContext context,
    AppLocalizations l10n,
    CatalogueCommands commands,
    PlatformCapabilities caps,
    double width,
    TracksState state,
    int index,
    String? playingKey,
  ) {
    final TrackRow track = state.tracks[index];
    final bool unsupported = isIosUnsupportedTrack(caps, track);
    final String quality = trackQualityLabel(track);
    final String subtitle = <String>[
      track.artist,
      if (width >= 600 && track.album.isNotEmpty) track.album,
      if (width >= 600 && quality.isNotEmpty) quality,
    ].join(' · ');
    final String? artistKey = track.artistKey;
    final TagEditorSeed seed = TagEditorSeed(
      title: track.title,
      artist: track.artist,
      album: track.album,
      year: track.year > 0 ? track.year : null,
      track: track.trackNumber > 0 ? track.trackNumber : null,
      disc: track.discNumber > 0 ? track.discNumber : null,
    );

    /// §9.3: the selected rows when multi-select is active, else the focused
    /// row. The selection bar's actions use the same order.
    List<String> actionKeys() {
      final List<String> selected = <String>[
        for (final int i in _selection.ordered)
          if (i >= 0 && i < state.tracks.length) state.tracks[i].key,
      ];
      return selected.isEmpty ? <String>[track.key] : selected;
    }

    void addToPlaylist() =>
        unawaited(showAddToPlaylist(context, ref, trackKeys: actionKeys()));
    void editTags() {
      final List<String> keys = actionKeys();
      unawaited(
        showTagEditor(
          context,
          paths: keys,
          seed: keys.length == 1 ? seed : null,
          trackCount: keys.length,
        ),
      );
    }

    return CatalogueKeyShortcuts(
      // §9.3 chords a track row does not consume itself; Enter, Space and
      // Shift/Ctrl+Enter stay on `TrackRow`.
      onAddToFavorites: () =>
          unawaited(commands.toggleLikeTracks(actionKeys())),
      onAddToPlaylist: addToPlaylist,
      onEditTags: editTags,
      child: IosTrackSupport(
        unsupported: unsupported,
        label: l10n.iosUnsupportedFormatLabel,
        child: ui.TrackRow(
          title: track.title,
          subtitle: iosTrackSubtitle(
            subtitle,
            unsupported: unsupported,
            label: l10n.iosUnsupportedFormatLabel,
          ),
          coverPath: track.coverThumbPath,
          coverLetter: track.album,
          durationLabel: formatDuration(track.durationS),
          isSelected: _selection.contains(index),
          isPlaying: playingKey == track.key,
          playingSemanticLabel: l10n.trackPlaying,
          onTap: unsupported ? null : () => _onRowTap(index),
          onPlay: unsupported ? null : () => _playFrom(state, index),
          onToggleSelected: unsupported
              ? null
              : () => setState(() => _selection = _selection.toggled(index)),
          onPlayNext: unsupported
              ? null
              : () => unawaited(
                  commands.playNext(<String>[
                    track.key,
                  ], confirmation: l10n.snackPlaysNext(1)),
                ),
          onAddToQueue: unsupported
              ? null
              : () => unawaited(
                  commands.addToQueue(<String>[
                    track.key,
                  ], confirmation: l10n.snackAddedToQueue(1)),
                ),
          menuController: _menuControllerFor(track.key),
          // §4.2: (+) appears on hover/focus on pointer layouts; keep compact
          // rows clean so the playing row never sprouts an extra trailing icon.
          actions:
              WindowSizeClass.fromWidth(MediaQuery.sizeOf(context).width) ==
                  WindowSizeClass.compact
              ? const <Widget>[]
              : <Widget>[
                  IconButton(
                    icon: const Icon(AzuroseIcons.playlistPlay),
                    tooltip: l10n.actionAddToPlaylist,
                    onPressed: () => unawaited(
                      showAddToPlaylist(
                        context,
                        ref,
                        trackKeys: <String>[track.key],
                      ),
                    ),
                  ),
                ],
          menu: ActionMenuButton(
            controller: _menuControllerFor(track.key),
            tooltip: l10n.actionMoreOptions,
            sectionsBuilder: () => TrackActions.menu(
              commands,
              l10n,
              TrackTarget(
                trackKey: track.key,
                title: track.title,
                playable: !unsupported,
                onPlay: unsupported ? null : () => _playFrom(state, index),
                onGoToArtist: artistKey == null
                    ? null
                    : () => context.go(LibraryRoutes.artist(artistKey)),
                onAddToPlaylist: () => unawaited(
                  showAddToPlaylist(
                    context,
                    ref,
                    trackKeys: <String>[track.key],
                  ),
                ),
                onEditTags: () => unawaited(
                  showTagEditor(
                    context,
                    paths: <String>[track.key],
                    seed: seed,
                    trackCount: 1,
                  ),
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    _syncBackLayer();
    final AppLocalizations l10n = AppLocalizations.of(context);
    final AsyncValue<TracksState> tracks = ref.watch(tracksProvider);
    final PlatformCapabilities caps = ref.watch(capabilitiesProvider);
    final double width = MediaQuery.sizeOf(context).width;
    final bool wideDesktop = caps.isDesktop && width >= 840;
    final CatalogueCommands commands = ref.read(catalogueCommandsProvider);
    final String? playingKey = ref.watch(
      projectionProvider.select(
        (ProjectionState s) => s.snapshot?.playback.current?.key,
      ),
    );
    // A library change can shrink the list: drop stale selection indices.
    ref.listen<int>(libraryGenerationProvider, (int? previous, int next) {
      if (!mounted ||
          previous == null ||
          previous == next ||
          _selection.isEmpty) {
        return;
      }
      setState(() => _selection = _selection.cleared());
    });

    return SelectionShortcuts(
      onSelectAll: () {
        final TracksState? state = tracks.value;
        if (state != null) {
          final PlatformCapabilities caps = ref.read(capabilitiesProvider);
          setState(
            () => _selection = _selection.selectAll(
              state.tracks.length,
              isSelectable: (int i) =>
                  !isIosUnsupportedTrack(caps, state.tracks[i]),
            ),
          );
        }
      },
      onClear: () => setState(() => _selection = _selection.cleared()),
      clearEnabled: () => _selection.isNotEmpty,
      child: tracks.when(
        skipLoadingOnReload: true,
        loading: () => const SizedBox.expand(),
        error: (Object error, StackTrace stack) => StateMessage(
          icon: AzuroseIcons.close,
          title: l10n.libraryLoadError,
          body: l10n.libraryLoadErrorBody,
          actionLabel: l10n.libraryRetry,
          onAction: () => ref.read(tracksProvider.notifier).refresh().ignore(),
          detail: formatBridgeError(
            error,
            libraryPath: libraryPathFor(ref.watch(bridgeInfoProvider)),
          ),
          copyDetailLabel: l10n.commonCopyDetails,
        ),
        data: (TracksState state) {
          if (state.tracks.isEmpty) {
            final int generation = ref.watch(libraryGenerationProvider);
            if (generation == 0 || state.generation != generation) {
              return const SizedBox.expand();
            }
            if (state.hasActiveQuery) {
              return Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: <Widget>[
                  _toolbarSection(state),
                  Expanded(
                    child: StateMessage(
                      icon: AzuroseIcons.search,
                      title: l10n.libraryNoTracksMatch,
                      actionLabel: l10n.libraryClearFilters,
                      onAction: () {
                        _filterController.clear();
                        _setFilter(state.filter.cleared());
                      },
                    ),
                  ),
                ],
              );
            }
            return LibraryEmptyState(
              onAddMusic: () => addMusic(context, ref).ignore(),
              onRescan: () =>
                  ref.read(libraryPlaybackProvider).rescanLibrary().ignore(),
            );
          }
          final bool selecting = _selection.ordered.any(
            (int i) => i < state.tracks.length,
          );
          return Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: <Widget>[
              if (selecting)
                TracksSelectionBarSection(
                  state: state,
                  selection: _selection,
                  onClear: () =>
                      setState(() => _selection = _selection.cleared()),
                )
              else
                _toolbarSection(state),
              Expanded(
                child: NotificationListener<ScrollNotification>(
                  onNotification: (ScrollNotification notification) {
                    if (notification.metrics.extentAfter <
                        TracksSection._loadMoreThreshold) {
                      ref.read(tracksProvider.notifier).loadMore().ignore();
                    }
                    return false;
                  },
                  child: ListView.builder(
                    controller: _scrollController,
                    addAutomaticKeepAlives: false,
                    scrollCacheExtent: ScrollCacheExtent.pixels(
                      width < 600 ? 256 : 640,
                    ),
                    padding: wideDesktop
                        ? const EdgeInsets.fromLTRB(8, 8, 8, 24)
                        : EdgeInsets.zero,
                    itemCount: state.tracks.length,
                    // ListView.builder adds a RepaintBoundary per row automatically.
                    itemBuilder: (BuildContext context, int index) => _row(
                      context,
                      l10n,
                      commands,
                      caps,
                      width,
                      state,
                      index,
                      playingKey,
                    ),
                  ),
                ),
              ),
            ],
          );
        },
      ),
    );
  }
}
