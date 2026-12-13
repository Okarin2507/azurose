/// The action-menu presenter (WP5.0).
///
/// The catalogue in the app builds [UiMenuSection]s; this widget is the one
/// place that chooses the official container for them: `MenuAnchor` on desktop
/// and expanded widths, a modal bottom sheet on compact (UX_SPEC §3.2 O1, §7).
/// It never invents a menu look: `MenuItemButton`, `ListTile`, `Divider` and
/// the scheme roles do the drawing.
library;

import 'package:azurose_ui/adaptive/window_size_class.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:material_ui/material_ui.dart';

/// One catalogue entry, ready to render.
@immutable
class UiMenuAction {
  const UiMenuAction({
    required this.label,
    required this.onSelected,
    this.id,
    this.icon,
    this.shortcut,
    this.enabled = true,
    this.danger = false,
  });

  /// The catalogue id, for tests and analytics; not rendered.
  final String? id;

  final String label;
  final VoidCallback onSelected;
  final IconData? icon;

  /// The shortcut hint ("Ctrl+Enter"); separate from the label (UX_SPEC §10.2).
  final String? shortcut;
  final bool enabled;
  final bool danger;
}

/// A group of entries; a divider separates it from the previous group.
@immutable
class UiMenuSection {
  const UiMenuSection({required this.actions, this.danger = false});

  final List<UiMenuAction> actions;

  /// Draws the whole section in the error role (UX_SPEC §7.0 danger group).
  final bool danger;
}

/// An overflow button that opens the catalogue's sections.
class ActionMenuButton extends StatefulWidget {
  const ActionMenuButton({
    required this.tooltip,
    required this.sections,
    this.icon = AzuroseIcons.moreVert,
    this.compact,
    super.key,
  });

  /// The button's tooltip, in ARB ("More options").
  final String tooltip;
  final List<UiMenuSection> sections;
  final IconData icon;

  /// Force the compact container; by default the window width decides.
  final bool? compact;

  @override
  State<ActionMenuButton> createState() => _ActionMenuButtonState();
}

class _ActionMenuButtonState extends State<ActionMenuButton> {
  final MenuController _controller = MenuController();

  bool _isCompact(BuildContext context) =>
      widget.compact ??
      WindowSizeClass.fromWidth(MediaQuery.sizeOf(context).width) ==
          WindowSizeClass.compact;

  @override
  Widget build(BuildContext context) {
    if (widget.sections.every((UiMenuSection s) => s.actions.isEmpty)) {
      return const SizedBox.shrink();
    }
    if (_isCompact(context)) {
      return IconButton(
        icon: Icon(widget.icon),
        tooltip: widget.tooltip,
        onPressed: () => _showSheet(context),
      );
    }
    return MenuAnchor(
      controller: _controller,
      menuChildren: _menuChildren(context),
      child: IconButton(
        icon: Icon(widget.icon),
        tooltip: widget.tooltip,
        onPressed: () =>
            _controller.isOpen ? _controller.close() : _controller.open(),
      ),
    );
  }

  List<Widget> _menuChildren(BuildContext context) {
    final ColorScheme scheme = Theme.of(context).colorScheme;
    final TextTheme text = Theme.of(context).textTheme;
    final List<Widget> children = <Widget>[];
    for (int i = 0; i < widget.sections.length; i++) {
      final UiMenuSection section = widget.sections[i];
      if (section.actions.isEmpty) {
        continue;
      }
      if (children.isNotEmpty) {
        children.add(const Divider(height: 1));
      }
      for (final UiMenuAction action in section.actions) {
        final bool danger = section.danger || action.danger;
        children.add(
          MenuItemButton(
            leadingIcon: action.icon == null ? null : Icon(action.icon),
            trailingIcon: action.shortcut == null
                ? null
                : Text(action.shortcut!, style: text.labelSmall),
            style: danger
                ? MenuItemButton.styleFrom(foregroundColor: scheme.error)
                : null,
            onPressed: action.enabled ? action.onSelected : null,
            child: Text(action.label),
          ),
        );
      }
    }
    return children;
  }

  Future<void> _showSheet(BuildContext context) async {
    await showModalBottomSheet<void>(
      context: context,
      useSafeArea: true,
      showDragHandle: true,
      builder: (BuildContext context) {
        final ColorScheme scheme = Theme.of(context).colorScheme;
        final TextTheme text = Theme.of(context).textTheme;
        final List<Widget> children = <Widget>[];
        for (int i = 0; i < widget.sections.length; i++) {
          final UiMenuSection section = widget.sections[i];
          if (section.actions.isEmpty) {
            continue;
          }
          if (children.isNotEmpty) {
            children.add(const Divider(height: 1));
          }
          for (final UiMenuAction action in section.actions) {
            final bool danger = section.danger || action.danger;
            children.add(
              ListTile(
                enabled: action.enabled,
                leading: action.icon == null ? null : Icon(action.icon),
                title: Text(action.label),
                trailing: action.shortcut == null
                    ? null
                    : Text(action.shortcut!, style: text.labelSmall),
                textColor: danger ? scheme.error : null,
                iconColor: danger ? scheme.error : null,
                onTap: action.enabled
                    ? () {
                        Navigator.of(context).pop();
                        // Run after the sheet closes so a route change or a
                        // dialog opens over the page, not the sheet.
                        WidgetsBinding.instance.addPostFrameCallback(
                          (_) => action.onSelected(),
                        );
                      }
                    : null,
              ),
            );
          }
        }
        return ListView(
          shrinkWrap: true,
          children: <Widget>[
            Padding(
              padding: const EdgeInsets.fromLTRB(16, 0, 16, 8),
              child: Text(widget.tooltip, style: text.titleSmall),
            ),
            ...children,
          ],
        );
      },
    );
  }
}
