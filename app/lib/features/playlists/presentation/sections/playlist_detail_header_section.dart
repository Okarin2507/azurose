/// The S6 playlist hero header (UX_SPEC §4.4, iced 1.0 detail proportions):
/// cover or track-cover mosaic, title, track count and total duration,
/// balanced Play / Shuffle / Add to queue actions, and — for a smart
/// playlist — its rules summary with "Edit rules".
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
    this.trackCovers = const <String>[],
    this.smartRules,
    this.showMenu = true,
    super.key,
  });

  final PlaylistRef playlist;
  final String name;
  final int trackCount;
  final double durationS;

  /// The playlist action target built by the page.
  final PlaylistTarget target;
  final String? coverArt;

  /// Up to four track cover paths, used for the mosaic when there is no
  /// custom playlist cover.
  final List<String> trackCovers;

  /// The smart playlist's rules; null for Favorites and custom playlists.
  final List<SmartRuleData>? smartRules;

  /// Whether to render the overflow menu inside the header (true for embedded
  /// wide panes; false on pushed routes where the AppBar hosts the menu).
  final bool showMenu;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final ThemeData theme = Theme.of(context);
    final TextTheme text = theme.textTheme;
    final CatalogueCommands commands = ref.read(catalogueCommandsProvider);
    final bool smart = playlist.isSmart;
    final String subtitle = durationS > 0
        ? l10n.playlistDetailSubtitle(trackCount, formatDuration(durationS))
        : l10n.playlistSongs(trackCount);
    final bool hasRules = smart && smartRules != null && smartRules!.isNotEmpty;
    return LayoutBuilder(
      builder: (BuildContext context, BoxConstraints constraints) {
        final bool compact = constraints.maxWidth < 600;
        final double cover = compact ? 96 : 196;
        final double inset = compact ? 16 : 24;
        final Widget artwork = _artwork(cover);
        final Widget heading = Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: <Widget>[
            Text(
              name,
              style: compact
                  ? text.headlineSmall?.copyWith(fontWeight: FontWeight.w700)
                  : text.headlineSmall?.copyWith(fontWeight: FontWeight.w700),
              maxLines: 2,
              overflow: TextOverflow.ellipsis,
            ),
            const SizedBox(height: 4),
            Text(
              subtitle,
              style: text.bodyMedium?.copyWith(
                color: theme.colorScheme.onSurfaceVariant,
              ),
            ),
            if (hasRules) ...<Widget>[
              const SizedBox(height: 4),
              Text(
                smartRulesSummary(l10n, smartRules!),
                style: text.bodySmall?.copyWith(
                  color: theme.colorScheme.onSurfaceVariant,
                ),
                maxLines: 2,
                overflow: TextOverflow.ellipsis,
              ),
            ],
          ],
        );
        final bool showInlineEditRules =
            !compact && smart && target.onEditRules != null;
        final PlaylistTarget menuTarget = showInlineEditRules
            ? PlaylistTarget(
                playlistId: target.playlistId,
                name: target.name,
                kind: target.kind,
                onOpen: target.onOpen,
                onPlay: target.onPlay,
                onShuffle: target.onShuffle,
                onPlayNext: target.onPlayNext,
                onAddToQueue: target.onAddToQueue,
                onRename: target.onRename,
                onChangeCover: target.onChangeCover,
                onRemoveCover: target.onRemoveCover,
                onEditRules: null,
                onExportM3u8: target.onExportM3u8,
                onExportZip: target.onExportZip,
              )
            : target;
        final Widget? overflowButton = showMenu
            ? ActionMenuButton(
                tooltip: l10n.actionMoreOptions,
                sections: PlaylistActions.menu(commands, l10n, menuTarget),
              )
            : null;
        final Widget compactActions = Row(
          children: <Widget>[
            Expanded(
              child: FilledButton.icon(
                icon: const Icon(AzuroseIcons.playArrow),
                label: Text(
                  l10n.playerPlay,
                  maxLines: 1,
                  overflow: TextOverflow.ellipsis,
                ),
                onPressed: target.onPlay,
              ),
            ),
            const SizedBox(width: 8),
            Expanded(
              child: FilledButton.tonalIcon(
                icon: const Icon(AzuroseIcons.shuffle),
                label: Text(
                  l10n.playerShuffle,
                  maxLines: 1,
                  overflow: TextOverflow.ellipsis,
                ),
                onPressed: target.onShuffle,
              ),
            ),
            if (target.onAddToQueue != null) ...<Widget>[
              const SizedBox(width: 8),
              IconButton.filledTonal(
                tooltip: l10n.actionAddToQueue,
                icon: const Icon(AzuroseIcons.queueMusic),
                onPressed: target.onAddToQueue,
              ),
            ],
            ?overflowButton,
          ],
        );
        final Widget wideActions = Wrap(
          spacing: 8,
          runSpacing: 8,
          crossAxisAlignment: WrapCrossAlignment.center,
          children: <Widget>[
            FilledButton.icon(
              icon: const Icon(AzuroseIcons.playArrow),
              label: Text(l10n.playerPlay),
              onPressed: target.onPlay,
            ),
            FilledButton.tonalIcon(
              icon: const Icon(AzuroseIcons.shuffle),
              label: Text(l10n.playerShuffle),
              onPressed: target.onShuffle,
            ),
            if (target.onAddToQueue != null)
              IconButton.filledTonal(
                tooltip: l10n.actionAddToQueue,
                icon: const Icon(AzuroseIcons.queueMusic),
                onPressed: target.onAddToQueue,
              ),
            if (smart && target.onEditRules != null)
              FilledButton.tonalIcon(
                icon: const Icon(AzuroseIcons.tune),
                label: Text(l10n.actionEditRules),
                onPressed: target.onEditRules,
              ),
            ?overflowButton,
          ],
        );
        return Padding(
          padding: EdgeInsets.fromLTRB(inset, 16, inset, 8),
          child: Card.filled(
            margin: EdgeInsets.zero,
            color: theme.colorScheme.surfaceContainerLow,
            clipBehavior: Clip.antiAlias,
            child: Padding(
              padding: EdgeInsets.all(inset),
              child: compact
                  ? Column(
                      crossAxisAlignment: CrossAxisAlignment.stretch,
                      children: <Widget>[
                        Row(
                          crossAxisAlignment: CrossAxisAlignment.center,
                          children: <Widget>[
                            artwork,
                            const SizedBox(width: 16),
                            Expanded(child: heading),
                          ],
                        ),
                        const SizedBox(height: 16),
                        compactActions,
                      ],
                    )
                  : Row(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: <Widget>[
                        artwork,
                        const SizedBox(width: 28),
                        Expanded(
                          child: Column(
                            crossAxisAlignment: CrossAxisAlignment.start,
                            children: <Widget>[
                              heading,
                              const SizedBox(height: 14),
                              wideActions,
                            ],
                          ),
                        ),
                      ],
                    ),
            ),
          ),
        );
      },
    );
  }

  Widget _artwork(double size) {
    final String? path = coverArt;
    final Widget child;
    if (path != null && path.isNotEmpty) {
      child = CoverImage(path: path, letter: name, semanticLabel: name);
    } else if (playlist.isSmart) {
      child = CoverImage(
        semanticLabel: name,
        placeholderIcon: AzuroseIcons.tune,
      );
    } else if (playlist.isLiked) {
      child = CoverImage(
        semanticLabel: name,
        placeholderIcon: AzuroseIcons.favorite,
      );
    } else if (trackCovers.length >= 2) {
      child = Semantics(
        image: true,
        label: name,
        child: _PlaylistMosaic(covers: trackCovers),
      );
    } else if (trackCovers.length == 1) {
      child = CoverImage(
        path: trackCovers.first,
        letter: name,
        semanticLabel: name,
      );
    } else {
      child = CoverImage(
        letter: name,
        semanticLabel: name,
        placeholderIcon: AzuroseIcons.playlistPlay,
      );
    }
    return SizedBox.square(
      dimension: size,
      child: Card.filled(
        margin: EdgeInsets.zero,
        clipBehavior: Clip.antiAlias,
        child: child,
      ),
    );
  }
}

class _PlaylistMosaic extends StatelessWidget {
  const _PlaylistMosaic({required this.covers});

  final List<String> covers;

  Widget _cell(BuildContext context, int index) {
    if (index >= covers.length) {
      return ColoredBox(
        color: Theme.of(context).colorScheme.surfaceContainerHighest,
        child: const SizedBox.expand(),
      );
    }
    return CoverImage(path: covers[index]);
  }

  @override
  Widget build(BuildContext context) {
    return Column(
      children: <Widget>[
        Expanded(
          child: Row(
            children: <Widget>[
              Expanded(child: _cell(context, 0)),
              Expanded(child: _cell(context, 1)),
            ],
          ),
        ),
        Expanded(
          child: Row(
            children: <Widget>[
              Expanded(child: _cell(context, 2)),
              Expanded(child: _cell(context, 3)),
            ],
          ),
        ),
      ],
    );
  }
}
