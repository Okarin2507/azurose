/// Artist detail (S4, UX_SPEC §3.1): the route exists in P4; P5 builds the albums list/detail pane.
library;

import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/util/placeholder_body.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';

/// One artist's page, keyed by the opaque, percent-encoded artist key.
class ArtistDetailPage extends StatelessWidget {
  const ArtistDetailPage({required this.artistKey, super.key});

  /// The opaque `ArtistSummary.key`, decoded by the router.
  final String artistKey;

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    return Scaffold(
      appBar: AppBar(
        leading: IconButton(
          icon: const Icon(AzuroseIcons.arrowBack),
          tooltip: l10n.backTo(l10n.navLibrary),
          onPressed: () =>
              context.canPop() ? context.pop() : context.go('/library'),
        ),
        title: Text(l10n.libraryArtistsTab),
      ),
      body: const PlaceholderBody(),
    );
  }
}
