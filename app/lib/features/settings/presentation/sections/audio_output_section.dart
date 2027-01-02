/// Settings → Audio output (UX_SPEC §6.2 group 2): the output device picker (shared and
/// direct cards tagged bit-perfect) and, on Linux, how volume keys follow a direct device.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:azurose/features/settings/application/settings_controller.dart';
import 'package:azurose/features/settings/presentation/widgets/settings_control_row.dart';
import 'package:azurose/features/settings/presentation/widgets/settings_save_failure.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

/// The system-default output's setting string (`OutputId::SystemDefault`).
const String systemDefaultOutputId = 'auto';

/// The Audio output group section.
class AudioOutputSection extends ConsumerStatefulWidget {
  const AudioOutputSection({
    required this.settings,
    this.onlyRowIds,
    super.key,
  });

  final AppSettings settings;

  /// When set, only these catalogue row ids render (search results; null = whole group).
  final Set<String>? onlyRowIds;

  @override
  ConsumerState<AudioOutputSection> createState() => _AudioOutputSectionState();
}

class _AudioOutputSectionState extends ConsumerState<AudioOutputSection> {
  bool _show(String id) =>
      widget.onlyRowIds == null || widget.onlyRowIds!.contains(id);

  @override
  void initState() {
    super.initState();
    // Opening the whole group re-queries the devices (UX_SPEC §6.2 group 2); a search
    // result row mounts a filtered section and must not repeat the query per row.
    if (widget.onlyRowIds != null) {
      return;
    }
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted) {
        ref.read(settingsControllerProvider.notifier).refreshDevices().ignore();
      }
    });
  }

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final SettingsController actions = ref.read(
      settingsControllerProvider.notifier,
    );
    final List<DeviceOption> devices = ref.watch(
      snapshotProvider.select(
        (AppSnapshot? s) => s?.platform.devices ?? const <DeviceOption>[],
      ),
    );

    final List<DropdownMenuEntry<String>> deviceEntries =
        <DropdownMenuEntry<String>>[
          DropdownMenuEntry<String>(
            value: systemDefaultOutputId,
            label: l10n.settingsOutputSystemDefault,
          ),
          for (final DeviceOption device in devices)
            DropdownMenuEntry<String>(
              value: device.id,
              label: device.isDirect
                  ? l10n.settingsOutputBitPerfectDevice(device.label)
                  : device.label,
            ),
        ];
    final String selectedDevice =
        deviceEntries.any(
          (DropdownMenuEntry<String> entry) =>
              entry.value == widget.settings.audioDevice,
        )
        ? widget.settings.audioDevice
        : systemDefaultOutputId;

    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: <Widget>[
        if (_show('outputDevice'))
          SettingsControlRow(
            title: l10n.settingsOutputDevice,
            description: l10n.settingsOutputDeviceDescription,
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.end,
              children: <Widget>[
                LayoutBuilder(
                  builder: (BuildContext context, BoxConstraints constraints) {
                    return DropdownMenu<String>(
                      key: ValueKey<String>(selectedDevice),
                      width: constraints.maxWidth,
                      initialSelection: selectedDevice,
                      requestFocusOnTap: false,
                      enableSearch: false,
                      label: Text(l10n.settingsOutputDevice),
                      dropdownMenuEntries: deviceEntries,
                      onSelected: (String? device) {
                        if (device != null) {
                          runSettingsSave(
                            context,
                            () => actions.selectOutput(device),
                          );
                        }
                      },
                    );
                  },
                ),
                TextButton(
                  onPressed: () =>
                      runSettingsSave(context, actions.refreshDevices),
                  child: Text(l10n.settingsRefreshDevices),
                ),
              ],
            ),
          ),
        if (_show('directVolumeBridge'))
          SettingsControlRow(
            title: l10n.settingsDirectVolumeBridge,
            description: l10n.settingsDirectVolumeBridgeDescription,
            child: LayoutBuilder(
              builder: (BuildContext context, BoxConstraints constraints) {
                return DropdownMenu<DirectVolumeBridge>(
                  key: ValueKey<DirectVolumeBridge>(
                    widget.settings.directVolumeBridge,
                  ),
                  width: constraints.maxWidth,
                  initialSelection: widget.settings.directVolumeBridge,
                  requestFocusOnTap: false,
                  enableSearch: false,
                  label: Text(l10n.settingsDirectVolumeBridge),
                  dropdownMenuEntries: <DropdownMenuEntry<DirectVolumeBridge>>[
                    DropdownMenuEntry<DirectVolumeBridge>(
                      value: DirectVolumeBridge.virtualSink,
                      label: l10n.settingsDirectVolumeBridgeVirtualSink,
                    ),
                    DropdownMenuEntry<DirectVolumeBridge>(
                      value: DirectVolumeBridge.hardwareOnly,
                      label: l10n.settingsDirectVolumeBridgeHardwareOnly,
                    ),
                  ],
                  onSelected: (DirectVolumeBridge? bridge) {
                    if (bridge != null) {
                      runSettingsSave(
                        context,
                        () => actions.apply(
                          (AppSettings s) =>
                              s.copyWith(directVolumeBridge: bridge),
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
