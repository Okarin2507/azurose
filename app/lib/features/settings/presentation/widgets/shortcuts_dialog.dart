/// The O10 keyboard shortcuts sheet (WP5.6): the one searchable list of every §9 binding.
///
/// It renders the same `aboutShortcutRows` data the About page shows, so the `?` sheet and the
/// reference table can never disagree. Key combinations stay data; every action name is ARB.
library;

import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/features/settings/application/about_shortcuts_controller.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:material_ui/material_ui.dart';

/// Opens the shortcuts sheet; full screen on Compact (O10).
Future<void> showShortcutsDialog(BuildContext context) {
  final bool compact = MediaQuery.sizeOf(context).width < 600;
  return showDialog<void>(
    context: context,
    builder: (BuildContext dialogContext) => compact
        ? const Dialog.fullscreen(child: ShortcutsDialog())
        : Dialog(
            child: ConstrainedBox(
              constraints: const BoxConstraints(maxWidth: 720, maxHeight: 760),
              child: const ShortcutsDialog(),
            ),
          ),
  );
}

/// The sheet's content.
class ShortcutsDialog extends StatefulWidget {
  const ShortcutsDialog({super.key});

  @override
  State<ShortcutsDialog> createState() => _ShortcutsDialogState();
}

class _ShortcutsDialogState extends State<ShortcutsDialog> {
  final TextEditingController _search = TextEditingController();

  @override
  void dispose() {
    _search.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final TextTheme text = Theme.of(context).textTheme;
    final String query = _search.text.trim().toLowerCase();
    String sectionTitle(ShortcutSection section) => switch (section) {
      ShortcutSection.global => l10n.settingsShortcutsGlobal,
      ShortcutSection.playback => l10n.settingsShortcutsPlayback,
      ShortcutSection.lists => l10n.settingsShortcutsLists,
    };
    bool matches(ShortcutRowDef row) =>
        query.isEmpty ||
        row.keys.toLowerCase().contains(query) ||
        row.label(l10n).toLowerCase().contains(query);
    return SafeArea(
      child: Padding(
        padding: const EdgeInsets.fromLTRB(20, 12, 20, 16),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: <Widget>[
            Row(
              children: <Widget>[
                Expanded(
                  child: Text(
                    l10n.shortcutsDialogTitle,
                    style: text.titleLarge,
                  ),
                ),
                IconButton(
                  icon: const Icon(AzuroseIcons.close),
                  tooltip: l10n.commonClose,
                  onPressed: () => Navigator.of(context).pop(),
                ),
              ],
            ),
            TextField(
              controller: _search,
              autofocus: true,
              decoration: InputDecoration(
                prefixIcon: const Icon(AzuroseIcons.search),
                hintText: l10n.shortcutsSearch,
              ),
              onChanged: (_) => setState(() {}),
            ),
            const SizedBox(height: 8),
            Flexible(
              child: Builder(
                builder: (BuildContext context) {
                  final List<ShortcutRowDef> rows = aboutShortcutRows
                      .where(matches)
                      .toList(growable: false);
                  if (rows.isEmpty) {
                    return Center(child: Text(l10n.shortcutsNoMatches));
                  }
                  return ListView(
                    children: <Widget>[
                      for (final ShortcutSection section
                          in ShortcutSection.values)
                        if (rows.any(
                          (ShortcutRowDef row) => row.section == section,
                        )) ...<Widget>[
                          Padding(
                            padding: const EdgeInsets.fromLTRB(0, 12, 0, 4),
                            child: Text(
                              sectionTitle(section),
                              style: text.titleSmall,
                            ),
                          ),
                          for (final ShortcutRowDef row in rows.where(
                            (ShortcutRowDef row) => row.section == section,
                          ))
                            Padding(
                              padding: const EdgeInsets.symmetric(vertical: 3),
                              child: Row(
                                crossAxisAlignment: CrossAxisAlignment.start,
                                children: <Widget>[
                                  SizedBox(
                                    width:
                                        MediaQuery.sizeOf(context).width < 600
                                        ? 140
                                        : 240,
                                    child: Text(
                                      row.keys,
                                      style: text.labelLarge,
                                    ),
                                  ),
                                  const SizedBox(width: 12),
                                  Expanded(child: Text(row.label(l10n))),
                                ],
                              ),
                            ),
                        ],
                    ],
                  );
                },
              ),
            ),
          ],
        ),
      ),
    );
  }
}
