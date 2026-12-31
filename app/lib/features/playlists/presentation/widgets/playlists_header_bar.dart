/// The wide Playlists action header (D-33, WP5.22): section title and counts
/// pill on the left, with Spotify / YouTube Music link import on the right.
/// Custom / smart playlist creation lives in the left master sidebar right
/// below (avoiding duplicate create buttons), and whole-app backup/import live
/// exclusively in Settings.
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
    required this.onImportLink,
    super.key,
  });

  final int customCount;
  final int smartCount;
  final VoidCallback onImportLink;

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final TextTheme text = Theme.of(context).textTheme;
    final ColorScheme scheme = Theme.of(context).colorScheme;
    return Padding(
      padding: const EdgeInsets.symmetric(horizontal: 20, vertical: 12),
      child: ConstrainedBox(
        constraints: const BoxConstraints(minHeight: 38),
        child: SizedBox(
          width: double.infinity,
          child: Wrap(
            alignment: WrapAlignment.spaceBetween,
            crossAxisAlignment: WrapCrossAlignment.center,
            spacing: 12,
            runSpacing: 8,
            children: <Widget>[
              Row(
                mainAxisSize: MainAxisSize.min,
                children: <Widget>[
                  Text(
                    l10n.navPlaylists,
                    style: text.headlineSmall?.copyWith(
                      fontWeight: FontWeight.w700,
                    ),
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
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
              Tooltip(
                message: l10n.playlistImportLink,
                child: FilledButton.tonalIcon(
                  onPressed: onImportLink,
                  icon: const Icon(AzuroseIcons.smartDisplay, size: 18),
                  label: Text(l10n.playlistImportLink),
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }
}
