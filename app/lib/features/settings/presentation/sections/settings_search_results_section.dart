/// Settings search results (UX_SPEC §4.8): a flat list of the matching rows — the real
/// controls, not links — each prefixed by its group ("Playback · Crossfade"), replacing
/// the detail pane while the query is live.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose_ui/widgets/state_message.dart';
import 'package:azurose/features/settings/application/settings_catalog_controller.dart';
import 'package:azurose/features/settings/application/settings_row_text_controller.dart';
import 'package:azurose/features/settings/presentation/widgets/settings_group_section.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:material_ui/material_ui.dart';

/// The flat matching-rows list for one query.
class SettingsSearchResultsSection extends StatelessWidget {
  const SettingsSearchResultsSection({
    required this.rows,
    required this.query,
    required this.settings,
    super.key,
  });

  /// The visible catalogue rows matching [query], in catalogue order.
  final List<SettingsRowDef> rows;
  final String query;
  final AppSettings settings;

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    if (rows.isEmpty) {
      return StateMessage(
        icon: AzuroseIcons.search,
        title: l10n.settingsSearchNoResults(query),
      );
    }
    final TextTheme textTheme = Theme.of(context).textTheme;
    final ColorScheme scheme = Theme.of(context).colorScheme;
    return ListView(
      padding: const EdgeInsets.only(bottom: 24),
      scrollCacheExtent: const ScrollCacheExtent.pixels(640),
      children: <Widget>[
        for (final SettingsRowDef row in rows) ...<Widget>[
          Padding(
            padding: const EdgeInsets.fromLTRB(16, 16, 16, 0),
            child: Text(
              l10n.settingsSearchResultPrefix(
                settingsGroupTitle(l10n, row.group),
                settingsRowText(l10n, row.id).title,
              ),
              style: textTheme.labelLarge?.copyWith(
                color: scheme.onSurfaceVariant,
              ),
            ),
          ),
          SettingsGroupSection(
            group: row.group,
            settings: settings,
            onlyRowIds: <String>{row.id},
          ),
        ],
      ],
    );
  }
}
