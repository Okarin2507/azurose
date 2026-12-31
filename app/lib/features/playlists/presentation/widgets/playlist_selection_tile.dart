// One playlist master row on a rounded selection highlight that animates when
// the desktop pane's selection changes; snaps when animations are disabled.
library;

import 'package:material_ui/material_ui.dart';

/// A master-list row with a `secondaryContainer` selection highlight.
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
    final RoundedRectangleBorder shape = RoundedRectangleBorder(
      borderRadius: BorderRadius.circular(12),
    );
    return AnimatedContainer(
      duration: disabled ? Duration.zero : Durations.short4,
      curve: Easing.standard,
      decoration: ShapeDecoration(
        shape: shape,
        color: selected ? scheme.secondaryContainer : Colors.transparent,
      ),
      child: Material(
        type: MaterialType.transparency,
        shape: shape,
        clipBehavior: Clip.antiAlias,
        child: ListTile(
          selected: selected,
          selectedColor: scheme.onSecondaryContainer,
          selectedTileColor: Colors.transparent,
          shape: shape,
          contentPadding: EdgeInsetsDirectional.fromSTEB(
            12,
            2,
            trailing != null ? 4 : 12,
            2,
          ),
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

/// A 40x40 rounded-square icon tile matching custom playlist covers in S5.
class PlaylistLeadingBadge extends StatelessWidget {
  const PlaylistLeadingBadge({
    required this.icon,
    required this.backgroundColor,
    required this.iconColor,
    super.key,
  });

  final IconData icon;
  final Color backgroundColor;
  final Color iconColor;

  @override
  Widget build(BuildContext context) => SizedBox.square(
    dimension: 40,
    child: DecoratedBox(
      decoration: BoxDecoration(
        color: backgroundColor,
        borderRadius: BorderRadius.circular(8),
      ),
      child: Icon(icon, size: 20, color: iconColor),
    ),
  );
}

/// Single-line title styled for S5 playlist sidebar rows.
Widget playlistRowTitle(ThemeData theme, String label, bool selected) => Text(
  label,
  maxLines: 1,
  overflow: TextOverflow.ellipsis,
  style: theme.textTheme.titleSmall?.copyWith(
    fontWeight: selected ? FontWeight.w600 : FontWeight.w500,
    color: selected
        ? theme.colorScheme.onSecondaryContainer
        : theme.colorScheme.onSurface,
  ),
);

/// Single-line subtitle styled for S5 playlist sidebar rows.
Widget playlistRowSubtitle(ThemeData theme, String label, bool selected) =>
    Text(
      label,
      maxLines: 1,
      overflow: TextOverflow.ellipsis,
      style: theme.textTheme.bodySmall?.copyWith(
        color: selected
            ? theme.colorScheme.onSecondaryContainer.withValues(alpha: 0.85)
            : theme.colorScheme.onSurfaceVariant,
      ),
    );
