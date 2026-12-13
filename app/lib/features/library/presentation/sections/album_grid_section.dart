/// The album grid: the P4 piece of Library → Albums (UX_SPEC §4.2 S2a).
///
/// It appends pages as the grid scrolls, shows the spec's empty and error states, and leaves the
/// Artists and Tracks tabs to P5.
library;

import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/util/state_message.dart';
import 'package:azurose/features/library/application/albums_controller.dart';
import 'package:azurose/features/library/presentation/widgets/album_card.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';

/// The paged album grid.
class AlbumGridSection extends ConsumerWidget {
  const AlbumGridSection({super.key});

  /// The card's minimum width; the grid derives its column count from it.
  static const double _minCardWidth = 160;

  /// Prefetch the next page when this many pixels of grid remain below the viewport.
  static const double _loadMoreThreshold = 600;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final AsyncValue<AlbumsState> albums = ref.watch(albumsProvider);

    return albums.when(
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
          return StateMessage(
            icon: AzuroseIcons.folderOpen,
            title: l10n.libraryEmpty,
            actionLabel: l10n.libraryAddMusic,
            // P5 replaces this with the folder picker; Settings → Library owns folders today.
            onAction: () => context.go('/settings'),
          );
        }
        return NotificationListener<ScrollNotification>(
          onNotification: (ScrollNotification notification) {
            if (notification.metrics.extentAfter < _loadMoreThreshold) {
              ref.read(albumsProvider.notifier).loadMore().ignore();
            }
            return false;
          },
          child: GridView.builder(
            padding: const EdgeInsets.all(16),
            gridDelegate: const SliverGridDelegateWithMaxCrossAxisExtent(
              maxCrossAxisExtent: _minCardWidth * 1.5,
              mainAxisSpacing: 16,
              crossAxisSpacing: 16,
              childAspectRatio: 0.72,
            ),
            itemCount: state.albums.length,
            itemBuilder: (BuildContext context, int index) =>
                AlbumCard(album: state.albums[index]),
          ),
        );
      },
    );
  }
}
