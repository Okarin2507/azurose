/// The S7 smart-playlist editor (WP5.6, UX_SPEC §4.4): name, match all/any, a rule list, order
/// and limit.
///
/// Save stays enabled: an empty name does not save, it shows "Enter a name" and focuses the field
/// (the spec rejects a disabled Create for giving no reason). The engine evaluates the rules, so
/// the dialog sends the engine's field/op vocabulary (core `SmartPlaylists::FIELDS`).
library;

import 'package:azurose/core/actions/catalogue_commands.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/features/playlists/presentation/widgets/smart_rule_row.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

/// One rule field the editor offers: its engine key, label and allowed operators.
Future<void> showSmartPlaylistDialog(
  BuildContext context, {
  SmartPlaylistData? existing,
}) {
  final Widget body = SmartPlaylistDialog(existing: existing);
  if (MediaQuery.sizeOf(context).width < 600) {
    return showDialog<void>(
      context: context,
      builder: (BuildContext dialogContext) => Dialog.fullscreen(child: body),
    );
  }
  return showDialog<void>(
    context: context,
    builder: (BuildContext dialogContext) => Dialog(
      child: ConstrainedBox(
        constraints: const BoxConstraints(maxWidth: 700, maxHeight: 780),
        child: body,
      ),
    ),
  );
}

/// The editor's content.
class SmartPlaylistDialog extends ConsumerStatefulWidget {
  const SmartPlaylistDialog({this.existing, super.key});

  final SmartPlaylistData? existing;

  @override
  ConsumerState<SmartPlaylistDialog> createState() =>
      _SmartPlaylistDialogState();
}

class _SmartPlaylistDialogState extends ConsumerState<SmartPlaylistDialog> {
  late final TextEditingController _name = TextEditingController(
    text: widget.existing?.name ?? '',
  );
  late final TextEditingController _limit = TextEditingController(
    text: (widget.existing?.limit ?? 0) > 0 ? '${widget.existing!.limit}' : '',
  );
  final FocusNode _nameFocus = FocusNode();
  late bool _matchAll = widget.existing?.matchAll ?? true;
  late String _sort = widget.existing?.sort ?? 'album';
  late final List<SmartRuleData> _rules =
      widget.existing?.rules.toList(growable: true) ??
      <SmartRuleData>[
        const SmartRuleData(field: 'artist', op: 'contains', value: ''),
      ];
  String? _nameError;

  @override
  void dispose() {
    _name.dispose();
    _limit.dispose();
    _nameFocus.dispose();
    super.dispose();
  }

