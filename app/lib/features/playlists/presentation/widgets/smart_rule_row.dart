/// The S7 rule editor's data and one editable row (WP5.6, UX_SPEC §4.4).
///
/// Split out of `smart_playlist_dialog.dart` for the §3.8 size limit. The field/operator
/// vocabulary mirrors core's `SmartPlaylists::FIELDS`; value-less operators (`never`, `yes`,
/// `no`) hide their value field and still save.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:material_ui/material_ui.dart';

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

class SmartRuleRow extends StatefulWidget {
  const SmartRuleRow({
    required this.rule,
    required this.onChanged,
    required this.onRemove,
    super.key,
  });

  final SmartRuleData rule;
  final ValueChanged<SmartRuleData> onChanged;
  final VoidCallback onRemove;

  @override
  State<SmartRuleRow> createState() => _SmartRuleRowState();
}

class _SmartRuleRowState extends State<SmartRuleRow> {
  late final TextEditingController _value = TextEditingController(
    text: widget.rule.value,
  );

  @override
  void didUpdateWidget(SmartRuleRow oldWidget) {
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
    final bool takesValue = smartOpTakesValue(widget.rule.op);
    final Widget fieldMenu = DropdownMenu<String>(
      key: ValueKey<String>('field-${widget.rule.field}'),
      initialSelection: _field.key,
      width: 150,
      requestFocusOnTap: false,
      enableSearch: false,
      dropdownMenuEntries: <DropdownMenuEntry<String>>[
        for (final SmartFieldDef field in smartFieldDefs)
          DropdownMenuEntry<String>(value: field.key, label: field.label(l10n)),
      ],
      onSelected: (String? value) {
        if (value == null) {
          return;
        }
        final SmartFieldDef next = smartFieldDefs.firstWhere(
          (SmartFieldDef field) => field.key == value,
        );
        widget.onChanged(
          widget.rule.copyWith(field: value, op: next.ops.first, value: ''),
        );
      },
    );
    final Widget opMenu = DropdownMenu<String>(
      key: ValueKey<String>('op-${widget.rule.field}-${widget.rule.op}'),
      initialSelection: _field.ops.contains(widget.rule.op)
          ? widget.rule.op
          : _field.ops.first,
      width: 150,
      requestFocusOnTap: false,
      enableSearch: false,
      dropdownMenuEntries: <DropdownMenuEntry<String>>[
        for (final String op in _field.ops)
          DropdownMenuEntry<String>(value: op, label: smartOpLabel(l10n, op)),
      ],
      onSelected: (String? value) {
        if (value == null) {
          return;
        }
        widget.onChanged(
          widget.rule.copyWith(
            op: value,
            value: smartOpTakesValue(value) ? widget.rule.value : '',
          ),
        );
      },
    );
    final Widget? valueField = takesValue
        ? TextField(
            controller: _value,
            decoration: InputDecoration(labelText: l10n.smartRuleValue),
            onChanged: (String value) =>
                widget.onChanged(widget.rule.copyWith(value: value)),
          )
        : null;
    final Widget remove = IconButton(
      icon: const Icon(AzuroseIcons.close),
      tooltip: l10n.smartRemoveRule,
      onPressed: widget.onRemove,
    );
    return Padding(
      padding: const EdgeInsets.only(bottom: 8),
      child: LayoutBuilder(
        builder: (BuildContext context, BoxConstraints constraints) {
          if (constraints.maxWidth < 560) {
            return Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: <Widget>[
                Row(
                  children: <Widget>[
                    Expanded(child: fieldMenu),
                    const SizedBox(width: 8),
                    Expanded(child: opMenu),
                    remove,
                  ],
                ),
                ?valueField,
              ],
            );
          }
          return Row(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: <Widget>[
              fieldMenu,
              const SizedBox(width: 8),
              opMenu,
              const SizedBox(width: 8),
              Expanded(child: valueField ?? const SizedBox.shrink()),
              remove,
            ],
          );
        },
      ),
    );
  }
}

/// Whether an operator compares against a value; `never`, `yes` and `no` do not.
bool smartOpTakesValue(String op) => op != 'never' && op != 'yes' && op != 'no';

/// One rule set as a row subtitle: localized field and operator labels, and the value only for
/// operators that take one (`never`/`yes`/`no` have none).
String smartRulesSummary(AppLocalizations l10n, List<SmartRuleData> rules) =>
    rules
        .map((SmartRuleData rule) {
          final SmartFieldDef field = smartFieldDefs.firstWhere(
            (SmartFieldDef field) => field.key == rule.field,
            orElse: () => smartFieldDefs.first,
          );
          final String op = smartOpLabel(l10n, rule.op);
          return smartOpTakesValue(rule.op)
              ? '${field.label(l10n)} $op ${rule.value}'
              : '${field.label(l10n)} $op';
        })
        .join(' · ');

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
