/// The playing row at the top of the Up next pane (WP5.4, UX_SPEC §4.6).
///
/// Cover (or the equalizer glyph while no cover path resolves), title in
/// the `primary` role, elapsed/total — the label listens to the position
/// notifier itself so ticks rebuild only it (§7.3 rule 4) — and the Track
/// catalogue menu for the current track.
library;

import 'package:azurose/core/actions/action_targets.dart';
import 'package:azurose/core/actions/catalogue_commands.dart';
import 'package:azurose/core/actions/track_actions.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/platform/capabilities.dart';
import 'package:azurose/core/platform/ios_track_support.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:azurose/core/util/format.dart';
import 'package:azurose/features/player/application/current_cover_controller.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:azurose_ui/widgets/action_menu.dart';
import 'package:azurose_ui/widgets/cover_image.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

/// The current track's row in the Up next pane.
class QueueNowPlayingRow extends ConsumerWidget {
  const QueueNowPlayingRow({
    required this.track,
    required this.currentRef,
    super.key,
  });

  final Track track;

  /// Where the track sits in the queue (for the catalogue target), if known.
  final QueueRef? currentRef;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final String? coverPath = ref.watch(currentCoverProvider);
    final TextTheme text = Theme.of(context).textTheme;
    final ColorScheme scheme = Theme.of(context).colorScheme;
    final ValueNotifier<double> position = ref.watch(playbackPositionProvider);
    final double playbackDuration = ref.watch(
      projectionProvider.select(
        (ProjectionState s) => s.snapshot?.playback.durationS ?? 0,
      ),
    );
    final double totalDuration = playbackDuration > 0
        ? playbackDuration
        : track.durationS;
    final bool compact = MediaQuery.sizeOf(context).width < 600;
    final Widget duration = RepaintBoundary(
      child: _QueueElapsedLabel(
        position: position,
        totalDuration: totalDuration,
        compact: compact,
        style: text.labelMedium,
      ),
    );
    final bool unsupported = isIosUnsupportedFormat(
      ref.watch(capabilitiesProvider),
      key: track.key,
      codec: track.codec,
    );
    final Widget menu = ActionMenuButton(
      tooltip: l10n.actionMoreOptions,
      sections: TrackActions.menu(
        ref.read(catalogueCommandsProvider),
        l10n,
        TrackTarget(
          trackKey: track.key,
          title: track.title,
          queueSection: currentRef?.section,
          queueIndex: currentRef?.index,
          playable: !unsupported,
        ),
      ),
    );
    final Widget row = Row(
      mainAxisSize: MainAxisSize.min,
      children: <Widget>[
        if (compact) Flexible(child: duration) else duration,
        menu,
      ],
    );
    final Widget trailing = compact
        ? ConstrainedBox(
            constraints: const BoxConstraints(maxWidth: 148),
            child: row,
          )
        : row;
    return ListTile(
      selected: true,
      leading: SizedBox(
        width: 40,
        height: 40,
        child: coverPath != null
            ? CoverImage(
                path: coverPath,
                decodeExtent: 40,
                letter: track.album,
              )
            : Icon(
                AzuroseIcons.equalizer,
                fill: 1,
                color: scheme.primary,
                semanticLabel: l10n.trackPlaying,
              ),
      ),
      title: Text(
        track.title,
        maxLines: 1,
        overflow: TextOverflow.ellipsis,
        style: text.bodyLarge?.copyWith(color: scheme.primary),
      ),
      subtitle: Text(
        track.artist,
        maxLines: 1,
        overflow: TextOverflow.ellipsis,
      ),
      trailing: trailing,
    );
  }
}

class _QueueElapsedLabel extends StatefulWidget {
  const _QueueElapsedLabel({
    required this.position,
    required this.totalDuration,
    required this.compact,
    required this.style,
  });

  final ValueNotifier<double> position;
  final double totalDuration;
  final bool compact;
  final TextStyle? style;

  @override
  State<_QueueElapsedLabel> createState() => _QueueElapsedLabelState();
}

class _QueueElapsedLabelState extends State<_QueueElapsedLabel> {
  late int _seconds;

  static int _roundSeconds(double value) =>
      value.isFinite ? value.round() : -1;

  @override
  void initState() {
    super.initState();
    _seconds = _roundSeconds(widget.position.value);
    widget.position.addListener(_onPosition);
  }

  @override
  void didUpdateWidget(covariant _QueueElapsedLabel oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (oldWidget.position != widget.position) {
      oldWidget.position.removeListener(_onPosition);
      _seconds = _roundSeconds(widget.position.value);
      widget.position.addListener(_onPosition);
    }
  }

  @override
  void dispose() {
    widget.position.removeListener(_onPosition);
    super.dispose();
  }

  void _onPosition() {
    final int next = _roundSeconds(widget.position.value);
    if (next != _seconds) {
      setState(() => _seconds = next);
    }
  }

  @override
  Widget build(BuildContext context) {
    final double seconds = _seconds.toDouble();
    final String label = widget.totalDuration > 0
        ? '${formatDuration(seconds)} / ${formatDuration(widget.totalDuration)}'
        : (seconds > 0 ? formatDuration(seconds) : '');
    return Text(
      label,
      maxLines: widget.compact ? 1 : null,
      overflow: widget.compact ? TextOverflow.ellipsis : null,
      style: widget.style,
    );
  }
}
