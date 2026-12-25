/// The wide full player's minimal header (WP5.19b).
///
/// Feature-private: the wide layout imports it directly; it is not part
/// of the player barrel. Split out of `full_player_wide_layout.dart`
/// (WP5.19b r1, §3.8 file-size rule).
///
/// Keyboard-arrow-down close on the left, the centred "Now playing"
/// kicker and album title, and mute / audio / overflow on the right —
/// both sides the same fixed width so the centre text stays centred.
/// Over the blurred backdrop every glyph takes the on-media foreground
/// (white), including the overflow trigger (threaded through
/// `FullPlayerActions.iconColor`), so a light scheme never renders
/// dark-on-dark over the scrim.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/features/player/presentation/widgets/full_player_actions.dart';
import 'package:azurose/features/player/presentation/widgets/volume_controls.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:material_ui/material_ui.dart';

/// Close left, centred kicker + album, volume slider / audio / overflow right.
class FullPlayerHeader extends StatelessWidget {
  const FullPlayerHeader({
    required this.track,
    required this.mediaForeground,
    required this.muted,
    required this.volume,
    required this.onClose,
    required this.onMutePressed,
    required this.onVolumeChanged,
    required this.onAudioPressed,
    this.showVideoToggle = false,
    this.videoActive = false,
    this.showPanelToggle = false,
    this.videoPanelShown = true,
    this.onVideoModeChanged,
    this.onToggleVideoPanel,
    super.key,
  });

  final Track? track;

  /// On-media foreground over the dark scrim; null on the tonal
  /// gradient fallback, where the scheme roles apply.
  final Color? mediaForeground;

  final bool muted;
  final double volume;
  final VoidCallback onClose;
  final VoidCallback onMutePressed;
  final ValueChanged<double> onVolumeChanged;
  final VoidCallback onAudioPressed;

  /// Whether the Cover | Video segmented toggle shows in the header (YTM MV available).
  final bool showVideoToggle;

  /// Selected segment of the Cover | Video toggle (true = Video).
  final bool videoActive;

  /// Whether the Lyrics & Queue Cinema-mode toggle shows (Video mode active).
  final bool showPanelToggle;