  Future<void> _save() async {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final String name = _name.text.trim();
    if (name.isEmpty) {
      setState(() => _nameError = l10n.smartNameRequired);
      _nameFocus.requestFocus();
      return;
    }
    final int limit = int.tryParse(_limit.text.trim()) ?? 0;
    final SmartPlaylistData playlist = SmartPlaylistData(
      id: widget.existing?.id ?? 0,
      name: name,
      matchAll: _matchAll,
      rules: _rules
          .where(
            (SmartRuleData rule) =>
                !smartOpTakesValue(rule.op) || rule.value.trim().isNotEmpty,
          )
          .toList(growable: false),
      sort: _sort,
      limit: limit < 0 ? 0 : limit,
    );
    final bool ok = await ref
        .read(catalogueCommandsProvider)
        .saveSmartPlaylist(playlist);
    if (!mounted) {
      return;
    }
    if (ok) {
      Navigator.of(context).pop();
    }
  }

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final ThemeData theme = Theme.of(context);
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
                    widget.existing == null
                        ? l10n.smartEditorNew
                        : l10n.smartEditorEdit,
                    style: theme.textTheme.titleLarge,
                  ),
                ),
                IconButton(
                  icon: const Icon(AzuroseIcons.close),
                  tooltip: l10n.commonClose,
                  onPressed: () => Navigator.of(context).pop(),
                ),
              ],
            ),
            Flexible(
              child: SingleChildScrollView(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: <Widget>[
                    TextField(
                      controller: _name,
                      focusNode: _nameFocus,
                      decoration: InputDecoration(
                        labelText: l10n.smartName,
                        errorText: _nameError,
                      ),
                      onChanged: (_) {
                        if (_nameError != null) {
                          setState(() => _nameError = null);
                        }
                      },
                    ),
                    const SizedBox(height: 12),
                    Wrap(
                      spacing: 12,
                      runSpacing: 8,
                      crossAxisAlignment: WrapCrossAlignment.center,
                      children: <Widget>[
                        Text(l10n.smartMatch),
                        SegmentedButton<bool>(
                          segments: <ButtonSegment<bool>>[
                            ButtonSegment<bool>(
                              value: true,
                              label: Text(l10n.smartMatchAll),
                            ),
                            ButtonSegment<bool>(
                              value: false,
                              label: Text(l10n.smartMatchAny),
                            ),
                          ],
                          selected: <bool>{_matchAll},
                          onSelectionChanged: (Set<bool> value) =>
                              setState(() => _matchAll = value.single),
                        ),
                        Text(l10n.smartMatchSuffix),
                      ],
                    ),
                    const SizedBox(height: 8),
                    for (int i = 0; i < _rules.length; i++)
                      SmartRuleRow(
                        key: ValueKey<int>(i),
                        rule: _rules[i],
                        onChanged: (SmartRuleData rule) =>
                            setState(() => _rules[i] = rule),
                        onRemove: () => setState(() => _rules.removeAt(i)),
                      ),
                    Align(
                      alignment: Alignment.centerLeft,
                      child: TextButton.icon(
                        icon: const Icon(AzuroseIcons.add),
                        label: Text(l10n.smartAddRule),
                        onPressed: () => setState(
                          () => _rules.add(
                            const SmartRuleData(
                              field: 'artist',
                              op: 'contains',
                              value: '',
                            ),
                          ),
                        ),
                      ),
                    ),
                    const SizedBox(height: 12),
                    LayoutBuilder(
                      builder:
                          (BuildContext context, BoxConstraints constraints) {
                            final Widget order = DropdownMenu<String>(
                              key: ValueKey<String>('sort-$_sort'),
                              initialSelection: _sort,
                              label: Text(l10n.smartOrder),
                              width: constraints.maxWidth < 560
                                  ? constraints.maxWidth
                                  : 240,
                              dropdownMenuEntries: <DropdownMenuEntry<String>>[
                                for (final (
                                      String key,
                                      String Function(AppLocalizations) label,
                                    )
                                    in smartSortDefs)
                                  DropdownMenuEntry<String>(
                                    value: key,
                                    label: label(l10n),
                                  ),
                              ],
                              onSelected: (String? value) {
                                if (value != null) {
                                  setState(() => _sort = value);
                                }
                              },
                            );
                            final Widget limit = TextField(
                              controller: _limit,
                              keyboardType: TextInputType.number,
                              decoration: InputDecoration(
                                labelText: l10n.smartLimit,
                                hintText: l10n.smartLimitNone,
                              ),
                            );
                            if (constraints.maxWidth < 560) {
                              return Column(
                                crossAxisAlignment: CrossAxisAlignment.stretch,
                                children: <Widget>[
                                  order,
                                  const SizedBox(height: 8),
                                  limit,
                                ],
                              );
                            }
                            return Row(
                              children: <Widget>[
                                Expanded(child: order),
                                const SizedBox(width: 16),
                                Expanded(child: limit),
                              ],
                            );
                          },
                    ),
                  ],
                ),
              ),
            ),
            const SizedBox(height: 12),
            OverflowBar(
              alignment: MainAxisAlignment.end,
              overflowAlignment: OverflowBarAlignment.end,
              children: <Widget>[
                TextButton(
                  onPressed: () => Navigator.of(context).pop(),
                  child: Text(l10n.commonCancel),
                ),
                const SizedBox(width: 8),
                FilledButton(
                  onPressed: _save,
                  child: Text(
                    widget.existing == null
                        ? l10n.commonCreate
                        : l10n.commonSave,
                  ),
                ),
              ],
            ),
          ],
        ),
      ),
    );
  }
}

/// One editable rule row.
