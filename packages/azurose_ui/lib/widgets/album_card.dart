/// The album card on the official `Card` (WP5.0, UX_SPEC §4.2 S2a); labels in, scheme roles only.
library;

import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:azurose_ui/scroll/lenis_scroll.dart';
import 'package:azurose_ui/widgets/action_menu.dart';
import 'package:azurose_ui/widgets/cover_image.dart';
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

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
    this.coverDecodeExtent,
    this.selected = false,
    this.selectionMode = false,
    this.onSelectionChanged,
    this.focusNode,
    super.key,
  });

  final String title;

  final String? subtitle;

  final String? quality;

  final String? coverPath;

  final Widget? coverOverride;

  final String? letter;

  final String? playTooltip;

  final String? coverSemanticLabel;

  final VoidCallback? onOpen;

  final VoidCallback? onPlay;

  final VoidCallback? onSecondaryTap;

  final Widget? menu;

  final ActionMenuController? menuController;

  final double? coverDecodeExtent;
  final bool selected;
  final bool selectionMode;
  final ValueChanged<bool>? onSelectionChanged;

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

  void _updateHover(bool value) {
    if (!mounted) {
      return;
    }
    if (value && ScrollGlideScope.isScrollingOf(context)) {
      return;
    }
    if (_hovered == value) {
      return;
    }
    setState(() => _hovered = value);
  }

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
      color: scheme.surfaceContainerLow,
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
        onHover: _updateHover,
        onFocusChange: (bool value) => setState(() => _focused = value),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: <Widget>[
            Expanded(
              child: Align(
                alignment: Alignment.topCenter,
                child: AspectRatio(
                  aspectRatio: 1,
                  child: Stack(
                    fit: StackFit.expand,
                    children: <Widget>[
                      widget.coverOverride ??
                          CoverImage(
                            path: widget.coverPath,
                            letter: widget.letter ?? widget.title,
                            semanticLabel: widget.coverSemanticLabel,
                            decodeExtent: widget.coverDecodeExtent,
                          ),
                      if (widget.menu != null)
                        Positioned(
                          key: const ValueKey<String>('album-card-menu'),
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
                          key: const ValueKey<String>('album-card-selection'),
                          left: 4,
                          top: 4,
                          child: Checkbox(
                            value: widget.selected,
                            onChanged: widget.onSelectionChanged == null
                                ? null
                                : (bool? _) => _toggleSelection(),
                          ),
                        ),
                      if (widget.onPlay != null && _showActions)
                        Positioned(
                          key: const ValueKey<String>('album-card-play'),
                          right: 8,
                          bottom: 8,
                          child: IconButton.filled(
                            icon: const Icon(AzuroseIcons.playArrow),
                            tooltip: widget.playTooltip,
                            onPressed: widget.onPlay,
                          ),
                        ),
                    ],
                  ),
                ),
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
                    style: text.titleSmall?.copyWith(
                      fontWeight: FontWeight.w600,
                    ),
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
                      style: text.bodySmall?.copyWith(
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
      onEnter: (_) => _updateHover(true),
      onExit: (_) => _updateHover(false),
      child: card,
    );
  }
}
