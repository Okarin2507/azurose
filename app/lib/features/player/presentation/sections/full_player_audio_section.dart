/// The compact full player's Audio tab body (WP5.3, UX_SPEC §4.7).
///
/// Volume (where the platform has an app volume) and the output chip,
/// which opens the audio settings destination until the O4 audio panel
/// lands (WP5.6) — the same temporary wiring as the player bar's chip.
/// The device list, EQ, ReplayGain and crossfade controls of §4.7 belong
/// to the settings feature (WP5.5) and the audio panel (WP5.6); they are
/// not duplicated here.
library;

import 'dart:async';

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/features/player/application/player_controller.dart';
import 'package:azurose/features/player/presentation/widgets/bar/output_chip.dart';
import 'package:azurose/features/player/presentation/widgets/bar/stream_spec_chip.dart';
import 'package:azurose/features/player/presentation/widgets/bar/volume_controls.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

/// Volume and output of the current track (compact Audio tab).
class FullPlayerAudioSection extends ConsumerWidget {
  const FullPlayerAudioSection({
    required this.audio,
    required this.platform,
    required this.track,
    required this.onOutputPressed,
    super.key,
  });

  final AudioState audio;
  final PlatformState platform;
  final Track? track;
  final VoidCallback onOutputPressed;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final PlayerController controller = ref.read(playerControllerProvider);
    final String? spec = specChipLabel(l10n, track, platform.streamInfo);
    return ListView(
      padding: const EdgeInsets.symmetric(vertical: 8),
      children: <Widget>[
        Padding(
          padding: const EdgeInsets.symmetric(horizontal: 16),
          child: Row(
            children: <Widget>[
              Expanded(
                child: Text(
                  l10n.playerVolume,
                  style: Theme.of(context).textTheme.titleSmall,
                ),
              ),
              VolumeControls(
                volume: audio.volume,
                muted: audio.muted,
                onMutePressed: () => controller.toggleMute().ignore(),
                onVolumeChanged: (double v) => controller.setVolume(v).ignore(),
              ),
            ],
          ),
        ),
        Padding(
          padding: const EdgeInsets.fromLTRB(16, 8, 16, 8),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: <Widget>[
              Text(
                l10n.outputChipTooltip,
                style: Theme.of(context).textTheme.bodyMedium,
              ),
              const SizedBox(height: 8),
              Wrap(
                spacing: 8,
                runSpacing: 8,
                children: <Widget>[
                  OutputChip(
                    status: platform.directStatus,
                    audioKind: audio.bitPerfectKind,
                    streamInfo: platform.streamInfo,
                    onPressed: onOutputPressed,
                  ),
                  if (spec != null) StreamSpecChip(label: spec),
                ],
              ),
              const SizedBox(height: 16),
              FilledButton.tonal(
                onPressed: onOutputPressed,
                child: Text(l10n.audioPanelOpenSettings),
              ),
            ],
          ),
        ),
      ],
    );
  }
}