  /// True while the Lyrics & Queue side panel is visible in Video mode.
  final bool videoPanelShown;
  final ValueChanged<bool>? onVideoModeChanged;
  final VoidCallback? onToggleVideoPanel;

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final TextTheme text = Theme.of(context).textTheme;
    final ColorScheme scheme = Theme.of(context).colorScheme;
    final Color variant =
        mediaForeground?.withValues(alpha: 0.78) ?? scheme.onSurfaceVariant;
    final double width = MediaQuery.sizeOf(context).width;
    final double sideWidth = showVideoToggle
        ? (width < 1160 ? 360 : 460)
        : (width < 1020 ? 228 : 288);
    final double leftWidth = showVideoToggle && width < 1160 ? 56 : sideWidth;
    final double sliderWidth = showVideoToggle
        ? (width < 1260 ? 0 : 84)
        : (width < 1020 ? 80 : 108);
    return Padding(
      padding: const EdgeInsets.fromLTRB(20, 8, 20, 2),
      child: Row(
        children: <Widget>[
          SizedBox(
            width: leftWidth,
            child: Align(
              alignment: Alignment.centerLeft,
              child: IconButton(
                iconSize: 28,
                icon: Icon(
                  AzuroseIcons.keyboardArrowDown,
                  color: mediaForeground,
                ),
                tooltip: l10n.playerCloseFull,
                onPressed: onClose,
              ),
            ),
          ),
          Expanded(
            child: Column(
              mainAxisSize: MainAxisSize.min,
              children: <Widget>[
                Text(
                  l10n.queueNowPlaying,
                  textAlign: TextAlign.center,
                  style: text.labelMedium?.copyWith(
                    color: variant,
                    fontWeight: FontWeight.w600,
                  ),
                ),
                if (track != null && track!.album.isNotEmpty)
                  Text(
                    track!.album,
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    textAlign: TextAlign.center,
                    style: text.titleSmall?.copyWith(
                      color: mediaForeground,
                      fontWeight: FontWeight.w700,
                    ),
                  ),
              ],
            ),
          ),
          SizedBox(
            width: sideWidth,
            child: Row(
              mainAxisAlignment: MainAxisAlignment.end,
              mainAxisSize: MainAxisSize.min,
              children: <Widget>[
                if (showVideoToggle && onVideoModeChanged != null) ...<Widget>[
                  _HeaderVideoModeToggle(
                    videoActive: videoActive,
                    onDarkBackdrop: mediaForeground != null,
                    onChanged: onVideoModeChanged!,
                  ),
                  const SizedBox(width: 4),
                ],
                if (showPanelToggle && onToggleVideoPanel != null)
                  IconButton(
                    icon: Icon(
                      AzuroseIcons.queueMusic,
                      color: videoPanelShown
                          ? (mediaForeground ?? scheme.primary)
                          : variant,
                    ),
                    isSelected: videoPanelShown,
                    tooltip: videoPanelShown
                        ? l10n.playerVideoHidePanel
                        : l10n.playerVideoShowPanel,
                    onPressed: onToggleVideoPanel,
                  ),
                if (sliderWidth > 0)
                  VolumeControls(
                    volume: volume,
                    muted: muted,
                    foregroundColor: mediaForeground,
                    sliderWidth: sliderWidth,
                    onMutePressed: onMutePressed,
                    onVolumeChanged: onVolumeChanged,
                  )
                else
                  IconButton(
                    icon: Icon(
                      muted || volume <= 0
                          ? AzuroseIcons.volumeOff
                          : AzuroseIcons.volumeUp,
                      color: mediaForeground,
                    ),
                    tooltip: muted ? l10n.playerUnmute : l10n.playerMute,
                    onPressed: onMutePressed,
                  ),
                IconButton(
                  icon: Icon(AzuroseIcons.tune, color: mediaForeground),
                  tooltip: l10n.playerAudio,
                  onPressed: onAudioPressed,
                ),
                if (track != null)
                  FullPlayerActions(
                    track: track!,
                    primaryActions: false,
                    iconColor: mediaForeground,
                  ),
              ],
            ),
          ),
        ],
      ),
    );
  }
}

class _HeaderVideoModeToggle extends StatelessWidget {
  const _HeaderVideoModeToggle({
    required this.videoActive,
    required this.onDarkBackdrop,
    required this.onChanged,
  });

  final bool videoActive;
  final bool onDarkBackdrop;
  final ValueChanged<bool> onChanged;

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final ColorScheme scheme = Theme.of(context).colorScheme;
    return SegmentedButton<bool>(
      showSelectedIcon: false,
      style: SegmentedButton.styleFrom(
        visualDensity: VisualDensity.compact,
        tapTargetSize: MaterialTapTargetSize.shrinkWrap,
        padding: const EdgeInsets.symmetric(horizontal: 10),
        backgroundColor: onDarkBackdrop
            ? Colors.black.withValues(alpha: 0.28)
            : null,
        foregroundColor: onDarkBackdrop ? Colors.white : null,
        selectedForegroundColor: onDarkBackdrop ? scheme.onPrimary : null,
        selectedBackgroundColor: onDarkBackdrop ? scheme.primary : null,
        side: onDarkBackdrop
            ? BorderSide(color: Colors.white.withValues(alpha: 0.22))
            : null,
      ),
      segments: <ButtonSegment<bool>>[
        ButtonSegment<bool>(
          value: false,
          label: Text(l10n.playerVideoModeCover),
        ),
        ButtonSegment<bool>(
          value: true,
          label: Text(l10n.playerVideoModeVideo),
        ),
      ],
      selected: <bool>{videoActive},
      onSelectionChanged: (Set<bool> selection) {
        if (selection.isNotEmpty) {
          onChanged(selection.first);
        }
      },
    );
  }
}
