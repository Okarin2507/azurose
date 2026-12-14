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
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

/// One rule field the editor offers: its engine key, label and allowed operators.
final class SmartFieldDef {
  const SmartFieldDef(this.key, this.label, this.ops);

  final String key;
  final String Function(AppLocalizations l10n) label;
  final List<String> ops;
}

/// The engine's rule fields in their menu order.
const List<SmartFieldDef> smartFieldDefs = <SmartFieldDef>[
  SmartFieldDef('title', smartFieldTitleLabel, <String>[
    'contains',
    'not_contains',
    'is',
  ]),
  SmartFieldDef('artist', smartFieldArtistLabel, <String>[
    'contains',
    'not_contains',
    'is',
  ]),
  SmartFieldDef('album', smartFieldAlbumLabel, <String>[
    'contains',
    'not_contains',
    'is',
  ]),
  SmartFieldDef('codec', smartFieldCodecLabel, <String>['is', 'is_not']),
  SmartFieldDef('bits', smartFieldBitsLabel, <String>['gte', 'lte', 'eq']),
  SmartFieldDef('rate', smartFieldRateLabel, <String>['gte', 'lte', 'eq']),
  SmartFieldDef('year', smartFieldYearLabel, <String>['gte', 'lte', 'eq']),
  SmartFieldDef('duration', smartFieldDurationLabel, <String>['gte', 'lte']),
  SmartFieldDef('plays', smartFieldPlaysLabel, <String>['gte', 'lte', 'eq']),
  SmartFieldDef('played', smartFieldPlayedLabel, <String>[
    'within',
    'not_within',
    'never',
  ]),
  SmartFieldDef('added', smartFieldAddedLabel, <String>[
    'within',
    'not_within',
  ]),
  SmartFieldDef('liked', smartFieldLikedLabel, <String>['yes', 'no']),
];

/// The engine's sort keys with their menu labels.
const List<(String, String Function(AppLocalizations))> smartSortDefs =
    <(String, String Function(AppLocalizations))>[
      ('album', smartSortAlbumLabel),
      ('added_desc', smartSortAddedLabel),
      ('plays_desc', smartSortPlaysLabel),
      ('played_desc', smartSortPlayedLabel),
      ('title', smartSortTitleLabel),
      ('random', smartSortRandomLabel),
    ];

