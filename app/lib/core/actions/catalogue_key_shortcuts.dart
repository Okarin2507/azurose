/// Reusable §9.3 key handling for catalogue rows and cards (WP5.9).
///
/// `azurose_ui`'s `TrackRow` and `AlbumCard` answer Enter, Space and
/// Menu/Shift+F10 themselves, but the catalogue chords (`Ctrl+L/P/E`,
/// `Ctrl+Enter`, `Shift+Enter`, `Shift+Delete`) have no slot on those
/// widgets. This wrapper adds them to any item without restyling it:
///
/// * keys only fire while the item itself (not a child button, checkbox or
///   menu item) owns focus;
/// * an open modal layer or `MenuAnchor` keeps its own keys;
/// * the callbacks are the same catalogue commands the item's menu uses.
///
/// `AlbumEntry` and `AlbumTrackRow` can adopt it in one line each (WP5.14
/// owns those files in the parallel wave).
library;

import 'package:azurose/core/actions/focus_guards.dart';
import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';

/// Wraps [child] with the focused-item catalogue chords.
class CatalogueKeyShortcuts extends StatefulWidget {
  const CatalogueKeyShortcuts({
    required this.child,
    this.onPlay,
    this.onOpen,
    this.onAddToFavorites,
    this.onAddToPlaylist,
    this.onEditTags,
    this.onPlayNext,
    this.onAddToQueue,
    this.onRemove,
    this.onOpenMenu,
    this.onRename,
    this.onDelete,
    this.onMoveUp,
    this.onMoveDown,
    super.key,
  });

  final Widget child;

  /// `Enter`: play the item (for rows such as `ListTile` whose `onTap` opens).
  final VoidCallback? onPlay;

  /// `Alt+Enter`: open the item's detail page.
  final VoidCallback? onOpen;

  /// `Ctrl+L`: add to / remove from favorites.
  final VoidCallback? onAddToFavorites;

  /// `Ctrl+P`: the add-to-playlist picker.
  final VoidCallback? onAddToPlaylist;

  /// `Ctrl+E`: edit tags / edit rules.
  final VoidCallback? onEditTags;

  /// `Ctrl+Enter`: play next.
  final VoidCallback? onPlayNext;

  /// `Shift+Enter`: add to queue.
  final VoidCallback? onAddToQueue;

  /// `Shift+Delete`: remove from the library (with its confirmation).
  final VoidCallback? onRemove;

  /// `Menu` / `Shift+F10`: open the item's catalogue menu.
  final VoidCallback? onOpenMenu;

  /// `F2`: rename a playlist.
  final VoidCallback? onRename;

  /// `Delete`: delete a playlist (Undo-only).
  final VoidCallback? onDelete;

  /// `Alt+↑`: move the row up (queue and playlist rows).
  final VoidCallback? onMoveUp;

  /// `Alt+↓`: move the row down (queue and playlist rows).
  final VoidCallback? onMoveDown;

  @override
  State<CatalogueKeyShortcuts> createState() => _CatalogueKeyShortcutsState();
}

class _CatalogueKeyShortcutsState extends State<CatalogueKeyShortcuts> {
  final FocusNode _node = FocusNode(
    debugLabel: 'CatalogueKeyShortcuts',
    canRequestFocus: false,
    skipTraversal: true,
  );

  @override
  void dispose() {
    _node.dispose();
    super.dispose();
  }

  /// True only when the item's own top focus node is primary. A child
  /// button, checkbox or menu trigger sits deeper, so its keys stay its own.
  bool get _itemOwnsFocus {
    final FocusNode? primary = FocusManager.instance.primaryFocus;
    if (primary == null || !_node.hasFocus) {
      return false;
    }
    // Walk from the primary node to our wrapper; the last node before the
    // wrapper is the item's top node. Anything deeper is a child control.
    FocusNode? current = primary;
    FocusNode? topmost = primary;
    while (current != null && current != _node) {
      topmost = current;
      current = current.parent;
    }
    return current == _node && topmost == primary;
  }

  KeyEventResult _onKeyEvent(FocusNode node, KeyEvent event) {
    if (event is! KeyDownEvent || !_itemOwnsFocus || modalLayerOpen()) {
      return KeyEventResult.ignored;
    }
    final HardwareKeyboard keyboard = HardwareKeyboard.instance;
    final List<(SingleActivator, VoidCallback?)> bindings =
        <(SingleActivator, VoidCallback?)>[
          (const SingleActivator(LogicalKeyboardKey.enter), widget.onPlay),
          (
            const SingleActivator(LogicalKeyboardKey.numpadEnter),
            widget.onPlay,
          ),
          (
            const SingleActivator(LogicalKeyboardKey.enter, alt: true),
            widget.onOpen,
          ),
          (
            const SingleActivator(LogicalKeyboardKey.keyL, control: true),
            widget.onAddToFavorites,
          ),
          (
            const SingleActivator(LogicalKeyboardKey.keyP, control: true),
            widget.onAddToPlaylist,
          ),
          (
            const SingleActivator(LogicalKeyboardKey.keyE, control: true),
            widget.onEditTags,
          ),
          (
            const SingleActivator(LogicalKeyboardKey.enter, control: true),
            widget.onPlayNext,
          ),
          (
            const SingleActivator(LogicalKeyboardKey.enter, shift: true),
            widget.onAddToQueue,
          ),
          (
            const SingleActivator(LogicalKeyboardKey.delete, shift: true),
            widget.onRemove,
          ),
          (
            const SingleActivator(LogicalKeyboardKey.contextMenu),
            widget.onOpenMenu,
          ),
          (
            const SingleActivator(LogicalKeyboardKey.f10, shift: true),
            widget.onOpenMenu,
          ),
          (const SingleActivator(LogicalKeyboardKey.f2), widget.onRename),
          (const SingleActivator(LogicalKeyboardKey.delete), widget.onDelete),
          (
            const SingleActivator(LogicalKeyboardKey.arrowUp, alt: true),
            widget.onMoveUp,
          ),
          (
            const SingleActivator(LogicalKeyboardKey.arrowDown, alt: true),
            widget.onMoveDown,
          ),
        ];
    for (final (SingleActivator activator, VoidCallback? callback)
        in bindings) {
      if (callback != null && activator.accepts(event, keyboard)) {
        callback();
        return KeyEventResult.handled;
      }
    }
    return KeyEventResult.ignored;
  }

  @override
  Widget build(BuildContext context) =>
      Focus(focusNode: _node, onKeyEvent: _onKeyEvent, child: widget.child);
}
