/// Builds the rendered menu sections from catalogue definitions (WP5.0).
///
/// Only entries with support today (no `gap`) and a callback are kept, and the
/// group order of UX_SPEC §7.0 is preserved. A group with no visible entry is
/// omitted, so an empty divider never appears.
library;

import 'package:flutter/foundation.dart';

import 'package:azurose/core/actions/catalogue_action.dart';
import 'package:azurose/core/actions/catalogue_labels.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose_ui/widgets/action_menu.dart';

/// The menu sections for [definitions], in the spec's group order.
List<UiMenuSection> catalogueSections({
  required List<CatalogueAction> definitions,
  required AppLocalizations l10n,
  required Map<String, VoidCallback> callbacks,
}) {
  final Map<CatalogueGroup, List<UiMenuAction>> grouped =
      <CatalogueGroup, List<UiMenuAction>>{};
  for (final CatalogueAction definition in definitions) {
    // A gap entry stays in the catalogue and the tests, but no surface shows it.
    if (definition.gap != null) {
      continue;
    }
    final VoidCallback? callback = callbacks[definition.id];
    if (callback == null) {
      continue;
    }
    grouped
        .putIfAbsent(definition.group, () => <UiMenuAction>[])
        .add(
          UiMenuAction(
            id: definition.id,
            label: catalogueLabel(l10n, definition.labelKey),
            icon: definition.icon,
            shortcut: definition.shortcut,
            danger: definition.group == CatalogueGroup.danger,
            onSelected: callback,
          ),
        );
  }
  return <UiMenuSection>[
    for (final CatalogueGroup group in CatalogueGroup.values)
      if (grouped[group]?.isNotEmpty ?? false)
        UiMenuSection(
          actions: grouped[group]!,
          danger: group == CatalogueGroup.danger,
        ),
  ];
}

/// The ids the menu would show, for tests and the shortcuts sheet.
List<String> visibleCatalogueIds({
  required List<CatalogueAction> definitions,
  required Set<String> callbacks,
}) => <String>[
  for (final CatalogueAction definition in definitions)
    if (definition.gap == null && callbacks.contains(definition.id))
      definition.id,
];
