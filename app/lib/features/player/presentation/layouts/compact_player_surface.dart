/// The compact (< 600 dp) full-player surface (WP6.5, Compose
/// `NowPlayingScreen.kt`): a tonal, cover-seeded backdrop with no blur
/// (§3.6/§7.3), a transparent AppBar with the back arrow, volume/audio sheet
/// trigger and track overflow menu, and the tabbed body.
///
/// Swiping down anywhere outside a scrollable (the cover has its own swipe
/// handler) or pressing the back arrow closes the route; system/predictive
/// back pops the route normally. All content sits inside `SafeArea` so the
/// header, tabs and bottom strip never clip under status or navigation bars.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/features/player/presentation/layouts/full_player_compact_layout.dart';
import 'package:azurose/features/player/presentation/widgets/full_player_actions.dart';
import 'package:azurose/features/player/presentation/widgets/full_player_backdrop.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:material_ui/material_ui.dart';

/// The compact full-player chrome plus tab layout.
class CompactPlayerSurface extends StatelessWidget {
  const CompactPlayerSurface({
    required this.playback,
    required this.queue,
    required this.audio,
    required this.platform,
    required this.coverPath,
    required this.titleBar,
    required this.onClose,
    required this.onAudioPressed,
    super.key,
  });

  final PlaybackState playback;
  final QueueState queue;
  final AudioState audio;
  final PlatformState platform;
  final String? coverPath;

  /// Desktop window title bar (drag area + window buttons), injected by the
  /// router on desktop; null on touch hosts.
  final Widget? titleBar;
  final VoidCallback onClose;
  final VoidCallback onAudioPressed;

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final ColorScheme scheme = Theme.of(context).colorScheme;
    final Track? track = playback.current;
    return Scaffold(
      backgroundColor: scheme.surface,
      body: GestureDetector(
        behavior: HitTestBehavior.opaque,
        onVerticalDragEnd: (DragEndDetails details) {
          if ((details.primaryVelocity ?? 0) > 300) {
            onClose();
          }
        },
        child: Stack(
          fit: StackFit.expand,
          children: <Widget>[
            // Tonal cover-seeded backdrop: the scheme follows the cover accent;
            // `blurBackdrop: false` keeps it a pure gradient with no blur.
            Positioned.fill(
              child: FullPlayerBackdrop(
                coverPath: coverPath,
                track: track,
                blurBackdrop: false,
              ),
            ),
            SafeArea(
              top: titleBar == null,
              bottom: true,
              left: true,
              right: true,
              child: Column(
                children: <Widget>[
                  ?titleBar,
                  AppBar(
                    backgroundColor: scheme.surface.withValues(alpha: 0),
                    surfaceTintColor: scheme.surface.withValues(alpha: 0),
                    shadowColor: scheme.surface.withValues(alpha: 0),
                    elevation: 0,
                    scrolledUnderElevation: 0,
                    centerTitle: true,
                    leading: IconButton(
                      iconSize: 28,
                      icon: const Icon(AzuroseIcons.keyboardArrowDown),
                      tooltip: l10n.playerCloseFull,
                      onPressed: onClose,
                    ),
                    title: Column(
                      mainAxisSize: MainAxisSize.min,
                      children: <Widget>[
                        Text(
                          track == null
                              ? l10n.playerNothingPlaying
                              : l10n.queueNowPlaying,
                          maxLines: 1,
                          overflow: TextOverflow.ellipsis,
                          style: Theme.of(context).textTheme.titleSmall
                              ?.copyWith(color: scheme.onSurfaceVariant),
                        ),
                        if (track != null && track.album.isNotEmpty)
                          Text(
                            track.album,
                            maxLines: 1,
                            overflow: TextOverflow.ellipsis,
                            style: Theme.of(context).textTheme.bodySmall
                                ?.copyWith(color: scheme.onSurface),
                          ),
                      ],
                    ),
                    actions: <Widget>[
                      IconButton(
                        icon: Icon(
                          audio.muted || audio.volume <= 0
                              ? AzuroseIcons.volumeOff
                              : AzuroseIcons.volumeUp,
                        ),
                        tooltip: l10n.playerAudio,
                        onPressed: onAudioPressed,
                      ),
                      if (track != null)
                        FullPlayerActions(track: track, primaryActions: false),
                    ],
                  ),
                  Expanded(
                    child: FullPlayerCompactLayout(
                      playback: playback,
                      queue: queue,
                      audio: audio,
                      platform: platform,
                      coverPath: coverPath,
                      onClose: onClose,
                      onAudioPressed: onAudioPressed,
                    ),
                  ),
                ],
              ),
            ),
          ],
        ),
      ),
    );
  }
}
