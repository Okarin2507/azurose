/// Desktop drop handling for the S5 master list (WP5.14, UX_SPEC §5.4).
///
/// The page only maps a row to one of these functions; the engine commands
/// and the confirmation live in `core/actions/drag_drop_actions.dart`, and the
/// refreshed counts come from the collections notifier. The notifier is
/// captured before the await and the refresh is skipped once the page is gone.
library;

import 'package:azurose/core/actions/drag_drop_actions.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/actions/catalogue_drag.dart';
import 'package:azurose/features/playlists/application/collections_controller.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

/// Adds a dropped track, selection or album to one custom playlist.
Future<void> dropOnPlaylist({
  required WidgetRef ref,
  required BuildContext context,
  required AppLocalizations l10n,
  required PlaylistData playlist,
  required CatalogueDrag drag,
}) async {
  final CollectionsController controller = ref.read(
    collectionsProvider.notifier,
  );
  final bool added = await ref
      .read(dragDropActionsProvider)
      .addToPlaylist(
        playlist.id,
        drag,
        confirmation: l10n.snackAddedToPlaylist(playlist.name),
      );
  if (added && context.mounted) {
    await controller.refresh();
  }
}

/// Adds a drop to Favorites; already-liked tracks are filtered out first, so
/// a drop never removes anything.
Future<void> dropOnFavorites({
  required WidgetRef ref,
  required BuildContext context,
  required AppLocalizations l10n,
  required CollectionsSnapshot data,
  required CatalogueDrag drag,
}) async {
  final CollectionsController controller = ref.read(
    collectionsProvider.notifier,
  );
  final bool added = await ref
      .read(dragDropActionsProvider)
      .addToFavorites(
        drag,
        liked: data.liked.toSet(),
        confirmation: l10n.snackAddedToPlaylist(l10n.playlistsFavorites),
      );
  if (added && context.mounted) {
    await controller.refresh();
  }
}
