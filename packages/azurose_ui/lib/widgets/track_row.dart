/// A track row, on the official `ListTile` (WP5.0, UX_SPEC §4.2 S2c and §4.3).
///
/// One row for the Tracks tab, album and playlist detail, search and the
/// queue. The app passes every label and the catalogue's menu widget, so the
/// package stays free of the app's localisations, bridge models and commands.
/// Selection is `ListTile.selected`; the playing state uses the equaliser
/// glyph in the `primary` role (UX_SPEC §4.2).
library;

import 'package:azurose_ui/scroll/lenis_scroll.dart';
import 'package:azurose_ui/widgets/action_menu.dart';
import 'package:azurose_ui/widgets/track_row_leading.dart';
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

/// A dense track row.
class TrackRow extends StatefulWidget {
  const TrackRow({
    required this.title,
    this.subtitle,
    this.number,
    this.coverPath,
    this.coverLetter,
    this.coverSemanticLabel,
    this.playingSemanticLabel,
    this.durationLabel,
    this.isPlaying = false,
    this.isSelected = false,
    this.onTap,
    this.onPlay,
    this.onToggleSelected,
    this.onPlayNext,
    this.onAddToQueue,
    this.onToggleFavorite,
    this.menu,
    this.menuController,
    this.actions = const <Widget>[],
    this.enableLongPressMenu = true,
    this.enableLongPressSelection = true,
    this.focusNode,
    super.key,
  });

  final String title;

  /// The second line (artist, album, or both), already localised.
  final String? subtitle;

  /// The track number; when null and [coverPath] is null, a music-note glyph
  /// is shown.
  final int? number;
  final String? coverPath;
  final String? coverLetter;
  final String? coverSemanticLabel;

  /// The playing indicator's accessibility label ("Playing").
  final String? playingSemanticLabel;

  /// The duration or another trailing label, already formatted.
  final String? durationLabel;

  final bool isPlaying;
  final bool isSelected;

  /// Single click. The playing surfaces pass their play callback here.
  final VoidCallback? onTap;

  /// Enter, and the row's play affordance.
  final VoidCallback? onPlay;

  /// Space and long-press: selection in multi-select mode.
  final VoidCallback? onToggleSelected;

  /// `Ctrl+Enter` (UX_SPEC §7.1).
  final VoidCallback? onPlayNext;

  /// `Shift+Enter` (UX_SPEC §7.1).
  final VoidCallback? onAddToQueue;

  /// `Ctrl+L` (UX_SPEC §7.1).
  final VoidCallback? onToggleFavorite;

  /// The catalogue's `ActionMenuButton`; always visible so it is keyboard
  /// reachable (UX_SPEC §9: every action is in the menu).
  final Widget? menu;

  /// Opens the menu from right-click, `Menu`/`Shift+F10` or long-press.
  final ActionMenuController? menuController;

  /// Row buttons such as the heart and the add-to-playlist button. They appear
  /// on hover, on focus and on the playing row (UX_SPEC §4.2).
  final List<Widget> actions;

  /// Whether long-pressing opens [menuController] when [onToggleSelected] is
  /// null. Editable reorderable rows disable this so long-press starts a drag
  /// instead of competing with the menu.
  final bool enableLongPressMenu;

  /// Whether long-pressing invokes [onToggleSelected]. Reorderable rows that
  /// support keyboard `Space` selection disable this so long-press starts a
  /// drag instead of competing with selection.
  final bool enableLongPressSelection;

  /// Optional external focus node, so a list can own keyboard traversal.
  final FocusNode? focusNode;

  @override
  State<TrackRow> createState() => _TrackRowState();
}

class _TrackRowState extends State<TrackRow> {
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
  void didUpdateWidget(covariant TrackRow oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (oldWidget.focusNode != widget.focusNode) {
      _detach();
      _attach(widget.focusNode);
    }
  }

  void _attach(FocusNode? node) {
    _ownsFocusNode = node == null;
    _focusNode = node ?? FocusNode(debugLabel: 'TrackRow');
    _focusNode.addListener(_onFocusChange);
    _focusNode.onKeyEvent = _onKeyEvent;
  }

  void _detach() {
    _focusNode.removeListener(_onFocusChange);
    _focusNode.onKeyEvent = null;
    if (_ownsFocusNode) {
      _focusNode.dispose();
    }
  }

