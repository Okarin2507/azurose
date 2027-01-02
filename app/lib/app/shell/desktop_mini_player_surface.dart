/// The desktop mini-player surface (S12, UX_SPEC §2.4 item 6, §4.7; D-30 /
/// WP5.20b), matching the legacy iced 1.0 `mini_player.rs` card:
/// rounded cover on the left, tight title/artist + favourite & expand on top,
/// shuffle / previous / play-pause / next / repeat centred right below, and a
/// slim seek bar tucked directly underneath — no stretched vertical void even
/// when a tiling WM resizes the window. Position ticks stay inside `SeekBar`'s
/// local `ValueListenableBuilder`, so a tick never rebuilds the mini window
/// itself (§7.3 rule 4). The whole surface is the window drag region (a drag
/// starts the native move; controls keep their taps).
library;

import 'package:azurose/app/shell/mini_player_mode_controller.dart';
import 'package:azurose/app/shell/window_controls.dart';
import 'package:azurose/core/actions/catalogue_commands.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:azurose/features/player/application/current_cover_controller.dart';
import 'package:azurose/features/player/application/full_player_actions_controller.dart';
import 'package:azurose/features/player/application/player_controller.dart';
import 'package:azurose/features/player/presentation/widgets/bar/expressive_icon_morph.dart';
import 'package:azurose/features/player/presentation/widgets/bar/seek_bar.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:azurose_ui/widgets/cover_image.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart' hide RepeatMode;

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
    final bool shuffle = queue?.shuffle ?? false;
    final RepeatMode repeat = queue?.repeat ?? RepeatMode.off;

    Widget buildCover(double size) => ClipRRect(
      borderRadius: BorderRadius.circular(8),
      child: SizedBox.square(
        dimension: size,
        child: CoverImage(
          path: coverPath,
          letter: track?.album,
          semanticLabel: track?.album,
          decodeExtent: size,
        ),
      ),
    );

    final Widget topRow = Row(
      crossAxisAlignment: CrossAxisAlignment.start,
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
                  style: text.titleSmall?.copyWith(
                    color: scheme.onSurface,
                    fontWeight: FontWeight.w700,
                    height: 1.15,
                  ),
                ),
              ),
              const SizedBox(height: 1),
              Tooltip(
                message: artist,
                child: Text(
                  artist,
                  maxLines: 1,
                  overflow: TextOverflow.ellipsis,
                  style: text.bodySmall?.copyWith(
                    color: scheme.onSurfaceVariant,
                    height: 1.15,
                  ),
                ),
              ),
            ],
          ),
        ),
        const SizedBox(width: 4),
        _miniIconButton(
          icon: ExpressiveHeartIcon(
            liked: liked,
            color: liked ? scheme.tertiary : scheme.onSurfaceVariant,
          ),
          isSelected: liked,
          tooltip: liked
              ? l10n.actionRemoveFromFavorites
              : l10n.actionAddToFavorites,
          onPressed: track == null
              ? null
              : () => commands.toggleLikeTracks(<String>[track.key]).ignore(),
          size: 28,
          iconSize: 16,
        ),
        _miniIconButton(
          icon: Icon(AzuroseIcons.openInFull, color: scheme.onSurfaceVariant),
          tooltip: l10n.playerMiniOpenMain,
          onPressed: () =>
              ref.read(miniPlayerModeProvider.notifier).exit().ignore(),
          size: 28,
          iconSize: 15,
        ),
      ],
    );

    final Widget controlsRow = Row(
      mainAxisAlignment: MainAxisAlignment.center,
      children: <Widget>[
        _miniIconButton(
          icon: Icon(AzuroseIcons.shuffle, fill: shuffle ? 1 : 0),
          isSelected: shuffle,
          selectedColor: scheme.primary,
          restingColor: scheme.onSurfaceVariant,
          tooltip: l10n.playerShuffle,
          onPressed: () => player.toggleShuffle().ignore(),
          size: 28,
          iconSize: 17,
        ),
        const SizedBox(width: 8),
        _miniIconButton(
          icon: const Icon(AzuroseIcons.skipPrevious, fill: 1),
          restingColor: scheme.onSurface,
          tooltip: l10n.playerPreviousTooltip,
          onPressed: hasTrack && (queue?.canPrevious ?? false)
              ? () => player.previous().ignore()
              : null,
          size: 30,
          iconSize: 22,
        ),
        const SizedBox(width: 8),
        _miniIconButton(
          icon: ExpressivePlayPauseIcon(playing: playing, size: 30),
          restingColor: scheme.onSurface,
          hoverColor: scheme.primary.withValues(alpha: 0.10),
          tooltip: playing ? l10n.playerPauseTooltip : l10n.playerPlayTooltip,
          onPressed: hasTrack ? () => player.togglePlayPause().ignore() : null,
          size: 38,
          iconSize: 30,
        ),
        const SizedBox(width: 8),
        _miniIconButton(
          icon: const Icon(AzuroseIcons.skipNext, fill: 1),
          restingColor: scheme.onSurface,
          tooltip: l10n.playerNextTooltip,
          onPressed: hasTrack && (queue?.canNext ?? false)
              ? () => player.next().ignore()
              : null,
          size: 30,
          iconSize: 22,
        ),
        const SizedBox(width: 8),
        _miniIconButton(
          icon: Icon(
            repeat == RepeatMode.one
                ? AzuroseIcons.repeatOne
                : AzuroseIcons.repeat,
            fill: repeat != RepeatMode.off ? 1 : 0,
          ),
          isSelected: repeat != RepeatMode.off,
          selectedColor: scheme.primary,
          restingColor: scheme.onSurfaceVariant,
          tooltip: l10n.playerRepeat,
          onPressed: () => player.cycleRepeat().ignore(),
          size: 28,
          iconSize: 17,
        ),
      ],
    );

    final Widget content = LayoutBuilder(
      builder: (BuildContext context, BoxConstraints constraints) {
        final double coverSize = (constraints.maxHeight - 24)
            .clamp(72.0, 98.0)
            .toDouble();
        return Padding(
          padding: const EdgeInsets.all(12),
          child: Row(
            crossAxisAlignment: CrossAxisAlignment.center,
            children: <Widget>[
              buildCover(coverSize),
              const SizedBox(width: 12),
              Expanded(
                child: Column(
                  mainAxisAlignment: MainAxisAlignment.spaceBetween,
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: <Widget>[
                    topRow,
                    controlsRow,
                    SizedBox(
                      height: 20,
                      child: SeekBar(
                        controller: player,
                        trackKey: track?.key ?? '',
                        durationS: durationS,
                        semanticLabel: l10n.playerSeek,
                        compact: true,
                      ),
                    ),
                  ],
                ),
              ),
            ],
          ),
        );
      },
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

/// A compact transparent-at-rest `IconButton` sized for the 400×122 mini card.
Widget _miniIconButton({
  required Widget icon,
  required String tooltip,
  required VoidCallback? onPressed,
  bool? isSelected,
  Color? selectedColor,
  Color? restingColor,
  Color? hoverColor,
  double size = 28,
  double iconSize = 18,
}) {
  final ButtonStyle style = IconButton.styleFrom(
    minimumSize: Size.square(size),
    maximumSize: Size.square(size),
    padding: EdgeInsets.zero,
    tapTargetSize: MaterialTapTargetSize.shrinkWrap,
    visualDensity: VisualDensity.standard,
    backgroundColor: Colors.transparent,
    foregroundColor: (isSelected ?? false) ? selectedColor : restingColor,
    hoverColor: hoverColor,
  );
  return IconButton(
    style: style,
    icon: icon,
    iconSize: iconSize,
    isSelected: isSelected,
    tooltip: tooltip,
    onPressed: onPressed,
  );
}
