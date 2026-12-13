/// The player bar's overflow menu (§4.1 condensation home, WP5.1).
///
/// Feature-private: the player bar imports it directly; it is not part of the
/// player barrel. The mini-player window item arrives with the desktop
/// integration (WP5.8).
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:material_ui/material_ui.dart' hide RepeatMode;

/// The bar's overflow menu (§4.1): the transport toggles condensation hides
/// at medium width, the full player everywhere. The mini-player window item
/// arrives with the desktop integration (WP5.8).
class PlayerOverflowMenu extends StatelessWidget {
  const PlayerOverflowMenu({
    required this.medium,
    required this.queue,
    required this.muted,
    required this.onShuffle,
    required this.onRepeat,
    required this.onMute,
    required this.onLyrics,
    required this.onFullPlayer,
    super.key,
  });

  final bool medium;
  final QueueState queue;
  final bool muted;
  final VoidCallback onShuffle;
  final VoidCallback onRepeat;
  final VoidCallback onMute;
  final VoidCallback? onLyrics;
  final VoidCallback? onFullPlayer;

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    return MenuAnchor(
      builder:
          (BuildContext context, MenuController controller, Widget? child) =>
              IconButton(
                icon: const Icon(AzuroseIcons.moreVert),
                tooltip: l10n.actionMoreOptions,
                onPressed: () =>
                    controller.isOpen ? controller.close() : controller.open(),
              ),
      menuChildren: <Widget>[
        if (medium)
          MenuItemButton(
            leadingIcon: const Icon(AzuroseIcons.shuffle),
            trailingIcon: queue.shuffle ? const Icon(AzuroseIcons.check) : null,
            onPressed: onShuffle,
            child: Text(l10n.playerShuffle),
          ),
        if (medium)
          MenuItemButton(
            leadingIcon: Icon(
              queue.repeat == RepeatMode.one
                  ? AzuroseIcons.repeatOne
                  : AzuroseIcons.repeat,
            ),
            trailingIcon: queue.repeat != RepeatMode.off
                ? const Icon(AzuroseIcons.check)
                : null,
            onPressed: onRepeat,
            child: Text(l10n.playerRepeat),
          ),
        if (medium)
          MenuItemButton(
            leadingIcon: Icon(
              muted ? AzuroseIcons.volumeOff : AzuroseIcons.volumeUp,
            ),
            onPressed: onMute,
            child: Text(muted ? l10n.playerUnmute : l10n.playerMute),
          ),
        if (medium)
          MenuItemButton(
            leadingIcon: const Icon(AzuroseIcons.lyrics),
            onPressed: onLyrics,
            child: Text(l10n.paneLyrics),
          ),
        MenuItemButton(
          leadingIcon: const Icon(AzuroseIcons.fullscreen),
          onPressed: onFullPlayer,
          child: Text(l10n.playerFull),
        ),
      ],
    );
  }
}
