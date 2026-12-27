/// Shared dense search-hit row for artist and playlist results (UX_SPEC §4.5, §7.1, §9.3):
/// tap / Space / Alt+Enter opens the detail route; Enter plays the scope,
/// Shift+Enter queues it, Ctrl+Enter plays it next, and ContextMenu / Shift+F10
/// opens the catalogue menu.
library;

import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose_ui/widgets/action_menu.dart';
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

/// Dense row with keyboard shortcuts, secondary-tap menu, and trailing overflow button.
class SearchListHitTile extends StatelessWidget {
  const SearchListHitTile({
    required this.leading,
    required this.title,
    required this.subtitle,
    required this.focusNode,
    required this.menuController,
    required this.isSelected,
    required this.onOpen,
    required this.onPlay,
    required this.onQueue,
    required this.onPlayNext,
    required this.menuSectionsBuilder,
    super.key,
  });

  final Widget leading;
  final String title;
  final String? subtitle;
  final FocusNode focusNode;
  final ActionMenuController menuController;
  final bool isSelected;
  final VoidCallback onOpen;
  final VoidCallback onPlay;
  final VoidCallback onQueue;
  final VoidCallback onPlayNext;
  final List<UiMenuSection> Function(AppLocalizations l10n) menuSectionsBuilder;

  KeyEventResult _onKeyEvent(FocusNode node, KeyEvent event) {
    if (event is! KeyDownEvent || !node.hasPrimaryFocus) {
      return KeyEventResult.ignored;
    }
    final HardwareKeyboard keyboard = HardwareKeyboard.instance;
    final LogicalKeyboardKey key = event.logicalKey;
    if (key == LogicalKeyboardKey.contextMenu ||
        (key == LogicalKeyboardKey.f10 && keyboard.isShiftPressed)) {
      menuController.open();
      return KeyEventResult.handled;
    }
    if (key == LogicalKeyboardKey.space) {
      onOpen();
      return KeyEventResult.handled;
    }
    if (key == LogicalKeyboardKey.enter ||
        key == LogicalKeyboardKey.numpadEnter) {
      if (keyboard.isAltPressed) {
        onOpen();
      } else if (keyboard.isControlPressed) {
        onPlayNext();
      } else if (keyboard.isShiftPressed) {
        onQueue();
      } else {
        onPlay();
      }
      return KeyEventResult.handled;
    }
    // Arrows fall through to the layout's traversal wrapper (§9.3).
    return KeyEventResult.ignored;
  }

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    focusNode.onKeyEvent = _onKeyEvent;
    return Material(
      type: MaterialType.transparency,
      child: GestureDetector(
        onSecondaryTapDown: (TapDownDetails details) =>
            menuController.open(position: details.globalPosition),
        child: ListTile(
          focusNode: focusNode,
          leading: leading,
          title: Text(title, maxLines: 1, overflow: TextOverflow.ellipsis),
          subtitle: subtitle == null
              ? null
              : Text(subtitle!, maxLines: 1, overflow: TextOverflow.ellipsis),
          selected: isSelected,
          trailing: ActionMenuButton(
            controller: menuController,
            tooltip: l10n.actionMoreOptions,
            sectionsBuilder: () => menuSectionsBuilder(l10n),
          ),
          onTap: onOpen,
        ),
      ),
    );
  }
}
