/// Settings → Playback (UX_SPEC §6.2 group 1): ReplayGain mode, crossfade, automatic
/// ReplayGain scanning and the scan-now action.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:azurose/features/settings/application/settings_controller.dart';
import 'package:azurose/features/settings/presentation/widgets/settings_action_row.dart';
import 'package:azurose/features/settings/presentation/widgets/settings_control_row.dart';
import 'package:azurose/features/settings/presentation/widgets/settings_save_failure.dart';
import 'package:azurose/features/settings/presentation/widgets/settings_switch_row.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

/// The engine's crossfade choices (core `CROSSFADE_CHOICES`); any other stored value is
/// normalised to off (UX_SPEC §6.2 group 1).
const List<int> crossfadeChoices = <int>[0, 2, 4, 6, 8, 10, 12];

/// The Playback group section.
class PlaybackSection extends ConsumerWidget {
  const PlaybackSection({required this.settings, this.onlyRowIds, super.key});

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
    // Crossfade is ignored under direct output; the engine says so with the live state.
    final bool directActive = ref.watch(
      snapshotProvider.select(
        (AppSnapshot? s) =>
            s?.platform.directStatus?.directActive ??
            s?.audio.isDirect ??
            false,
      ),
    );

    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: <Widget>[
        if (_show('replayGain'))
          SettingsControlRow(
            title: l10n.settingsReplayGain,
            description: l10n.settingsReplayGainDescription,
            child: SegmentedButton<ReplayGainMode>(
              segments: <ButtonSegment<ReplayGainMode>>[
                ButtonSegment<ReplayGainMode>(
                  value: ReplayGainMode.off,
                  label: Text(l10n.settingsReplayGainOff),
                ),
                ButtonSegment<ReplayGainMode>(
                  value: ReplayGainMode.track,
                  label: Text(l10n.settingsReplayGainTrack),
                ),
                ButtonSegment<ReplayGainMode>(
                  value: ReplayGainMode.album,
                  label: Text(l10n.settingsReplayGainAlbum),
                ),
              ],
              selected: <ReplayGainMode>{settings.replayGain},
              onSelectionChanged: (Set<ReplayGainMode> selected) =>
                  runSettingsSave(
                    context,
                    () => actions.setReplayGain(selected.single),
                  ),
            ),
          ),
        if (_show('crossfade'))
          _CrossfadeRow(
            seconds: crossfadeChoices.contains(settings.crossfadeSeconds)
                ? settings.crossfadeSeconds
                : 0,
            disabled: directActive,
            onSelect: (int seconds) => runSettingsSave(
              context,
              () => actions.setCrossfadeSeconds(seconds),
            ),
          ),
        if (_show('autoReplayGain'))
          SettingsSwitchRow(
            title: l10n.settingsAutoReplayGain,
            description: l10n.settingsAutoReplayGainDescription,
            value: settings.autoReplayGain,
            onChanged: (bool value) => runSettingsSave(
              context,
              () => actions.apply(
                (AppSettings s) => s.copyWith(autoReplayGain: value),
              ),
            ),
          ),
        if (_show('scanReplayGain'))
          SettingsActionRow(
            title: l10n.settingsScanReplayGainNow,
            description: l10n.settingsScanReplayGainNowDescription,
            actionLabel: l10n.settingsScanReplayGainNow,
            onPressed: () =>
                runSettingsSave(context, actions.scanReplayGainNow),
          ),
      ],
    );
  }
}

class _CrossfadeRow extends StatelessWidget {
  const _CrossfadeRow({
    required this.seconds,
    required this.disabled,
    required this.onSelect,
  });

  final int seconds;
  final bool disabled;
  final ValueChanged<int> onSelect;

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final int selected = crossfadeChoices.contains(seconds) ? seconds : 0;
    String labelFor(int value) => value == 0
        ? l10n.settingsCrossfadeOff
        : l10n.settingsCrossfadeValue(value);

    return SettingsControlRow(
      title: l10n.settingsCrossfade,
      description: disabled
          ? l10n.settingsCrossfadeDirectHint
          : l10n.settingsCrossfadeDescription,
      child: LayoutBuilder(
        builder: (BuildContext context, BoxConstraints constraints) {
          // Seven segments do not fit a compact window: a dropdown over the same values.
          if (constraints.maxWidth < 600) {
            return DropdownMenu<int>(
              key: ValueKey<int>(selected),
              // Clamped (round 2 nit): a zero/unbounded width during a
              // resize or route-transition frame asserts inside
              // DropdownMenu; 160 dp is the narrowest usable field.
              width: constraints.maxWidth.isFinite
                  ? constraints.maxWidth.clamp(160.0, 560.0)
                  : 280.0,
              initialSelection: selected,
              enabled: !disabled,
              requestFocusOnTap: false,
              enableSearch: false,
              label: Text(l10n.settingsCrossfade),
              dropdownMenuEntries: crossfadeChoices
                  .map(
                    (int value) => DropdownMenuEntry<int>(
                      value: value,
                      label: labelFor(value),
                    ),
                  )
                  .toList(growable: false),
              onSelected: (int? value) {
                if (value != null) {
                  onSelect(value);
                }
              },
            );
          }
          return SegmentedButton<int>(
            segments: crossfadeChoices
                .map(
                  (int value) => ButtonSegment<int>(
                    value: value,
                    label: Text(labelFor(value)),
                  ),
                )
                .toList(growable: false),
            selected: <int>{selected},
            onSelectionChanged: disabled
                ? null
                : (Set<int> values) => onSelect(values.single),
          );
        },
      ),
    );
  }
}
