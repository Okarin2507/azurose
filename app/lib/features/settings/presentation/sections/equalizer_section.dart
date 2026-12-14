/// Settings → Equalizer (UX_SPEC §4.8, §6.2 group 3): the parametric EQ page — on/off,
/// profile picker with save/import/export/reset/delete, the Rust-curve response graph,
/// preamp with auto preamp, and the band editor. There is no graphic EQ (UX-D24).
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/util/format.dart';
import 'package:azurose/core/util/state_message.dart';
import 'package:azurose/features/settings/application/peq_controller.dart';
import 'package:azurose/features/settings/application/settings_controller.dart';
import 'package:azurose/features/settings/presentation/sections/peq_bands_section.dart';
import 'package:azurose/features/settings/presentation/widgets/peq_response_graph.dart';
import 'package:azurose/features/settings/presentation/widgets/settings_save_failure.dart';
import 'package:azurose/features/settings/presentation/widgets/settings_switch_row.dart';
import 'package:azurose/features/settings/presentation/widgets/settings_text_entry_dialog.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:intl/intl.dart' show NumberFormat;
import 'package:material_ui/material_ui.dart';

/// The Equalizer group section (its own page, UX-D23).
class EqualizerSection extends ConsumerWidget {
  const EqualizerSection({required this.settings, this.onlyRowIds, super.key});

  final AppSettings settings;

  /// When set, only these catalogue row ids render (search results; null = whole group).
  final Set<String>? onlyRowIds;

