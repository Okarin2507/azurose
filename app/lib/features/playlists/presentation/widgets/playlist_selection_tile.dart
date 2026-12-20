// One playlist master row on a rounded selection pill that animates when the
// desktop pane's selection changes; snaps when animations are disabled.
library;

import 'package:material_ui/material_ui.dart';

/// A master-list row with a `secondaryContainer` selection pill.
class PlaylistSelectionTile extends StatelessWidget {
  const PlaylistSelectionTile({
    required this.selected,
    required this.leading,
    required this.title,
    required this.subtitle,
    required this.onTap,
    this.trailing,
    super.key,
  });

  final bool selected;
  final Widget leading;
  final Widget title;
  final Widget subtitle;
  final VoidCallback onTap;
  final Widget? trailing;

  @override
  Widget build(BuildContext context) {
    final ColorScheme scheme = Theme.of(context).colorScheme;
    final bool disabled = MediaQuery.disableAnimationsOf(context);
    return AnimatedContainer(
      duration: disabled ? Duration.zero : Durations.short4,
      curve: Easing.standard,
      decoration: ShapeDecoration(
        shape: const StadiumBorder(),
        color: selected ? scheme.secondaryContainer : Colors.transparent,
      ),
      child: Material(
        type: MaterialType.transparency,
        shape: const StadiumBorder(),
        clipBehavior: Clip.antiAlias,
        child: ListTile(
          selected: selected,
          selectedColor: scheme.onSecondaryContainer,
          selectedTileColor: Colors.transparent,
          shape: const StadiumBorder(),
          leading: leading,
          title: title,
          subtitle: subtitle,
          trailing: trailing,
          onTap: onTap,
        ),
      ),
    );
  }
}
