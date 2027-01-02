/// The action-menu presenter (WP5.0): `MenuAnchor` on wide windows, a modal
/// bottom sheet on compact (UX_SPEC §3.2 O1, §7), styled only by scheme roles.
library;

import 'package:azurose_ui/adaptive/window_size_class.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:azurose_ui/widgets/adaptive_dialog.dart';
import 'package:material_ui/material_ui.dart';

/// Builds a custom trigger widget for [ActionMenuButton] (for example a tonal
/// button in a desktop header) instead of the default overflow [IconButton].
typedef ActionMenuTriggerBuilder = Widget Function(
  BuildContext context,
  VoidCallback onToggle,
  bool isOpen,
  FocusNode focusNode,
);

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
    this.selected = false,
  });

  /// The catalogue id, for tests and analytics; not rendered.
  final String? id;
  final String label;
  final VoidCallback onSelected;
  final IconData? icon;

  final String? shortcut;

  /// The same shortcut as an activator, so `MenuItemButton` owns its keyboard
  /// handling and display rather than a hand-built trailing label.
  final MenuSerializableShortcut? shortcutActivator;
  final bool enabled;
  final bool danger;

  /// Marks this entry as currently active (sort field, toggle, quality choice).
  final bool selected;
}

/// A group of entries; a divider separates it from the previous group.
@immutable
class UiMenuSection {
  const UiMenuSection({required this.actions, this.danger = false});
  final List<UiMenuAction> actions;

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
    this.sections = const <UiMenuSection>[],
    this.sectionsBuilder,
    this.icon = AzuroseIcons.moreVert,
    this.compact,
    this.controller,
    this.iconColor,
    this.triggerBuilder,
    this.alignmentOffset = const Offset(0, 4),
    super.key,
  });

  /// The button's tooltip, in ARB ("More options").
  final String tooltip;

  /// Already-built menu sections (ignored when [sectionsBuilder] is set).
  final List<UiMenuSection> sections;

  /// Builds the sections only when the menu opens, so long lists never
  /// allocate `UiMenuAction` entries for off-screen or closed rows.
  final List<UiMenuSection> Function()? sectionsBuilder;
  final IconData icon;

  /// Foreground for the trigger icon only (never the menu surface), e.g. on a
  /// dark cover backdrop in a light scheme; null keeps `onSurfaceVariant`.
  final Color? iconColor;

  /// Force the compact container; by default the window width decides.
  final bool? compact;

  /// Lets the owning card/row open this menu from another gesture.
  final ActionMenuController? controller;

  /// Optional custom trigger widget instead of the default overflow icon button.
  final ActionMenuTriggerBuilder? triggerBuilder;

  /// Offset between the trigger and the anchored menu on wide layouts.
  final Offset alignmentOffset;

  @override
  State<ActionMenuButton> createState() => _ActionMenuButtonState();
}

class _ActionMenuButtonState extends State<ActionMenuButton> {
  final MenuController _controller = MenuController();
  final GlobalKey _buttonKey = GlobalKey();
  final FocusNode _triggerFocus = FocusNode();
  bool _menuBuilt = false;
  bool _openPending = false;
  Offset? _pendingGlobalPosition;
  List<UiMenuSection>? _openSections;

  List<UiMenuSection> _resolveSections() =>
      widget.sectionsBuilder?.call() ?? widget.sections;

