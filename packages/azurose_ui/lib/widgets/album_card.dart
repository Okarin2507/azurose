/// The album card, on the official `Card` (WP5.0, UX_SPEC §4.2 S2a).
///
/// The card is app-agnostic: every label is passed in, so the package never
/// imports the app's localisations or bridge models. It draws only official
/// Material widgets and theme roles; the hover and focus state layers are the
/// ones `Card`/`InkWell` already provide, and there is no custom restyling.
library;

import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:azurose_ui/widgets/action_menu.dart';
import 'package:azurose_ui/widgets/cover_image.dart';
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

/// A filled album card: cover, title, subtitle line and a hover play button.
class AlbumCard extends StatefulWidget {
  const AlbumCard({
    required this.title,
    this.subtitle,
    this.quality,
    this.coverPath,
    this.coverOverride,
    this.letter,
    this.playTooltip,
    this.coverSemanticLabel,
    this.onOpen,
    this.onPlay,
    this.onSecondaryTap,
    this.menu,
    this.menuController,
    this.selected = false,
    this.selectionMode = false,
    this.onSelectionChanged,
    this.focusNode,
    super.key,
  });

  /// The album name, one line.
  final String title;

  /// The artist and year line, already localised by the app ("Artist · 2024").
  final String? subtitle;

  /// The engine's quality string, shown verbatim as a data label.
  final String? quality;

  /// The cover thumb path, or null for a letter tile.
  final String? coverPath;

  /// A test/preview override for the cover widget; production uses
  /// [coverPath]/[CoverImage].
  final Widget? coverOverride;

  /// The fallback letter (the album name's first letter).
  final String? letter;

  /// The play button's tooltip; required when [onPlay] is set.
  final String? playTooltip;

  /// The cover's accessibility label.
  final String? coverSemanticLabel;

  /// Card click: open the album's page.
  final VoidCallback? onOpen;

  /// The cover's play button; null hides it.
  final VoidCallback? onPlay;

  /// Right-click: the app opens the album catalogue menu.
  final VoidCallback? onSecondaryTap;

  /// An optional catalogue menu button, drawn over the cover.
  final Widget? menu;

  /// The controller the menu button uses, so the card can open it from
  /// right-click, `Menu`/`Shift+F10` or long-press.
  final ActionMenuController? menuController;

  final bool selected;
  final bool selectionMode;
  final ValueChanged<bool>? onSelectionChanged;

  /// Optional external focus node for grids and tests.
  final FocusNode? focusNode;

  @override
  State<AlbumCard> createState() => _AlbumCardState();
}

class _AlbumCardState extends State<AlbumCard> {
  late FocusNode _focusNode;
  bool _ownsFocusNode = false;
  bool _hovered = false;
  bool _focused = false;

  @override
  void initState() {
    super.initState();
    _attach(widget.focusNode);
  }

  @override
  void didUpdateWidget(covariant AlbumCard oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (oldWidget.focusNode != widget.focusNode) {
      _detach();
      _attach(widget.focusNode);
    }
  }

  void _attach(FocusNode? node) {
    _ownsFocusNode = node == null;
    _focusNode = node ?? FocusNode(debugLabel: 'AlbumCard');
    _focusNode.addListener(_onFocusChanged);
    _focusNode.onKeyEvent = _onKeyEvent;
  }

  void _detach() {
    _focusNode.removeListener(_onFocusChanged);
    _focusNode.onKeyEvent = null;
    if (_ownsFocusNode) {
      _focusNode.dispose();
    }
  }

  /// Only the card itself, never a focused child button, owns these keys.
  KeyEventResult _onKeyEvent(FocusNode node, KeyEvent event) {
    if (event is! KeyDownEvent || !node.hasPrimaryFocus) {
      return KeyEventResult.ignored;
    }
    final HardwareKeyboard keyboard = HardwareKeyboard.instance;
    final bool alt = keyboard.isAltPressed;
    final bool control = keyboard.isControlPressed;
    final bool shift = keyboard.isShiftPressed;
    final LogicalKeyboardKey key = event.logicalKey;
    if (key == LogicalKeyboardKey.enter ||
        key == LogicalKeyboardKey.numpadEnter) {
      if (alt && widget.onOpen != null) {
        widget.onOpen!();
        return KeyEventResult.handled;
      }
      if (!alt && !control && !shift) {
        final VoidCallback? play = widget.onPlay ?? widget.onOpen;
        if (play != null) {
          play();
          return KeyEventResult.handled;
        }
      }
    }
    if (key == LogicalKeyboardKey.space && widget.onSelectionChanged != null) {
      _toggleSelection();
      return KeyEventResult.handled;
    }
    if ((key == LogicalKeyboardKey.contextMenu ||
            (key == LogicalKeyboardKey.f10 && shift)) &&
        widget.menuController != null) {
      _openMenu();
      return KeyEventResult.handled;
    }
    return KeyEventResult.ignored;
  }

