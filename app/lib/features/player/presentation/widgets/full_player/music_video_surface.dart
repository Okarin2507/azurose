/// The full player's cover-or-music-video surface (WP10.4).
///
/// Two modes:
/// - **Desktop video stage** (`stageMode: true`, hosted by `FullPlayerVideoLayout`):
///   fills the exact aspect-ratio box computed by the layout with zero letterboxing,
///   mounts the native `Texture` underneath a glass cover + spinner placeholder until
///   the first cropped frame arrives (matching legacy `video_body_view`), and supports
///   double-click to toggle Cinema mode (the Cover | Video toggle lives in
///   `FullPlayerHeader`).
/// - **Compact/mobile** (`stageMode: false`): displays the cover or natural-aspect
///   video above a clean `Cover | Video` segmented toggle (never overlaid on top of
///   the video picture).
library;

import 'dart:async';
import 'dart:math' as math;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:azurose/features/player/application/player_controller.dart';
import 'package:azurose/features/player/application/video_texture_controller.dart';
import 'package:azurose_ui/widgets/azurose_progress.dart';
import 'package:azurose_ui/widgets/cover_image.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

/// Cover/video media surface (desktop aspect-ratio stage or compact toggle layout).
class MusicVideoSurface extends ConsumerWidget {
  const MusicVideoSurface({
    required this.coverPath,
    required this.coverLetter,
    required this.coverSemanticLabel,
    this.extent,
    this.cornerRadius,
    this.stageMode = false,
    this.onDoubleTap,
    this.onSwipePrevious,
    this.onSwipeNext,
    this.onSwipeDown,
    super.key,
  });

  final String? coverPath;
  final String? coverLetter;
  final String? coverSemanticLabel;

  /// Square edge length for the compact layout; ignored when [stageMode] is true.
  final double? extent;

  /// Cover/video corner radius in dp; null keeps the Material square shape.
  final double? cornerRadius;

  /// Desktop Video-mode stage: fills parent constraints edge-to-edge with no
  /// overlaid toggle, showing the glass placeholder until the first frame lands.
  final bool stageMode;

  /// Double-tap callback on the desktop video stage (toggles Cinema mode).
  final VoidCallback? onDoubleTap;

  final VoidCallback? onSwipePrevious;
  final VoidCallback? onSwipeNext;
  final VoidCallback? onSwipeDown;

  static const double _defaultAspect = 16 / 9;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final YtmVideoInfo video = ref.watch(
      projectionProvider.select((ProjectionState state) => state.ytmVideo),
    );
    final int? textureId = ref.watch(videoTextureControllerProvider);
    final VideoFrameMetrics metrics = ref.watch(videoFrameMetricsProvider);
    final bool hasTexture = video.shown && textureId != null;
    final bool waitingForFirstFrame =
        hasTexture && metrics.reported && !metrics.hasFrame;
    final bool showLoadingPlaceholder =
        !hasTexture || video.loading || waitingForFirstFrame;
    final bool showSpinner = video.loading || waitingForFirstFrame;

    if (stageMode) {
      return _buildStage(
        context,
        ref,
        textureId: textureId,
        hasTexture: hasTexture,
        showLoadingPlaceholder: showLoadingPlaceholder,
        showSpinner: showSpinner,
      );
    }

    final double aspect = _resolveAspect(video, metrics);
    final Widget media = hasTexture
        ? _compactVideoFrame(
            context,
            ref,
            textureId: textureId,
            aspect: aspect,
            showPlaceholder: showLoadingPlaceholder,
            showSpinner: showSpinner,
          )
        : Stack(
            fit: StackFit.expand,
            children: <Widget>[
              _cover(context, l10n),
              if (video.loading)
                Positioned.fill(
                  child: DecoratedBox(
                    decoration: BoxDecoration(
                      color: Colors.black.withValues(alpha: 0.42),
                      borderRadius: BorderRadius.circular(cornerRadius ?? 0),
                    ),
                    child: const Center(child: AzuroseCircularProgress()),
                  ),
                ),
            ],
          );

    final double? side = extent;
    final Widget mediaBox = side == null
        ? AspectRatio(aspectRatio: hasTexture ? aspect : 1, child: media)
        : SizedBox(
            width: side,
            height: hasTexture ? (side / aspect).clamp(120.0, side) : side,
            child: media,
          );

