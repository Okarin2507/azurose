/// The full-player route (S11, UX_SPEC §4.7, WP5.3).
///
/// On Compact/Medium the full player is a pushed route (close pops back
/// to the page underneath — fix 9); on wide windows the shell shows the
/// same layout as a content layer instead (UX-D7), so a route that is
/// *widened* across the breakpoint hands off to the layer (fix 4) rather
/// than flipping hidden layer state under F/Q/L. A route that starts
/// wide (deep link) renders the wide layout in place — with the title
/// bar it has full chrome, and Esc/F leave it in one step.
/// Opening tab: the controller's last tab (default Playing on Compact,
/// UX-D21) — entry points set it before pushing, and `Q`/`L` switch it
/// while the route is up (§9.2). The route carries the shell's title bar
/// on desktop (the borderless window's only drag area there) and the
/// snackbar host, so queue Undo and lyrics-search results show on
/// Compact too (fixes 6, review round 1).
library;

import 'dart:async';

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:azurose/features/player/application/current_cover_controller.dart';
import 'package:azurose/features/player/application/full_player_controller.dart';
import 'package:azurose/features/player/application/video_texture_controller.dart';
import 'package:azurose/features/player/presentation/layouts/compact_player_surface.dart';
import 'package:azurose/features/player/presentation/layouts/full_player_compact_layout.dart';
import 'package:azurose/features/player/presentation/layouts/full_player_wide_layout.dart';
import 'package:azurose/features/player/presentation/widgets/bar/audio_panel.dart';
import 'package:azurose/features/player/presentation/widgets/full_player/full_player_actions.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:azurose_ui/widgets/azurose_progress.dart';
import 'package:flutter/scheduler.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';

/// The full-player route.
class FullPlayerPage extends ConsumerStatefulWidget {
  const FullPlayerPage({this.titleBar, super.key});

  /// The desktop title bar, injected by the router (app layer): the
  /// player feature may not import `app/` (§3.8 rule 1, review round 1),
  /// and the borderless window's drag/window buttons must exist on this
  /// route too. Null on non-desktop.
  final Widget? titleBar;

  @override
  ConsumerState<FullPlayerPage> createState() => _FullPlayerPageState();
}

class _FullPlayerPageState extends ConsumerState<FullPlayerPage> {
  late final VideoTextureController _videoController;
  bool _handedOff = false;

  @override
  void initState() {
    super.initState();
    _videoController = ref.read(videoTextureControllerProvider.notifier);
    unawaited(_videoController.openView());
  }

  @override
  void dispose() {
    unawaited(_videoController.closeView());
    super.dispose();
  }

  /// The width class at the previous build; null until the first build
  /// (an initial wide mount is a deep link, not a widening — fix 4).
  bool? _wasWide;

  /// Close = pop to the page underneath (fix 9); a deep link with
  /// nothing to pop falls back to Library.
  void _close() {
    if (context.canPop()) {
      context.pop();
    } else {
      context.go('/library');
    }
  }

  /// Audio button / output chip: Settings → Audio output (`audio` slug,
  /// WP5.5), closing any stale layer state first (fix 5).
  void _openAudioSettings() => showAudioPanel(context);

  /// Fix 4: widened past the layer breakpoint while this route is up,
  /// hand off to the shell layer (UX-D7). Only a narrow-to-wide crossing
  /// counts - navigating from a post-frame callback during the route's
  /// own mount transition corrupts go_router's page stack (reproduced
  /// in the shell tests), and entry points never open the route wide.
  /// Runs post-frame: close the route first, then open the layer (the
  /// router listener ignores player-to-shell navigations for this).
  void _maybeScheduleHandoff(bool wide) {
    final bool? wasWide = _wasWide;
    _wasWide = wide;
    if (!wide || wasWide == null || wasWide || _handedOff) {
      return;
    }
    _handedOff = true;
    final FullPlayerController notifier = ref.read(fullPlayerProvider.notifier);
    SchedulerBinding.instance.addPostFrameCallback((_) {
      if (!mounted) {
        return;
      }
      _close();
      SchedulerBinding.instance.addPostFrameCallback((_) {
        notifier.openLayer();
      });
    });
  }

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    // Select like the player bar (review nit), never the whole snapshot.
    final ({
      PlaybackState playback,
      QueueState queue,
      AudioState audio,
      PlatformState platform,
    })?
    selected = ref.watch(
      projectionProvider.select((ProjectionState s) {
        final AppSnapshot? snapshot = s.snapshot;
        return snapshot == null
            ? null
            : (
                playback: snapshot.playback,
                queue: snapshot.queue,
                audio: snapshot.audio,
                platform: snapshot.platform,
              );
      }),
    );
    final String? coverPath = ref.watch(currentCoverProvider);
    final double width = MediaQuery.sizeOf(context).width;
    final bool wide = width >= 840;

