/// Album detail (S3, UX_SPEC §3.1): P4 has the route and the back rule; P5 builds the track list.
library;

import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/util/placeholder_body.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';

/// The album detail route, keyed by the album's percent-encoded opaque key.
class AlbumDetailPage extends StatelessWidget {
  const AlbumDetailPage({required this.albumKey, super.key});

  /// The opaque `AlbumSummary.key`, already decoded by the router.
  final String albumKey;

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    return Scaffold(
      appBar: AppBar(
        leading: IconButton(
          icon: const Icon(AzuroseIcons.arrowBack),
          // UX_SPEC §2.3: one back template, labelled with the parent's name.
          tooltip: l10n.backTo(l10n.navLibrary),
          onPressed: () =>
              context.canPop() ? context.pop() : context.go('/library'),
        ),
        title: Text(l10n.libraryAlbumsTab),
      ),
      body: const PlaceholderBody(),
    );
  }
}
