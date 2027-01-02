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
import 'package:azurose/features/player/presentation/widgets/full_player/full_player_actions.dart';
import 'package:azurose/features/player/presentation/widgets/full_player/full_player_backdrop.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:azurose_ui/theme/motion.dart';
import 'package:flutter/physics.dart';
import 'package:material_ui/material_ui.dart';

/// The compact full-player chrome plus tab layout with interactive vertical
/// drag-to-dismiss feedback.
class CompactPlayerSurface extends StatefulWidget {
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
  State<CompactPlayerSurface> createState() => _CompactPlayerSurfaceState();
}

class _CompactPlayerSurfaceState extends State<CompactPlayerSurface>
    with SingleTickerProviderStateMixin {
  static const double _dismissDistanceDp = 120;
  static const double _dismissVelocity = 300;

  late final AnimationController _settleController;
  double _dragOffset = 0;
  int _settleGen = 0;

  @override
  void initState() {
    super.initState();
    _settleController = AnimationController.unbounded(vsync: this)
      ..addListener(_onSettleTick);
  }

  @override
  void dispose() {
    _settleController.dispose();
    super.dispose();
  }

  void _onSettleTick() {
    if (!mounted) {
      return;
    }
    final double clamped = _settleController.value.clamp(0.0, double.infinity);
    if (clamped != _dragOffset) {
      setState(() => _dragOffset = clamped);
    }
  }

  void _settleToZero() {
    if (!mounted || _dragOffset == 0) {
      return;
    }
    if (MediaQuery.disableAnimationsOf(context)) {
      setState(() => _dragOffset = 0);
      return;
    }
    final AzuroseMotion motion =
        Theme.of(context).extension<AzuroseMotion>() ??
        AzuroseMotion.expressive;
    final int gen = ++_settleGen;
    _settleController.stop();
    _settleController.value = _dragOffset;
    _settleController
        .animateWith(
          SpringSimulation(motion.spatialDefault, _dragOffset, 0, 0),
        )
        .whenCompleteOrCancel(() {
          if (mounted && gen == _settleGen && _dragOffset != 0) {
            setState(() => _dragOffset = 0);
          }
        });
  }

  void _onVerticalDragUpdate(DragUpdateDetails details) {
    if (_settleController.isAnimating) {
      _settleGen++;
      _settleController.stop();
    }
    final double next = (_dragOffset + details.delta.dy).clamp(
      0.0,
      double.infinity,
    );
    if (next != _dragOffset) {
      setState(() => _dragOffset = next);
    }
  }

  void _onVerticalDragEnd(DragEndDetails details) {
    final double velocity = details.primaryVelocity ?? 0;
    if (velocity > _dismissVelocity ||
        (_dragOffset > _dismissDistanceDp && velocity >= 0)) {
      widget.onClose();
      return;
    }
    _settleToZero();
  }

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final ColorScheme scheme = Theme.of(context).colorScheme;
    final Track? track = widget.playback.current;
    return Scaffold(
      backgroundColor: _dragOffset > 0 && widget.titleBar == null
          ? scheme.surface.withValues(alpha: 0)
          : scheme.surface,
      body: GestureDetector(
        behavior: HitTestBehavior.opaque,
        onVerticalDragUpdate: _onVerticalDragUpdate,
        onVerticalDragEnd: _onVerticalDragEnd,
        onVerticalDragCancel: _settleToZero,
        child: Transform.translate(
          offset: Offset(0, _dragOffset),
          child: Stack(
            fit: StackFit.expand,
            children: <Widget>[
              // Tonal cover-seeded backdrop: the scheme follows the cover accent;
              // `blurBackdrop: false` keeps it a pure gradient with no blur.
              Positioned.fill(
                child: FullPlayerBackdrop(
                  coverPath: widget.coverPath,
                  track: track,
                  blurBackdrop: false,
                ),
              ),
              SafeArea(
                top: widget.titleBar == null,
                bottom: true,
                left: true,
                right: true,
                child: Column(
                  children: <Widget>[
                    ?widget.titleBar,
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
                        onPressed: widget.onClose,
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
                            widget.audio.muted || widget.audio.volume <= 0
                                ? AzuroseIcons.volumeOff
                                : AzuroseIcons.volumeUp,
                          ),
                          tooltip: l10n.playerAudio,
                          onPressed: widget.onAudioPressed,
                        ),
                        if (track != null)
                          FullPlayerActions(track: track, primaryActions: false),
                      ],
                    ),
                    Expanded(
                      child: FullPlayerCompactLayout(
                        playback: widget.playback,
                        queue: widget.queue,
                        audio: widget.audio,
                        platform: widget.platform,
                        coverPath: widget.coverPath,
                        onClose: widget.onClose,
                        onAudioPressed: widget.onAudioPressed,
                      ),
                    ),
                  ],
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }
}
