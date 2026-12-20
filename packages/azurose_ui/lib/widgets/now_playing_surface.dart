/// The cover + title/artist block shared by the player bar, the compact mini
/// player and the full player (WP5.0).
///
/// The only custom part is the cover itself (Material has no cover image), so
/// this composes [CoverImage], the official text roles and, when a position
/// notifier is given, an official `LinearProgressIndicator` that alone listens
/// to the ticks. A tick therefore rebuilds the thin progress bar, never the
/// title, the artist or the bar around it (§7.3 rule 4).
library;

import 'package:azurose_ui/widgets/cover_image.dart';
import 'package:flutter/foundation.dart';
import 'package:material_ui/material_ui.dart';

/// Where the surface is used; it changes only sizes and text roles.
enum NowPlayingLayout { bar, mini, full }

/// The now-playing block.
class NowPlayingSurface extends StatelessWidget {
  const NowPlayingSurface({
    required this.title,
    this.artist,
    this.coverPath,
    this.coverLetter,
    this.coverSemanticLabel,
    this.layout = NowPlayingLayout.bar,
    this.onTap,
    this.position,
    this.durationS = 0,
    this.coverExtent,
    this.trailing = const <Widget>[],
    super.key,
  });

  /// The track title; when empty the caller passes its "Nothing playing" string.
  final String title;

  /// The artist (or artist plus output state), already localised by the app.
  final String? artist;

  final String? coverPath;
  final String? coverLetter;
  final String? coverSemanticLabel;

  final NowPlayingLayout layout;

  /// Tap / click: open the full player (UX_SPEC §2.4).
  final VoidCallback? onTap;

  /// Live playback position in seconds; only the progress bar listens to it.
  final ValueListenable<double>? position;
  final double durationS;

  /// Overrides the cover edge length; the defaults are 48 (bar), 40 (mini)
  /// and 240 dp (full).
  final double? coverExtent;

  /// Mini layout only: controls that sit at the end of the row while the
  /// progress line above them still spans the whole surface.
  final List<Widget> trailing;

  double get _defaultCover => switch (layout) {
    NowPlayingLayout.bar => 48,
    NowPlayingLayout.mini => 40,
    NowPlayingLayout.full => 240,
  };

  @override
  Widget build(BuildContext context) {
    final TextTheme text = Theme.of(context).textTheme;
    final ColorScheme scheme = Theme.of(context).colorScheme;
    final double cover = coverExtent ?? _defaultCover;
    final Widget coverWidget = SizedBox.square(
      dimension: cover,
      child: Material(
        color: scheme.surfaceContainerHighest,
        // The official Material square carries the rounded corners (§3.6).
        shape: MaterialShapeBorder(shape: MaterialShapes.square),
        clipBehavior: Clip.antiAlias,
        child: CoverImage(
          path: coverPath,
          letter: coverLetter,
          semanticLabel: coverSemanticLabel,
          // The edge is known here, so CoverImage skips its LayoutBuilder.
          decodeExtent: cover,
        ),
      ),
    );
    // The desktop bar gives the title two tight lines (WP5.19b): long
    // Japanese/Vietnamese titles wrap instead of being chopped to a few
    // characters in the left column, and the tooltip always shows the full
    // title. The mini player keeps one line (its 64 dp height has no room
    // for two) and the full layout keeps its centred headline. At a high
    // text scale (a 14 sp label scaled past 18 dp, e.g. 200%) even the
    // two-line bar title plus the artist line would overflow the 94 dp
    // desktop bar's inner height, so the bar drops back to one line there
    // (the tooltip still carries the full title).
    final bool highTextScale = MediaQuery.textScalerOf(context).scale(14) > 18;
    final Widget titleText = Text(
      title,
      maxLines: layout == NowPlayingLayout.bar && !highTextScale ? 2 : 1,
      overflow: TextOverflow.ellipsis,
      textAlign: layout == NowPlayingLayout.full
          ? TextAlign.center
          : TextAlign.start,
      style: switch (layout) {
        NowPlayingLayout.bar => text.titleSmall?.copyWith(
          height: 1.2,
          fontWeight: FontWeight.w600,
        ),
        NowPlayingLayout.mini => text.titleSmall?.copyWith(
          fontWeight: FontWeight.w600,
        ),
        NowPlayingLayout.full => text.headlineSmall,
      },
    );
    final Widget titleBlock = Column(
      mainAxisSize: MainAxisSize.min,
      crossAxisAlignment: layout == NowPlayingLayout.full
          ? CrossAxisAlignment.center
          : CrossAxisAlignment.start,
      children: <Widget>[
        if (layout == NowPlayingLayout.bar)
          Tooltip(message: title, child: titleText)
        else
          titleText,
        if (artist != null)
          Text(
            artist!,
            maxLines: 1,
            overflow: TextOverflow.ellipsis,
            textAlign: layout == NowPlayingLayout.full
                ? TextAlign.center
                : TextAlign.start,
            style: switch (layout) {
              NowPlayingLayout.bar || NowPlayingLayout.mini =>
                text.bodySmall?.copyWith(color: scheme.onSurfaceVariant),
              NowPlayingLayout.full => text.bodyLarge?.copyWith(
                color: scheme.onSurfaceVariant,
              ),
            },
          ),
      ],
    );

    final Widget content = switch (layout) {
      NowPlayingLayout.bar => Row(
        // Shrink-wrap the cover + text so a bar can tuck a trailing heart
        // right beside the track info instead of stranding it at the pane edge.
        mainAxisSize: MainAxisSize.min,
        children: <Widget>[
          coverWidget,
          const SizedBox(width: 12),
          Flexible(child: titleBlock),
        ],
      ),
      NowPlayingLayout.mini => Row(
        children: <Widget>[
          const SizedBox(width: 12),
          coverWidget,
          const SizedBox(width: 12),
          Expanded(child: titleBlock),
          ...trailing,
        ],
      ),
      NowPlayingLayout.full => Column(
        mainAxisSize: MainAxisSize.min,
        children: <Widget>[
          coverWidget,
          const SizedBox(height: 16),
          titleBlock,
          if (position != null) ...<Widget>[
            const SizedBox(height: 16),
            _Progress(position: position!, durationS: durationS),
          ],
        ],
      ),
    };

    final Widget tappable = onTap == null
        ? content
        : InkWell(onTap: onTap, child: content);

    if (layout == NowPlayingLayout.mini && position != null) {
      return Column(
        mainAxisSize: MainAxisSize.min,
        children: <Widget>[
          _Progress(position: position!, durationS: durationS),
          Expanded(child: tappable),
        ],
      );
    }
    return tappable;
  }
}

/// The thin progress line; the only widget that rebuilds on a position tick.
class _Progress extends StatelessWidget {
  const _Progress({required this.position, required this.durationS});

  final ValueListenable<double> position;
  final double durationS;

  @override
  Widget build(BuildContext context) {
    // §7.3 rule 4 (review WP5.1 Nit 6): isolate each tick's repaint.
    return RepaintBoundary(
      child: ValueListenableBuilder<double>(
        valueListenable: position,
        builder: (BuildContext context, double value, Widget? _) =>
            LinearProgressIndicator(
              // Determinate even when nothing plays: an indeterminate bar would
              // animate forever.
              value: durationS <= 0
                  ? 0
                  : (value / durationS).clamp(0.0, 1.0).toDouble(),
              minHeight: 2,
            ),
      ),
    );
  }
}
