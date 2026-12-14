/// The wide full player as a shell layer (WP5.3, UX_SPEC §4.7, UX-D7).
///
/// Entry widget for the shell: on Expanded/Large windows the full player
/// replaces the content area (the rail and title bar stay, the player bar
/// hides — the shell owns that), never the whole window. It renders the
/// wide layout on a tonal `surface` (no blur, §3.6/§7.3) while
/// `fullPlayerProvider.layerOpen` holds; the shell only mounts it then.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:azurose/features/player/application/current_cover_controller.dart';
import 'package:azurose/features/player/application/full_player_controller.dart';
import 'package:azurose/features/player/presentation/layouts/full_player_wide_layout.dart';
import 'package:azurose/features/settings/settings.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';

/// The content-area full-player layer for wide windows.
class FullPlayerLayer extends ConsumerWidget {
  const FullPlayerLayer({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final ColorScheme scheme = Theme.of(context).colorScheme;
    // Select like the player bar (review nit), never the whole snapshot.
    final ({
      PlaybackState playback,
      QueueState queue,
      AudioState audio,
      PlatformState platform,
    })?
    selected = ref.watch(
      projectionProvider.select((ProjectionState s) {
        final AppSnapshot? snapshot = s.snapshot;
        return snapshot == null
            ? null
            : (
                playback: snapshot.playback,
                queue: snapshot.queue,
                audio: snapshot.audio,
                platform: snapshot.platform,
              );
      }),
    );
    if (selected == null) {
      // No snapshot yet (§8.2: a thin progress line, no page spinner).
      return Material(
        color: scheme.surface,
        child: const Column(children: <Widget>[LinearProgressIndicator()]),
      );
    }
    final String? coverPath = ref.watch(currentCoverProvider);
    return Material(
      color: scheme.surface,
      child: FullPlayerWideLayout(
        playback: selected.playback,
        queue: selected.queue,
        audio: selected.audio,
        platform: selected.platform,
        coverPath: coverPath,
        onClose: () => ref.read(fullPlayerProvider.notifier).closeLayer(),
        // Settings → Audio output (WP5.5, `audio` slug). Explicit close
        // first (round 2, fix 4): already sitting on that page, the
        // `go` changes no location and the router listener never fires.
        onAudioPressed: () {
          ref.read(fullPlayerProvider.notifier).closeLayer();
          context.go(SettingsRoutes.group('audio'));
        },
      ),
    );
  }
}
