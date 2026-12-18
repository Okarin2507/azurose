/// Mute button + volume slider (WP5.3, UX_SPEC §4.7).
///
/// Shared by the wide layer's transport row and the compact Audio tab. The
/// player bar keeps its own inline copy (WP5.1 collapsed layouts differ);
/// this one always shows the slider, as the full player has the room.
/// Over the blurred-cover backdrop the caller passes [foregroundColor]:
/// the mute button takes it through `IconButton.styleFrom` (so disabled
/// fading still works) and the slider through a theme override, instead
/// of dark scheme colours on the dark scrim.
library;

import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:material_ui/material_ui.dart';

/// The mute toggle and the volume slider.
class VolumeControls extends StatelessWidget {
  const VolumeControls({
    required this.volume,
    required this.muted,
    required this.onMutePressed,
    required this.onVolumeChanged,
    this.foregroundColor,
    super.key,
  });

  final double volume;
  final bool muted;
  final VoidCallback onMutePressed;
  final ValueChanged<double> onVolumeChanged;

  /// On-media foreground over the blurred backdrop; null keeps the
  /// scheme roles (compact layout, Audio tab).
  final Color? foregroundColor;

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final Color? fg = foregroundColor;
    final Widget slider = Slider(
      value: volume.clamp(0, 1).toDouble(),
      semanticFormatterCallback: (double v) =>
          '${l10n.playerVolume} ${(v * 100).round()}%',
      onChanged: onVolumeChanged,
    );
    return Row(
      mainAxisSize: MainAxisSize.min,
      children: <Widget>[
        IconButton(
          icon: Icon(
            muted || volume == 0
                ? AzuroseIcons.volumeOff
                : AzuroseIcons.volumeUp,
          ),
          style: fg == null
              ? null
              : IconButton.styleFrom(
                  foregroundColor: fg,
                  disabledForegroundColor: fg.withValues(alpha: 0.38),
                ),
          tooltip: muted ? l10n.playerUnmute : l10n.playerMute,
          onPressed: onMutePressed,
        ),
        SizedBox(
          width: 120,
          child: fg == null
              ? slider
              : SliderTheme(
                  data: SliderTheme.of(context).copyWith(
                    thumbColor: fg,
                    activeTrackColor: fg,
                    inactiveTrackColor: fg.withValues(alpha: 0.35),
                  ),
                  child: slider,
                ),
        ),
      ],
    );
  }
}