  void _onFocusChanged() {
    if (mounted) {
      setState(() => _focused = _focusNode.hasFocus);
    }
  }

  @override
  void dispose() {
    _detach();
    super.dispose();
  }

  bool get _showActions => _hovered || _focused || widget.selected;

  void _toggleSelection() {
    widget.onSelectionChanged?.call(!widget.selected);
  }

  void _openMenu() => widget.menuController?.open();

  @override
  Widget build(BuildContext context) {
    final TextTheme text = Theme.of(context).textTheme;
    final ColorScheme scheme = Theme.of(context).colorScheme;
    final bool selection = widget.selectionMode || widget.selected;
    final Widget card = Card.filled(
      clipBehavior: Clip.antiAlias,
      child: InkWell(
        focusNode: _focusNode,
        onTap: widget.onOpen,
        onSecondaryTap: widget.onSecondaryTap,
        onSecondaryTapDown: (TapDownDetails details) =>
            widget.menuController?.open(position: details.globalPosition),
        onLongPress: widget.onSelectionChanged != null
            ? _toggleSelection
            : (widget.menuController == null ? null : _openMenu),
        onHover: (bool value) => setState(() => _hovered = value),
        onFocusChange: (bool value) => setState(() => _focused = value),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: <Widget>[
            Expanded(
              child: Stack(
                fit: StackFit.expand,
                children: <Widget>[
                  widget.coverOverride ??
                      CoverImage(
                        path: widget.coverPath,
                        letter: widget.letter ?? widget.title,
                        semanticLabel: widget.coverSemanticLabel,
                      ),
                  if (widget.onPlay != null)
                    Positioned(
                      right: 8,
                      bottom: 8,
                      child: Visibility(
                        visible: _showActions,
                        maintainSize: true,
                        maintainAnimation: true,
                        maintainState: true,
                        child: IconButton.filled(
                          icon: const Icon(AzuroseIcons.playArrow),
                          tooltip: widget.playTooltip,
                          onPressed: widget.onPlay,
                        ),
                      ),
                    ),
                  if (widget.menu != null)
                    Positioned(
                      right: 4,
                      top: 4,
                      child: Visibility(
                        visible: _showActions,
                        maintainSize: true,
                        maintainAnimation: true,
                        maintainState: true,
                        child: widget.menu!,
                      ),
                    ),
                  if (selection)
                    Positioned(
                      left: 4,
                      top: 4,
                      child: Checkbox(
                        value: widget.selected,
                        onChanged: widget.onSelectionChanged == null
                            ? null
                            : (bool? _) => _toggleSelection(),
                      ),
                    ),
                ],
              ),
            ),
            Padding(
              padding: const EdgeInsets.fromLTRB(12, 8, 12, 12),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                mainAxisSize: MainAxisSize.min,
                children: <Widget>[
                  Text(
                    widget.title,
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: text.titleSmall,
                  ),
                  if (widget.subtitle != null)
                    Text(
                      widget.subtitle!,
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      style: text.bodySmall?.copyWith(
                        color: scheme.onSurfaceVariant,
                      ),
                    ),
                  if (widget.quality != null && widget.quality!.isNotEmpty)
                    Text(
                      widget.quality!,
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      style: text.labelSmall?.copyWith(
                        color: scheme.onSurfaceVariant,
                      ),
                    ),
                ],
              ),
            ),
          ],
        ),
      ),
    );

    return MouseRegion(
      onEnter: (_) => setState(() => _hovered = true),
      onExit: (_) => setState(() => _hovered = false),
      child: card,
    );
  }
}
