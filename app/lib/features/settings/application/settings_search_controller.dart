/// Settings search and visibility helpers over the catalogue (split out of
/// `settings_catalog_controller.dart` for the file-size rule, §3.8 Dart rule 3): which
/// rows and groups render for a host, and how a query matches a row's text.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/platform/capabilities.dart';
import 'package:azurose/features/settings/application/settings_catalog_controller.dart';

/// The rows of [group] that render for this host, in catalogue order.
List<SettingsRowDef> visibleRows(
  SettingsGroupId group,
  PlatformCapabilities capabilities,
  PlatformState platform,
) => settingsCatalog
    .where(
      (SettingsRowDef row) =>
          row.group == group && row.visible(capabilities, platform),
    )
    .toList(growable: false);

/// The groups with at least one visible row, in catalogue order.
List<SettingsGroupId> visibleGroups(
  PlatformCapabilities capabilities,
  PlatformState platform,
) => SettingsGroupId.values
    .where(
      (SettingsGroupId group) => settingsCatalog.any(
        (SettingsRowDef row) =>
            row.group == group && row.visible(capabilities, platform),
      ),
    )
    .toList(growable: false);

/// Whether [row] renders for this host.
bool rowVisible(
  SettingsRowDef row,
  PlatformCapabilities capabilities,
  PlatformState platform,
) => row.visible(capabilities, platform);

/// Normalizes text for search matching: lowercase, trimmed, single-spaced.
String normalizeSettingsSearchText(String text) =>
    text.toLowerCase().trim().replaceAll(RegExp(r'\s+'), ' ');

/// Whether [query] matches a row whose combined title, description, group title and
/// keywords are [haystack]: every query word must appear (UX_SPEC §4.8: the index is the
/// ARB label, description and a keyword list per row, in Dart, no engine call).
bool settingsQueryMatches(String query, String haystack) {
  final String normalizedQuery = normalizeSettingsSearchText(query);
  if (normalizedQuery.isEmpty) {
    return false;
  }
  final String normalizedHaystack = normalizeSettingsSearchText(haystack);
  return normalizedQuery
      .split(' ')
      .every((String word) => normalizedHaystack.contains(word));
}
