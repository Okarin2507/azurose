/// The wide Playlists action header (D-33, WP5.22): New playlist, New smart
/// playlist, and Spotify / YouTube Music link import on the left, with the
/// custom / smart count on the right. Whole-app backup/import live in Settings.
///
/// Dumb: every action is a callback supplied by `PlaylistsPage`.
library;

import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:material_ui/material_ui.dart';

/// The single-row Playlists action bar.
class PlaylistsHeaderBar extends StatelessWidget {
  const PlaylistsHeaderBar({
    required this.customCount,
    required this.smartCount,
    required this.onCreatePlaylist,
    required this.onCreateSmart,
    required this.onImportLink,
    super.key,
  });

  final int customCount;
  final int smartCount;
  final VoidCallback onCreatePlaylist;
  final VoidCallback onCreateSmart;
  final VoidCallback onImportLink;

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final TextTheme text = Theme.of(context).textTheme;
    final ColorScheme scheme = Theme.of(context).colorScheme;
    return Padding(
      padding: const EdgeInsets.fromLTRB(24, 14, 24, 10),
      child: ConstrainedBox(
        constraints: const BoxConstraints(minHeight: 38),
        child: Row(
          children: <Widget>[
            Expanded(
              child: SingleChildScrollView(
                scrollDirection: Axis.horizontal,
                physics: const ClampingScrollPhysics(),
                child: Row(
                  children: <Widget>[
                    Tooltip(
                      message: l10n.actionNewPlaylist,
                      child: FilledButton.icon(
                        onPressed: onCreatePlaylist,
                        icon: const Icon(AzuroseIcons.add),
                        label: Text(l10n.actionNewPlaylist),
                      ),
                    ),
                    const SizedBox(width: 10),
                    Tooltip(
                      message: l10n.actionNewSmartPlaylist,
                      child: FilledButton.tonalIcon(
                        onPressed: onCreateSmart,
                        icon: const Icon(AzuroseIcons.add),
                        label: Text(l10n.actionNewSmartPlaylist),
                      ),
                    ),
                    const SizedBox(width: 10),
                    Tooltip(
                      message: l10n.playlistImportLink,
                      child: OutlinedButton.icon(
                        onPressed: onImportLink,
                        icon: const Icon(AzuroseIcons.smartDisplay),
                        label: Text(l10n.playlistImportLink),
                      ),
                    ),
                  ],
                ),
              ),
            ),
            const SizedBox(width: 12),
            DecoratedBox(
              decoration: ShapeDecoration(
                shape: const StadiumBorder(),
                color: scheme.surfaceContainerHigh,
              ),
              child: Padding(
                padding: const EdgeInsets.symmetric(
                  horizontal: 12,
                  vertical: 6,
                ),
                child: Text(
                  l10n.playlistsCounts(customCount, smartCount),
                  style: text.labelMedium?.copyWith(
                    color: scheme.onSurfaceVariant,
                  ),
                ),
              ),
            ),
          ],
        ),
      ),
    );
  }
}
