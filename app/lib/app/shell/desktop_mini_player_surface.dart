/// The desktop mini-player surface (S12, UX_SPEC §2.4 item 6, §4.7; D-30 /
/// WP5.20b).
///
/// `AppShell` swaps this in for the full shell chrome while
/// `miniPlayerModeProvider` is true on desktop; the GTK runner has already
/// shrunk the same window into a compact always-on-top card. Compact
/// components only: cover, title/artist, favourite, previous/play/next, seek,
/// "Open Azurose" and Close; no queue and no lyrics (UX-D8). Position ticks
/// stay inside `SeekBar`'s local `ValueListenableBuilder`, so a tick never
/// rebuilds the mini window itself (§7.3 rule 4). The whole surface is the
/// window drag region (a drag starts the native move; controls keep their
/// taps).
library;

import 'dart:async';

import 'package:azurose/app/shell/mini_player_mode_controller.dart';
import 'package:azurose/app/shell/window_close.dart';
import 'package:azurose/app/shell/window_controls.dart';
import 'package:azurose/core/actions/catalogue_commands.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:azurose/features/player/application/current_cover_controller.dart';
import 'package:azurose/features/player/application/full_player_actions_controller.dart';
import 'package:azurose/features/player/application/player_controller.dart';
import 'package:azurose/features/player/presentation/widgets/seek_bar.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:azurose_ui/widgets/cover_image.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

