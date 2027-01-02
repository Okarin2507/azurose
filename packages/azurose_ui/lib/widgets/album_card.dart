/// The album card on the official `Card` (WP5.0, UX_SPEC §4.2 S2a); WP6.11
/// adds Compose 1.0.1 [titleMaxLines], [meta] and selected-card styling.
library;

import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:azurose_ui/scroll/lenis_scroll.dart';
import 'package:azurose_ui/theme/motion.dart';
import 'package:azurose_ui/widgets/action_menu.dart';
import 'package:azurose_ui/widgets/animated_presence.dart';
import 'package:azurose_ui/widgets/cover_image.dart';
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

class AlbumCard extends StatefulWidget {
  const AlbumCard({
    required this.title,
    this.subtitle,
    this.meta,
    this.quality,
    this.titleMaxLines = 1,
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

  /// [meta] is the Compose 1.0.1 third line ("2026 · 12 tracks"); [quality]
  /// stays for existing desktop callers and takes the same slot when set.
  final String? subtitle, meta, quality;

  /// Title lines reserved so cards in a row stay aligned (1 desktop, 2 mobile).
  final int titleMaxLines;
  final String? coverPath, letter, playTooltip, coverSemanticLabel;
  final Widget? coverOverride, menu;
  final VoidCallback? onOpen, onPlay, onSecondaryTap;
  final ActionMenuController? menuController;
  final double? coverDecodeExtent;
  final bool selected, selectionMode;
  final ValueChanged<bool>? onSelectionChanged;
  final FocusNode? focusNode;

  @override
  State<AlbumCard> createState() => _AlbumCardState();
}

class _AlbumCardState extends State<AlbumCard> {
  late FocusNode _focusNode;
  KeyEventResult Function(FocusNode, KeyEvent)? _externalOnKeyEvent;
  bool _ownsFocusNode = false;
  bool _hovered = false;
  bool _focused = false;
  bool _menuMounted = false;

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
    _externalOnKeyEvent = _ownsFocusNode ? null : _focusNode.onKeyEvent;
    _focusNode.addListener(_onFocusChanged);
    _focusNode.onKeyEvent = _onKeyEvent;
  }

  void _detach() {
    _focusNode.removeListener(_onFocusChanged);
    _focusNode.onKeyEvent = _externalOnKeyEvent;
    _externalOnKeyEvent = null;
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
    if ((key == LogicalKeyboardKey.contextMenu ||
            (key == LogicalKeyboardKey.f10 && shift)) &&
        widget.menuController != null) {
      _openMenu();
      return KeyEventResult.handled;
    }
    final KeyEventResult Function(FocusNode, KeyEvent)? external =
        _externalOnKeyEvent;
    if (external != null) {
      final KeyEventResult result = external(node, event);
      if (result != KeyEventResult.ignored) {
        return result;
      }
    }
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
    return KeyEventResult.ignored;
  }

  void _onFocusChanged() {
    if (mounted) setState(() => _focused = _focusNode.hasFocus);
  }

  @override
  void dispose() {
    _detach();
    super.dispose();
  }

  bool get _showActions => _hovered || _focused || widget.selected;
  void _updateHover(bool value) {
    if (!mounted || (value && ScrollGlideScope.isScrollingOf(context))) return;
    if (_hovered != value) setState(() => _hovered = value);
  }

  void _toggleSelection() => widget.onSelectionChanged?.call(!widget.selected);

  void _openMenu({Offset? position}) {
    final ActionMenuController? ctrl = widget.menuController;
    if (ctrl == null) return;
    if (ctrl.isAttached) return ctrl.open(position: position);
    if (!_menuMounted) setState(() => _menuMounted = true);
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted) widget.menuController?.open(position: position);
    });
  }

  ShapeBorder? _cardShape(BuildContext context) {
    if (!widget.selected) return null;
    final ShapeBorder base =
        Theme.of(context).cardTheme.shape ?? const RoundedRectangleBorder();
    return base is RoundedRectangleBorder
        ? base.copyWith(
            side: BorderSide(
              color: Theme.of(context).colorScheme.primary,
              width: 2,
            ),
          )
        : base;
  }

  @override
  Widget build(BuildContext context) {
    final TextTheme text = Theme.of(context).textTheme;
    final ColorScheme scheme = Theme.of(context).colorScheme;
    final bool selection = widget.selectionMode || widget.selected;
    final String? m = widget.meta;
    final String? q = widget.quality;
    final String? caption = (m != null && m.isNotEmpty)
        ? m
        : (q != null && q.isNotEmpty ? q : null);
    final TextStyle? titleStyle = text.titleSmall?.copyWith(
      color: widget.selected ? scheme.primary : null,
      fontWeight: FontWeight.w600,
    );
    Widget muted(String value) => Text(
      value,
      maxLines: 1,
      overflow: TextOverflow.ellipsis,
      style: text.bodySmall?.copyWith(color: scheme.onSurfaceVariant),
    );
    final Widget titleText = Text(
      widget.title,
      maxLines: widget.titleMaxLines,
      overflow: TextOverflow.ellipsis,
      style: titleStyle,
    );
    final Widget card = Card.filled(
      color: scheme.surfaceContainerLow,
      shape: _cardShape(context),
      clipBehavior: Clip.antiAlias,
      child: InkWell(
        focusNode: _focusNode,
        onTap: widget.onOpen,
        onSecondaryTap: widget.onSecondaryTap,
        onSecondaryTapDown: (TapDownDetails details) =>
            _openMenu(position: details.globalPosition),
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
                      if (widget.menu != null && (_showActions || _menuMounted))
                        Positioned(
                          key: const ValueKey<String>('album-card-menu'),
                          right: 4,
                          top: 4,
                          child: widget.menu!,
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
                      if (widget.onPlay != null)
                        Positioned(
                          right: 8,
                          bottom: 8,
                          child: AzuroseAnimatedPresence(
                            visible: _showActions,
                            fast: true,
                            builder:
                                (
                                  BuildContext context,
                                  double t,
                                  Widget child,
                                ) => Opacity(
                                  opacity: t,
                                  child: Transform.scale(
                                    scale: 0.85 + 0.15 * t,
                                    child: child,
                                  ),
                                ),
                            child: KeyedSubtree(
                              key: const ValueKey<String>('album-card-play'),
                              child: IconButton.filled(
                                icon: const Icon(AzuroseIcons.playArrow),
                                tooltip: widget.playTooltip,
                                onPressed: widget.onPlay,
                              ),
                            ),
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
                  if (widget.titleMaxLines <= 1)
                    titleText
                  else
                    SizedBox(
                      height:
                          MediaQuery.textScalerOf(context)
                              .scale(titleStyle?.fontSize ?? 14) *
                          (titleStyle?.height ?? 1.43) *
                          widget.titleMaxLines,
                      child: Align(
                        alignment: Alignment.topLeft,
                        child: titleText,
                      ),
                    ),
                  if (widget.subtitle != null) muted(widget.subtitle!),
                  if (caption != null) muted(caption),
                ],
              ),
            ),
          ],
        ),
      ),
    );

    final bool disableAnimations = MediaQuery.disableAnimationsOf(context);
    final AzuroseMotion motion =
        Theme.of(context).extension<AzuroseMotion>() ??
        AzuroseMotion.expressive;
    return MouseRegion(
      onEnter: (_) => _updateHover(true),
      onExit: (_) => _updateHover(false),
      child: disableAnimations
          ? card
          : AnimatedScale(
              scale: _hovered ? 1.018 : 1.0,
              duration: motion.fastDuration,
              curve: motion.emphasizedDecelerate,
              child: card,
            ),
    );
  }
}
