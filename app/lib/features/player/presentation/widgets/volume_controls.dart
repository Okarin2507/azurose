/// Mute button + volume slider (WP5.3, UX_SPEC §4.7).
///
/// Shared by the wide layer's header / transport row and the compact Audio
/// tab / fullscreen controls. Supports mouse-wheel adjustment (±5%) and a
/// live percentage tooltip. Over the blurred-cover backdrop the caller passes
/// [foregroundColor]: the mute button takes it through `IconButton.styleFrom`
/// (so disabled fading still works) and the slider through a theme override,
/// instead of dark scheme colours on the dark scrim.
library;

import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:flutter/gestures.dart';
import 'package:material_ui/material_ui.dart';

/// The mute toggle and the volume slider.
class VolumeControls extends StatelessWidget {
  const VolumeControls({
    required this.volume,
    required this.muted,
    required this.onMutePressed,
    required this.onVolumeChanged,
    this.foregroundColor,
    this.sliderWidth = 120,
    this.expandSlider = false,
    super.key,
  });

  final double volume;
  final bool muted;
  final VoidCallback onMutePressed;
  final ValueChanged<double> onVolumeChanged;

  /// On-media foreground over the blurred backdrop; null keeps the
  /// scheme roles (compact layout, Audio tab).
  final Color? foregroundColor;

  /// Width of the volume slider when [expandSlider] is false.
  final double sliderWidth;

  /// When true, stretches the slider to fill the available horizontal width
  /// (used in compact mobile fullscreen controls).
  final bool expandSlider;

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final Color? fg = foregroundColor;
    final double clamped = volume.clamp(0.0, 1.0).toDouble();
    final ColorScheme scheme = Theme.of(context).colorScheme;
    final SliderThemeData baseTheme = SliderTheme.of(context);
    final Widget slider = Tooltip(
      message: '${l10n.playerVolume} ${(clamped * 100).round()}%',
      child: SliderTheme(
        data: baseTheme.copyWith(
          padding: EdgeInsets.zero,
          trackHeight: 3,
          thumbShape: const RoundSliderThumbShape(
            enabledThumbRadius: 6,
            disabledThumbRadius: 6,
            elevation: 0,
            pressedElevation: 0,
          ),
          overlayShape: const RoundSliderOverlayShape(overlayRadius: 12),
          thumbColor: muted ? (fg?.withValues(alpha: 0.5) ?? scheme.outline) : fg,
          activeTrackColor: muted
              ? (fg?.withValues(alpha: 0.5) ?? scheme.outline)
              : fg,
          inactiveTrackColor: fg?.withValues(alpha: 0.3),
        ),
        child: Slider(
          value: clamped,
          semanticFormatterCallback: (double v) =>
              '${l10n.playerVolume} ${(v * 100).round()}%',
          onChanged: onVolumeChanged,
        ),
      ),
    );
    return Listener(
      behavior: HitTestBehavior.translucent,
      onPointerSignal: (PointerSignalEvent event) {
        if (event is! PointerScrollEvent) return;
        final double dy = event.scrollDelta.dy;
        if (dy == 0) return;
        GestureBinding.instance.pointerSignalResolver.register(event, (
          PointerSignalEvent _,
        ) {
          final double next = (clamped + (dy < 0 ? 0.05 : -0.05))
              .clamp(0.0, 1.0)
              .toDouble();
          onVolumeChanged(next);
        });
      },
      child: Row(
        mainAxisSize: expandSlider ? MainAxisSize.max : MainAxisSize.min,
        children: <Widget>[
          IconButton(
            icon: Icon(
              muted || clamped == 0
                  ? AzuroseIcons.volumeOff
                  : AzuroseIcons.volumeUp,
              fill: 1,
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
          if (expandSlider)
            Expanded(child: SizedBox(height: 28, child: slider))
          else
            SizedBox(width: sliderWidth, height: 28, child: slider),
        ],
      ),
    );
  }
}
