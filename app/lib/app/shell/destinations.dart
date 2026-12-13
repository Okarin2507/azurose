/// The five destinations, in UX_SPEC §2.1 order, and the location ↔ index mapping.
///
/// The same list feeds the `NavigationBar` (compact) and the `NavigationRail` (medium and up), so
/// names, icons and order never diverge (§3.7 principle 2).
library;

import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:azurose_ui/adaptive/adaptive_scaffold.dart';
import 'package:material_ui/material_ui.dart';

/// The route of each destination, in the same order as [buildDestinations].
const List<String> destinationPaths = <String>[
  '/library',
  '/playlists',
  '/search',
  '/stats',
  '/settings',
];

/// The five destinations, localised.
List<AdaptiveDestination> buildDestinations(AppLocalizations l10n) =>
    <AdaptiveDestination>[
      AdaptiveDestination(
        icon: const Icon(AzuroseIcons.libraryMusic),
        selectedIcon: const Icon(AzuroseIcons.libraryMusic),
        label: l10n.navLibrary,
      ),
      AdaptiveDestination(
        icon: const Icon(AzuroseIcons.queueMusic),
        selectedIcon: const Icon(AzuroseIcons.queueMusic),
        label: l10n.navPlaylists,
      ),
      AdaptiveDestination(
        icon: const Icon(AzuroseIcons.search),
        selectedIcon: const Icon(AzuroseIcons.search),
        label: l10n.navSearch,
      ),
      AdaptiveDestination(
        icon: const Icon(AzuroseIcons.history),
        selectedIcon: const Icon(AzuroseIcons.history),
        label: l10n.navStats,
      ),
      AdaptiveDestination(
        icon: const Icon(AzuroseIcons.settings),
        selectedIcon: const Icon(AzuroseIcons.settings),
        label: l10n.navSettings,
      ),
    ];

/// The destination index for [location]; Library for anything unknown.
int destinationIndexFor(String location) {
  for (int i = 0; i < destinationPaths.length; i++) {
    final String path = destinationPaths[i];
    if (location == path || location.startsWith('$path/')) {
      return i;
    }
  }
  return 0;
}
