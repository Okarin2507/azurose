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
import 'package:azurose/core/state/projection.dart';
import 'package:azurose/features/library/library.dart';
import 'package:azurose/features/player/application/audio_panel_controller.dart';
import 'package:azurose/features/player/application/full_player_actions_controller.dart';
import 'package:azurose/features/player/application/full_player_controller.dart';
import 'package:azurose/features/playlists/playlists.dart';
import 'package:azurose/features/tag_editor/tag_editor.dart';
import 'package:azurose_ui/adaptive/window_size_class.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:azurose_ui/widgets/action_menu.dart';
import 'package:azurose_ui/widgets/adaptive_dialog.dart';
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

  bool get _isYtm =>
      !widget.track.isLocal && widget.track.key.startsWith('ytm:');

  String _audioQualityLabel(AppLocalizations l10n, YtmQuality quality) =>
      switch (quality) {
        YtmQuality.low => l10n.settingsYtmQualityLow,
        YtmQuality.normal => l10n.settingsYtmQualityNormal,
        YtmQuality.high => l10n.settingsYtmQualityHigh,
      };

  String _videoHeightLabel(AppLocalizations l10n, YtmVideoMaxHeight height) =>
      switch (height) {
        YtmVideoMaxHeight.p480 => l10n.settingsYtmVideoHeight480,
        YtmVideoMaxHeight.p720 => l10n.settingsYtmVideoHeight720,
        YtmVideoMaxHeight.p1080 => l10n.settingsYtmVideoHeight1080,
      };

  Future<void> _showQualityPicker<T>({
    required String title,
    required T current,
    required List<(T value, String label)> options,
    required ValueChanged<T> onSelected,
  }) async {
    final bool compact =
        WindowSizeClass.fromWidth(MediaQuery.sizeOf(context).width) ==
        WindowSizeClass.compact;
    Widget optionTile((T value, String label) item) {
      final bool selected = item.$1 == current;
      final ColorScheme scheme = Theme.of(context).colorScheme;
      return ListTile(
        title: Text(
          item.$2,
          style: selected
              ? TextStyle(color: scheme.primary, fontWeight: FontWeight.w600)
              : null,
        ),
        trailing: selected
            ? Icon(AzuroseIcons.check, color: scheme.primary)
            : null,
        onTap: () {
          Navigator.of(context).pop();
          if (!selected) {
            onSelected(item.$1);
          }
        },
      );
    }

    if (compact) {
      await showAzuroseBottomSheet<void>(
        context,
        maxHeightFraction: 0.65,
        builder: (BuildContext sheetContext) => ListView(
          shrinkWrap: true,
          children: <Widget>[
            Padding(
              padding: const EdgeInsets.fromLTRB(16, 0, 16, 8),
              child: Text(
                title,
                style: Theme.of(sheetContext).textTheme.titleSmall,
              ),
            ),
            ...options.map(optionTile),
          ],
        ),
      );
      return;
    }
    await showDialog<void>(
      context: context,
      animationStyle: azuroseDialogAnimationStyle(context),
      builder: (BuildContext dialogContext) => SimpleDialog(
        title: Text(title),
        children: options.map(optionTile).toList(growable: false),
      ),
    );
  }

  List<UiMenuSection> _buildMenuSections(
    AppLocalizations l10n,
    bool unsupported,
    AppSettings? settings,
    YtmVideoInfo ytmVideo,
  ) {
    final String? albumKey = widget.track.albumKey;
    final String? artistKey = widget.track.artistKey;
    final List<UiMenuSection> sections = <UiMenuSection>[
      ...TrackActions.menu(
        ref.read(catalogueCommandsProvider),
        l10n,
        TrackTarget(
          trackKey: widget.track.key,
          title: widget.track.title,
          playable: !unsupported,
          includePlaybackActions: false,
          includeFavorite: false,
          onAddToPlaylist: widget.primaryActions || !widget.track.isLocal
              ? null
              : () => unawaited(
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
    ];
    if (_isYtm) {
      final YtmQuality currentAudio = settings?.ytmQuality ?? YtmQuality.high;
      final YtmVideoMaxHeight currentVideo =
          settings?.ytmVideoMaxHeight ?? YtmVideoMaxHeight.p1080;
      final FullPlayerQualityActions qualityActions = ref.read(
        fullPlayerQualityActionsProvider,
      );
      final List<UiMenuAction> ytmActions = <UiMenuAction>[
        UiMenuAction(
          id: 'ytm.audioQuality',
          label:
              '${l10n.settingsYtmQuality} · ${_audioQualityLabel(l10n, currentAudio)}',
          icon: AzuroseIcons.tune,
          onSelected: () => unawaited(
            _showQualityPicker<YtmQuality>(
              title: l10n.settingsYtmQuality,
              current: currentAudio,
              options: <(YtmQuality, String)>[
                (YtmQuality.low, l10n.settingsYtmQualityLow),
                (YtmQuality.normal, l10n.settingsYtmQualityNormal),
                (YtmQuality.high, l10n.settingsYtmQualityHigh),
              ],
              onSelected: (YtmQuality next) =>
                  unawaited(qualityActions.setYtmQuality(next)),
            ),
          ),
        ),
        if (ytmVideo.key == widget.track.key &&
            (ytmVideo.available || ytmVideo.shown))
          UiMenuAction(
            id: 'ytm.videoQuality',
            label:
                '${l10n.settingsYtmVideoMaxHeight} · ${_videoHeightLabel(l10n, currentVideo)}',
            icon: AzuroseIcons.subtitles,
            onSelected: () => unawaited(
              _showQualityPicker<YtmVideoMaxHeight>(
                title: l10n.settingsYtmVideoMaxHeight,
                current: currentVideo,
                options: <(YtmVideoMaxHeight, String)>[
                  (YtmVideoMaxHeight.p480, l10n.settingsYtmVideoHeight480),
                  (YtmVideoMaxHeight.p720, l10n.settingsYtmVideoHeight720),
                  (YtmVideoMaxHeight.p1080, l10n.settingsYtmVideoHeight1080),
                ],
                onSelected: (YtmVideoMaxHeight next) =>
                    unawaited(qualityActions.setYtmVideoMaxHeight(next)),
              ),
            ),
          ),
      ];
      sections.add(UiMenuSection(actions: ytmActions));
    }
    return sections;
  }

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final bool liked =
        ref.watch(likedTrackProvider(widget.track.key)).value ?? false;
    final AppSettings? settings = _isYtm
        ? ref.watch(audioPanelSettingsProvider).value
        : null;
    final YtmVideoInfo ytmVideo = _isYtm
        ? ref.watch(
            projectionProvider.select((ProjectionState s) => s.ytmVideo),
          )
        : YtmVideoInfo.none;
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
          if (widget.showFavorite && widget.track.isLocal)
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
          if (widget.track.isLocal)
            IconButton(
              icon: Icon(AzuroseIcons.playlistAdd, color: widget.iconColor),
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
          sections: _buildMenuSections(l10n, unsupported, settings, ytmVideo),
        ),
      ],
    );
  }
}
