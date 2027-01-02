/// The Artists tab (UX_SPEC §4.2 S2b): filter and sort over the artist
/// master list, with the selected artist's detail beside it on wide
/// windows (list-detail at 720 dp and up) and a pushed page below that.
///
/// Selecting a row only changes which artist the pane shows; playback and
/// pictures come from the detail section's key-based scope.
library;

import 'dart:async';

import 'package:azurose/core/actions/catalogue_commands.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/bridge/api/bridge_provider.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/platform/capabilities.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:azurose_ui/widgets/state_message.dart';
import 'package:azurose/features/library/application/artists_controller.dart';
import 'package:azurose/features/library/application/library_playback_controller.dart';
import 'package:azurose/features/library/library.dart';
import 'package:azurose/features/library/presentation/sections/artist_detail_section.dart';
import 'package:azurose/features/library/presentation/widgets/add_music.dart';
import 'package:azurose/features/library/presentation/widgets/album_grid_metrics.dart';
import 'package:azurose/features/library/presentation/widgets/artist_grid_card.dart';
import 'package:azurose/features/library/presentation/widgets/artist_list_tile.dart';
import 'package:azurose/features/library/presentation/widgets/desktop_library_header.dart';
import 'package:azurose/features/library/presentation/widgets/library_empty_state.dart';
import 'package:azurose/features/library/presentation/widgets/library_toolbar.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:azurose_ui/widgets/action_menu.dart';
import 'package:azurose_ui/widgets/pane_switcher.dart';
import 'package:flutter/services.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';

/// The artist master list, plus its detail pane on wide windows.
class ArtistListSection extends ConsumerStatefulWidget {
  const ArtistListSection({super.key});

  @override
  ConsumerState<ArtistListSection> createState() => _ArtistListSectionState();
}

class _ArtistListSectionState extends ConsumerState<ArtistListSection> {
  final ScrollController _scrollController = ScrollController();
  late final TextEditingController _filterController;

  /// The selected artist key for the detail pane; null follows the first row.
  String? _selectedKey;

  final Map<String, ActionMenuController> _menuControllers =
      <String, ActionMenuController>{};
  final Map<String, FocusNode> _focusNodes = <String, FocusNode>{};
  final Map<String, ArtistSummary> _artistsByKey = <String, ArtistSummary>{};

  /// Whether the wide list-detail layout is showing (set by the
  /// LayoutBuilder below before the rows build).
  bool _isListDetail = false;

  /// Whether the desktop artist grid is showing and how many columns it has.
  bool _isGrid = false;
  int _gridColumns = 1;

  /// The loaded artist order so arrow traversal moves predictably across rows.
  List<String> _orderedKeys = const <String>[];

  @override
  void initState() {
    super.initState();
    // Seeded synchronously from the notifier (which outlives this State
    // across tab switches), so the clear icon is right on the first frame.
    _filterController = TextEditingController(
      text: ref.read(artistsProvider.notifier).filter.text ?? '',
    );
  }

  ActionMenuController _menuControllerFor(String key) =>
      _menuControllers.putIfAbsent(key, ActionMenuController.new);

  /// Moves focus vertically through the artist list, or in 2D on the grid.
  bool _moveArtistFocus(ArtistSummary artist, LogicalKeyboardKey key) {
    final int index = _orderedKeys.indexOf(artist.key);
    if (index < 0) return false;
    final int step = _isGrid ? _gridColumns : 1;
    final int next = switch (key) {
      LogicalKeyboardKey.arrowLeft when _isGrid => index - 1,
      LogicalKeyboardKey.arrowRight when _isGrid => index + 1,
      LogicalKeyboardKey.arrowUp => index - step,
      LogicalKeyboardKey.arrowDown => index + step,
      _ => -1,
    };
    if (next < 0 || next >= _orderedKeys.length) {
      return false;
    }
    final FocusNode? target = _focusNodes[_orderedKeys[next]];
    target?.requestFocus();
    return target != null;
  }

