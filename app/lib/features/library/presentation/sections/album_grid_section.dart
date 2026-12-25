/// The Albums tab (UX_SPEC §4.2 S2a): filter, chips, sort, grid/list, the
/// Play/Shuffle toolbar for what is shown, desktop multi-select with its
/// contextual bar, and the empty / no-matches states.
///
/// Pages append as the list scrolls and reload in place on a library
/// generation bump (previous rows and scroll offset kept, I5). The toolbar's
/// Play/Shuffle send `TrackScope.albums(sort, filter)` — Rust builds the
/// track list; Dart never loads every track key for it.
library;

import 'dart:async';

import 'package:azurose/core/actions/catalogue_commands.dart';
import 'package:azurose/core/actions/catalogue_key_shortcuts.dart';
import 'package:azurose/core/actions/confirm_dialog.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/bridge/bridge_provider.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/platform/capabilities.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:azurose/core/state/transient_back_controller.dart';
import 'package:azurose/core/util/format.dart';
import 'package:azurose/core/util/perf_log.dart';
import 'package:azurose/core/util/state_message.dart';
import 'package:azurose/features/library/application/albums_controller.dart';
import 'package:azurose/features/library/application/library_playback_controller.dart';
import 'package:azurose/features/library/application/library_selection_controller.dart';
import 'package:azurose/features/library/library.dart';
import 'package:azurose/features/library/presentation/sections/album_toolbar_section.dart';
import 'package:azurose/features/library/presentation/widgets/add_music.dart';
import 'package:azurose/features/library/presentation/widgets/selection_shortcuts.dart';
import 'package:azurose/features/library/presentation/widgets/album_entry.dart';
import 'package:azurose/features/library/presentation/widgets/album_grid_metrics.dart';
import 'package:azurose/features/library/presentation/widgets/library_empty_state.dart';
import 'package:azurose/features/library/presentation/widgets/library_toolbar.dart';
import 'package:azurose/features/library/presentation/sections/album_selection_bar_section.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:azurose_ui/widgets/action_menu.dart';
import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';

/// The paged album grid/list.
class AlbumGridSection extends ConsumerStatefulWidget {
  const AlbumGridSection({super.key});

  /// Prefetch the next page when this many pixels of grid remain below.
  static const double _loadMoreThreshold = 600;

  @override
  ConsumerState<AlbumGridSection> createState() => _AlbumGridSectionState();
}

class _AlbumGridSectionState extends ConsumerState<AlbumGridSection> {
  late final TransientBackController _back;
  final ScrollController _scrollController = ScrollController();
  late final TextEditingController _filterController;
  final Map<String, ActionMenuController> _menuControllers =
      <String, ActionMenuController>{};

  LibrarySelection _selection = const LibrarySelection();
  LibraryViewMode _viewMode = LibraryViewMode.grid;

  /// One-shot so the first useful frame is marked once, not on every rebuild.
  bool _reportedFirstFrame = false;

  ActionMenuController _menuControllerFor(String albumKey) =>
      _menuControllers.putIfAbsent(albumKey, ActionMenuController.new);

