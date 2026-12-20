/// A settings row whose control is wider than a switch: title and one-line description on
/// top, the official control (segmented button, dropdown, slider) below them, inset like a
/// `ListTile` (UX_SPEC §4.8).
library;

import 'package:material_ui/material_ui.dart';

/// One setting row with a full-width control.
class SettingsControlRow extends StatelessWidget {
  const SettingsControlRow({
    required this.title,
    required this.description,
    required this.child,
    super.key,
  });

  /// The setting's label (a noun phrase, UX_SPEC §10.5).
  final String title;

  /// One sentence saying what the control changes.
  final String description;

  /// The official control: `SegmentedButton`, `DropdownMenu`, `Slider`, …
  final Widget child;

  @override
  Widget build(BuildContext context) {
    final bool compact = MediaQuery.sizeOf(context).width < 600;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: <Widget>[
        ListTile(title: Text(title), subtitle: Text(description)),
        Padding(
          padding: EdgeInsets.fromLTRB(
            16,
            compact ? 0 : 4,
            16,
            compact ? 12 : 16,
          ),
          child: child,
        ),
      ],
    );
  }
}
