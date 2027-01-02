/// Dedicated desktop Music Video layout for the wide full player, matching
/// `legacy/desktop-iced/src/features/fullscreen/view.rs` (`compute_fs_video_layout`
/// + `video_body_view`).
///
/// The video fills its exact cropped/source aspect ratio with zero letterboxing,
/// the track title/chips/transport sit directly beneath it, and the translucent
/// Lyrics & Queue card sits beside it on wide windows (`>= 1100 × 460`) or below
/// it on narrower windows — unless hidden in Cinema mode (double-click on video,
/// header button, or `T` key).
library;

import 'dart:async';
import 'dart:math' as math;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:azurose/features/player/application/video_texture_controller.dart';
import 'package:azurose/features/player/application/ytm_video_panel_controller.dart';
import 'package:azurose/features/player/presentation/sections/full_player_head_section.dart';
import 'package:azurose/features/player/presentation/widgets/full_player/full_player_glass_tabs.dart';
import 'package:azurose/features/player/presentation/widgets/full_player/music_video_surface.dart';
import 'package:flutter/scheduler.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

/// Pure geometry matching legacy `compute_fs_video_layout`.
@immutable
final class _VideoStageGeometry {
  const _VideoStageGeometry({
    required this.videoW,
    required this.videoH,
    required this.panelW,
    required this.panelH,
    required this.sidePanel,
    required this.showPanel,
    required this.compactControls,
  });

  final double videoW;
  final double videoH;
  final double panelW;
  final double panelH;
  final bool sidePanel;
  final bool showPanel;
  final bool compactControls;

  static const double gap = 24;
  static const double controlsGap = 12;

  static _VideoStageGeometry compute({
    required double availW,
    required double availH,
    required double aspect,
    required bool withPanel,
  }) {
    final double clampedAspect = aspect.clamp(0.5, 3.0);
    final bool sidePanel = withPanel && availW >= 1100 && availH >= 460;
    final double panelW = sidePanel
        ? (availW * 0.28).clamp(300.0, 420.0).toDouble()
        : 0.0;
    final double colW = sidePanel
        ? math.max(320.0, availW - panelW - gap)
        : availW;
    final bool compactControls = availH < 660 || colW < 640;
    final double controlsH = compactControls ? 228.0 : 264.0;

    final double bottomPanelBudget = withPanel && !sidePanel
        ? (availH * 0.30).clamp(160.0, 260.0).toDouble()
        : 0.0;
    final double maxVideoH = math.max(
      140.0,
      availH -
          controlsH -
          controlsGap -
          (bottomPanelBudget > 0 ? bottomPanelBudget + gap : 0.0),
    );
    final double maxVideoW = math.max(240.0, colW);

    double videoW = maxVideoW;
    double videoH = videoW / clampedAspect;
    if (videoH > maxVideoH) {
      videoH = maxVideoH;
      videoW = videoH * clampedAspect;
    }
    videoW = videoW.clamp(160.0, maxVideoW).toDouble();
    videoH = videoH.clamp(90.0, maxVideoH).toDouble();

    final double leftoverH = availH - videoH - controlsGap - controlsH - gap;
    final bool showBottomPanel = withPanel && !sidePanel && leftoverH >= 150;
    final double panelH = showBottomPanel ? leftoverH : 0.0;

    return _VideoStageGeometry(
      videoW: videoW,
      videoH: videoH,
      panelW: panelW,
      panelH: panelH,
      sidePanel: sidePanel,
      showPanel: sidePanel || showBottomPanel,
      compactControls: compactControls,
    );
  }
}

/// Wide full-player body when Video mode is active or loading.
class FullPlayerVideoLayout extends ConsumerStatefulWidget {
  const FullPlayerVideoLayout({
    required this.playback,
    required this.queue,
    required this.audio,
    required this.platform,
    required this.coverPath,
    required this.track,
    required this.liked,
    required this.onLikePressed,
    required this.onAudioPressed,
    required this.onTogglePanel,
    this.mediaForeground,
    super.key,
  });

  final PlaybackState playback;
  final QueueState queue;
  final AudioState audio;
  final PlatformState platform;
  final String? coverPath;
  final Track track;
  final bool liked;
  final VoidCallback onLikePressed;
  final VoidCallback onAudioPressed;
  final VoidCallback onTogglePanel;
  final Color? mediaForeground;

  @override
  ConsumerState<FullPlayerVideoLayout> createState() =>
      _FullPlayerVideoLayoutState();
}

