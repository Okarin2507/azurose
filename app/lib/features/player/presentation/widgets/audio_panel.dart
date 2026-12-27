/// The O4 audio panel (WP5.6, UX_SPEC §3.2 O4, §4.7): output device, bit-perfect status,
/// ReplayGain, crossfade and the equalizer shortcut.
///
/// A `Dialog` on Medium and up, a modal bottom sheet on Compact. It reads the engine's settings
/// (re-read on `Settings::Saved`) and sends the dedicated audio commands, never a whole-settings
/// save, so the fields the engine owns stay authoritative.
library;

import 'dart:async';

import 'package:azurose/core/actions/snackbar_service.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:azurose/features/player/application/audio_panel_controller.dart';
import 'package:azurose/features/player/application/full_player_controller.dart';
import 'package:azurose/features/player/application/player_controller.dart';
import 'package:azurose/features/player/presentation/widgets/stream_spec_chip.dart';
import 'package:azurose/features/player/presentation/widgets/volume_controls.dart';
import 'package:azurose/features/settings/settings.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';

/// The engine's crossfade choices (core `CROSSFADE_CHOICES`).
const List<int> audioPanelCrossfadeChoices = <int>[0, 2, 4, 6, 8, 10, 12];

/// Opens the O4 audio panel.
Future<void> showAudioPanel(BuildContext context) {
  final Widget body = const AudioPanel();
  final bool disabled = MediaQuery.disableAnimationsOf(context);
  final AnimationStyle? style = disabled
      ? const AnimationStyle(
          duration: Duration.zero,
          reverseDuration: Duration.zero,
        )
      : null;
  if (MediaQuery.sizeOf(context).width < 600) {
    return showModalBottomSheet<void>(
      context: context,
      isScrollControlled: true,
      showDragHandle: true,
      sheetAnimationStyle: style,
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
    animationStyle: style,
    builder: (BuildContext dialogContext) => Dialog(
      clipBehavior: Clip.antiAlias,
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
    final AudioPanelActions actions = ref.read(audioPanelActionsProvider);
    final AppSettings? settings = ref.watch(audioPanelSettingsProvider).value;
    final String? eqProfileName = ref
        .watch(audioPanelPeqProfileProvider)
        .value
        ?.name
        .trim();
    final ({Track? track, PlatformState platform, AudioState? audio}) state =
        ref.watch(
          snapshotProvider.select(
            (AppSnapshot? s) => (
              track: s?.playback.current,
              platform: s?.platform ?? const PlatformState.empty(),
              audio: s?.audio,
            ),
          ),
        );
    final Track? track = state.track;
    final PlatformState platform = state.platform;
    final AudioState audio =
        state.audio ??
        const AudioState(
          volume: 0,
          muted: false,
          isDirect: false,
          bitPerfectKind: BitPerfect.unknown,
        );
    final String? spec = specChipLabel(l10n, track, platform.streamInfo);
    final List<DeviceOption> devices = platform.devices;
    final String selectedDevice = settings?.audioDevice ?? 'auto';
    final bool direct = platform.directStatus?.directActive ?? audio.isDirect;
    final BitPerfect bitPerfectKind =
        platform.directStatus?.bitPerfectKind ?? audio.bitPerfectKind;
    final List<BitPerfectReason> bitPerfectReasons = audio.bitPerfectReasons;
    final String eqSubtitleBase =
        eqProfileName != null && eqProfileName.isNotEmpty
        ? l10n.audioPanelEqualizerProfile(eqProfileName)
        : l10n.settingsEqualizerDescription;
    final String verdictLabel = switch (bitPerfectKind) {
      BitPerfect.perfect => l10n.outputBitPerfectPlain,
      BitPerfect.direct => l10n.outputDirectPlain,
      BitPerfect.notPerfect => l10n.outputNotBitPerfect,
      BitPerfect.inactive || BitPerfect.unknown =>
        direct ? l10n.audioPanelDirect : l10n.audioPanelNotDirect,
    };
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
                    Text(l10n.playerVolume, style: theme.textTheme.titleSmall),
                    const SizedBox(height: 4),
                    VolumeControls(
                      volume: audio.volume,
                      muted: audio.muted,
                      expandSlider: true,
                      onMutePressed: () => ref
                          .read(playerControllerProvider)
                          .toggleMute()
                          .ignore(),
                      onVolumeChanged: (double v) => ref
                          .read(playerControllerProvider)
                          .setVolume(v)
                          .ignore(),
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
                            onSelected: (String? device) async {
                              if (device == null) {
                                return;
                              }
                              if (!await actions.selectOutput(device) &&
                                  context.mounted) {
                                showAudioPanelFailure(ref, l10n);
                              }
                            },
                          ),
                    ),
                    const SizedBox(height: 16),
                    Text(
                      l10n.audioPanelBitPerfect,
                      style: theme.textTheme.titleSmall,
                    ),
                    LayoutBuilder(
                      builder:
                          (BuildContext context, BoxConstraints constraints) {
                            Future<void> refresh() async {
                              if (!await actions.refreshDevices() &&
                                  context.mounted) {
                                showAudioPanelFailure(ref, l10n);
                              }
                            }

                            // At large text scales the labelled refresh button
                            // alone can consume the whole tile width (360 dp @ 2x);
                            // keep the icon button with the same tooltip there.
                            final bool iconOnly =
                                constraints.maxWidth < 300 ||
                                MediaQuery.textScalerOf(context).scale(14) > 21;
                            return ListTile(
                              contentPadding: EdgeInsets.zero,
                              leading: Icon(
                                direct
                                    ? AzuroseIcons.speaker
                                    : AzuroseIcons.volumeUp,
                              ),
                              title: Text(verdictLabel),
                              subtitle: Text(
                                (audio.outputLabel ?? '').isEmpty
                                    ? l10n.settingsOutputSystemDefault
                                    : audio.outputLabel!,
                              ),
                              trailing: iconOnly
                                  ? IconButton(
                                      icon: const Icon(AzuroseIcons.speaker),
                                      tooltip: l10n.audioPanelRefresh,
                                      onPressed: refresh,
                                    )
                                  : TextButton.icon(
                                      icon: const Icon(AzuroseIcons.speaker),
                                      label: Text(l10n.audioPanelRefresh),
                                      onPressed: refresh,
                                    ),
                            );
                          },
                    ),
                    if (spec != null || bitPerfectReasons.isNotEmpty)
                      Padding(
                        padding: const EdgeInsets.only(bottom: 8),
                        child: Wrap(
                          spacing: 6,
                          runSpacing: 6,
                          children: <Widget>[
                            if (spec != null) StreamSpecChip(label: spec),
                            for (final BitPerfectReason reason
                                in bitPerfectReasons)
                              Chip(
                                label: Text(
                                  bitPerfectReasonLabel(l10n, reason),
                                ),
                              ),
                          ],
                        ),
                      ),
                    const Divider(),
                    SwitchListTile(
                      contentPadding: EdgeInsets.zero,
                      title: Text(l10n.settingsEqualizer),
                      subtitle: Column(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        children: <Widget>[
                          Text(eqSubtitleBase),
                          if (direct) ...<Widget>[
                            const SizedBox(height: 4),
                            Text(l10n.settingsPeqDirectOutputHint),
                          ],
                        ],
                      ),
                      value: settings?.eqEnabled ?? false,
                      // D-28(3): direct output bypasses the PEQ editor, so the
                      // switch is disabled with the same explanation.
                      onChanged: direct
                          ? null
                          : (bool value) async {
                              if (!await actions.setEqEnabled(value) &&
                                  context.mounted) {
                                showAudioPanelFailure(ref, l10n);
                              }
                            },
                    ),
                    const Divider(),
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
                      onSelectionChanged: (Set<ReplayGainMode> value) async {
                        if (!await actions.setReplayGain(value.single) &&
                            context.mounted) {
                          showAudioPanelFailure(ref, l10n);
                        }
                      },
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
                            enabled: !direct,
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
                            onSelected: direct
                                ? null
                                : (int? seconds) async {
                                    if (seconds == null) {
                                      return;
                                    }
                                    if (!await actions.setCrossfadeSeconds(
                                          seconds,
                                        ) &&
                                        context.mounted) {
                                      showAudioPanelFailure(ref, l10n);
                                    }
                                  },
                          ),
                    ),
                    if (direct)
                      Padding(
                        padding: const EdgeInsets.only(top: 8),
                        child: Text(
                          l10n.settingsCrossfadeDirectHint,
                          style: theme.textTheme.bodySmall,
                        ),
                      ),
                  ],
                ),
              ),
            ),
            const SizedBox(height: 12),
            Wrap(
              alignment: WrapAlignment.end,
              spacing: 8,
              runSpacing: 4,
              children: <Widget>[
                TextButton.icon(
                  icon: const Icon(AzuroseIcons.equalizer),
                  label: Text(l10n.audioPanelEqualizer),
                  onPressed: () {
                    Navigator.of(context).pop();
                    // A same-location `go` would leave the wide layer covering the page.
                    ref.read(fullPlayerProvider.notifier).closeLayer();
                    context.go(SettingsRoutes.group('equalizer'));
                  },
                ),
                TextButton(
                  onPressed: () {
                    Navigator.of(context).pop();
                    ref.read(fullPlayerProvider.notifier).closeLayer();
                    context.go(SettingsRoutes.group('audio'));
                  },
                  child: Text(l10n.audioPanelOpenSettings),
                ),
              ],
            ),
          ],
        ),
      ),
    );
  }
}