  /// Opens/selects [artist]: the pane selection on wide windows, else the
  /// pushed route (the same target Alt+Enter and the menu's Open use).
  void _openArtist(BuildContext context, ArtistSummary artist) {
    if (_isListDetail) {
      setState(() => _selectedKey = artist.key);
    } else {
      context.go(LibraryRoutes.artist(artist.key));
    }
  }

  /// The row's focus node with the §9.3 keys: Enter plays the artist scope,
  /// Alt+Enter opens, Ctrl+Enter play-next, Shift+Enter add-to-queue, Space
  /// activates, Menu/Shift+F10 opens the catalogue menu.
  FocusNode _focusNodeFor(BuildContext context, ArtistSummary artist) {
    _artistsByKey[artist.key] = artist;
    final FocusNode? existing = _focusNodes[artist.key];
    if (existing != null) {
      return existing;
    }
    final String artistKey = artist.key;
    final FocusNode node = FocusNode(debugLabel: 'artist:$artistKey');
    _focusNodes[artistKey] = node;
    node.onKeyEvent = (FocusNode node, KeyEvent event) {
      final ArtistSummary? current = _artistsByKey[artistKey];
      if (current == null ||
          event is! KeyDownEvent ||
          !node.hasPrimaryFocus ||
          !mounted) {
        return KeyEventResult.ignored;
      }
      final HardwareKeyboard keyboard = HardwareKeyboard.instance;
      final LogicalKeyboardKey key = event.logicalKey;
      final AppLocalizations l10n = AppLocalizations.of(this.context);
      final CatalogueCommands commands = ref.read(catalogueCommandsProvider);
      final TrackScope scope = TrackScope.artist(current.key);
      if ((key == LogicalKeyboardKey.arrowDown ||
              key == LogicalKeyboardKey.arrowUp ||
              key == LogicalKeyboardKey.arrowLeft ||
              key == LogicalKeyboardKey.arrowRight) &&
          !keyboard.isControlPressed &&
          !keyboard.isShiftPressed &&
          !keyboard.isAltPressed &&
          _moveArtistFocus(current, key)) {
        return KeyEventResult.handled;
      }
      if (key == LogicalKeyboardKey.contextMenu ||
          (key == LogicalKeyboardKey.f10 && keyboard.isShiftPressed)) {
        _menuControllerFor(current.key).open();
        return KeyEventResult.handled;
      }
      if (key == LogicalKeyboardKey.space) {
        _openArtist(this.context, current);
        return KeyEventResult.handled;
      }
      if (key == LogicalKeyboardKey.enter ||
          key == LogicalKeyboardKey.numpadEnter) {
        if (keyboard.isAltPressed) {
          _openArtist(this.context, current);
        } else if (keyboard.isControlPressed) {
          unawaited(
            commands.playNextScope(
              scope,
              confirmation: l10n.snackPlaysNext(current.trackCount),
            ),
          );
        } else if (keyboard.isShiftPressed) {
          unawaited(
            commands.addScopeToQueue(
              scope,
              confirmation: l10n.snackAddedToQueue(current.trackCount),
            ),
          );
        } else {
          ref.read(libraryPlaybackProvider).playScope(scope).ignore();
        }
        return KeyEventResult.handled;
      }
      return KeyEventResult.ignored;
    };
    return node;
  }

  @override
  void dispose() {
    _scrollController.dispose();
    _filterController.dispose();
    _menuControllers.clear();
    _artistsByKey.clear();
    for (final FocusNode node in _focusNodes.values) {
      node.dispose();
    }
    _focusNodes.clear();
    super.dispose();
  }

