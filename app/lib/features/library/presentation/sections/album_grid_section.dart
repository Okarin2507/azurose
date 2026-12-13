/// The album grid: the P4 piece of Library → Albums (UX_SPEC §4.2 S2a).
///
/// It appends pages as the grid scrolls, shows the spec's empty and error states, and leaves the
/// Artists and Tracks tabs to P5. A library generation bump reloads the pages in place: the grid
/// keeps the previous rows (and its scroll offset) while the first page is in flight, so a rescan
/// never blanks the screen or throws the user back to the top (I5). The first full grid also
/// writes the `AZUROSE_PERF_LOG` cold-start line, when the perf harness asked for it.
library;

import 'dart:async';

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:azurose/core/util/perf_log.dart';
import 'package:azurose/core/util/state_message.dart';
import 'package:azurose/features/library/application/albums_controller.dart';
import 'package:azurose/features/library/application/library_playback_controller.dart';
import 'package:azurose/features/library/library.dart';
import 'package:azurose/features/library/presentation/widgets/album_card.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';

/// The paged album grid.
class AlbumGridSection extends ConsumerStatefulWidget {
  const AlbumGridSection({super.key});

  /// The card's minimum width; the grid derives its column count from it.
  static const double _minCardWidth = 160;

  /// Prefetch the next page when this many pixels of grid remain below the viewport.
  static const double _loadMoreThreshold = 600;

  @override
  ConsumerState<AlbumGridSection> createState() => _AlbumGridSectionState();
}

class _AlbumGridSectionState extends ConsumerState<AlbumGridSection> {
  /// Owns the grid's scroll position for the life of the page, across a reload and a resize.
  final ScrollController _scrollController = ScrollController();

  @override
  void dispose() {
    _scrollController.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final AsyncValue<AlbumsState> albums = ref.watch(albumsProvider);

    return albums.when(
      // I5: a generation bump keeps showing the loaded rows while page one reloads; without this
      // every rescan flashed the empty `loading` branch and reset the scroll position.
      skipLoadingOnReload: true,
      // UX_SPEC §8.1 S2: nothing while the first page arrives; no skeleton, no spinner.
      loading: () => const SizedBox.expand(),
      error: (Object error, StackTrace stack) => StateMessage(
        icon: AzuroseIcons.close,
        title: l10n.libraryLoadError,
        secondaryLabel: l10n.libraryRetry,
        onSecondary: () => ref.read(albumsProvider.notifier).refresh().ignore(),
      ),
      data: (AlbumsState state) {
        if (state.albums.isEmpty) {
          final int generation = ref.watch(libraryGenerationProvider);
          // Show "Library is empty" only for data computed from the current generation. Generation
          // 0 is the attach snapshot before the engine finished reading `library.json`; a stale
          // page (the empty pre-load page kept by `skipLoadingOnReload` while the first real page
          // is in flight) is still "not loaded yet" (I10).
          if (generation == 0 || state.generation != generation) {
            return const SizedBox.expand();
          }
          return StateMessage(
            icon: AzuroseIcons.folderOpen,
            title: l10n.libraryEmpty,
            actionLabel: l10n.libraryAddMusic,
            // P5 replaces this with the folder picker; Settings → Library owns folders today.
            onAction: () => context.go('/settings'),
          );
        }
        // The album grid is the first useful frame; the perf harness times startup to it.
        WidgetsBinding.instance.addPostFrameCallback(
          (_) => markFirstUsefulFrame(),
        );
        return NotificationListener<ScrollNotification>(
          onNotification: (ScrollNotification notification) {
            if (notification.metrics.extentAfter <
                AlbumGridSection._loadMoreThreshold) {
              ref.read(albumsProvider.notifier).loadMore().ignore();
            }
            return false;
          },
          child: GridView.builder(
            controller: _scrollController,
            padding: const EdgeInsets.all(16),
            gridDelegate: const SliverGridDelegateWithMaxCrossAxisExtent(
              maxCrossAxisExtent: AlbumGridSection._minCardWidth * 1.5,
              mainAxisSpacing: 16,
              crossAxisSpacing: 16,
              childAspectRatio: 0.72,
            ),
            itemCount: state.albums.length,
            itemBuilder: (BuildContext context, int index) {
              final AlbumSummary album = state.albums[index];
              void open() => context.go(LibraryRoutes.album(album.key));
              void play() => ref
                  .read(libraryPlaybackProvider)
                  .playAlbum(album.key)
                  .ignore();
              return _AlbumCardKeys(
                onOpen: open,
                onPlay: play,
                child: AlbumCard(album: album, onOpen: open, onPlay: play),
              );
            },
          ),
        );
      },
    );
  }
}

/// The per-card keyboard map from UX_SPEC §7.1 and §9.3: `Enter` plays the album, `Alt+Enter`
/// opens its page (I11). `Space` stays with the card's `InkWell` until P5 adds selection
/// (`UX_SPEC §9.3`: Space toggles selection of the focused item), which needs grid traversal.
class _AlbumCardKeys extends StatelessWidget {
  const _AlbumCardKeys({
    required this.child,
    required this.onPlay,
    required this.onOpen,
  });

  final Widget child;
  final VoidCallback onPlay;
  final VoidCallback onOpen;

  @override
  Widget build(BuildContext context) {
    return Actions(
      actions: <Type, Action<Intent>>{
        _PlayAlbumIntent: CallbackAction<_PlayAlbumIntent>(
          onInvoke: (_) {
            onPlay();
            return null;
          },
        ),
        _OpenAlbumIntent: CallbackAction<_OpenAlbumIntent>(
          onInvoke: (_) {
            onOpen();
            return null;
          },
        ),
      },
      child: Shortcuts(
        shortcuts: const <ShortcutActivator, Intent>{
          SingleActivator(LogicalKeyboardKey.enter): _PlayAlbumIntent(),
          SingleActivator(LogicalKeyboardKey.numpadEnter): _PlayAlbumIntent(),
          SingleActivator(LogicalKeyboardKey.enter, alt: true):
              _OpenAlbumIntent(),
          SingleActivator(LogicalKeyboardKey.numpadEnter, alt: true):
              _OpenAlbumIntent(),
        },
        child: child,
      ),
    );
  }
}

/// `Enter` on a focused album card: play the album from its first track.
class _PlayAlbumIntent extends Intent {
  const _PlayAlbumIntent();
}

/// `Alt+Enter` on a focused album card: open its detail page.
class _OpenAlbumIntent extends Intent {
  const _OpenAlbumIntent();
}
