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

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final TextTheme text = Theme.of(context).textTheme;
    final ColorScheme scheme = Theme.of(context).colorScheme;
    final Color variant =
        mediaForeground?.withValues(alpha: 0.78) ?? scheme.onSurfaceVariant;
    final double width = MediaQuery.sizeOf(context).width;
    final double sideWidth = width < 1020 ? 228 : 288;
    final double sliderWidth = width < 1020 ? 80 : 108;
    return Padding(
      padding: const EdgeInsets.fromLTRB(20, 8, 20, 2),
      child: Row(
        children: <Widget>[
          SizedBox(
            width: sideWidth,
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
                VolumeControls(
                  volume: volume,
                  muted: muted,
                  foregroundColor: mediaForeground,
                  sliderWidth: sliderWidth,
                  onMutePressed: onMutePressed,
                  onVolumeChanged: onVolumeChanged,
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
