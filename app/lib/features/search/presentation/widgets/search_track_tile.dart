/// One track hit (UX_SPEC §4.5): the shared `azurose_ui` track row with its
/// Track catalogue menu (§7.1) — never an ad-hoc menu. Enter, Shift+Enter
/// and Ctrl+Enter are the row's own keys (§9.3); arrows and Alt+Enter are
/// handled by the layout's wrapper around this tile.
library;

import 'package:azurose/core/actions/action_targets.dart';
import 'package:azurose/core/actions/catalogue_commands.dart';
import 'package:azurose/core/actions/track_actions.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose_ui/widgets/action_menu.dart';
import 'package:azurose_ui/widgets/track_row.dart' as ui;
import 'package:flutter/widgets.dart';
import 'package:material_ui/material_ui.dart' show Material, MaterialType;
import 'package:flutter_riverpod/flutter_riverpod.dart';

/// A track search hit.
class SearchTrackTile extends ConsumerWidget {
  const SearchTrackTile({
    required this.track,
    required this.subtitle,
    required this.durationLabel,
    required this.playingLabel,
    required this.focusNode,
    required this.menuController,
    required this.isSelected,
    required this.isPlaying,
    required this.onTap,
    required this.onPlay,
    required this.onQueue,
    required this.onPlayNext,
    this.onGoToArtist,
    super.key,
  });

  final TrackRow track;

  /// Artist · album (· quality on wide windows), already joined.
  final String subtitle;
  final String durationLabel;

  /// Accessibility label of the playing glyph ("Playing").
  final String playingLabel;
  final FocusNode focusNode;
  final ActionMenuController menuController;

  /// The top-hit / arrow highlight (§4.5).
  final bool isSelected;
  final bool isPlaying;

  /// Single click: plays on Compact, selects/-double-click-plays on
  /// Expanded (§7.1, round-1 important) — the layout decides.
  final VoidCallback onTap;

  /// Plays the returned track list from this track (§4.5, §7.1).
  final VoidCallback onPlay;
  final VoidCallback onQueue;
  final VoidCallback onPlayNext;
  final VoidCallback? onGoToArtist;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    return Material(
      type: MaterialType.transparency,
      child: ui.TrackRow(
        title: track.title,
        subtitle: subtitle,
        coverPath: track.coverThumbPath,
        coverLetter: track.album,
        durationLabel: durationLabel,
        isSelected: isSelected,
        isPlaying: isPlaying,
        playingSemanticLabel: playingLabel,
        focusNode: focusNode,
        menuController: menuController,
        onTap: onTap,
        onPlay: onPlay,
        onPlayNext: onPlayNext,
        onAddToQueue: onQueue,
        menu: ActionMenuButton(
          controller: menuController,
          tooltip: l10n.actionMoreOptions,
          sections: TrackActions.menu(
            ref.read(catalogueCommandsProvider),
            l10n,
            TrackTarget(
              trackKey: track.key,
              title: track.title,
              onPlay: onPlay,
              onGoToArtist: onGoToArtist,
            ),
          ),
        ),
      ),
    );
  }
}
