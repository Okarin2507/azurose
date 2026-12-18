/// The top-level destinations, in UX_SPEC §2.1 order, and the location ↔ index mapping.
///
/// The compact `NavigationBar` keeps all five destinations, Search included.
/// The desktop `NavigationRail` shows only [railDestinationPaths]: on desktop
/// the title-bar search field is the Search entry point, so a rail Search tab
/// would duplicate it (WP5.19a). Names, icons and order never diverge between
/// the two lists (§3.7 principle 2) — the rail list is the bar list without
/// Search, and the selected icon is the filled glyph (`fill: 1`; the bundled
/// Material Symbols font preserves the variable FILL axis) everywhere.
library;

import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:azurose_ui/adaptive/adaptive_scaffold.dart';
import 'package:material_ui/material_ui.dart';

/// The route of each compact-bar destination, in the same order as
/// [buildDestinations]. Shortcuts (`Ctrl+1…5`) index into this list.
const List<String> destinationPaths = <String>[
  '/library',
  '/playlists',
  '/search',
  '/stats',
  '/settings',
];

/// The route of each desktop-rail destination, in the same order as
/// [buildRailDestinations] (no `/search`: the title-bar field owns it).
const List<String> railDestinationPaths = <String>[
  '/library',
  '/playlists',
  '/stats',
  '/settings',
];

/// One destination: the outline glyph at rest, the filled glyph
/// (`fill: 1`) when selected.
AdaptiveDestination _destination(IconData icon, String label) =>
    AdaptiveDestination(
      icon: Icon(icon),
      selectedIcon: Icon(icon, fill: 1),
      label: label,
    );

/// The five destinations for the compact bar, localised.
List<AdaptiveDestination> buildDestinations(AppLocalizations l10n) =>
    <AdaptiveDestination>[
      _destination(AzuroseIcons.libraryMusic, l10n.navLibrary),
      _destination(AzuroseIcons.queueMusic, l10n.navPlaylists),
      _destination(AzuroseIcons.search, l10n.navSearch),
      _destination(AzuroseIcons.history, l10n.navStats),
      _destination(AzuroseIcons.settings, l10n.navSettings),
    ];

/// The four destinations for the desktop rail, localised (no Search).
List<AdaptiveDestination> buildRailDestinations(AppLocalizations l10n) =>
    <AdaptiveDestination>[
      _destination(AzuroseIcons.libraryMusic, l10n.navLibrary),
      _destination(AzuroseIcons.queueMusic, l10n.navPlaylists),
      _destination(AzuroseIcons.history, l10n.navStats),
      _destination(AzuroseIcons.settings, l10n.navSettings),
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

/// The rail index for [location], or null when the route has no rail item
/// (`/search` on desktop, where the title-bar field carries the highlight).
int? railDestinationIndexFor(String location) {
  for (int i = 0; i < railDestinationPaths.length; i++) {
    final String path = railDestinationPaths[i];
    if (location == path || location.startsWith('$path/')) {
      return i;
    }
  }
  return null;
}