/// The borderless compact card that replaces the shell in mini mode.
class DesktopMiniPlayerSurface extends ConsumerWidget {
  const DesktopMiniPlayerSurface({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final ThemeData theme = Theme.of(context);
    final ColorScheme scheme = theme.colorScheme;
    final TextTheme text = theme.textTheme;
    final (PlaybackState?, QueueState?) selected = ref.watch(
      projectionProvider.select(
        (ProjectionState state) =>
            (state.snapshot?.playback, state.snapshot?.queue),
      ),
    );
    final PlaybackState? playback = selected.$1;
    final QueueState? queue = selected.$2;
    final Track? track = playback?.current;
    final bool hasTrack = track != null;
    final bool playing = playback?.playing ?? false;
    final double durationS = playback?.durationS ?? 0;
    final String? coverPath = ref.watch(currentCoverProvider);
    final bool liked = track == null
        ? false
        : ref.watch(likedTrackProvider(track.key)).value ?? false;
    final PlayerController player = ref.read(playerControllerProvider);
    final CatalogueCommands commands = ref.read(catalogueCommandsProvider);
    final WindowControls controls = ref.read(windowControlsProvider);
    final String title = track?.title ?? l10n.playerNothingPlaying;
    final String artist = track?.artist ?? l10n.playerMiniEmptyArtist;

    Future<void> closeWindow() async {
      if (ref.read(miniPlayerModeProvider)) {
        // Restore the main geometry first so a first-close prompt or the
        // tray hand-off never sits in a 380x148 card.
        await ref.read(miniPlayerModeProvider.notifier).exit();
      }
      await requestWindowClose();
    }

    final Widget topRow = Row(
      children: <Widget>[
        Expanded(
          child: Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.start,
            children: <Widget>[
              Tooltip(
                message: title,
                child: Text(
                  title,
                  maxLines: 1,
                  overflow: TextOverflow.ellipsis,
                  style: text.titleSmall?.copyWith(color: scheme.onSurface),
                ),
              ),
              Tooltip(
                message: artist,
                child: Text(
                  artist,
                  maxLines: 1,
                  overflow: TextOverflow.ellipsis,
                  style: text.bodySmall?.copyWith(
                    color: scheme.onSurfaceVariant,
                  ),
                ),
              ),
            ],
          ),
        ),
        _miniIconButton(
          icon: Icon(
            AzuroseIcons.favorite,
            fill: liked ? 1 : 0,
            color: liked ? scheme.tertiary : null,
          ),
          tooltip: liked
              ? l10n.actionRemoveFromFavorites
              : l10n.actionAddToFavorites,
          onPressed: track == null
              ? null
              : () => commands.toggleLikeTracks(<String>[track.key]).ignore(),
        ),
        _miniIconButton(
          icon: const Icon(AzuroseIcons.openInFull),
          tooltip: l10n.playerMiniOpenMain,
          onPressed: () =>
              ref.read(miniPlayerModeProvider.notifier).exit().ignore(),
        ),
        _miniIconButton(
          icon: const Icon(AzuroseIcons.close),
          tooltip: l10n.windowClose,
          onPressed: () => unawaited(closeWindow()),
        ),
      ],
    );

    final Widget controlsRow = Row(
      mainAxisAlignment: MainAxisAlignment.center,
      children: <Widget>[
        _miniIconButton(
          icon: const Icon(AzuroseIcons.skipPrevious, fill: 1),
          tooltip: l10n.playerPreviousTooltip,
          onPressed: hasTrack && (queue?.canPrevious ?? false)
              ? () => player.previous().ignore()
              : null,
        ),
        const SizedBox(width: 8),
        _miniIconButton(
          icon: Icon(
            playing ? AzuroseIcons.pause : AzuroseIcons.playArrow,
            fill: 1,
          ),
          tooltip: playing ? l10n.playerPauseTooltip : l10n.playerPlayTooltip,
          onPressed: hasTrack ? () => player.togglePlayPause().ignore() : null,
          filled: true,
          size: 36,
        ),
        const SizedBox(width: 8),
        _miniIconButton(
          icon: const Icon(AzuroseIcons.skipNext, fill: 1),
          tooltip: l10n.playerNextTooltip,
          onPressed: hasTrack && (queue?.canNext ?? false)
              ? () => player.next().ignore()
              : null,
        ),
      ],
    );

    final Widget content = Padding(
      padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 10),
      child: Row(
        children: <Widget>[
          SizedBox.square(
            dimension: 80,
            child: CoverImage(
              path: coverPath,
              letter: track?.album,
              semanticLabel: track?.album,
            ),
          ),
          const SizedBox(width: 12),
          Expanded(
            child: Column(
              mainAxisSize: MainAxisSize.min,
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: <Widget>[
                topRow,
                const SizedBox(height: 2),
                controlsRow,
                const SizedBox(height: 2),
                SizedBox(
                  height: 28,
                  child: SeekBar(
                    controller: player,
                    trackKey: track?.key ?? '',
                    durationS: durationS,
                    semanticLabel: l10n.playerSeek,
                  ),
                ),
              ],
            ),
          ),
        ],
      ),
    );

    return SizedBox.expand(
      child: Material(
        color: scheme.surfaceContainer,
        child: GestureDetector(
          behavior: HitTestBehavior.opaque,
          onPanStart: (DragStartDetails details) => controls
              .startMove(details.globalPosition.dx, details.globalPosition.dy)
              .ignore(),
          child: content,
        ),
      ),
    );
  }
}

/// A compact M3 Expressive `IconButton` sized for the 340×128 mini card.
Widget _miniIconButton({
  required Widget icon,
  required String tooltip,
  required VoidCallback? onPressed,
  bool filled = false,
  double size = 32,
}) {
  final ButtonStyle style = IconButton.styleFrom(
    minimumSize: Size.square(size),
    maximumSize: Size.square(size),
    padding: EdgeInsets.zero,
    tapTargetSize: MaterialTapTargetSize.shrinkWrap,
  );
  if (filled) {
    return IconButton.filled(
      style: style,
      icon: icon,
      iconSize: 20,
      tooltip: tooltip,
      onPressed: onPressed,
    );
  }
  return IconButton(
    style: style,
    icon: icon,
    iconSize: 18,
    tooltip: tooltip,
    onPressed: onPressed,
  );
}
