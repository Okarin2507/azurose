/// The Artists tab (UX_SPEC §4.2 S2b): filter and sort over the artist
/// master list, with the selected artist's detail beside it on wide
/// windows (list-detail at 720 dp and up) and a pushed page below that.
///
/// Selecting a row only changes which artist the pane shows; playback and
/// pictures come from the detail section's key-based scope.
library;

import 'dart:async';

import 'package:azurose/core/actions/action_targets.dart';
import 'package:azurose/core/actions/artist_actions.dart';
import 'package:azurose/core/actions/catalogue_commands.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/bridge/bridge_provider.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:azurose/core/util/state_message.dart';
import 'package:azurose/features/library/application/artists_controller.dart';
import 'package:azurose/features/library/application/library_playback_controller.dart';
import 'package:azurose/features/library/library.dart';
import 'package:azurose/features/library/presentation/sections/artist_detail_section.dart';
import 'package:azurose/features/library/presentation/widgets/desktop_library_header.dart';
import 'package:azurose/features/library/presentation/widgets/library_empty_state.dart';
import 'package:azurose/features/library/presentation/widgets/library_toolbar.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:azurose_ui/widgets/action_menu.dart';
import 'package:azurose_ui/widgets/cover_image.dart';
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

  /// Whether the wide list-detail layout is showing (set by the
  /// LayoutBuilder below before the rows build).
  bool _isListDetail = false;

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
    final FocusNode node = _focusNodes.putIfAbsent(
      artist.key,
      () => FocusNode(debugLabel: 'artist:${artist.key}'),
    );
    node.onKeyEvent = (FocusNode node, KeyEvent event) {
      if (event is! KeyDownEvent || !node.hasPrimaryFocus || !mounted) {
        return KeyEventResult.ignored;
      }
      final HardwareKeyboard keyboard = HardwareKeyboard.instance;
      final LogicalKeyboardKey key = event.logicalKey;
      final AppLocalizations l10n = AppLocalizations.of(this.context);
      final CatalogueCommands commands = ref.read(catalogueCommandsProvider);
      final TrackScope scope = TrackScope.artist(artist.key);
      if (key == LogicalKeyboardKey.contextMenu ||
          (key == LogicalKeyboardKey.f10 && keyboard.isShiftPressed)) {
        _menuControllerFor(artist.key).open();
        return KeyEventResult.handled;
      }
      if (key == LogicalKeyboardKey.space) {
        _openArtist(this.context, artist);
        return KeyEventResult.handled;
      }
      if (key == LogicalKeyboardKey.enter ||
          key == LogicalKeyboardKey.numpadEnter) {
        if (keyboard.isAltPressed) {
          _openArtist(this.context, artist);
        } else if (keyboard.isControlPressed) {
          unawaited(
            commands.playNextScope(
              scope,
              confirmation: l10n.snackPlaysNext(artist.trackCount),
            ),
          );
        } else if (keyboard.isShiftPressed) {
          unawaited(
            commands.addScopeToQueue(
              scope,
              confirmation: l10n.snackAddedToQueue(artist.trackCount),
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

    return LayoutBuilder(
      builder: (BuildContext context, BoxConstraints constraints) {
        if (constraints.maxWidth >= 600) {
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
      },
    );
  }

  Widget _masterList(
    BuildContext context,
    ArtistsState state,
    bool listDetail,
    AppLocalizations l10n, {
    String? selectedKey,
  }) {
    final CatalogueCommands commands = ref.read(catalogueCommandsProvider);
    return ListView.builder(
      controller: _scrollController,
      scrollCacheExtent: const ScrollCacheExtent.pixels(640),
      itemCount: state.artists.length,
      itemBuilder: (BuildContext context, int index) {
        final ArtistSummary artist = state.artists[index];
        final ActionMenuController menuController = _menuControllerFor(
          artist.key,
        );
        return GestureDetector(
          onSecondaryTapDown: (TapDownDetails details) =>
              menuController.open(position: details.globalPosition),
          child: ListTile(
            focusNode: _focusNodeFor(context, artist),
            leading: ClipOval(
              child: SizedBox(
                width: 40,
                height: 40,
                child: CoverImage(
                  letter: artist.name,
                  semanticLabel: artist.name,
                  placeholderIcon: AzuroseIcons.person,
                  decodeExtent: 40,
                ),
              ),
            ),
            title: Text(
              artist.name,
              maxLines: 1,
              overflow: TextOverflow.ellipsis,
            ),
            subtitle: Text(l10n.artistAlbumCount(artist.albumCount)),
            selected: listDetail && artist.key == selectedKey,
            trailing: ActionMenuButton(
              controller: menuController,
              tooltip: l10n.actionMoreOptions,
              sectionsBuilder: () => ArtistActions.menu(
                commands,
                l10n,
                ArtistTarget(
                  name: artist.name,
                  artistKey: artist.key,
                  trackCount: artist.trackCount,
                  onOpen: () => _openArtist(context, artist),
                ),
              ),
            ),
            onTap: () => _openArtist(context, artist),
          ),
        );
      },
    );
  }

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final AsyncValue<ArtistsState> artists = ref.watch(artistsProvider);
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
            onAddMusic: () => ref
                .read(libraryPlaybackProvider)
                .pickAndScanMusicFolders(
                  failureText: l10n.libraryAddMusicFailed,
                  unavailableText: l10n.libraryAddMusicUnavailable,
                )
                .ignore(),
            onRescan: () =>
                ref.read(libraryPlaybackProvider).rescanLibrary().ignore(),
          );
        }
        final ArtistSummary? selectedSummary = _selectedSummary(state);
        return Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: <Widget>[
            _toolbar(state, l10n),
            Expanded(
              child: LayoutBuilder(
                builder: (BuildContext context, BoxConstraints constraints) {
                  final bool listDetail = constraints.maxWidth >= 720;
                  _isListDetail = listDetail;
                  final String effectiveKey =
                      selectedSummary?.key ?? state.artists.first.key;
                  final Widget master =
                      NotificationListener<ScrollNotification>(
                        onNotification: (ScrollNotification notification) {
                          if (notification.metrics.extentAfter < 600) {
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
                        child: ArtistDetailSection(
                          key: ValueKey<String>(detailArtist.key),
                          artistKey: detailArtist.key,
                          summary: detailArtist,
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
    if (key == null) {
      return null;
    }
    for (final ArtistSummary artist in state.artists) {
      if (artist.key == key) {
        return artist;
      }
    }
    return null;
  }
}