  bool _show(String id) => onlyRowIds == null || onlyRowIds!.contains(id);

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final SettingsController settingsActions = ref.read(
      settingsControllerProvider.notifier,
    );
    final PeqController peq = ref.read(peqControllerProvider.notifier);
    final bool showProfile = _show('peqProfile');
    final bool showPreamp = _show('peqPreamp');
    final bool showBands = _show('peqBands');

    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: <Widget>[
        if (_show('eqEnabled'))
          SettingsSwitchRow(
            title: l10n.settingsEqualizer,
            description: l10n.settingsEqualizerDescription,
            value: settings.eqEnabled,
            onChanged: (bool value) => runSettingsSave(
              context,
              () => settingsActions.setEqEnabled(value),
            ),
          ),
        if (showProfile || showPreamp || showBands)
          ref
              .watch(peqControllerProvider)
              .when(
                data: (PeqEditorState state) => Column(
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: <Widget>[
                    if (showProfile)
                      _profileActions(context, ref, peq, state, l10n),
                    if (showProfile || showBands) ...<Widget>[
                      Padding(
                        padding: const EdgeInsets.fromLTRB(16, 12, 16, 4),
                        child: PeqResponseGraph(curve: state.curve),
                      ),
                    ],
                    if (showPreamp) _preampRow(context, peq, state, l10n),
                    if (showBands) PeqBandsSection(state: state),
                  ],
                ),
                loading: () => const Padding(
                  padding: EdgeInsets.all(16),
                  child: LinearProgressIndicator(),
                ),
                error: (Object error, StackTrace stack) => StateMessage(
                  icon: AzuroseIcons.equalizer,
                  title: l10n.settingsPeqLoadFailed,
                  body: l10n.settingsLoadFailedHint,
                  actionLabel: l10n.libraryRetry,
                  onAction: () => ref.invalidate(peqControllerProvider),
                ),
              ),
      ],
    );
  }

  Widget _profileActions(
    BuildContext context,
    WidgetRef ref,
    PeqController peq,
    PeqEditorState state,
    AppLocalizations l10n,
  ) {
    final List<PeqProfile> entries = <PeqProfile>[
      ...state.selectable,
      if (!state.selectable.any(
        (PeqProfile profile) => profile.name == state.draft.name,
      ))
        state.draft,
    ];
    final bool canDelete = state.profiles.any(
      (PeqProfile saved) => saved.name == state.draft.name,
    );

    Future<void> saveAs() async {
      final String? name = await SettingsTextEntryDialog.show(
        context,
        title: l10n.settingsPeqSaveAs,
        label: l10n.settingsPeqProfileName,
        confirmLabel: l10n.settingsPeqSaveAs,
        initialValue: state.draft.name,
      );
      if (name != null && context.mounted) {
        await runSettingsSave(context, () => peq.saveAs(name));
      }
    }

    Future<void> importFile() async {
      final SettingsController settingsActions = ref.read(
        settingsControllerProvider.notifier,
      );
      String? path;
      try {
        path = await settingsActions.pickPeqImportFile();
      } on PickerUnavailable {
        if (!context.mounted) {
          return;
        }
        path = await SettingsTextEntryDialog.show(
          context,
          title: l10n.settingsPeqImport,
          label: l10n.settingsFilePath,
          confirmLabel: l10n.settingsPeqImport,
        );
      } on Object catch (error) {
        debugPrint('EqualizerSection import picker failed: $error');
        if (context.mounted) {
          showSettingsPickerFailure(context, importFile);
        }
        return;
      }
      if (path != null && context.mounted) {
        final String chosen = path;
        await runSettingsSave(context, () => peq.importFile(chosen));
      }
    }

    Future<void> exportFile() async {
      final SettingsController settingsActions = ref.read(
        settingsControllerProvider.notifier,
      );
      String? path;
      try {
        path = await settingsActions.pickPeqExportFile(state.draft.name);
      } on PickerUnavailable {
        if (!context.mounted) {
          return;
        }
        path = await SettingsTextEntryDialog.show(
          context,
          title: l10n.settingsPeqExport,
          label: l10n.settingsFilePath,
          confirmLabel: l10n.settingsPeqExport,
          initialValue: '${state.draft.name}.apo',
        );
      } on Object catch (error) {
        debugPrint('EqualizerSection export picker failed: $error');
        if (context.mounted) {
          showSettingsPickerFailure(context, exportFile);
        }
        return;
      }
      if (path != null && context.mounted) {
        final String chosen = path;
        await runSettingsSave(context, () => peq.exportFile(chosen));
      }
    }

    return Padding(
      padding: const EdgeInsets.fromLTRB(16, 12, 16, 0),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: <Widget>[
          LayoutBuilder(
            builder: (BuildContext context, BoxConstraints constraints) {
              return DropdownMenu<String>(
                key: ValueKey<String>(state.draft.name),
                width: constraints.maxWidth,
                initialSelection: state.draft.name,
                label: Text(l10n.settingsPeqProfile),
                dropdownMenuEntries: entries
                    .map(
                      (PeqProfile profile) => DropdownMenuEntry<String>(
                        value: profile.name,
                        label: profile.name,
                      ),
                    )
                    .toList(growable: false),
                onSelected: (String? name) {
                  if (name == null) {
                    return;
                  }
                  for (final PeqProfile profile in state.selectable) {
                    if (profile.name == name) {
                      peq.selectProfile(profile).ignore();
                      break;
                    }
                  }
                },
              );
            },
          ),
          const SizedBox(height: 8),
          Wrap(
            spacing: 8,
            runSpacing: 8,
            children: <Widget>[
              FilledButton.tonal(
                onPressed: saveAs,
                child: Text(l10n.settingsPeqSaveAs),
              ),
              TextButton(
                onPressed: importFile,
                child: Text(l10n.settingsPeqImport),
              ),
              TextButton(
                onPressed: exportFile,
                child: Text(l10n.settingsPeqExport),
              ),
              TextButton(
                onPressed: () => runSettingsSave(context, peq.resetDraft),
                child: Text(l10n.settingsPeqReset),
              ),
              TextButton(
                style: TextButton.styleFrom(
                  foregroundColor: Theme.of(context).colorScheme.error,
                ),
                onPressed: canDelete
                    ? () => runSettingsSave(context, peq.deleteCurrent)
                    : null,
                child: Text(l10n.settingsPeqDelete),
              ),
            ],
          ),
        ],
      ),
    );
  }

  Widget _preampRow(
    BuildContext context,
    PeqController peq,
    PeqEditorState state,
    AppLocalizations l10n,
  ) {
    final PeqProfile draft = state.draft;
    final double shown = clampDouble(
      draft.autoPreamp ? draft.effectivePreamp : draft.preamp,
      -24,
      12,
    );
    final String formatted = NumberFormat('0.0').format(shown);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: <Widget>[
        Padding(
          padding: const EdgeInsets.fromLTRB(16, 12, 16, 0),
          child: Row(
            children: <Widget>[
              Text(l10n.settingsPeqPreamp),
              const SizedBox(width: 16),
              Expanded(
                child: Slider(
                  value: shown,
                  min: -24,
                  max: 12,
                  onChanged: draft.autoPreamp
                      ? null
                      : (double value) => peq.setPreamp(value),
                  onChangeEnd: (_) => peq.applyNow().ignore(),
                ),
              ),
              const SizedBox(width: 8),
              Text(l10n.settingsPeqDecibels(formatted)),
            ],
          ),
        ),
        SwitchListTile(
          title: Text(l10n.settingsPeqAutoPreamp),
          subtitle: Text(l10n.settingsPeqAutoPreampDescription),
          value: draft.autoPreamp,
          onChanged: (bool value) => peq.setAutoPreamp(value),
        ),
      ],
    );
  }
}