  /// Only the row itself, never the focused ⋮ or a row action, owns these keys.
  KeyEventResult _onKeyEvent(FocusNode node, KeyEvent event) {
    if (event is! KeyDownEvent || !node.hasPrimaryFocus) {
      return KeyEventResult.ignored;
    }
    final HardwareKeyboard keyboard = HardwareKeyboard.instance;
    final bool control = keyboard.isControlPressed;
    final bool shift = keyboard.isShiftPressed;
    final LogicalKeyboardKey key = event.logicalKey;
    if (key == LogicalKeyboardKey.enter ||
        key == LogicalKeyboardKey.numpadEnter) {
      if (control && widget.onPlayNext != null) {
        widget.onPlayNext!();
        return KeyEventResult.handled;
      }
      if (shift && widget.onAddToQueue != null) {
        widget.onAddToQueue!();
        return KeyEventResult.handled;
      }
      if (!control && !shift && !keyboard.isAltPressed) {
        final VoidCallback? play = widget.onPlay ?? widget.onTap;
        if (play != null) {
          play();
          return KeyEventResult.handled;
        }
      }
    }
    if (key == LogicalKeyboardKey.space && widget.onToggleSelected != null) {
      widget.onToggleSelected!();
      return KeyEventResult.handled;
    }
    if (key == LogicalKeyboardKey.keyL &&
        control &&
        widget.onToggleFavorite != null) {
      widget.onToggleFavorite!();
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

  void _onFocusChange() {
    if (mounted) {
      setState(() => _focused = _focusNode.hasFocus);
    }
  }

  @override
  void dispose() {
    _detach();
    super.dispose();
  }

  bool get _showActions =>
      _hovered || _focused || widget.isPlaying || widget.isSelected;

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

  void _openMenu() => widget.menuController?.open();

  VoidCallback? get _longPress {
    if (widget.onToggleSelected != null && widget.enableLongPressSelection) {
      return widget.onToggleSelected;
    }
    if (!widget.enableLongPressMenu) {
      return null;
    }
    return widget.menuController == null ? null : _openMenu;
  }

  @override
  Widget build(BuildContext context) {
    final ColorScheme scheme = Theme.of(context).colorScheme;
    final TextTheme text = Theme.of(context).textTheme;
    final List<Widget> trailing = <Widget>[
      if (widget.durationLabel != null)
        KeyedSubtree(
          key: const ValueKey<String>('track-row-duration'),
          child: Text(
            widget.durationLabel!,
            style: text.labelMedium?.copyWith(color: scheme.onSurfaceVariant),
          ),
        ),
      if (_showActions && widget.actions.isNotEmpty)
        KeyedSubtree(
          key: const ValueKey<String>('track-row-actions'),
          child: Row(mainAxisSize: MainAxisSize.min, children: widget.actions),
        ),
      if (widget.menu != null)
        KeyedSubtree(
          key: const ValueKey<String>('track-row-menu'),
          child: widget.menu!,
        ),
    ];
    final Widget tile = ListTile(
      focusNode: _focusNode,
      selected: widget.isSelected,
      onTap: widget.onTap,
      onLongPress: _longPress,
      leading: SizedBox(
        width: 40,
        height: 40,
        child: TrackRowLeading(
          number: widget.number,
          coverPath: widget.coverPath,
          coverLetter: widget.coverLetter,
          coverSemanticLabel: widget.coverSemanticLabel,
          playingSemanticLabel: widget.playingSemanticLabel,
          isPlaying: widget.isPlaying,
          playingColor: scheme.primary,
        ),
      ),
      title: Text(
        widget.title,
        maxLines: 1,
        overflow: TextOverflow.ellipsis,
        style: widget.isPlaying
            ? text.bodyLarge?.copyWith(
                color: scheme.primary,
                fontWeight: FontWeight.w600,
              )
            : text.bodyLarge?.copyWith(fontWeight: FontWeight.w500),
      ),
      subtitle: widget.subtitle == null
          ? null
          : Text(
              widget.subtitle!,
              maxLines: 1,
              overflow: TextOverflow.ellipsis,
              style: text.bodyMedium?.copyWith(color: scheme.onSurfaceVariant),
            ),
      trailing: trailing.isEmpty
          ? null
          : Row(mainAxisSize: MainAxisSize.min, children: trailing),
    );

    return MouseRegion(
      onEnter: (_) => _updateHover(true),
      onExit: (_) => _updateHover(false),
      child: GestureDetector(
        onSecondaryTapDown: (TapDownDetails details) =>
            widget.menuController?.open(position: details.globalPosition),
        child: tile,
      ),
    );
  }
}
