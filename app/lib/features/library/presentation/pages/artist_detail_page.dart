/// Artist detail (S4, UX_SPEC §4.3): the pushed-page form of the shared
/// artist detail section (the Artists tab shows the same blocks in its
/// list-detail pane).
library;

import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/features/library/application/artist_detail_controller.dart';
import 'package:azurose/features/library/application/albums_controller.dart';
import 'package:azurose/features/library/presentation/sections/artist_detail_section.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';

/// One artist's page, keyed by the opaque, percent-encoded artist key.
class ArtistDetailPage extends ConsumerWidget {
  const ArtistDetailPage({required this.artistKey, super.key});

  /// The opaque `ArtistSummary.key`, decoded by the router.
  final String artistKey;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    // The app bar names the artist once its albums arrive; until then the
    // tab's name is the honest fallback (the album page does the same).
    final AsyncValue<AlbumsState> albums = ref.watch(
      artistAlbumsProvider(artistKey),
    );
    final albumRows = albums.value?.albums;
    final String name = albumRows == null || albumRows.isEmpty
        ? l10n.libraryArtistsTab
        : albumRows.first.artist;
    return Scaffold(
      appBar: AppBar(
        leading: IconButton(
          icon: const Icon(AzuroseIcons.arrowBack),
          tooltip: l10n.backTo(l10n.navLibrary),
          onPressed: () =>
              context.canPop() ? context.pop() : context.go('/library'),
        ),
        title: Text(name, maxLines: 1, overflow: TextOverflow.ellipsis),
      ),
      body: ArtistDetailSection(
        key: ValueKey<String>(artistKey),
        artistKey: artistKey,
      ),
    );
  }
}
