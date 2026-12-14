/// Mute button + volume slider (WP5.3, UX_SPEC §4.7).
///
/// Shared by the wide layer's transport row and the compact Audio tab. The
/// player bar keeps its own inline copy (WP5.1 collapsed layouts differ);
/// this one always shows the slider, as the full player has the room.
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
    super.key,
  });

  final double volume;
  final bool muted;
  final VoidCallback onMutePressed;
  final ValueChanged<double> onVolumeChanged;

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    return Row(
      mainAxisSize: MainAxisSize.min,
      children: <Widget>[
        IconButton(
          icon: Icon(
            muted || volume == 0
                ? AzuroseIcons.volumeOff
                : AzuroseIcons.volumeUp,
          ),
          tooltip: muted ? l10n.playerUnmute : l10n.playerMute,
          onPressed: onMutePressed,
        ),
        SizedBox(
          width: 120,
          child: Slider(
            value: volume.clamp(0, 1).toDouble(),
            semanticFormatterCallback: (double v) =>
                '${l10n.playerVolume} ${(v * 100).round()}%',
            onChanged: onVolumeChanged,
          ),
        ),
      ],
    );
  }
}