/// Opens the S7 editor; [existing] null creates, otherwise edits in place.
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
          .where((SmartRuleData rule) => rule.value.trim().isNotEmpty)
          .toList(growable: false),
      sort: _sort,
      limit: limit < 0 ? 0 : limit,
    );
    final bool ok = await ref
        .read(catalogueCommandsProvider)
        .saveSmartPlaylist(playlist)
        .then((_) => true);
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
                    Row(
                      children: <Widget>[
                        Text(l10n.smartMatch),
                        const SizedBox(width: 12),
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
                        const SizedBox(width: 12),
                        Text(l10n.smartMatchSuffix),
                      ],
                    ),
                    const SizedBox(height: 8),
                    for (int i = 0; i < _rules.length; i++)
                      _RuleRow(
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
                    Row(
                      children: <Widget>[
                        Expanded(
                          child: DropdownMenu<String>(
                            key: ValueKey<String>('sort-$_sort'),
                            initialSelection: _sort,
                            label: Text(l10n.smartOrder),
                            width: 240,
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
                          ),
                        ),
                        const SizedBox(width: 16),
                        Expanded(
                          child: TextField(
                            controller: _limit,
                            keyboardType: TextInputType.number,
                            decoration: InputDecoration(
                              labelText: l10n.smartLimit,
                              hintText: l10n.smartLimitNone,
                            ),
                          ),
                        ),
                      ],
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
class _RuleRow extends StatefulWidget {
  const _RuleRow({
    required this.rule,
    required this.onChanged,
    required this.onRemove,
    super.key,
  });

  final SmartRuleData rule;
  final ValueChanged<SmartRuleData> onChanged;
  final VoidCallback onRemove;

  @override
  State<_RuleRow> createState() => _RuleRowState();
}

class _RuleRowState extends State<_RuleRow> {
  late final TextEditingController _value = TextEditingController(
    text: widget.rule.value,
  );

  @override
  void didUpdateWidget(_RuleRow oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (widget.rule.value != _value.text) {
      _value.text = widget.rule.value;
    }
  }

  @override
  void dispose() {
    _value.dispose();
    super.dispose();
  }

  SmartFieldDef get _field => smartFieldDefs.firstWhere(
    (SmartFieldDef field) => field.key == widget.rule.field,
    orElse: () => smartFieldDefs.first,
  );

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    return Padding(
      padding: const EdgeInsets.only(bottom: 8),
      child: Row(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: <Widget>[
          DropdownMenu<String>(
            key: ValueKey<String>('field-${widget.rule.field}'),
            initialSelection: _field.key,
            width: 150,
            dropdownMenuEntries: <DropdownMenuEntry<String>>[
              for (final SmartFieldDef field in smartFieldDefs)
                DropdownMenuEntry<String>(
                  value: field.key,
                  label: field.label(l10n),
                ),
            ],
            onSelected: (String? value) {
              if (value == null) {
                return;
              }
              final SmartFieldDef next = smartFieldDefs.firstWhere(
                (SmartFieldDef field) => field.key == value,
              );
              widget.onChanged(
                widget.rule.copyWith(field: value, op: next.ops.first),
              );
            },
          ),
          const SizedBox(width: 8),
          DropdownMenu<String>(
            key: ValueKey<String>('op-${widget.rule.field}-${widget.rule.op}'),
            initialSelection: _field.ops.contains(widget.rule.op)
                ? widget.rule.op
                : _field.ops.first,
            width: 150,
            dropdownMenuEntries: <DropdownMenuEntry<String>>[
              for (final String op in _field.ops)
                DropdownMenuEntry<String>(
                  value: op,
                  label: smartOpLabel(l10n, op),
                ),
            ],
            onSelected: (String? value) {
              if (value != null) {
                widget.onChanged(widget.rule.copyWith(op: value));
              }
            },
          ),
          const SizedBox(width: 8),
          Expanded(
            child: TextField(
              controller: _value,
              decoration: InputDecoration(labelText: l10n.smartRuleValue),
              onChanged: (String value) =>
                  widget.onChanged(widget.rule.copyWith(value: value)),
            ),
          ),
          IconButton(
            icon: const Icon(AzuroseIcons.close),
            tooltip: l10n.smartRemoveRule,
            onPressed: widget.onRemove,
          ),
        ],
      ),
    );
  }
}

/// One localized operator label.
String smartOpLabel(AppLocalizations l10n, String op) => switch (op) {
  'contains' => l10n.smartOpContains,
  'not_contains' => l10n.smartOpNotContains,
  'is' => l10n.smartOpIs,
  'is_not' => l10n.smartOpIsNot,
  'gte' => l10n.smartOpGte,
  'lte' => l10n.smartOpLte,
  'eq' => l10n.smartOpEq,
  'within' => l10n.smartOpWithin,
  'not_within' => l10n.smartOpNotWithin,
  'never' => l10n.smartOpNever,
  'yes' => l10n.smartOpYes,
  'no' => l10n.smartOpNo,
  _ => op,
};

String smartFieldTitleLabel(AppLocalizations l10n) => l10n.smartFieldTitle;
String smartFieldArtistLabel(AppLocalizations l10n) => l10n.smartFieldArtist;
String smartFieldAlbumLabel(AppLocalizations l10n) => l10n.smartFieldAlbum;
String smartFieldCodecLabel(AppLocalizations l10n) => l10n.smartFieldCodec;
String smartFieldBitsLabel(AppLocalizations l10n) => l10n.smartFieldBits;
String smartFieldRateLabel(AppLocalizations l10n) => l10n.smartFieldRate;
String smartFieldYearLabel(AppLocalizations l10n) => l10n.smartFieldYear;
String smartFieldDurationLabel(AppLocalizations l10n) =>
    l10n.smartFieldDuration;
String smartFieldPlaysLabel(AppLocalizations l10n) => l10n.smartFieldPlays;
String smartFieldPlayedLabel(AppLocalizations l10n) => l10n.smartFieldPlayed;
String smartFieldAddedLabel(AppLocalizations l10n) => l10n.smartFieldAdded;
String smartFieldLikedLabel(AppLocalizations l10n) => l10n.smartFieldLiked;
String smartSortAlbumLabel(AppLocalizations l10n) => l10n.smartSortAlbum;
String smartSortAddedLabel(AppLocalizations l10n) => l10n.smartSortAddedDesc;
String smartSortPlaysLabel(AppLocalizations l10n) => l10n.smartSortPlaysDesc;
String smartSortPlayedLabel(AppLocalizations l10n) => l10n.smartSortPlayedDesc;
String smartSortTitleLabel(AppLocalizations l10n) => l10n.smartSortTitle;
String smartSortRandomLabel(AppLocalizations l10n) => l10n.smartSortRandom;