    final Widget body = video.available
        ? Column(
            mainAxisSize: MainAxisSize.min,
            children: <Widget>[
              Flexible(child: mediaBox),
              const SizedBox(height: 10),
              _CoverVideoToggle(
                showVideo: video.shown || video.loading,
                onChanged: (bool on) => unawaited(
                  ref
                      .read(videoTextureControllerProvider.notifier)
                      .setVideoActive(on),
                ),
              ),
            ],
          )
        : mediaBox;

    if (onSwipePrevious == null && onSwipeNext == null && onSwipeDown == null) {
      return body;
    }
    final PlayerController controller = ref.read(playerControllerProvider);
    return GestureDetector(
      onHorizontalDragEnd: (DragEndDetails details) {
        final double velocity = details.primaryVelocity ?? 0;
        if (velocity > 300) {
          (onSwipePrevious ?? () => controller.previous().ignore())();
        } else if (velocity < -300) {
          (onSwipeNext ?? () => controller.next().ignore())();
        }
      },
      onVerticalDragEnd: onSwipeDown == null
          ? null
          : (DragEndDetails details) {
              if ((details.primaryVelocity ?? 0) > 300) {
                onSwipeDown!();
              }
            },
      child: body,
    );
  }

  static double _resolveAspect(YtmVideoInfo video, VideoFrameMetrics metrics) {
    final double? raw = metrics.aspect ?? video.aspect;
    if (raw != null && raw.isFinite && raw > 0) {
      return raw.clamp(0.5, 3.0);
    }
    return _defaultAspect;
  }

  Widget _buildStage(
    BuildContext context,
    WidgetRef ref, {
    required int? textureId,
    required bool hasTexture,
    required bool showLoadingPlaceholder,
    required bool showSpinner,
  }) {
    final double radius = cornerRadius ?? 18;
    final ColorScheme scheme = Theme.of(context).colorScheme;
    final Widget stage = LayoutBuilder(
      builder: (BuildContext context, BoxConstraints constraints) {
        if (hasTexture) {
          _reportSize(
            context,
            ref,
            constraints.maxWidth,
            constraints.maxHeight,
          );
        }
        return DecoratedBox(
          decoration: BoxDecoration(
            borderRadius: BorderRadius.circular(radius),
            boxShadow: <BoxShadow>[
              BoxShadow(
                color: scheme.shadow.withValues(alpha: 0.28),
                blurRadius: 28,
                offset: const Offset(0, 10),
              ),
            ],
          ),
          child: ClipRRect(
            borderRadius: BorderRadius.circular(radius),
            child: Stack(
              fit: StackFit.expand,
              children: <Widget>[
                if (hasTexture)
                  ColoredBox(
                    color: Colors.black,
                    child: Texture(
                      textureId: textureId!,
                      filterQuality: FilterQuality.medium,
                    ),
                  ),
                if (showLoadingPlaceholder)
                  _GlassVideoPlaceholder(
                    coverPath: coverPath,
                    coverLetter: coverLetter,
                    coverSemanticLabel: coverSemanticLabel,
                    stageWidth: constraints.maxWidth,
                    stageHeight: constraints.maxHeight,
                    showSpinner: showSpinner,
                  ),
              ],
            ),
          ),
        );
      },
    );
    if (onDoubleTap == null) {
      return stage;
    }
    return GestureDetector(
      behavior: HitTestBehavior.opaque,
      onDoubleTap: onDoubleTap,
      child: stage,
    );
  }

  Widget _compactVideoFrame(
    BuildContext context,
    WidgetRef ref, {
    required int textureId,
    required double aspect,
    required bool showPlaceholder,
    required bool showSpinner,
  }) {
    return LayoutBuilder(
      builder: (BuildContext context, BoxConstraints constraints) {
        _reportSize(context, ref, constraints.maxWidth, constraints.maxHeight);
        return _mediaShape(
          context,
          child: Stack(
            fit: StackFit.expand,
            children: <Widget>[
              ColoredBox(
                color: Colors.black,
                child: Texture(
                  textureId: textureId,
                  filterQuality: FilterQuality.medium,
                ),
              ),
              if (showPlaceholder)
                _GlassVideoPlaceholder(
                  coverPath: coverPath,
                  coverLetter: coverLetter,
                  coverSemanticLabel: coverSemanticLabel,
                  stageWidth: constraints.maxWidth,
                  stageHeight: constraints.maxHeight,
                  showSpinner: showSpinner,
                ),
            ],
          ),
        );
      },
    );
  }

  void _reportSize(
    BuildContext context,
    WidgetRef ref,
    double logicalWidth,
    double logicalHeight,
  ) {
    final double dpr = MediaQuery.devicePixelRatioOf(context);
    final double rawWidth = logicalWidth * dpr;
    final double rawHeight = logicalHeight * dpr;
    if (rawWidth.isFinite &&
        rawHeight.isFinite &&
        rawWidth > 0 &&
        rawHeight > 0) {
      final int width = rawWidth.clamp(1.0, 16384.0).round();
      final int height = rawHeight.clamp(1.0, 16384.0).round();
      unawaited(
        ref
            .read(videoTextureControllerProvider.notifier)
            .setSize(width, height),
      );
    }
  }

  Widget _mediaShape(BuildContext context, {required Widget child}) {
    final double? radius = cornerRadius;
    return Material(
      color: Theme.of(context).colorScheme.surfaceContainerHighest,
      shape: radius == null
          ? MaterialShapeBorder(shape: MaterialShapes.square)
          : RoundedRectangleBorder(borderRadius: BorderRadius.circular(radius)),
      clipBehavior: Clip.antiAlias,
      child: child,
    );
  }

  Widget _cover(BuildContext context, AppLocalizations l10n) {
    final bool swipable =
        onSwipeNext != null || onSwipePrevious != null || onSwipeDown != null;
    final Widget cover = Semantics(
      label: coverSemanticLabel,
      hint: swipable ? l10n.playerCoverSwipeHint : null,
      child: _mediaShape(
        context,
        child: CoverImage(
          path: coverPath,
          letter: coverLetter,
          semanticLabel: coverSemanticLabel,
        ),
      ),
    );
    if (cornerRadius == null) {
      return cover;
    }
    return DecoratedBox(
      decoration: BoxDecoration(
        borderRadius: BorderRadius.circular(cornerRadius!),
        boxShadow: <BoxShadow>[
          BoxShadow(
            color: Theme.of(context).colorScheme.shadow.withValues(alpha: 0.18),
            blurRadius: 24,
            offset: const Offset(0, 8),
          ),
        ],
      ),
      child: cover,
    );
  }
}

