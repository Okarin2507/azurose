/// Interface scale slider with drag preview and a Reset-to-100% action.
///
/// Updates a local preview value while dragging and commits to [onCommit] on
/// release (`onChangeEnd`) so rescaling the viewport never shifts the slider
/// thumb out from under the user's pointer mid-drag.
library;

import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/state/app_scale.dart';
import 'package:material_ui/material_ui.dart';

/// Slider (80% – 125% in 5% steps) + live percentage badge + Reset button.
class AppScaleControl extends StatefulWidget {
  const AppScaleControl({
    required this.scale,
    required this.onCommit,
    required this.onReset,
    super.key,
  });

  final double scale;
  final ValueChanged<double> onCommit;
  final VoidCallback onReset;

  @override
  State<AppScaleControl> createState() => _AppScaleControlState();
}

class _AppScaleControlState extends State<AppScaleControl> {
  double? _dragging;

  @override
  void didUpdateWidget(covariant AppScaleControl oldWidget) {
    super.didUpdateWidget(oldWidget);
    if ((oldWidget.scale - widget.scale).abs() > 0.0001) {
      _dragging = null;
    }
  }

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final double shown = normalizeAppScale(_dragging ?? widget.scale);
    final int percent = (shown * 100).round();
    final bool isDefault = (shown - defaultAppScale).abs() < 0.001;
    final TextTheme text = Theme.of(context).textTheme;
    final ColorScheme scheme = Theme.of(context).colorScheme;

    return Row(
      children: <Widget>[
        SizedBox(
          width: 48,
          child: Text(
            '$percent%',
            style: text.labelLarge?.copyWith(
              color: scheme.onSurface,
              fontFeatures: const <FontFeature>[FontFeature.tabularFigures()],
            ),
          ),
        ),
        Expanded(
          child: Slider(
            value: shown,
            min: minAppScale,
            max: maxAppScale,
            divisions: appScaleDivisions,
            label: '$percent%',
            semanticFormatterCallback: (double v) => '${(v * 100).round()}%',
            onChanged: (double value) =>
                setState(() => _dragging = normalizeAppScale(value)),
            onChangeEnd: (double value) {
              final double next = normalizeAppScale(value);
              setState(() => _dragging = null);
              if ((next - widget.scale).abs() > 0.0001) {
                widget.onCommit(next);
              }
            },
          ),
        ),
        const SizedBox(width: 8),
        TextButton(
          onPressed: isDefault
              ? null
              : () {
                  setState(() => _dragging = null);
                  widget.onReset();
                },
          child: Text(l10n.settingsAppScaleReset),
        ),
      ],
    );
  }
}
