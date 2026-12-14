/// A settings switch row: title, one-line description and a [Switch] (UX_SPEC §4.8, §3.6:
/// settings rows are `ListTile` + `Switch`).
library;

import 'package:material_ui/material_ui.dart';

/// One boolean setting row.
class SettingsSwitchRow extends StatelessWidget {
  const SettingsSwitchRow({
    required this.title,
    required this.description,
    required this.value,
    required this.onChanged,
    super.key,
  });

  /// The setting's label (a noun phrase, UX_SPEC §10.5).
  final String title;

  /// One sentence saying what the switch changes (or why the row is disabled).
  final String description;

  final bool value;

  /// Null disables the row (the description then states the prerequisite).
  final ValueChanged<bool>? onChanged;

  @override
  Widget build(BuildContext context) => SwitchListTile(
    title: Text(title),
    subtitle: description.isEmpty ? null : Text(description),
    value: value,
    onChanged: onChanged,
  );
}
