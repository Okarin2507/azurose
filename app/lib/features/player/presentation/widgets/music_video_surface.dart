/// The full player's cover-or-music-video surface (WP10.4).
///
/// When `ytmVideo.available` is false the call sites keep rendering the
/// existing `FullPlayerCover`, so the widget tree and goldens are unchanged.
/// When a music video is available this surface shows the native `Texture`
/// while `ytmVideo.shown` is true (falling back to the cover otherwise), a
/// progress overlay while loading, and the official M3 Cover | Video toggle.
library;

import 'dart:async';

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:azurose/features/player/application/player_controller.dart';
import 'package:azurose/features/player/application/video_texture_controller.dart';
import 'package:azurose_ui/widgets/cover_image.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

/// Cover/video media surface with the Cover | Video toggle.
class MusicVideoSurface extends ConsumerWidget {
  const MusicVideoSurface({
    required this.coverPath,
    required this.coverLetter,
    required this.coverSemanticLabel,
    this.extent,
    this.cornerRadius,
    this.onSwipePrevious,
    this.onSwipeNext,
    this.onSwipeDown,
    super.key,
  });

  final String? coverPath;
  final String? coverLetter;
  final String? coverSemanticLabel;

  /// Square edge length for the fallback cover; the video keeps its own aspect.
  final double? extent;

  /// Cover corner radius in dp; null keeps the Material square shape.
  final double? cornerRadius;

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
    final bool showTexture = video.shown && textureId != null;
    final Widget media = showTexture
        ? _textureSurface(context, ref, textureId, video.aspect)
        : _cover(context, l10n);
    final Widget content = Stack(
      fit: StackFit.expand,
      children: <Widget>[
        media,
        if (video.loading)
          const Positioned.fill(
            child: Center(child: CircularProgressIndicator()),
          ),
        if (video.available)
          Positioned(
            left: 8,
            right: 8,
            bottom: 8,
            child: Center(
              child: _CoverVideoToggle(
                showVideo: video.shown,
                onChanged: (bool on) => unawaited(
                  ref
                      .read(videoTextureControllerProvider.notifier)
                      .setVideoActive(on),
                ),
              ),
            ),
          ),
      ],
    );
    final Widget sized = extent == null
        ? AspectRatio(aspectRatio: 1, child: content)
        : SizedBox.square(dimension: extent, child: content);
    if (onSwipePrevious == null && onSwipeNext == null && onSwipeDown == null) {
      return sized;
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
      child: sized,
    );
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

  Widget _textureSurface(
    BuildContext context,
    WidgetRef ref,
    int textureId,
    double? aspect,
  ) {
    final double ratio = aspect != null && aspect.isFinite && aspect > 0
        ? aspect
        : _defaultAspect;
    return Center(
      child: AspectRatio(
        aspectRatio: ratio,
        child: LayoutBuilder(
          builder: (BuildContext context, BoxConstraints constraints) {
            final double dpr = MediaQuery.devicePixelRatioOf(context);
            final double rawWidth = constraints.maxWidth * dpr;
            final double rawHeight = constraints.maxHeight * dpr;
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
            return _mediaShape(context, child: Texture(textureId: textureId));
          },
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
      segments: <ButtonSegment<bool>>[
        ButtonSegment<bool>(
          value: false,
          // TODO(WP10.2c merge): use l10n.playerVideoCover once the ARB lands.
          label: Text(l10n.tagFieldCover),
        ),
        const ButtonSegment<bool>(
          value: true,
          // TODO(WP10.2c merge): use l10n.playerVideoVideo once the ARB lands.
          label: Text('Video'),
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
