/// One track row of the album detail list (UX_SPEC §4.3 S3): number, title,
/// the artist only when it differs from the album artist, quality when the
/// album mixes formats, duration, and the Track catalogue menu.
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
import 'package:azurose/core/actions/catalogue_drag.dart';
import 'package:azurose/core/actions/catalogue_drag_source.dart';
import 'package:azurose/core/util/format.dart';
import 'package:azurose/features/library/application/library_playback_controller.dart';
import 'package:azurose/features/library/library.dart';
import 'package:azurose/features/playlists/playlists.dart';
import 'package:azurose/features/tag_editor/tag_editor.dart';
import 'package:azurose_ui/widgets/action_menu.dart';
import 'package:azurose_ui/widgets/track_row.dart' as ui;
import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';

/// A track row inside one album, playing from its album index.
class AlbumTrackRow extends ConsumerWidget {
  const AlbumTrackRow({
    required this.track,
    required this.index,
    required this.albumKey,
    required this.albumArtist,
    required this.mixedQuality,
    required this.isPlaying,
    required this.isSelected,
    required this.onTap,
    required this.onToggleSelected,
    this.dragTrackKeys,
    this.menuController,
    super.key,
  });

  final TrackRow track;

  /// Shown index in the album (the play start and selection index).
  final int index;
  final String albumKey;
  final String albumArtist;
  final bool mixedQuality;
  final bool isPlaying;
  final bool isSelected;

  /// Modifier-aware tap handled by the page (play, or select with Ctrl/Shift).
  final VoidCallback onTap;
  final VoidCallback onToggleSelected;

  /// The whole multi-selection this row drags (WP5.14); null means just
  /// [track]. The page passes the selected keys so one drag carries them all.
  final List<String>? dragTrackKeys;
  final ActionMenuController? menuController;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final CatalogueCommands commands = ref.read(catalogueCommandsProvider);
    final PlatformCapabilities caps = ref.watch(capabilitiesProvider);
    final bool unsupported = isIosUnsupportedTrack(caps, track);
    final String subtitle = <String>[
      if (track.artist != albumArtist) track.artist,
      if (mixedQuality && track.quality.isNotEmpty) track.quality,
    ].join(' · ');
    final String? artistKey = track.artistKey;
    void play() => ref
        .read(libraryPlaybackProvider)
        .playAlbum(albumKey, start: index)
        .ignore();
    final List<String> dragKeys = dragTrackKeys ?? <String>[track.key];
    final TagEditorSeed seed = TagEditorSeed(
      title: track.title,
      artist: track.artist,
      album: track.album,
      year: track.year > 0 ? track.year : null,
      track: track.trackNumber > 0 ? track.trackNumber : null,
      disc: track.discNumber > 0 ? track.discNumber : null,
    );
    return CatalogueKeyShortcuts(
      onAddToFavorites: () => unawaited(commands.toggleLikeTracks(dragKeys)),
      onAddToPlaylist: () =>
          unawaited(showAddToPlaylist(context, ref, trackKeys: dragKeys)),
      onEditTags: () => unawaited(
        showTagEditor(
          context,
          paths: dragKeys,
          albumKey: albumKey,
          seed: dragKeys.length == 1 ? seed : null,
          trackCount: dragKeys.length,
        ),
      ),
      child: CatalogueDragSource(
        drag: dragKeys.length == 1
            ? CatalogueDrag(
                trackKeys: dragKeys,
                title: track.title,
                subtitle: track.artist,
                count: 1,
              )
            : CatalogueDrag(
                trackKeys: dragKeys,
                title: l10n.playlistSongs(dragKeys.length),
                count: dragKeys.length,
              ),
        child: IosTrackSupport(
          unsupported: unsupported,
          label: l10n.iosUnsupportedFormatLabel,
          child: ui.TrackRow(
            title: track.title,
            subtitle: iosTrackSubtitle(
              subtitle.isEmpty ? null : subtitle,
              unsupported: unsupported,
              label: l10n.iosUnsupportedFormatLabel,
            ),
            number: track.trackNumber > 0 ? track.trackNumber : null,
            durationLabel: formatDuration(track.durationS),
            isPlaying: isPlaying,
            isSelected: isSelected,
            playingSemanticLabel: l10n.trackPlaying,
            onTap: unsupported ? null : onTap,
            onPlay: unsupported ? null : play,
            onToggleSelected: unsupported ? null : onToggleSelected,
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
              sectionsBuilder: () => TrackActions.menu(
                commands,
                l10n,
                TrackTarget(
                  trackKey: track.key,
                  title: track.title,
                  playable: !unsupported,
                  albumKey: albumKey,
                  albumStart: index,
                  onGoToArtist: artistKey == null
                      ? null
                      : () => context.go(LibraryRoutes.artist(artistKey)),
                  onAddToPlaylist: () => unawaited(
                    showAddToPlaylist(
                      context,
                      ref,
                      trackKeys: <String>[track.key],
                    ),
                  ),
                  onEditTags: () => unawaited(
                    showTagEditor(
                      context,
                      paths: <String>[track.key],
                      albumKey: albumKey,
                      seed: seed,
                    ),
                  ),
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }
}
