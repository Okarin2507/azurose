/// The Artists tab (UX_SPEC §4.2 S2b): filter and sort over the artist
/// master list, with the selected artist's detail beside it on wide
/// windows (list-detail at 720 dp and up) and a pushed page below that.
///
/// Selecting a row only changes which artist the pane shows; playback and
/// pictures come from the detail section's key-based scope.
library;

import 'dart:async';

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:azurose/core/util/state_message.dart';
import 'package:azurose/features/library/application/artists_controller.dart';
import 'package:azurose/features/library/library.dart';
import 'package:azurose/features/library/presentation/sections/artist_detail_section.dart';
import 'package:azurose/features/library/presentation/widgets/library_toolbar.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:azurose_ui/widgets/cover_image.dart';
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
  final TextEditingController _filterController = TextEditingController();

  /// The selected artist key for the detail pane; null follows the first row.
  String? _selectedKey;

  @override
  void initState() {
    super.initState();
    _focusFilterFromNotifier();
  }

  void _focusFilterFromNotifier() {
    // The notifier outlives this State (a tab switch recreates the widget):
    // restore its text so the field and the query stay in step.
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (!mounted) {
        return;
      }
      _filterController.text =
          ref.read(artistsProvider.notifier).filter.text ?? '';
    });
  }

  @override
  void dispose() {
    _scrollController.dispose();
    _filterController.dispose();
    super.dispose();
  }

  Widget _masterList(
    BuildContext context,
    ArtistsState state,
    bool listDetail,
    AppLocalizations l10n, {
    String? selectedKey,
  }) {
    return ListView.builder(
      controller: _scrollController,
      itemCount: state.artists.length,
      itemBuilder: (BuildContext context, int index) {
        final ArtistSummary artist = state.artists[index];
        return ListTile(
          leading: ClipOval(
            child: SizedBox(
              width: 40,
              height: 40,
              child: CoverImage(
                letter: artist.name,
                semanticLabel: artist.name,
                placeholderIcon: AzuroseIcons.person,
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
          onTap: () {
            if (listDetail) {
              setState(() => _selectedKey = artist.key);
            } else {
              context.go(LibraryRoutes.artist(artist.key));
            }
          },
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
        secondaryLabel: l10n.libraryRetry,
        onSecondary: () =>
            ref.read(artistsProvider.notifier).refresh().ignore(),
      ),
      data: (ArtistsState state) {
        if (state.artists.isEmpty) {
          final int generation = ref.watch(libraryGenerationProvider);
          if (generation == 0 || state.generation != generation) {
            return const SizedBox.expand();
          }
          if (state.hasActiveQuery) {
            return StateMessage(
              icon: AzuroseIcons.search,
              title: l10n.libraryNoArtistsMatch,
              actionLabel: l10n.libraryClearFilters,
              onAction: () {
                _filterController.clear();
                ref
                    .read(artistsProvider.notifier)
                    .setQuery(filter: const ArtistFilter());
              },
            );
          }
          return StateMessage(
            icon: AzuroseIcons.folderOpen,
            title: l10n.libraryEmpty,
            actionLabel: l10n.libraryAddMusic,
            onAction: () => context.go('/settings'),
          );
        }
        final ArtistSummary? selectedSummary = _selectedSummary(state);
        return Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: <Widget>[
            LibraryToolbar(
              filterController: _filterController,
              filterHint: l10n.libraryFilterArtistsHint,
              onFilterChanged: (String text) => ref
                  .read(artistsProvider.notifier)
                  .setQuery(
                    filter: ArtistFilter(
                      text: text.trim().isEmpty ? null : text,
                    ),
                  ),
              onClearFilter: () {
                _filterController.clear();
                ref
                    .read(artistsProvider.notifier)
                    .setQuery(filter: const ArtistFilter());
              },
              sort: state.sort,
              onSortChanged: (LibrarySort sort) =>
                  ref.read(artistsProvider.notifier).setQuery(sort: sort),
            ),
            Expanded(
              child: LayoutBuilder(
                builder: (BuildContext context, BoxConstraints constraints) {
                  final bool listDetail = constraints.maxWidth >= 720;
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