class _FullPlayerVideoLayoutState extends ConsumerState<FullPlayerVideoLayout> {
  bool _hintScheduled = false;

  void _maybeScheduleHint(
    AppLocalizations l10n,
    YtmVideoPanelState panel,
    bool videoShown,
  ) {
    if (_hintScheduled ||
        !videoShown ||
        !panel.loaded ||
        panel.hintShown ||
        panel.hidden) {
      return;
    }
    _hintScheduled = true;
    final String hint = l10n.playerVideoPanelHint;
    SchedulerBinding.instance.addPostFrameCallback((_) {
      if (!mounted) {
        return;
      }
      unawaited(ref.read(ytmVideoPanelProvider.notifier).maybeShowHint(hint));
    });
  }

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final YtmVideoInfo video = ref.watch(
      projectionProvider.select((ProjectionState s) => s.ytmVideo),
    );
    final VideoFrameMetrics metrics = ref.watch(videoFrameMetricsProvider);
    final YtmVideoPanelState panel = ref.watch(ytmVideoPanelProvider);
    _maybeScheduleHint(l10n, panel, video.shown);

    final double aspect = (metrics.aspect ?? video.aspect ?? (16 / 9))
        .clamp(0.5, 3.0)
        .toDouble();

    return LayoutBuilder(
      builder: (BuildContext context, BoxConstraints constraints) {
        final double padH = constraints.maxWidth < 960 ? 16 : 24;
        final double padV = constraints.maxHeight < 580 ? 10 : 16;
        final double availW = math.max(320.0, constraints.maxWidth - padH * 2);
        final double availH = math.max(240.0, constraints.maxHeight - padV * 2);
        final _VideoStageGeometry geo = _VideoStageGeometry.compute(
          availW: availW,
          availH: availH,
          aspect: aspect,
          withPanel: !panel.hidden,
        );
        final double mainColW = geo.sidePanel
            ? math.max(320.0, availW - geo.panelW - _VideoStageGeometry.gap)
            : availW;
        final double controlsMaxW = math
            .min(mainColW, math.max(geo.videoW, 560.0))
            .clamp(280.0, mainColW)
            .toDouble();

        final Widget mainColumn = Column(
          mainAxisAlignment: MainAxisAlignment.center,
          crossAxisAlignment: CrossAxisAlignment.center,
          children: <Widget>[
            Flexible(
              child: ConstrainedBox(
                constraints: BoxConstraints(
                  maxWidth: geo.videoW,
                  maxHeight: geo.videoH,
                ),
                child: AspectRatio(
                  aspectRatio: aspect,
                  child: MusicVideoSurface(
                    coverPath: widget.coverPath,
                    coverLetter: widget.track.album,
                    coverSemanticLabel: widget.track.title,
                    cornerRadius: 18,
                    stageMode: true,
                    onDoubleTap: widget.onTogglePanel,
                  ),
                ),
              ),
            ),
            const SizedBox(height: _VideoStageGeometry.controlsGap),
            SizedBox(
              width: controlsMaxW,
              child: FullPlayerHeadSection(
                track: widget.track,
                platform: widget.platform,
                audio: widget.audio,
                playback: widget.playback,
                queue: widget.queue,
                mediaForeground: widget.mediaForeground,
                liked: widget.liked,
                compact: geo.compactControls,
                onLikePressed: widget.onLikePressed,
                onAudioPressed: widget.onAudioPressed,
              ),
            ),
          ],
        );

        final Widget body;
        if (geo.sidePanel) {
          body = Row(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: <Widget>[
              Expanded(child: Center(child: mainColumn)),
              const SizedBox(width: _VideoStageGeometry.gap),
              SizedBox(
                width: geo.panelW,
                child: FullPlayerGlassTabs(
                  onDarkBackdrop: widget.mediaForeground != null,
                ),
              ),
            ],
          );
        } else if (geo.showPanel && geo.panelH > 0) {
          body = Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: <Widget>[
              Expanded(child: Center(child: mainColumn)),
              const SizedBox(height: _VideoStageGeometry.gap),
              SizedBox(
                height: geo.panelH,
                child: FullPlayerGlassTabs(
                  onDarkBackdrop: widget.mediaForeground != null,
                ),
              ),
            ],
          );
        } else {
          body = Center(child: mainColumn);
        }

        return Padding(
          padding: EdgeInsets.symmetric(horizontal: padH, vertical: padV),
          child: body,
        );
      },
    );
  }
}
