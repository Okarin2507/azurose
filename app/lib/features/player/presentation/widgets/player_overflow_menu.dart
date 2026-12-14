/// The player bar's overflow menu (§4.1 condensation home, WP5.1).
///
/// Feature-private: the player bar imports it directly; it is not part of the
/// player barrel. The mini-player window item arrives with the desktop
/// integration (WP5.8).
///
/// WP5.19b: the menu exists only below 1000 dp, where the condensed bar
/// moves shuffle, repeat, lyrics, add-to-playlist and audio into it. The
/// full-player button is always visible on the bar itself, so it never
/// hides in here any more. Below 760 dp the queue button folds in here
/// too ([narrow]), so Queue stays reachable by pointer at every width
/// the desktop bar serves (WP5.19b r1).
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:material_ui/material_ui.dart' hide RepeatMode;

/// The condensed bar's overflow menu: the actions the medium layout moves
/// here (transport toggles, lyrics, add-to-playlist, audio).
class PlayerOverflowMenu extends StatelessWidget {
  const PlayerOverflowMenu({
    required this.queue,
    required this.muted,
    required this.onShuffle,
    required this.onRepeat,
    required this.onMute,
    required this.onLyrics,
    required this.onAddToPlaylist,
    required this.onAudio,
    this.narrow = false,
    this.onQueue,
    super.key,
  });

  final QueueState queue;
  final bool muted;
  final VoidCallback onShuffle;
  final VoidCallback onRepeat;
  final VoidCallback onMute;
  final VoidCallback? onLyrics;
  final VoidCallback? onAddToPlaylist;
  final VoidCallback? onAudio;

  /// Below 760 dp the bar's own queue button is hidden, so the menu
  /// carries Queue instead (see [onQueue]).
  final bool narrow;

  /// The bar's queue toggle (`Q`); only rendered when [narrow].
  final VoidCallback? onQueue;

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
        MenuItemButton(
          leadingIcon: const Icon(AzuroseIcons.shuffle),
          trailingIcon: queue.shuffle ? const Icon(AzuroseIcons.check) : null,
          onPressed: onShuffle,
          child: Text(l10n.playerShuffle),
        ),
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
        MenuItemButton(
          leadingIcon: Icon(
            muted ? AzuroseIcons.volumeOff : AzuroseIcons.volumeUp,
          ),
          onPressed: onMute,
          child: Text(muted ? l10n.playerUnmute : l10n.playerMute),
        ),
        MenuItemButton(
          leadingIcon: const Icon(AzuroseIcons.lyrics),
          onPressed: onLyrics,
          child: Text(l10n.paneLyrics),
        ),
        MenuItemButton(
          leadingIcon: const Icon(AzuroseIcons.playlistAdd),
          onPressed: onAddToPlaylist,
          child: Text(l10n.actionAddToPlaylist),
        ),
        if (narrow)
          MenuItemButton(
            leadingIcon: const Icon(AzuroseIcons.queueMusic),
            onPressed: onQueue,
            child: Text(l10n.paneUpNext),
          ),
        MenuItemButton(
          leadingIcon: const Icon(AzuroseIcons.tune),
          onPressed: onAudio,
          child: Text(l10n.playerAudio),
        ),
      ],
    );
  }
}
