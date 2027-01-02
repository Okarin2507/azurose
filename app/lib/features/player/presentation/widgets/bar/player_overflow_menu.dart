/// The player bar's overflow menu (§4.1 condensation home, WP5.1).
///
/// Feature-private: the player bar imports it directly; it is not part of the
/// player barrel. WP5.20b adds the desktop "Mini player" entry; the shell
/// supplies its toggle through [provideMiniPlayerToggle] so this feature never
/// imports `app/` (§3.8 rule 1).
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
import 'package:azurose_ui/widgets/action_menu.dart';
import 'package:material_ui/material_ui.dart' hide RepeatMode;

/// The shell's mini-player toggle, scoped above the bar when the shell builds
/// it (kept private so this file still has one public widget; the shared
/// helper is [PlayerOverflowMenu.provideMiniPlayerToggle]).
class _MiniPlayerToggleScope extends InheritedWidget {
  const _MiniPlayerToggleScope({required this.onToggle, required super.child});

  final VoidCallback onToggle;

  @override
  bool updateShouldNotify(_MiniPlayerToggleScope oldWidget) =>
      onToggle != oldWidget.onToggle;
}

/// The condensed bar's overflow menu: the actions the medium layout moves
/// here (transport toggles, lyrics, add-to-playlist, audio, mini player).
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
    this.onMiniPlayer,
    super.key,
  });

  /// Wraps [child] with the shell's mini-player toggle so the menu can open
  /// the desktop mini player without a feature → app import.
  static Widget provideMiniPlayerToggle({
    required VoidCallback onToggle,
    required Widget child,
  }) => _MiniPlayerToggleScope(onToggle: onToggle, child: child);

  /// Reads the desktop mini-player toggle provided by the shell, or `null`
  /// off-desktop / when no shell scope is mounted.
  static VoidCallback? miniPlayerToggleOf(BuildContext context) => context
      .dependOnInheritedWidgetOfExactType<_MiniPlayerToggleScope>()
      ?.onToggle;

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

  /// The desktop mini-player toggle (WP5.20b); falls back to the shell scope.
  final VoidCallback? onMiniPlayer;

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final VoidCallback? miniPlayer =
        onMiniPlayer ??
        context
            .dependOnInheritedWidgetOfExactType<_MiniPlayerToggleScope>()
            ?.onToggle;
    return ActionMenuButton(
      tooltip: l10n.actionMoreOptions,
      sectionsBuilder: () => <UiMenuSection>[
        UiMenuSection(
          actions: <UiMenuAction>[
            UiMenuAction(
              id: 'player.shuffle',
              label: l10n.playerShuffle,
              icon: AzuroseIcons.shuffle,
              selected: queue.shuffle,
              onSelected: onShuffle,
            ),
            UiMenuAction(
              id: 'player.repeat',
              label: l10n.playerRepeat,
              icon: queue.repeat == RepeatMode.one
                  ? AzuroseIcons.repeatOne
                  : AzuroseIcons.repeat,
              selected: queue.repeat != RepeatMode.off,
              onSelected: onRepeat,
            ),
          ],
        ),
        UiMenuSection(
          actions: <UiMenuAction>[
            UiMenuAction(
              id: 'player.lyrics',
              label: l10n.paneLyrics,
              icon: AzuroseIcons.lyrics,
              enabled: onLyrics != null,
              onSelected: onLyrics ?? _noop,
            ),
            UiMenuAction(
              id: 'player.addToPlaylist',
              label: l10n.actionAddToPlaylist,
              icon: AzuroseIcons.playlistAdd,
              enabled: onAddToPlaylist != null,
              onSelected: onAddToPlaylist ?? _noop,
            ),
            if (narrow)
              UiMenuAction(
                id: 'player.queue',
                label: l10n.paneUpNext,
                icon: AzuroseIcons.queueMusic,
                enabled: onQueue != null,
                onSelected: onQueue ?? _noop,
              ),
            UiMenuAction(
              id: 'player.audio',
              label: l10n.playerAudio,
              icon: AzuroseIcons.tune,
              enabled: onAudio != null,
              onSelected: onAudio ?? _noop,
            ),
            if (miniPlayer != null)
              UiMenuAction(
                id: 'player.miniPlayer',
                label: l10n.playerMiniPlayer,
                icon: AzuroseIcons.subtitles,
                onSelected: miniPlayer,
              ),
          ],
        ),
      ],
    );
  }
}

void _noop() {}
