/// One row of the artist detail's "Most played" list (UX_SPEC §4.3 S4):
/// chart number, title, album, duration, and the Track catalogue menu.
library;

import 'dart:async';

import 'package:azurose/core/actions/action_targets.dart';
import 'package:azurose/core/actions/catalogue_commands.dart';
import 'package:azurose/core/actions/catalogue_key_shortcuts.dart';
import 'package:azurose/core/actions/track_actions.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/platform/capabilities.dart';
import 'package:azurose/core/platform/ios_track_support.dart';
import 'package:azurose/core/util/format.dart';
import 'package:azurose/features/playlists/playlists.dart';
import 'package:azurose/features/tag_editor/tag_editor.dart';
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
    final PlatformCapabilities caps = ref.watch(capabilitiesProvider);
    final bool unsupported = isIosUnsupportedTrack(caps, track);
    void addToPlaylist() => unawaited(
      showAddToPlaylist(context, ref, trackKeys: <String>[track.key]),
    );
    void editTags() => unawaited(
      showTagEditor(
        context,
        paths: <String>[track.key],
        seed: TagEditorSeed(
          title: track.title,
          artist: track.artist,
          album: track.album,
          year: track.year > 0 ? track.year : null,
          track: track.trackNumber > 0 ? track.trackNumber : null,
          disc: track.discNumber > 0 ? track.discNumber : null,
        ),
      ),
    );
    return CatalogueKeyShortcuts(
      onAddToFavorites: () =>
          unawaited(commands.toggleLikeTracks(<String>[track.key])),
      onAddToPlaylist: addToPlaylist,
      onEditTags: editTags,
      child: IosTrackSupport(
        unsupported: unsupported,
        label: l10n.iosUnsupportedFormatLabel,
        child: ui.TrackRow(
          title: track.title,
          subtitle: iosTrackSubtitle(
            track.album,
            unsupported: unsupported,
            label: l10n.iosUnsupportedFormatLabel,
          ),
          number: index + 1,
          coverPath: track.coverThumbPath,
          coverLetter: track.album,
          durationLabel: formatDuration(track.durationS),
          isPlaying: isPlaying,
          playingSemanticLabel: l10n.trackPlaying,
          onTap: unsupported ? null : onPlay,
          onPlay: unsupported ? null : onPlay,
          onPlayNext: unsupported
              ? null
              : () => unawaited(
                  commands.playNext(<String>[
                    track.key,
                  ], confirmation: l10n.snackPlaysNext(1)),
                ),
          onAddToQueue: unsupported
              ? null
              : () => unawaited(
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
              TrackTarget(
                trackKey: track.key,
                title: track.title,
                playable: !unsupported,
                onPlay: unsupported ? null : onPlay,
                onAddToPlaylist: addToPlaylist,
                onEditTags: editTags,
              ),
            ),
          ),
        ),
      ),
    );
  }
}
