/// The shell (S1, UX_SPEC §2.2, §4.1): adaptive navigation, the page, and the player bar.
///
/// `AdaptiveScaffold` (from `azurose_ui`) picks the official navigation component for the window
/// size class and keeps the page's state across a resize. The shell puts the persistent player
/// bar in its full-width bottom slot, below the page *and* the rail, so music is always one action
/// away (§3.7 principle 1, UX_SPEC §2.4).
library;

import 'package:azurose/app/shell/destinations.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/features/player/player.dart';
import 'package:azurose_ui/adaptive/adaptive_scaffold.dart';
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
    final int selected = destinationIndexFor(location);
    return AdaptiveScaffold(
      destinations: buildDestinations(l10n),
      selectedIndex: selected,
      onDestinationSelected: (int index) => context.go(destinationPaths[index]),
      body: child,
      bottomBar: const PlayerBar(),
    );
  }
}
