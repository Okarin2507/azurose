/// One row of the artist detail's "Most played" list (UX_SPEC §4.3 S4):
/// chart number, title, album, duration, and the Track catalogue menu.
library;

import 'dart:async';

import 'package:azurose/core/actions/action_targets.dart';
import 'package:azurose/core/actions/catalogue_commands.dart';
import 'package:azurose/core/actions/track_actions.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/util/format.dart';
import 'package:azurose_ui/widgets/action_menu.dart';
import 'package:azurose_ui/widgets/track_row.dart' as ui;
import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

/// A most-played track row; tapping plays the artist's list from this row.
class ArtistTrackRow extends ConsumerWidget {
  const ArtistTrackRow({
    required this.track,
    required this.index,
    required this.isPlaying,
    required this.onPlay,
    this.menuController,
    super.key,
  });

  final TrackRow track;

  /// Chart position (zero-based); the row shows it one-based.
  final int index;
  final bool isPlaying;

  /// Plays the artist scope in play-count order from this row.
  final VoidCallback onPlay;
  final ActionMenuController? menuController;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final CatalogueCommands commands = ref.read(catalogueCommandsProvider);
    return ui.TrackRow(
      title: track.title,
      subtitle: track.album,
      number: index + 1,
      coverPath: track.coverThumbPath,
      coverLetter: track.album,
      durationLabel: formatDuration(track.durationS),
      isPlaying: isPlaying,
      playingSemanticLabel: l10n.trackPlaying,
      onTap: onPlay,
      onPlay: onPlay,
      onPlayNext: () => unawaited(
        commands.playNext(<String>[
          track.key,
        ], confirmation: l10n.snackPlaysNext(1)),
      ),
      onAddToQueue: () => unawaited(
        commands.addToQueue(<String>[
          track.key,
        ], confirmation: l10n.snackAddedToQueue(1)),
      ),
      menuController: menuController,
      menu: ActionMenuButton(
        controller: menuController,
        tooltip: l10n.actionMoreOptions,
        sections: TrackActions.menu(
          commands,
          l10n,
          TrackTarget(trackKey: track.key, title: track.title, onPlay: onPlay),
        ),
      ),
    );
  }
}
