/// The full-player route (S11, UX_SPEC §4.7, WP5.3).
///
/// On Compact/Medium the full player is a route (the shell's rail and
/// player bar are gone); on wide windows the shell shows the same wide
/// layout as a content layer instead (UX-D7) and this route is only
/// reached directly (deep link, the shot harness). The body adapts by
/// width either way. Opening tab: the controller's last tab (default
/// Playing on Compact, UX-D21) — the shell sets it before navigating, and
/// `Q`/`L` switch it while the route is up (§9.2).
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:azurose/features/player/application/current_cover_controller.dart';
import 'package:azurose/features/player/presentation/layouts/full_player_compact_layout.dart';
import 'package:azurose/features/player/presentation/layouts/full_player_wide_layout.dart';
import 'package:azurose/features/settings/settings.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';

/// The full-screen player route.
class FullPlayerPage extends ConsumerWidget {
  const FullPlayerPage({super.key});

  void _close(BuildContext context) {
    if (context.canPop()) {
      context.pop();
    } else {
      context.go('/library');
    }
  }

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final AppSnapshot? snapshot = ref.watch(snapshotProvider);
    final Track? track = snapshot?.playback.current;
    final String? coverPath = ref.watch(currentCoverProvider);
    final bool wide = MediaQuery.sizeOf(context).width >= 840;
    if (snapshot == null) {
      // Loading (§8.2): a thin progress line, no page spinner.
      return const Scaffold(
        body: Column(children: <Widget>[LinearProgressIndicator()]),
      );
    }
    if (wide) {
      // The wide layout carries its own header (UX-D7 layer framing);
      // an AppBar here would duplicate its title and close button.
      return Scaffold(
        body: FullPlayerWideLayout(
          playback: snapshot.playback,
          queue: snapshot.queue,
          audio: snapshot.audio,
          platform: snapshot.platform,
          coverPath: coverPath,
          onClose: () => _close(context),
          onAudioPressed: () => context.go(SettingsRoutes.settings),
        ),
      );
    }
    return Scaffold(
      appBar: AppBar(
        leading: IconButton(
          icon: const Icon(AzuroseIcons.close),
          tooltip: l10n.playerCloseFull,
          onPressed: () => _close(context),
        ),
        title: Text(
          track == null ? l10n.playerNothingPlaying : l10n.queueNowPlaying,
        ),
      ),
      body: FullPlayerCompactLayout(
        playback: snapshot.playback,
        queue: snapshot.queue,
        audio: snapshot.audio,
        platform: snapshot.platform,
        coverPath: coverPath,
        onClose: () => _close(context),
        onAudioPressed: () => context.go(SettingsRoutes.settings),
      ),
    );
  }
}
