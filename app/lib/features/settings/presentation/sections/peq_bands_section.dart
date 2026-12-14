/// The equalizer band table (UX_SPEC §4.8): the column headings on wide windows, one
/// editor per band (a card per band on compact), and the add-band action. Split out of
/// the equalizer section for the file-size rule (§3.8 Dart rule 3).
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/features/settings/application/peq_controller.dart';
import 'package:azurose/features/settings/application/peq_state.dart';
import 'package:azurose/features/settings/presentation/widgets/peq_band_editor.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

/// The band table of the equalizer page.
class PeqBandsSection extends ConsumerWidget {
  const PeqBandsSection({
    required this.state,
    required this.enabled,
    super.key,
  });

  /// The editor state whose draft bands are edited.
  final PeqEditorState state;

  /// False while bit-perfect (direct) output is active (D-28): bands render
  /// read-only and add/remove are disabled.
  final bool enabled;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final PeqController peq = ref.read(peqControllerProvider.notifier);

    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: <Widget>[
        LayoutBuilder(
          builder: (BuildContext context, BoxConstraints constraints) {
            if (constraints.maxWidth < 680) {
              return const SizedBox.shrink();
            }
            final TextStyle? style = Theme.of(context).textTheme.labelLarge;
            return Padding(
              padding: const EdgeInsets.fromLTRB(16, 12, 16, 4),
              child: Row(
                children: <Widget>[
                  const SizedBox(width: 72),
                  const SizedBox(width: 60),
                  SizedBox(
                    width: 168,
                    child: Text(l10n.settingsPeqType, style: style),
                  ),
                  const SizedBox(width: 8),
                  SizedBox(
                    width: 104,
                    child: Text(l10n.settingsPeqFrequency, style: style),
                  ),
                  const SizedBox(width: 8),
                  SizedBox(
                    width: 84,
                    child: Text(l10n.settingsPeqGain, style: style),
                  ),
                  const SizedBox(width: 8),
                  SizedBox(
                    width: 76,
                    child: Text(l10n.settingsPeqQ, style: style),
                  ),
                ],
              ),
            );
          },
        ),
        for (int i = 0; i < state.draft.bands.length; i++)
          PeqBandEditor(
            index: i,
            band: state.draft.bands[i],
            enabled: enabled,
            onChanged: (PeqBand band) => peq.updateBand(i, band),
            onRemove: () => peq.removeBand(i),
          ),
        Padding(
          padding: const EdgeInsets.fromLTRB(16, 8, 16, 16),
          child: Align(
            alignment: Alignment.centerLeft,
            child: FilledButton.tonal(
              onPressed: enabled && state.draft.bands.length < peqMaxBands
                  ? () => peq.addBand()
                  : null,
              child: Text(l10n.settingsPeqAddBand),
            ),
          ),
        ),
      ],
    );
  }
}
