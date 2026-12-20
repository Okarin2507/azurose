/// The wide Playlists action header (D-33, WP5.22), matching the legacy iced
/// 1.0 `browse.rs` Playlists bar: one crisp row with New playlist, New smart
/// playlist, Import and Spotify / YT Music actions on the left and the
/// custom / smart count on the right.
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
    required this.onImport,
    required this.onImportLink,
    this.onOpenBackup,
    super.key,
  });

  final int customCount;
  final int smartCount;
  final VoidCallback onCreatePlaylist;
  final VoidCallback onCreateSmart;
  final VoidCallback onImport;
  final VoidCallback onImportLink;
  final VoidCallback? onOpenBackup;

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
                      message: l10n.playlistImportFile,
                      child: OutlinedButton.icon(
                        onPressed: onImport,
                        icon: const Icon(AzuroseIcons.playlistAdd),
                        label: Text(l10n.playlistImportFile),
                      ),
                    ),
                    const SizedBox(width: 10),
                    Tooltip(
                      message: l10n.playlistImportLink,
                      child: OutlinedButton.icon(
                        onPressed: onImportLink,
                        icon: const Icon(AzuroseIcons.musicNote),
                        label: Text(l10n.playlistImportLink),
                      ),
                    ),
                    if (onOpenBackup != null) ...<Widget>[
                      const SizedBox(width: 6),
                      IconButton(
                        tooltip: l10n.playlistsBackupRestore,
                        onPressed: onOpenBackup,
                        icon: const Icon(AzuroseIcons.folderOpen),
                      ),
                    ],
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
