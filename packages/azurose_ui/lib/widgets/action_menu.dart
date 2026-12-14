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
    this.shortcutActivator,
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

  /// The same shortcut as an activator, so `MenuItemButton` owns its keyboard
  /// handling and display rather than a hand-built trailing label.
  final MenuSerializableShortcut? shortcutActivator;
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

/// An external handle for opening an [ActionMenuButton] from a card's or row's
/// right-click, `Menu`/`Shift+F10` or long-press handler.
class ActionMenuController {
  _ActionMenuButtonState? _state;

  bool get isAttached => _state != null;

  /// Opens the menu, optionally at a global pointer position.
  void open({Offset? position}) => _state?._open(position);

  void _attach(_ActionMenuButtonState state) => _state = state;

  void _detach(_ActionMenuButtonState state) {
    if (identical(_state, state)) {
      _state = null;
    }
  }
}

/// An overflow button that opens the catalogue's sections.
class ActionMenuButton extends StatefulWidget {
  const ActionMenuButton({
    required this.tooltip,
    required this.sections,
    this.icon = AzuroseIcons.moreVert,
    this.compact,
    this.controller,
    this.iconColor,
    super.key,
  });

  /// The button's tooltip, in ARB ("More options").
  final String tooltip;
  final List<UiMenuSection> sections;
  final IconData icon;

  /// Foreground for the trigger icon only (never the menu surface): set
  /// when the button sits over a dark backdrop (a blurred cover) in a
  /// light scheme, where the default `onSurfaceVariant` icon would be
  /// dark-on-dark. Null keeps the scheme role.
  final Color? iconColor;

  /// Force the compact container; by default the window width decides.
  final bool? compact;

  /// Lets the owning card/row open this menu from another gesture.
  final ActionMenuController? controller;

  @override
  State<ActionMenuButton> createState() => _ActionMenuButtonState();
}

class _ActionMenuButtonState extends State<ActionMenuButton> {
  final MenuController _controller = MenuController();

  @override
  void initState() {
    super.initState();
    widget.controller?._attach(this);
  }

  @override
  void didUpdateWidget(covariant ActionMenuButton oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (oldWidget.controller != widget.controller) {
      oldWidget.controller?._detach(this);
      widget.controller?._attach(this);
    }
  }

  @override
  void dispose() {
    widget.controller?._detach(this);
    super.dispose();
  }

  void _open(Offset? globalPosition) {
    if (!mounted ||
        widget.sections.every((UiMenuSection s) => s.actions.isEmpty)) {
      return;
    }
    if (_isCompact(context)) {
      _showSheet(context);
      return;
    }
    final RenderBox? box = context.findRenderObject() as RenderBox?;
    Offset? position;
    if (globalPosition != null && box != null && box.hasSize) {
      position = box.globalToLocal(globalPosition);
    }
    if (_controller.isOpen) {
      _controller.close();
    }
    _controller.open(position: position);
  }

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
        icon: Icon(widget.icon, color: widget.iconColor),
        tooltip: widget.tooltip,
        onPressed: () => _showSheet(context),
      );
    }
    return MenuAnchor(
      controller: _controller,
      menuChildren: _menuChildren(context),
      child: IconButton(
        icon: Icon(widget.icon, color: widget.iconColor),
        tooltip: widget.tooltip,
        onPressed: () =>
            _controller.isOpen ? _controller.close() : _controller.open(),
      ),
    );
  }

  List<Widget> _menuChildren(BuildContext context) {
    final ColorScheme scheme = Theme.of(context).colorScheme;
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
            shortcut: action.shortcutActivator,
            style: danger
                ? MenuItemButton.styleFrom(
                    foregroundColor: scheme.error,
                    iconColor: scheme.error,
                  )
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