  /// The Artists toolbar (also kept above the no-matches state, so typing
  /// never loses the filter field's focus).
  Widget _toolbar(ArtistsState state, AppLocalizations l10n) {
    void onFilterChanged(String text) => ref
        .read(artistsProvider.notifier)
        .setQuery(
          filter: ArtistFilter(text: text.trim().isEmpty ? null : text),
        );
    void onClearFilter() {
      _filterController.clear();
      ref.read(artistsProvider.notifier).setQuery(filter: const ArtistFilter());
    }

    void onSortChanged(LibrarySort sort) =>
        ref.read(artistsProvider.notifier).setQuery(sort: sort);

    final bool desktop =
        ref.watch(capabilitiesProvider).isDesktop &&
        MediaQuery.sizeOf(context).width >= 600;
    if (desktop) {
      return DesktopLibraryHeader(
        filterController: _filterController,
        filterHint: l10n.libraryFilterArtistsHint,
        onFilterChanged: onFilterChanged,
        onClearFilter: onClearFilter,
        sort: state.sort,
        onSortChanged: onSortChanged,
      );
    }
    return LibraryToolbar(
      filterController: _filterController,
      filterHint: l10n.libraryFilterArtistsHint,
      onFilterChanged: onFilterChanged,
      onClearFilter: onClearFilter,
      sort: state.sort,
      onSortChanged: onSortChanged,
    );
  }

  Widget _artistGrid(
    BuildContext context,
    ArtistsState state,
    CatalogueCommands commands,
  ) {
    _orderedKeys = <String>[
      for (final ArtistSummary artist in state.artists) artist.key,
    ];
    return LayoutBuilder(
      builder: (BuildContext context, BoxConstraints constraints) {
        final TextScaler scaler = MediaQuery.textScalerOf(context);
        final AlbumGridMetrics metrics = AlbumGridMetrics.forWidth(
          constraints.maxWidth,
          textScale: scaler.scale(14) / 14,
        );
        _gridColumns = metrics.columns;
        return GridView.builder(
          controller: _scrollController,
          padding: metrics.gridPadding,
          scrollCacheExtent: const ScrollCacheExtent.pixels(640),
          gridDelegate: SliverGridDelegateWithFixedCrossAxisCount(
            crossAxisCount: metrics.columns,
            mainAxisSpacing: metrics.spacing,
            crossAxisSpacing: metrics.spacing,
            mainAxisExtent: metrics.cardHeight,
          ),
          addAutomaticKeepAlives: false,
          itemCount: state.artists.length,
          // GridView.builder adds a RepaintBoundary per tile automatically.
          itemBuilder: (BuildContext context, int index) {
            final ArtistSummary artist = state.artists[index];
            return ArtistGridCard(
              artist: artist,
              focusNode: _focusNodeFor(context, artist),
              menuController: _menuControllerFor(artist.key),
              commands: commands,
              coverDecodeExtent: metrics.cardWidth,
              onOpen: () => context.go(LibraryRoutes.artist(artist.key)),
            );
          },
        );
      },
    );
  }

  Widget _masterList(
    BuildContext context,
    ArtistsState state,
    bool listDetail,
    bool wideDesktop,
    AppLocalizations l10n, {
    String? selectedKey,
  }) {
    final CatalogueCommands commands = ref.read(catalogueCommandsProvider);
    _orderedKeys = <String>[
      for (final ArtistSummary artist in state.artists) artist.key,
    ];
    return ListView.separated(
      controller: _scrollController,
      addAutomaticKeepAlives: false,
      scrollCacheExtent: ScrollCacheExtent.pixels(wideDesktop ? 640 : 256),
      padding: wideDesktop
          ? EdgeInsets.fromLTRB(
              listDetail ? 12 : 24,
              12,
              listDetail ? 12 : 24,
              24,
            )
          : EdgeInsets.zero,
      itemCount: state.artists.length,
      separatorBuilder: (BuildContext context, int _) =>
          SizedBox(height: wideDesktop ? 8 : 0),
      // ListView.separated adds a RepaintBoundary per row automatically.
      itemBuilder: (BuildContext context, int index) => _artistTile(
        context,
        state.artists[index],
        listDetail,
        l10n,
        commands,
        card: wideDesktop,
        selectedKey: selectedKey,
      ),
    );
  }