  @override
  void initState() {
    super.initState();
    _back = ref.read(transientBackProvider);
    // Seeded synchronously from the notifier (which outlives this State
    // across tab switches), so the clear icon is right on the first frame.
    _filterController = TextEditingController(
      text: ref.read(albumsProvider.notifier).filter.text ?? '',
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

  void _clearSelection() => setState(() => _selection = _selection.cleared());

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

  void _handleTap(int index, AlbumSummary album) {
    final HardwareKeyboard keyboard = HardwareKeyboard.instance;
    if (!keyboard.isAltPressed && keyboard.isShiftPressed) {
      setState(() => _selection = _selection.rangeTo(index));
      return;
    }
    if (!keyboard.isAltPressed && keyboard.isControlPressed) {
      setState(() => _selection = _selection.toggled(index));
      return;
    }
    if (_selection.isNotEmpty && !keyboard.isAltPressed) {
      setState(() => _selection = _selection.toggled(index));
      return;
    }
    context.go(LibraryRoutes.album(album.key));
  }

  void _onQueryChanged() {
    setState(() => _selection = _selection.cleared());
  }

  /// Shift+Delete (§9.3): the album's remove-from-library confirmation; the
  /// grid reloads on the library generation bump (same flow as the detail header).
  Future<void> _removeFromLibrary(
    BuildContext context,
    AlbumSummary album,
  ) async {
    final AppLocalizations l10n = AppLocalizations.of(context);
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
    await ref.read(catalogueCommandsProvider).deleteAlbums(
      <({String name, String artist})>[
        (name: album.name, artist: album.artist),
      ],
    );
  }

  /// The Albums toolbar (also kept above the no-matches state, so typing
  /// never loses the filter field's focus).
  Widget _toolbarSection(AlbumsState state) => AlbumToolbarSection(
    state: state,
    filterController: _filterController,
    viewMode: _viewMode,
    onViewModeChanged: (LibraryViewMode mode) =>
        setState(() => _viewMode = mode),
    onQueryChanged: _onQueryChanged,
  );

  /// One album, as a grid card or a list row, with its calibre of callbacks.
  Widget _entry(
    BuildContext context,
    AlbumsState state,
    int index, {
    required AppLocalizations l10n,
    required CatalogueCommands commands,
    required bool compact,
    required bool isDesktop,
    double? coverDecodeExtent,
  }) {
    final AlbumSummary album = state.albums[index];
    final String cardSubtitle = album.year > 0
        ? l10n.albumCardSubtitle(album.artist, album.year)
        : album.artist;
    final String listSubtitle = <String>[
      album.artist,
      if (album.year > 0) '${album.year}',
      if (album.quality != null && album.quality!.isNotEmpty) album.quality!,
      l10n.albumTrackCount(album.trackCount),
    ].join(' \u00b7 ');
    final List<AlbumSummary> draggedAlbums =
        _selection.contains(index) && _selection.length > 1
        ? <AlbumSummary>[
            for (final int i in _selection.ordered)
              if (i >= 0 && i < state.albums.length) state.albums[i],
          ]
        : const <AlbumSummary>[];
    final List<String>? dragAlbumKeys = draggedAlbums.length > 1
        ? <String>[for (final AlbumSummary a in draggedAlbums) a.key]
        : null;
    final int? dragCount = draggedAlbums.length > 1
        ? draggedAlbums.fold<int>(
            0,
            (int sum, AlbumSummary a) => sum + a.trackCount,
          )
        : null;
    return CatalogueKeyShortcuts(
      // §9.3 keys the card/list row does not consume itself; the album scope
      // answers Ctrl+Enter / Shift+Enter and Shift+Delete asks to remove it.
      onOpen: () => context.go(LibraryRoutes.album(album.key)),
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
      onRemove: () => unawaited(_removeFromLibrary(context, album)),
      child: AlbumEntry(
        album: album,
        grid: _viewMode == LibraryViewMode.grid,
        cardSubtitle: cardSubtitle,
        listSubtitle: listSubtitle,
        durationLabel: formatDuration(album.durationS),
        coverDecodeExtent: coverDecodeExtent,
        compact: compact,
        isDesktop: isDesktop,
        selected: _selection.contains(index),
        selectionMode: _selection.isNotEmpty,
        dragAlbumKeys: dragAlbumKeys,
        dragCount: dragCount,
        onOpen: () => _handleTap(index, album),
        onPlay: () =>
            ref.read(libraryPlaybackProvider).playAlbum(album.key).ignore(),
        onToggleSelected: () =>
            setState(() => _selection = _selection.toggled(index)),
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
        artistKey: album.artistKey,
        menuController: _menuControllerFor(album.key),
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    _syncBackLayer();
    final AppLocalizations l10n = AppLocalizations.of(context);
    final CatalogueCommands commands = ref.read(catalogueCommandsProvider);
    final bool isDesktop = ref.watch(capabilitiesProvider).isDesktop;
    final bool compact = MediaQuery.sizeOf(context).width < 600;
    final AsyncValue<AlbumsState> albums = ref.watch(albumsProvider);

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
        final AlbumsState? state = albums.value;
        if (state != null) {
          setState(
            () => _selection = _selection.selectAll(state.albums.length),
          );
        }
      },
      onClear: _clearSelection,
      clearEnabled: () => _selection.isNotEmpty,
      child: albums.when(
        // I5: a generation bump keeps showing the loaded rows while page one reloads.
        skipLoadingOnReload: true,
        // UX_SPEC §8.1 S2: nothing while the first page arrives; no skeleton, no spinner.
        loading: () => const SizedBox.expand(),
        error: (Object error, StackTrace stack) => StateMessage(
          icon: AzuroseIcons.close,
          title: l10n.libraryLoadError,
          body: l10n.libraryLoadErrorBody,
          actionLabel: l10n.libraryRetry,
          onAction: () => ref.read(albumsProvider.notifier).refresh().ignore(),
          detail: formatBridgeError(
            error,
            libraryPath: libraryPathFor(ref.watch(bridgeInfoProvider)),
          ),
          copyDetailLabel: l10n.commonCopyDetails,
        ),
        data: (AlbumsState state) {
          if (state.albums.isEmpty) {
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
                      title: l10n.libraryNoAlbumsMatch,
                      actionLabel: l10n.libraryClearFilters,
                      onAction: () {
                        _filterController.clear();
                        _onQueryChanged();
                        ref
                            .read(albumsProvider.notifier)
                            .setQuery(filter: state.filter.cleared());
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
          // The album grid is the first useful frame; the perf harness times startup to it.
          if (!_reportedFirstFrame) {
            _reportedFirstFrame = true;
            WidgetsBinding.instance.addPostFrameCallback(
              (_) => markFirstUsefulFrame(),
            );
          }
          final bool selecting = _selection.ordered.any(
            (int i) => i < state.albums.length,
          );
          final Widget list = _viewMode == LibraryViewMode.grid
              ? LayoutBuilder(
                  builder: (BuildContext context, BoxConstraints constraints) {
                    final TextScaler scaler = MediaQuery.textScalerOf(context);
                    final AlbumGridMetrics metrics = AlbumGridMetrics.forWidth(
                      constraints.maxWidth,
                      textScale: scaler.scale(14) / 14,
                    );
                    return GridView.builder(
                      controller: _scrollController,
                      padding: metrics.gridPadding,
                      gridDelegate: SliverGridDelegateWithFixedCrossAxisCount(
                        crossAxisCount: metrics.columns,
                        mainAxisSpacing: metrics.spacing,
                        crossAxisSpacing: metrics.spacing,
                        mainAxisExtent: metrics.cardHeight,
                      ),
                      // Pre-decode covers ahead without over-caching on phones
                      // where DPR=3 tiles would otherwise hitch touch flings.
                      scrollCacheExtent: ScrollCacheExtent.pixels(
                        compact ? 256 : 640,
                      ),
                      itemCount: state.albums.length,
                      itemBuilder: (BuildContext context, int index) =>
                          RepaintBoundary(
                            child: _entry(
                              context,
                              state,
                              index,
                              l10n: l10n,
                              commands: commands,
                              compact: compact,
                              isDesktop: isDesktop,
                              coverDecodeExtent: metrics.cardWidth,
                            ),
                          ),
                    );
                  },
                )
              : ListView.builder(
                  controller: _scrollController,
                  padding: const EdgeInsets.only(bottom: 16),
                  scrollCacheExtent: ScrollCacheExtent.pixels(
                    compact ? 256 : 640,
                  ),
                  itemCount: state.albums.length,
                  itemBuilder: (BuildContext context, int index) =>
                      RepaintBoundary(
                        child: _entry(
                          context,
                          state,
                          index,
                          l10n: l10n,
                          commands: commands,
                          compact: compact,
                          isDesktop: isDesktop,
                        ),
                      ),
                );
          return Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: <Widget>[
              if (selecting)
                AlbumSelectionBarSection(
                  state: state,
                  selection: _selection,
                  onClear: _clearSelection,
                )
              else
                _toolbarSection(state),
              Expanded(
                child: NotificationListener<ScrollNotification>(
                  onNotification: (ScrollNotification notification) {
                    if (notification.metrics.extentAfter <
                        AlbumGridSection._loadMoreThreshold) {
                      ref.read(albumsProvider.notifier).loadMore().ignore();
                    }
                    return false;
                  },
                  // §9.3: a 2D grid moves focus in two dimensions. The reading-order
                  // policy is the MaterialApp default; stating it here keeps the grid's
                  // diagonal/arrow traversal stable if the app policy ever changes.
                  child: FocusTraversalGroup(
                    policy: ReadingOrderTraversalPolicy(),
                    child: list,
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