    if (selected == null) {
      // Loading (§8.2): a thin progress line, no page spinner.
      return _host(
        context,
        width,
        Scaffold(
          body: Column(
            children: <Widget>[
              if (widget.titleBar != null) widget.titleBar!,
              const AzuroseLinearProgress(),
            ],
          ),
        ),
      );
    }
    _maybeScheduleHandoff(wide);
    if (wide) {
      final ColorScheme scheme = Theme.of(context).colorScheme;
      return _host(
        context,
        width,
        Scaffold(
          body: SafeArea(
            top: widget.titleBar == null,
            bottom: true,
            left: true,
            right: true,
            child: Material(
              color: scheme.surface,
              child: Column(
                children: <Widget>[
                  if (widget.titleBar != null) widget.titleBar!,
                  Expanded(
                    child: FullPlayerWideLayout(
                      playback: selected.playback,
                      queue: selected.queue,
                      audio: selected.audio,
                      platform: selected.platform,
                      coverPath: coverPath,
                      onClose: _close,
                      onAudioPressed: _openAudioSettings,
                    ),
                  ),
                ],
              ),
            ),
          ),
        ),
      );
    }
    final Track? track = selected.playback.current;
    // WP6.5: the compact (< 600 dp) route is a full-screen tonal surface with
    // safe-area-aware chrome (Compose NowPlayingScreen parity); Medium keeps
    // the existing chrome + compact tab layout.
    if (width < 600) {
      return _host(
        context,
        width,
        CompactPlayerSurface(
          playback: selected.playback,
          queue: selected.queue,
          audio: selected.audio,
          platform: selected.platform,
          coverPath: coverPath,
          titleBar: widget.titleBar,
          onClose: _close,
          onAudioPressed: _openAudioSettings,
        ),
      );
    }
    return _host(
      context,
      width,
      Scaffold(
        body: Column(
          children: <Widget>[
            if (widget.titleBar != null) widget.titleBar!,
            Expanded(
              child: Scaffold(
                appBar: AppBar(
                  leading: IconButton(
                    icon: const Icon(AzuroseIcons.close),
                    tooltip: l10n.playerCloseFull,
                    onPressed: _close,
                  ),
                  title: Text(
                    track == null
                        ? l10n.playerNothingPlaying
                        : l10n.queueNowPlaying,
                  ),
                  actions: <Widget>[
                    IconButton(
                      icon: Icon(
                        selected.audio.muted || selected.audio.volume <= 0
                            ? AzuroseIcons.volumeOff
                            : AzuroseIcons.volumeUp,
                      ),
                      tooltip: l10n.playerAudio,
                      onPressed: _openAudioSettings,
                    ),
                    if (track != null)
                      FullPlayerActions(track: track, primaryActions: false),
                  ],
                ),
                body: FullPlayerCompactLayout(
                  playback: selected.playback,
                  queue: selected.queue,
                  audio: selected.audio,
                  platform: selected.platform,
                  coverPath: coverPath,
                  onClose: _close,
                  onAudioPressed: _openAudioSettings,
                ),
              ),
            ),
          ],
        ),
      ),
    );
  }

  /// Snackbar hosting is app-root (`AppSnackBarHost`, fix 3 round 2);
  /// this pass-through keeps the three route branches uniform.
  Widget _host(BuildContext context, double width, Widget child) => child;
}