/// Opens a one-line failure message from the panel via the app snackbar host.
void showAudioPanelFailure(WidgetRef ref, AppLocalizations l10n) {
  ref
      .read(actionSnackBarProvider)
      .show(SnackMessage(text: l10n.commonSaveFailed));
}

/// One localized not-bit-perfect reason (GAP-E8).
String bitPerfectReasonLabel(AppLocalizations l10n, BitPerfectReason reason) =>
    switch (reason) {
      BitPerfectReason.volume => l10n.bitPerfectReasonVolume,
      BitPerfectReason.equalizer => l10n.bitPerfectReasonEqualizer,
      BitPerfectReason.replayGain => l10n.bitPerfectReasonReplayGain,
      BitPerfectReason.resampling => l10n.bitPerfectReasonResampling,
      BitPerfectReason.channelMixing => l10n.bitPerfectReasonChannelMixing,
      BitPerfectReason.bitDepthReduction =>
        l10n.bitPerfectReasonBitDepthReduction,
      BitPerfectReason.lossyCodec => l10n.bitPerfectReasonLossyCodec,
      BitPerfectReason.sharedOutput => l10n.bitPerfectReasonSharedOutput,
      BitPerfectReason.hardwareUnavailable =>
        l10n.bitPerfectReasonHardwareUnavailable,
      BitPerfectReason.other => l10n.bitPerfectReasonOther,
    };
