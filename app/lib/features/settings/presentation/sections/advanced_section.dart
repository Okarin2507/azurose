/// Settings → Advanced (UX_SPEC §6.2 group 10): on Linux the graphics processor and
/// display backend, both restart-bound (no restart action in 2.0.0, UX-D22). Diagnostics
/// and logs are not part of 2.0.0.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/features/settings/application/settings_controller.dart';
import 'package:azurose/features/settings/presentation/widgets/settings_control_row.dart';
import 'package:azurose/features/settings/presentation/widgets/settings_save_failure.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

/// The Advanced group section.
class AdvancedSection extends ConsumerWidget {
  const AdvancedSection({required this.settings, this.onlyRowIds, super.key});

  final AppSettings settings;

  /// When set, only these catalogue row ids render (search results; null = whole group).
  final Set<String>? onlyRowIds;

  bool _show(String id) => onlyRowIds == null || onlyRowIds!.contains(id);

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final SettingsController actions = ref.read(
      settingsControllerProvider.notifier,
    );

    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: <Widget>[
        if (_show('gpuPreference'))
          SettingsControlRow(
            title: l10n.settingsGpuPreference,
            description: l10n.settingsAppliesAfterRestart,
            child: LayoutBuilder(
              builder: (BuildContext context, BoxConstraints constraints) {
                return DropdownMenu<GpuPreference>(
                  key: ValueKey<GpuPreference>(settings.gpuPreference),
                  width: constraints.maxWidth,
                  initialSelection: settings.gpuPreference,
                  requestFocusOnTap: false,
                  enableSearch: false,
                  label: Text(l10n.settingsGpuPreference),
                  dropdownMenuEntries: <DropdownMenuEntry<GpuPreference>>[
                    DropdownMenuEntry<GpuPreference>(
                      value: GpuPreference.igpu,
                      label: l10n.settingsGpuIntegrated,
                    ),
                    DropdownMenuEntry<GpuPreference>(
                      value: GpuPreference.dgpu,
                      label: l10n.settingsGpuDiscrete,
                    ),
                  ],
                  onSelected: (GpuPreference? value) {
                    if (value != null) {
                      runSettingsSave(
                        context,
                        () => actions.apply(
                          (AppSettings s) => s.copyWith(gpuPreference: value),
                        ),
                      );
                    }
                  },
                );
              },
            ),
          ),
        if (_show('displayBackend'))
          SettingsControlRow(
            title: l10n.settingsDisplayBackend,
            description: l10n.settingsAppliesAfterRestart,
            child: LayoutBuilder(
              builder: (BuildContext context, BoxConstraints constraints) {
                return DropdownMenu<DisplayBackendPref>(
                  key: ValueKey<DisplayBackendPref>(settings.displayBackend),
                  width: constraints.maxWidth,
                  initialSelection: settings.displayBackend,
                  requestFocusOnTap: false,
                  enableSearch: false,
                  label: Text(l10n.settingsDisplayBackend),
                  dropdownMenuEntries: <DropdownMenuEntry<DisplayBackendPref>>[
                    DropdownMenuEntry<DisplayBackendPref>(
                      value: DisplayBackendPref.auto,
                      label: l10n.settingsDisplayAuto,
                    ),
                    DropdownMenuEntry<DisplayBackendPref>(
                      value: DisplayBackendPref.wayland,
                      label: l10n.settingsDisplayWayland,
                    ),
                    DropdownMenuEntry<DisplayBackendPref>(
                      value: DisplayBackendPref.x11,
                      label: l10n.settingsDisplayX11,
                    ),
                  ],
                  onSelected: (DisplayBackendPref? value) {
                    if (value != null) {
                      runSettingsSave(
                        context,
                        () => actions.apply(
                          (AppSettings s) => s.copyWith(displayBackend: value),
                        ),
                      );
                    }
                  },
                );
              },
            ),
          ),
      ],
    );
  }
}
