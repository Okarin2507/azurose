/// The shell (S1, UX_SPEC §2.2, §4.1): adaptive navigation, the page, and the player bar.
///
/// `AdaptiveScaffold` (from `azurose_ui`) picks the official navigation component for the window
/// size class and keeps the page's state across a resize. The shell puts the persistent player
/// bar in its full-width bottom slot, below the page *and* the rail, so music is always one action
/// away (§3.7 principle 1, UX_SPEC §2.4).
library;

import 'package:azurose/app/shell/destinations.dart';
import 'package:azurose/core/actions/snackbar_host.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:azurose/core/util/state_message.dart';
import 'package:azurose/features/player/player.dart';
import 'package:azurose_ui/adaptive/adaptive_scaffold.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';

/// The composition shell around every destination.
class AppShell extends ConsumerWidget {
  const AppShell({required this.location, required this.child, super.key});

  /// The current location, used to highlight the destination.
  final String location;

  /// The routed page.
  final Widget child;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final ProjectionState projection = ref.watch(projectionProvider);
    // The bridge stream broke or the engine crashed: one official state surface with a retry
    // (which re-subscribes; every subscription starts with a fresh snapshot). A clean shutdown is
    // `engineStopped`, not a failure, and the app is about to exit.
    if (projection.status == ProjectionStatus.stopped) {
      // The engine stopped before a snapshot arrived: there is nothing to draw while the
      // shutdown observer closes the process.
      return const Scaffold(body: SizedBox.shrink());
    }
    if (projection.status == ProjectionStatus.failed) {
      return Scaffold(
        body: StateMessage(
          icon: AzuroseIcons.close,
          title: l10n.engineDisconnected,
          body: l10n.engineDisconnectedHint,
          actionLabel: l10n.libraryRetry,
          onAction: () => ref.read(projectionProvider.notifier).reconnect(),
        ),
      );
    }
    final int selected = destinationIndexFor(location);
    final bool hasTrack = projection.snapshot?.playback.current != null;
    final bool compact = MediaQuery.sizeOf(context).width < 600;
    // The host is outside AdaptiveScaffold's Scaffold, so its inset includes
    // the compact NavigationBar (80 dp) as well as the 64 dp mini player or
    // the 88 dp desktop bar (UX_SPEC §10.4 rule 2).
    final double bottomInset = compact
        ? (hasTrack ? 152 : 88)
        : (hasTrack ? 96 : 8);
    return ActionSnackBarHost(
      bottomInset: bottomInset,
      child: AdaptiveScaffold(
        destinations: buildDestinations(l10n),
        selectedIndex: selected,
        onDestinationSelected: (int index) =>
            context.go(destinationPaths[index]),
        body: child,
        bottomBar: const PlayerBar(),
      ),
    );
  }
}
