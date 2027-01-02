/// The persistent player bar and the compact mini player (UX_SPEC §2.4).
///
/// One widget for every width: the shell stacks it under the page content,
/// and the bar itself picks the compact mini layout (< 600 dp) or the desktop
/// bar with the §4.1 collapse rules (medium condenses into the overflow menu;
/// the volume slider shows from 1050 dp). It is dumb: it reads the
/// projection store and the cover lookup, calls [PlayerController], and never
/// touches the bridge (§3.8 Dart rule 2). The cover + title/artist block is
/// the shared [NowPlayingSurface]; position ticks rebuild only the seek bar
/// and the mini progress line (§7.3 rule 4).
///
/// WP5.1 adds the current track's cover (looked up in the bridge by
/// `currentCoverProvider`), the output / bit-perfect chip, shuffle / repeat /
/// volume transport and the queue / lyrics toggles. WP5.15b adds the like and
/// add-to-playlist buttons (§2.4 item 1), so T3a is two steps: (+pl), pick.
/// The shell owns what the pane toggles do: open the supporting pane on wide
/// windows, the full-player tabs elsewhere (§2.2).
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:azurose/features/player/application/current_cover_controller.dart';
import 'package:azurose/features/player/application/player_controller.dart';
import 'package:azurose/features/player/presentation/widgets/bar/desktop_player_bar.dart';
import 'package:azurose/features/player/presentation/widgets/bar/mini_player.dart';
import 'package:azurose_ui/widgets/now_playing_surface.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

/// The player bar, or the compact mini player.
class PlayerBar extends ConsumerWidget {
  const PlayerBar({
    this.onCoverTap,
    this.onQueuePressed,
    this.onLyricsPressed,
    this.queueActive = false,
    this.lyricsActive = false,
    super.key,
  });

  /// 94 dp on desktop (legacy iced `player_bar.rs` height, WP-DESK-1), 64 dp
  /// for the compact mini player. The centre transport column is width-
  /// constrained inside the desktop bar, which supersedes the old 1440 dp
  /// content cap (D-25).
  static const double barHeight = 94;
  static const double miniHeight = 64;

  /// Opens the full player (shell supplies the navigation).
  final VoidCallback? onCoverTap;

  /// Queue toggle (`Q`): shell opens the pane or the full player.
  final VoidCallback? onQueuePressed;

  /// Lyrics toggle (`L`): shell opens the pane or the full player.
  final VoidCallback? onLyricsPressed;

  /// Whether the supporting pane shows "Up next" (toggle selected state).
  final bool queueActive;

  /// Whether the supporting pane shows "Lyrics" (toggle selected state).
  final bool lyricsActive;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    // Select only the fields the player bars actually render (never the whole PlatformState,
    // which updates on Discord RPC, stream info, devices, accent palette, and power tier).
    final selected = ref.watch(
      projectionProvider.select(
        (ProjectionState s) => (
          s.snapshot?.playback,
          s.snapshot?.audio,
          s.snapshot?.platform.directStatus?.bitPerfectKind,
        ),
      ),
    );
    final PlaybackState? playback = selected.$1;
    final AudioState? audio = selected.$2;
    final BitPerfect? directBitPerfectKind = selected.$3;
    final Track? track = playback?.current;
    // UX_SPEC §4.1: the mini player hides when nothing is loaded; the desktop
    // bar has nothing to show either, and an empty 94 dp strip would only
    // push the page up.
    if (playback == null || track == null) {
      return const SizedBox.shrink();
    }
    final String? coverPath = ref.watch(currentCoverProvider);

    return Material(
      // Transparent so desktop owns its tonal bar and the compact mini player
      // can float as its own rounded card over the page surface.
      color: Colors.transparent,
      child: SafeArea(
        top: false,
        child: LayoutBuilder(
          builder: (BuildContext context, BoxConstraints constraints) {
            if (constraints.maxWidth < 600) {
              return CompactMiniPlayer(
                playback: playback,
                audio: audio,
                directBitPerfectKind: directBitPerfectKind,
                coverPath: coverPath,
                onCoverTap: onCoverTap,
              );
            }
            return DesktopPlayerBar(
              playback: playback,
              audio: audio,
              coverPath: coverPath,
              onCoverTap: onCoverTap,
              onQueuePressed: onQueuePressed,
              onLyricsPressed: onLyricsPressed,
              queueActive: queueActive,
              lyricsActive: lyricsActive,
            );
          },
        ),
      ),
    );
  }
}
