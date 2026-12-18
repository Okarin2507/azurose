/// The top-level destinations, in UX_SPEC §2.1 order, and the location ↔ index mapping.
///
/// The compact `NavigationBar` keeps five destinations, Search included. When
/// YouTube Music is enabled (D-30, P10 `WP10.2c`) slot 4 swaps from Stats to
/// **YT Music**; Stats stays reachable through the Library compact header
/// action button (Compose `Navigation.kt` parity). The desktop `NavigationRail`
/// shows only [railDestinationPaths]: on desktop the title-bar search field is
/// the Search entry point (WP5.19a), and P10 adds YTM there separately.
library;

import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:azurose_ui/adaptive/adaptive_scaffold.dart';
import 'package:material_ui/material_ui.dart';

/// The route of each compact-bar destination with YTM off, in the same order
/// as [buildDestinations]. Shortcuts (`Ctrl+1…5`) index into this list.
const List<String> destinationPaths = <String>[
  '/library',
  '/playlists',
  '/search',
  '/stats',
  '/settings',
];

/// The YouTube Music destination route (replaces slot 4 when enabled, P10).
const String ytmDestinationPath = '/ytm';

/// The compact-bar paths for the active feature set.
List<String> destinationPathsFor({required bool ytmEnabled}) => ytmEnabled
    ? const <String>['/library', '/playlists', '/search', ytmDestinationPath, '/settings']
    : destinationPaths;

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

/// The five destinations for the compact bar, localised. With [ytmEnabled]
/// slot 4 is YT Music instead of Stats (D-30).
List<AdaptiveDestination> buildDestinations(
  AppLocalizations l10n, {
  bool ytmEnabled = false,
}) => <AdaptiveDestination>[
  _destination(AzuroseIcons.libraryMusic, l10n.navLibrary),
  _destination(AzuroseIcons.queueMusic, l10n.navPlaylists),
  _destination(AzuroseIcons.search, l10n.navSearch),
  ytmEnabled
      ? _destination(AzuroseIcons.playlistPlay, l10n.navYtMusic)
      : _destination(AzuroseIcons.history, l10n.navStats),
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
int destinationIndexFor(String location, {bool ytmEnabled = false}) {
  final List<String> paths = destinationPathsFor(ytmEnabled: ytmEnabled);
  for (int i = 0; i < paths.length; i++) {
    final String path = paths[i];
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
