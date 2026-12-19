/// One artist hit (UX_SPEC §4.5): a dense row with its Artist catalogue
/// menu (§7.1). A tap / Space / Alt+Enter opens S4; Enter plays the artist
/// scope, Shift+Enter queues it, Ctrl+Enter plays it next (§9.3).
library;

import 'package:azurose/core/actions/action_targets.dart';
import 'package:azurose/core/actions/artist_actions.dart';
import 'package:azurose/core/actions/catalogue_commands.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:azurose_ui/widgets/action_menu.dart';
import 'package:azurose_ui/widgets/cover_image.dart';
import 'package:flutter/services.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

/// An artist search hit.
class SearchArtistTile extends ConsumerWidget {
  const SearchArtistTile({
    required this.artist,
    required this.subtitle,
    required this.focusNode,
    required this.menuController,
    required this.isSelected,
    required this.onOpen,
    required this.onPlay,
    required this.onQueue,
    required this.onPlayNext,
    super.key,
  });

  final ArtistSummary artist;

  /// Album count, already localised.
  final String subtitle;
  final FocusNode focusNode;
  final ActionMenuController menuController;
  final bool isSelected;

  /// Opens S4 (a tap, Space, Alt+Enter, or the menu's Open).
  final VoidCallback onOpen;
  final VoidCallback onPlay;
  final VoidCallback onQueue;
  final VoidCallback onPlayNext;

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
  Widget build(BuildContext context, WidgetRef ref) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    focusNode.onKeyEvent = _onKeyEvent;
    return Material(
      type: MaterialType.transparency,
      child: GestureDetector(
        onSecondaryTapDown: (TapDownDetails details) =>
            menuController.open(position: details.globalPosition),
        child: ListTile(
          focusNode: focusNode,
          leading: ClipOval(
            child: SizedBox(
              width: 40,
              height: 40,
              child: CoverImage(
                letter: artist.name,
                semanticLabel: artist.name,
                placeholderIcon: AzuroseIcons.person,
                decodeExtent: 40,
              ),
            ),
          ),
          title: Text(
            artist.name,
            maxLines: 1,
            overflow: TextOverflow.ellipsis,
          ),
          subtitle: Text(
            subtitle,
            maxLines: 1,
            overflow: TextOverflow.ellipsis,
          ),
          selected: isSelected,
          trailing: ActionMenuButton(
            controller: menuController,
            tooltip: l10n.actionMoreOptions,
            sectionsBuilder: () => ArtistActions.menu(
              ref.read(catalogueCommandsProvider),
              l10n,
              ArtistTarget(
                name: artist.name,
                artistKey: artist.key,
                trackCount: artist.trackCount,
                onOpen: onOpen,
              ),
            ),
          ),
          onTap: onOpen,
        ),
      ),
    );
  }
}
