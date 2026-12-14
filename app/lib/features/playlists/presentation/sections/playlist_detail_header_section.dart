/// The S6 playlist header (UX_SPEC §4.4): cover, title, subtitle, Play/Shuffle, the overflow menu
/// and — for a smart playlist — its rules as read-only chips with "Edit rules".
library;

import 'package:azurose/core/actions/action_targets.dart';
import 'package:azurose/core/actions/catalogue_commands.dart';
import 'package:azurose/core/actions/playlist_actions.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/util/format.dart';
import 'package:azurose/features/playlists/application/playlist_detail_state.dart';
import 'package:azurose/features/playlists/presentation/widgets/smart_rule_row.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:azurose_ui/widgets/action_menu.dart';
import 'package:azurose_ui/widgets/cover_image.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

/// One playlist's title block and actions.
class PlaylistDetailHeaderSection extends ConsumerWidget {
  const PlaylistDetailHeaderSection({
    required this.playlist,
    required this.name,
    required this.trackCount,
    required this.durationS,
    required this.target,
    this.coverArt,
    this.smartRules,
    super.key,
  });

  final PlaylistRef playlist;
  final String name;
  final int trackCount;
  final double durationS;

  /// The overflow menu built by the page (every callback it can support).
  final PlaylistTarget target;
  final String? coverArt;

  /// The smart playlist's rules; null for Favorites and custom playlists.
  final List<SmartRuleData>? smartRules;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final ThemeData theme = Theme.of(context);
    final CatalogueCommands commands = ref.read(catalogueCommandsProvider);
    final bool smart = playlist.isSmart;
    final String subtitle = durationS > 0
        ? l10n.playlistDetailSubtitle(trackCount, formatDuration(durationS))
        : l10n.playlistSongs(trackCount);
    return LayoutBuilder(
      builder: (BuildContext context, BoxConstraints constraints) {
        final double cover = constraints.maxWidth < 600 ? 96 : 160;
        return Padding(
          padding: const EdgeInsets.fromLTRB(16, 16, 16, 8),
          child: Row(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: <Widget>[
              SizedBox.square(
                dimension: cover,
                child: CoverImage(
                  path: coverArt,
                  letter: smart ? null : name,
                  semanticLabel: name,
                  placeholderIcon: smart
                      ? AzuroseIcons.tune
                      : AzuroseIcons.playlistPlay,
                ),
              ),
              const SizedBox(width: 16),
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: <Widget>[
                    Text(
                      name,
                      style: theme.textTheme.headlineSmall,
                      maxLines: 2,
                      overflow: TextOverflow.ellipsis,
                    ),
                    const SizedBox(height: 4),
                    Text(subtitle, style: theme.textTheme.bodyMedium),
                    if (smart) ...<Widget>[
                      const SizedBox(height: 8),
                      Wrap(
                        spacing: 8,
                        runSpacing: 4,
                        children: <Widget>[
                          Chip(
                            avatar: const Icon(AzuroseIcons.tune, size: 16),
                            label: Text(l10n.playlistSmartBadge),
                            visualDensity: VisualDensity.compact,
                          ),
                          if (smartRules != null && smartRules!.isNotEmpty)
                            Chip(
                              label: Text(
                                smartRulesSummary(l10n, smartRules!),
                                maxLines: 1,
                                overflow: TextOverflow.ellipsis,
                              ),
                              visualDensity: VisualDensity.compact,
                            ),
                        ],
                      ),
                    ],
                    const SizedBox(height: 12),
                    Wrap(
                      spacing: 8,
                      runSpacing: 8,
                      crossAxisAlignment: WrapCrossAlignment.center,
                      children: <Widget>[
                        FilledButton.icon(
                          icon: const Icon(AzuroseIcons.playArrow),
                          label: Text(l10n.playerPlay),
                          onPressed: target.onPlay,
                        ),
                        OutlinedButton.icon(
                          icon: const Icon(AzuroseIcons.shuffle),
                          label: Text(l10n.playerShuffle),
                          onPressed: target.onShuffle,
                        ),
                        if (smart && target.onEditRules != null)
                          FilledButton.tonalIcon(
                            icon: const Icon(AzuroseIcons.tune),
                            label: Text(l10n.actionEditRules),
                            onPressed: target.onEditRules,
                          ),
                        ActionMenuButton(
                          tooltip: l10n.actionMoreOptions,
                          sections: PlaylistActions.menu(
                            commands,
                            l10n,
                            target,
                          ),
                        ),
                      ],
                    ),
                  ],
                ),
              ),
            ],
          ),
        );
      },
    );
  }
}