  Widget _artistTile(
    BuildContext context,
    ArtistSummary artist,
    bool listDetail,
    AppLocalizations l10n,
    CatalogueCommands commands, {
    bool card = false,
    String? selectedKey,
  }) => ArtistListTile(
    artist: artist,
    focusNode: _focusNodeFor(context, artist),
    menuController: _menuControllerFor(artist.key),
    commands: commands,
    selected: listDetail && artist.key == selectedKey,
    card: card,
    onOpen: () => _openArtist(context, artist),
  );
  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final AsyncValue<ArtistsState> artists = ref.watch(artistsProvider);
    final bool wideDesktop =
        ref.watch(capabilitiesProvider).isDesktop &&
        MediaQuery.sizeOf(context).width >= 600;
    _isGrid = wideDesktop;
    return artists.when(
      skipLoadingOnReload: true,
      loading: () => const SizedBox.expand(),
      error: (Object error, StackTrace stack) => StateMessage(
        icon: AzuroseIcons.close,
        title: l10n.libraryLoadError,
        body: l10n.libraryLoadErrorBody,
        actionLabel: l10n.libraryRetry,
        onAction: () => ref.read(artistsProvider.notifier).refresh().ignore(),
        detail: formatBridgeError(
          error,
          libraryPath: libraryPathFor(ref.watch(bridgeInfoProvider)),
        ),
        copyDetailLabel: l10n.commonCopyDetails,
      ),
      data: (ArtistsState state) {
        if (state.artists.isEmpty) {
          final int generation = ref.watch(libraryGenerationProvider);
          if (generation == 0 || state.generation != generation) {
            return const SizedBox.expand();
          }
          if (state.hasActiveQuery) {
            return Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: <Widget>[
                _toolbar(state, l10n),
                Expanded(
                  child: StateMessage(
                    icon: AzuroseIcons.search,
                    title: l10n.libraryNoArtistsMatch,
                    actionLabel: l10n.libraryClearFilters,
                    onAction: () {
                      _filterController.clear();
                      ref
                          .read(artistsProvider.notifier)
                          .setQuery(filter: const ArtistFilter());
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
        final ArtistSummary? selectedSummary = _selectedSummary(state);
        final CatalogueCommands commands = ref.read(catalogueCommandsProvider);
        return Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: <Widget>[
            _toolbar(state, l10n),
            Expanded(
              child: wideDesktop
                  ? NotificationListener<ScrollNotification>(
                      onNotification: (ScrollNotification notification) {
                        if (notification.metrics.extentAfter < 600) {
                          ref
                              .read(artistsProvider.notifier)
                              .loadMore()
                              .ignore();
                        }
                        return false;
                      },
                      child: _artistGrid(context, state, commands),
                    )
                  : LayoutBuilder(
                      builder:
                          (BuildContext context, BoxConstraints constraints) {
                            final bool listDetail = constraints.maxWidth >= 720;
                            _isListDetail = listDetail;
                            final String effectiveKey =
                                selectedSummary?.key ?? state.artists.first.key;
                            final Widget master =
                                NotificationListener<ScrollNotification>(
                                  onNotification:
                                      (ScrollNotification notification) {
                                        if (notification.metrics.extentAfter <
                                            600) {
                                          ref
                                              .read(artistsProvider.notifier)
                                              .loadMore()
                                              .ignore();
                                        }
                                        return false;
                                      },
                                  child: _masterList(
                                    context,
                                    state,
                                    listDetail,
                                    false,
                                    l10n,
                                    selectedKey: effectiveKey,
                                  ),
                                );
                            if (!listDetail) {
                              return master;
                            }
                            final ArtistSummary detailArtist =
                                selectedSummary ?? state.artists.first;
                            return Row(
                              crossAxisAlignment: CrossAxisAlignment.stretch,
                              children: <Widget>[
                                SizedBox(width: 320, child: master),
                                const VerticalDivider(width: 1),
                                Expanded(
                                  child: PaneSwitcher(
                                    child: ArtistDetailSection(
                                      key: ValueKey<String>(detailArtist.key),
                                      artistKey: detailArtist.key,
                                      summary: detailArtist,
                                    ),
                                  ),
                                ),
                              ],
                            );
                          },
                    ),
            ),
          ],
        );
      },
    );
  }

  ArtistSummary? _selectedSummary(ArtistsState state) {
    final String? key = _selectedKey;
    for (final ArtistSummary artist in state.artists) {
      if (artist.key == key) return artist;
    }
    return null;
  }
}