  bool _hasActions(List<UiMenuSection> sections) =>
      sections.any((UiMenuSection section) => section.actions.isNotEmpty);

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
    _triggerFocus.dispose();
    super.dispose();
  }

  void _open(Offset? globalPosition) {
    if (!mounted) {
      return;
    }
    final List<UiMenuSection> sections = _resolveSections();
    if (!_hasActions(sections)) {
      return;
    }
    if (_isCompact(context)) {
      _showSheet(context, sections);
      return;
    }
    if (_controller.isOpen) {
      _controller.close();
    }
    _pendingGlobalPosition = globalPosition;
    setState(() {
      _menuBuilt = true;
      _openSections = sections;
    });
    if (_openPending) {
      return;
    }
    _openPending = true;
    WidgetsBinding.instance.addPostFrameCallback((_) {
      _openPending = false;
      final Offset? pending = _pendingGlobalPosition;
      _pendingGlobalPosition = null;
      _openAt(pending);
    });
  }

  void _openAt(Offset? globalPosition) {
    if (!mounted || !_menuBuilt || _isCompact(context)) {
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

  void _onMenuOpen() {
    if (mounted) {
      setState(() {});
    }
  }

  void _onMenuClose() {
    if (!mounted || _openSections == null) {
      return;
    }
    setState(() => _openSections = null);
  }

  bool _isCompact(BuildContext context) =>
      widget.compact ??
      WindowSizeClass.fromWidth(MediaQuery.sizeOf(context).width) ==
          WindowSizeClass.compact;

  @override
  Widget build(BuildContext context) {
    if (widget.sectionsBuilder == null && !_hasActions(widget.sections)) {
      return const SizedBox.shrink();
    }
    void toggle() => _controller.isOpen ? _controller.close() : _open(null);
    final Widget trigger = widget.triggerBuilder != null
        ? widget.triggerBuilder!(
            context,
            toggle,
            _controller.isOpen,
            _triggerFocus,
          )
        : IconButton(
            key: _buttonKey,
            focusNode: _triggerFocus,
            icon: Icon(widget.icon, color: widget.iconColor),
            tooltip: widget.tooltip,
            onPressed: toggle,
          );
    if (!_menuBuilt || _isCompact(context)) {
      return trigger;
    }
    return MenuAnchor(
      controller: _controller,
      childFocusNode: _triggerFocus,
      alignmentOffset: widget.alignmentOffset,
      onOpen: _onMenuOpen,
      onClose: _onMenuClose,
      menuChildren: _menuChildren(
        context,
        _openSections ?? const <UiMenuSection>[],
      ),
      child: trigger,
    );
  }

  List<Widget> _menuChildren(
    BuildContext context,
    List<UiMenuSection> sections,
  ) {
    final ColorScheme scheme = Theme.of(context).colorScheme;
    final bool anyLeadingIcon = sections.any(
      (UiMenuSection s) =>
          s.actions.any((UiMenuAction a) => a.icon != null || a.selected),
    );
    final List<Widget> children = <Widget>[];
    for (int i = 0; i < sections.length; i++) {
      final UiMenuSection section = sections[i];
      if (section.actions.isEmpty) {
        continue;
      }
      if (children.isNotEmpty) {
        children.add(const Divider(height: 1));
      }
      for (final UiMenuAction action in section.actions) {
        final bool danger = section.danger || action.danger;
        final bool selected = !danger && action.selected;
        final Widget? leadingIcon = action.icon != null
            ? Icon(action.icon, size: 18)
            : anyLeadingIcon
            ? SizedBox(
                width: 18,
                child: selected
                    ? Icon(AzuroseIcons.check, size: 18, color: scheme.primary)
                    : null,
              )
            : null;
        final Widget? trailingIcon = action.icon != null && selected
            ? Icon(AzuroseIcons.check, size: 18, color: scheme.primary)
            : null;
        final ButtonStyle? itemStyle = danger
            ? MenuItemButton.styleFrom(
                foregroundColor: scheme.error,
                iconColor: scheme.error,
              )
            : selected
            ? MenuItemButton.styleFrom(
                foregroundColor: scheme.primary,
                iconColor: scheme.primary,
                backgroundColor: scheme.secondaryContainer.withValues(
                  alpha: 0.45,
                ),
              )
            : null;
        children.add(
          MenuItemButton(
            leadingIcon: leadingIcon,
            trailingIcon: trailingIcon,
            shortcut: action.shortcutActivator,
            style: itemStyle,
            onPressed: action.enabled ? action.onSelected : null,
            child: Text(
              action.label,
              style: selected
                  ? const TextStyle(fontWeight: FontWeight.w600)
                  : null,
            ),
          ),
        );
      }
    }
    return children;
  }

  Future<void> _showSheet(
    BuildContext context,
    List<UiMenuSection> sections,
  ) async {
    await showAzuroseBottomSheet<void>(
      context,
      maxHeightFraction: 0.78,
      builder: (BuildContext context) {
        final ColorScheme scheme = Theme.of(context).colorScheme;
        final TextTheme text = Theme.of(context).textTheme;
        final List<Widget> children = <Widget>[];
        for (int i = 0; i < sections.length; i++) {
          final UiMenuSection section = sections[i];
          if (section.actions.isEmpty) {
            continue;
          }
          if (children.isNotEmpty) {
            children.add(const Divider(height: 1));
          }
          for (final UiMenuAction action in section.actions) {
            final bool danger = section.danger || action.danger;
            final bool selected = !danger && action.selected;
            children.add(
              ListTile(
                enabled: action.enabled,
                selected: selected,
                leading: action.icon == null
                    ? (selected
                          ? Icon(AzuroseIcons.check, color: scheme.primary)
                          : null)
                    : Icon(action.icon),
                trailing: action.icon != null && selected
                    ? Icon(AzuroseIcons.check, color: scheme.primary)
                    : null,
                title: Text(
                  action.label,
                  style: selected
                      ? const TextStyle(fontWeight: FontWeight.w600)
                      : null,
                ),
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
