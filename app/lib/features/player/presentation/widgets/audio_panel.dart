/// The O4 audio panel (WP5.6, UX_SPEC §3.2 O4, §4.7): output device, bit-perfect status,
/// ReplayGain, crossfade and the equalizer shortcut.
///
/// A `Dialog` on Medium and up, a modal bottom sheet on Compact. It reads the engine's settings
/// (re-read on `Settings::Saved`) and sends the dedicated audio commands, never a whole-settings
/// save, so the fields the engine owns stay authoritative.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/bridge/bridge_provider.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:azurose/features/settings/settings.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';

/// The engine's crossfade choices (core `CROSSFADE_CHOICES`).
const List<int> audioPanelCrossfadeChoices = <int>[0, 2, 4, 6, 8, 10, 12];

/// The live settings the panel edits; re-read when the engine saves any settings.
final audioPanelSettingsProvider = FutureProvider<AppSettings>(
  (Ref ref) {
    ref.watch(
      projectionProvider.select(
        (ProjectionState state) => state.snapshot?.settingsGeneration ?? 0,
      ),
    );
    return ref.read(bridgeProvider).settings();
  },
  retry: (int retryCount, Object error) => null,
  name: 'audioPanelSettings',
);

/// Opens the O4 audio panel.
Future<void> showAudioPanel(BuildContext context) {
  final Widget body = const AudioPanel();
  if (MediaQuery.sizeOf(context).width < 600) {
    return showModalBottomSheet<void>(
      context: context,
      isScrollControlled: true,
      builder: (BuildContext sheetContext) => ConstrainedBox(
        constraints: BoxConstraints(
          maxHeight: MediaQuery.sizeOf(sheetContext).height * 0.85,
        ),
        child: body,
      ),
    );
  }
  return showDialog<void>(
    context: context,
    builder: (BuildContext dialogContext) => Dialog(
      child: ConstrainedBox(
        constraints: const BoxConstraints(maxWidth: 560, maxHeight: 720),
        child: body,
      ),
    ),
  );
}

/// The panel's content.
class AudioPanel extends ConsumerWidget {
  const AudioPanel({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final ThemeData theme = Theme.of(context);
    final Bridge bridge = ref.read(bridgeProvider);
    final AppSettings? settings = ref.watch(audioPanelSettingsProvider).value;
    final PlatformState platform =
        ref.watch(snapshotProvider)?.platform ?? const PlatformState.empty();
    final AudioState audio =
        ref.watch(snapshotProvider)?.audio ??
        const AudioState(
          volume: 0,
          muted: false,
          isDirect: false,
          bitPerfectKind: BitPerfect.unknown,
        );
    final List<DeviceOption> devices = platform.devices;
    final String selectedDevice = settings?.audioDevice ?? 'auto';
    final bool direct = audio.isDirect;
    return SafeArea(
      child: Padding(
        padding: const EdgeInsets.fromLTRB(20, 12, 20, 16),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: <Widget>[
            Row(
              children: <Widget>[
                Expanded(
                  child: Text(
                    l10n.playerAudio,
                    style: theme.textTheme.titleLarge,
                  ),
                ),
                IconButton(
                  icon: const Icon(AzuroseIcons.close),
                  tooltip: l10n.commonClose,
                  onPressed: () => Navigator.of(context).pop(),
                ),
              ],
            ),
            Flexible(
              child: SingleChildScrollView(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: <Widget>[
                    Text(
                      l10n.audioPanelBitPerfect,
                      style: theme.textTheme.titleSmall,
                    ),
                    ListTile(
                      contentPadding: EdgeInsets.zero,
                      leading: Icon(
                        direct ? AzuroseIcons.speaker : AzuroseIcons.volumeUp,
                      ),
                      title: Text(
                        direct
                            ? l10n.audioPanelDirect
                            : l10n.audioPanelNotDirect,
                      ),
                      subtitle: Text(
                        (audio.outputLabel ?? '').isEmpty
                            ? l10n.settingsOutputSystemDefault
                            : audio.outputLabel!,
                      ),
                      trailing: IconButton(
                        icon: const Icon(AzuroseIcons.equalizer),
                        tooltip: l10n.audioPanelRefresh,
                        onPressed: () => bridge.refreshDevices(),
                      ),
                    ),
                    const Divider(),
                    Text(
                      l10n.settingsOutputDevice,
                      style: theme.textTheme.titleSmall,
                    ),
                    const SizedBox(height: 8),
                    LayoutBuilder(
                      builder:
                          (
                            BuildContext context,
                            BoxConstraints constraints,
                          ) => DropdownMenu<String>(
                            key: ValueKey<String>(selectedDevice),
                            width: constraints.maxWidth,
                            initialSelection: selectedDevice,
                            label: Text(l10n.settingsOutputDevice),
                            dropdownMenuEntries: <DropdownMenuEntry<String>>[
                              DropdownMenuEntry<String>(
                                value: 'auto',
                                label: l10n.settingsOutputSystemDefault,
                              ),
                              for (final DeviceOption device in devices)
                                DropdownMenuEntry<String>(
                                  value: device.id,
                                  label: device.isDirect
                                      ? l10n.settingsOutputBitPerfectDevice(
                                          device.label,
                                        )
                                      : device.label,
                                ),
                            ],
                            onSelected: (String? device) {
                              if (device != null) {
                                bridge.selectOutput(device);
                              }
                            },
                          ),
                    ),
                    const SizedBox(height: 16),
                    Text(
                      l10n.settingsReplayGain,
                      style: theme.textTheme.titleSmall,
                    ),
                    const SizedBox(height: 8),
                    SegmentedButton<ReplayGainMode>(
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
                      selected: <ReplayGainMode>{
                        settings?.replayGain ?? ReplayGainMode.off,
                      },
                      onSelectionChanged: (Set<ReplayGainMode> value) =>
                          bridge.setReplayGain(value.single),
                    ),
                    const SizedBox(height: 16),
                    Text(
                      l10n.settingsCrossfade,
                      style: theme.textTheme.titleSmall,
                    ),
                    const SizedBox(height: 8),
                    LayoutBuilder(
                      builder:
                          (
                            BuildContext context,
                            BoxConstraints constraints,
                          ) => DropdownMenu<int>(
                            key: ValueKey<int>(settings?.crossfadeSeconds ?? 0),
                            width: constraints.maxWidth,
                            initialSelection:
                                audioPanelCrossfadeChoices.contains(
                                  settings?.crossfadeSeconds,
                                )
                                ? settings!.crossfadeSeconds
                                : 0,
                            dropdownMenuEntries: <DropdownMenuEntry<int>>[
                              for (final int seconds
                                  in audioPanelCrossfadeChoices)
                                DropdownMenuEntry<int>(
                                  value: seconds,
                                  label: seconds == 0
                                      ? l10n.settingsCrossfadeOff
                                      : l10n.settingsCrossfadeValue(seconds),
                                ),
                            ],
                            onSelected: (int? seconds) {
                              if (seconds != null) {
                                bridge.setCrossfadeSeconds(seconds);
                              }
                            },
                          ),
                    ),
                  ],
                ),
              ),
            ),
            const SizedBox(height: 12),
            Row(
              mainAxisAlignment: MainAxisAlignment.end,
              children: <Widget>[
                TextButton.icon(
                  icon: const Icon(AzuroseIcons.equalizer),
                  label: Text(l10n.audioPanelEqualizer),
                  onPressed: () {
                    Navigator.of(context).pop();
                    context.go(SettingsRoutes.group('equalizer'));
                  },
                ),
              ],
            ),
          ],
        ),
      ),
    );
  }
}
