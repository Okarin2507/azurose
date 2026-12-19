/// The full player's header actions (WP5.6, UX_SPEC §4.7): heart, add-to-playlist and the track
/// catalogue overflow (Go to album / Go to artist / Edit tags / the rest).
///
/// It uses the one action catalogue (`TrackActions`), so the entries, order and shortcuts match
/// every other track surface (§3.7 principle 9).
library;

import 'dart:async';

import 'package:azurose/core/actions/action_targets.dart';
import 'package:azurose/core/actions/catalogue_commands.dart';
import 'package:azurose/core/actions/track_actions.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/platform/capabilities.dart';
import 'package:azurose/core/platform/ios_track_support.dart';
import 'package:azurose/features/library/library.dart';
import 'package:azurose/features/player/application/full_player_actions_controller.dart';
import 'package:azurose/features/player/application/full_player_controller.dart';
import 'package:azurose/features/playlists/playlists.dart';
import 'package:azurose/features/tag_editor/tag_editor.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:azurose_ui/widgets/action_menu.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';

/// The heart, add-to-playlist and overflow actions of one playing track.
///
/// WP5.19b: with [primaryActions] false only the catalogue overflow (⋮)
/// renders — the wide layer's minimal header keeps its heart in the head
/// block and its secondary menu here.
class FullPlayerActions extends ConsumerStatefulWidget {
  const FullPlayerActions({
    required this.track,
    this.primaryActions = true,
    this.showFavorite = true,
    this.iconColor,
    super.key,
  });

  final Track track;

  /// False renders only the overflow menu (the wide layer's header).
  final bool primaryActions;

  /// False omits the favourite heart when the layout renders it beside the
  /// track title instead (compact Compose layout), while keeping Add to
  /// playlist in the header for T3a.
  final bool showFavorite;

  /// On-media foreground over the blurred backdrop (the wide layer's
  /// header in a light scheme): colours the overflow trigger — and the
  /// unliked heart / playlist icons when [primaryActions] is on — so
  /// they stay readable over the dark scrim. The liked heart keeps its
  /// tertiary fill, and the menu surface itself keeps the scheme roles.
  final Color? iconColor;

  @override
  ConsumerState<FullPlayerActions> createState() => _FullPlayerActionsState();
}

class _FullPlayerActionsState extends ConsumerState<FullPlayerActions> {
  final ActionMenuController _menuController = ActionMenuController();

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final bool liked =
        ref.watch(likedTrackProvider(widget.track.key)).value ?? false;
    final String? albumKey = widget.track.albumKey;
    final String? artistKey = widget.track.artistKey;
    final ColorScheme scheme = Theme.of(context).colorScheme;
    final bool unsupported = isIosUnsupportedFormat(
      ref.watch(capabilitiesProvider),
      key: widget.track.key,
      codec: widget.track.codec,
    );
    return Row(
      mainAxisSize: MainAxisSize.min,
      children: <Widget>[
        if (widget.primaryActions) ...<Widget>[
          if (widget.showFavorite)
            IconButton(
              icon: Icon(
                AzuroseIcons.favorite,
                fill: liked ? 1 : 0,
                color: liked ? scheme.tertiary : widget.iconColor,
              ),
              isSelected: liked,
              tooltip: liked
                  ? l10n.actionRemoveFromFavorites
                  : l10n.actionAddToFavorites,
              onPressed: () => ref
                  .read(catalogueCommandsProvider)
                  .toggleLikeTracks(<String>[widget.track.key]),
            ),
          IconButton(
            icon: Icon(AzuroseIcons.playlistPlay, color: widget.iconColor),
            tooltip: l10n.actionAddToPlaylist,
            onPressed: () => showAddToPlaylist(
              context,
              ref,
              trackKeys: <String>[widget.track.key],
            ),
          ),
        ],
        ActionMenuButton(
          controller: _menuController,
          iconColor: widget.iconColor,
          tooltip: l10n.actionMoreOptions,
          sections: TrackActions.menu(
            ref.read(catalogueCommandsProvider),
            l10n,
            TrackTarget(
              trackKey: widget.track.key,
              title: widget.track.title,
              playable: !unsupported,
              onPlay: () => unawaited(
                ref
                    .read(catalogueCommandsProvider)
                    .playTracks(trackKeys: <String>[widget.track.key]),
              ),
              onAddToPlaylist: () => unawaited(
                showAddToPlaylist(
                  context,
                  ref,
                  trackKeys: <String>[widget.track.key],
                ),
              ),
              onEditTags: !widget.track.isLocal
                  ? null
                  : () => unawaited(
                      showTagEditor(
                        context,
                        paths: <String>[widget.track.key],
                        albumKey: albumKey,
                        seed: TagEditorSeed(
                          title: widget.track.title,
                          artist: widget.track.artist,
                          album: widget.track.album,
                        ),
                      ),
                    ),
              onGoToAlbum: albumKey == null
                  ? null
                  : () {
                      ref.read(fullPlayerProvider.notifier).closeLayer();
                      context.go(LibraryRoutes.album(albumKey));
                    },
              onGoToArtist: artistKey == null
                  ? null
                  : () {
                      ref.read(fullPlayerProvider.notifier).closeLayer();
                      context.go(LibraryRoutes.artist(artistKey));
                    },
            ),
          ),
        ),
      ],
    );
  }
}
