/// Playlist detail (S6, UX_SPEC §3.1): P4 has the route; P5 builds the track list.
library;

import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/util/placeholder_body.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';

/// One playlist's page.
class PlaylistDetailPage extends StatelessWidget {
  const PlaylistDetailPage({required this.playlistId, super.key});

  /// The engine's playlist id.
  final int playlistId;

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    return Scaffold(
      appBar: AppBar(
        leading: IconButton(
          icon: const Icon(AzuroseIcons.arrowBack),
          tooltip: l10n.backTo(l10n.navPlaylists),
          onPressed: () =>
              context.canPop() ? context.pop() : context.go('/playlists'),
        ),
      ),
      body: const PlaceholderBody(),
    );
  }
}