/// Legacy-style translucent glass loading card sized to the video stage:
/// shows the centered square cover art behind a dark scrim + progress ring
/// until the first cropped video frame lands.
class _GlassVideoPlaceholder extends StatelessWidget {
  const _GlassVideoPlaceholder({
    required this.coverPath,
    required this.coverLetter,
    required this.coverSemanticLabel,
    required this.stageWidth,
    required this.stageHeight,
    required this.showSpinner,
  });

  final String? coverPath;
  final String? coverLetter;
  final String? coverSemanticLabel;
  final double stageWidth;
  final double stageHeight;
  final bool showSpinner;

  @override
  Widget build(BuildContext context) {
    final double minDim = math.min(
      stageWidth.isFinite ? stageWidth : 320,
      stageHeight.isFinite ? stageHeight : 180,
    );
    final double artSide = (minDim * 0.62).clamp(80.0, 260.0);
    return DecoratedBox(
      decoration: BoxDecoration(
        color: Colors.black.withValues(alpha: 0.42),
        border: Border.all(color: Colors.white.withValues(alpha: 0.10)),
      ),
      child: Center(
        child: SizedBox.square(
          dimension: artSide,
          child: ClipRRect(
            borderRadius: BorderRadius.circular(14),
            child: Stack(
              fit: StackFit.expand,
              children: <Widget>[
                CoverImage(
                  path: coverPath,
                  letter: coverLetter,
                  semanticLabel: coverSemanticLabel,
                ),
                if (showSpinner) ...<Widget>[
                  ColoredBox(color: Colors.black.withValues(alpha: 0.45)),
                  const Center(child: AzuroseCircularProgress()),
                ],
              ],
            ),
          ),
        ),
      ),
    );
  }
}

class _CoverVideoToggle extends StatelessWidget {
  const _CoverVideoToggle({required this.showVideo, required this.onChanged});

  final bool showVideo;
  final ValueChanged<bool> onChanged;

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    return SegmentedButton<bool>(
      showSelectedIcon: false,
      style: SegmentedButton.styleFrom(
        visualDensity: VisualDensity.compact,
        tapTargetSize: MaterialTapTargetSize.shrinkWrap,
      ),
      segments: <ButtonSegment<bool>>[
        ButtonSegment<bool>(
          value: false,
          label: Text(l10n.playerVideoModeCover),
        ),
        ButtonSegment<bool>(
          value: true,
          label: Text(l10n.playerVideoModeVideo),
        ),
      ],
      selected: <bool>{showVideo},
      onSelectionChanged: (Set<bool> selection) {
        if (selection.isNotEmpty) {
          onChanged(selection.first);
        }
      },
    );
  }
}
