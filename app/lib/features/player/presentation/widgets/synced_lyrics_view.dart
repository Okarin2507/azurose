/// The synced/plain lyrics list (WP5.4, UX_SPEC §4.6 S10).
///
/// The one custom widget §3.6 allows where Material has no component. It
/// listens to the position notifier itself (§7.3 rule 4): a tick that stays
/// inside the current line rebuilds nothing; crossing a line boundary
/// highlights that line in the `primary` role at a larger text style and
/// scrolls it into view. Tapping a synced line seeks (the caller sends the
/// command); plain lines have no timestamps and never seek.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter/scheduler.dart';
import 'package:material_ui/material_ui.dart';

/// The line active at [seconds], or -1 before the first line / for plain
/// lyrics (every line untimed).
int activeLyricLine(LyricsDoc doc, double seconds) {
  if (!doc.isSynced) {
    return -1;
  }
  int active = -1;
  for (int index = 0; index < doc.lines.length; index++) {
    final double start = doc.lines[index].seconds;
    if (start < 0) {
      continue;
    }
    if (start <= seconds) {
      active = index;
    } else {
      break;
    }
  }
  return active;
}

/// Scrolling synced lyrics with click-to-seek.
class SyncedLyricsView extends StatefulWidget {
  const SyncedLyricsView({
    required this.doc,
    required this.positionListenable,
    required this.onSeekLine,
    super.key,
  });

  final LyricsDoc doc;

  /// The live playback position in seconds (the projection store's notifier).
  final ValueListenable<double> positionListenable;

  /// A synced line was tapped; its [LyricLine.seconds] is the seek target.
  final ValueChanged<LyricLine> onSeekLine;

  @override
  State<SyncedLyricsView> createState() => _SyncedLyricsViewState();
}

class _SyncedLyricsViewState extends State<SyncedLyricsView> {
  final ScrollController _scrollController = ScrollController();
  final Map<int, GlobalKey> _lineKeys = <int, GlobalKey>{};
  int _activeIndex = -2;
  bool _scrollQueued = false;

  @override
  void initState() {
    super.initState();
    widget.positionListenable.addListener(_onPosition);
    _activeIndex = activeLyricLine(widget.doc, widget.positionListenable.value);
    // Opened mid-song (e.g. paused at 120 s): land on the active line
    // instead of line 0 (WP5.4 review round 2).
    _queueScroll();
  }

  @override
  void didUpdateWidget(covariant SyncedLyricsView oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (!identical(oldWidget.positionListenable, widget.positionListenable)) {
      oldWidget.positionListenable.removeListener(_onPosition);
      widget.positionListenable.addListener(_onPosition);
    }
    if (oldWidget.doc != widget.doc) {
      _lineKeys.clear();
      _activeIndex = activeLyricLine(
        widget.doc,
        widget.positionListenable.value,
      );
      _queueScroll();
    }
  }

  @override
  void dispose() {
    widget.positionListenable.removeListener(_onPosition);
    _scrollController.dispose();
    super.dispose();
  }

  void _onPosition() {
    final int next = activeLyricLine(
      widget.doc,
      widget.positionListenable.value,
    );
    if (next == _activeIndex) {
      return;
    }
    setState(() => _activeIndex = next);
    _queueScroll();
  }

  GlobalKey _keyFor(int index) =>
      _lineKeys.putIfAbsent(index, () => GlobalKey(debugLabel: 'lyric-$index'));

  void _queueScroll() {
    if (_scrollQueued || _activeIndex < 0) {
      return;
    }
    _scrollQueued = true;
    SchedulerBinding.instance.addPostFrameCallback((_) {
      _scrollQueued = false;
      if (mounted && _activeIndex >= 0) {
        _scrollToActive(_maxEstimatePasses);
      }
    });
  }

  /// How many estimate-and-jump passes an off-screen target gets before
  /// the view gives up (each pass builds more lines to measure).
  static const int _maxEstimatePasses = 4;

  /// Scrolls the active line into view. An off-screen line has no context
  /// yet (the lazy list builds only near the viewport): jump to an offset
  /// estimated from the lines built so far, then retry next frame with the
  /// newly built lines measured, at most [passesLeft] times. Line heights
  /// vary (wrapping), so one estimate from a single line can miss (WP5.4
  /// review round 3).
  void _scrollToActive(int passesLeft) {
    final BuildContext? lineContext = _keyFor(_activeIndex).currentContext;
    if (lineContext != null) {
      final bool reduceMotion = MediaQuery.disableAnimationsOf(context);
      Scrollable.ensureVisible(
        lineContext,
        alignment: 0.35,
        duration: reduceMotion
            ? Duration.zero
            : const Duration(milliseconds: 250),
        curve: Curves.easeOutCubic,
      );
      return;
    }
    if (passesLeft <= 0 || !_scrollController.hasClients) {
      return;
    }
    final ScrollPosition position = _scrollController.position;
    final double estimate = _estimatedOffset(_activeIndex);
    position.jumpTo(
      estimate.clamp(position.minScrollExtent, position.maxScrollExtent),
    );
    SchedulerBinding.instance.addPostFrameCallback((_) {
      if (mounted && _activeIndex >= 0) {
        _scrollToActive(passesLeft - 1);
      }
    });
  }

  /// Scroll offset estimated for line [target]: from the built line nearest
  /// to it, stepping by the mean height of every built line; before any
  /// line builds, a typical line height from the top.
  double _estimatedOffset(int target) {
    final RenderObject? viewport = context.findRenderObject();
    final double pixels = _scrollController.position.pixels;
    double totalHeight = 0;
    int measured = 0;
    int? nearestIndex;
    double nearestTop = 0;
    _lineKeys.forEach((int index, GlobalKey key) {
      final RenderObject? object = key.currentContext?.findRenderObject();
      if (object is! RenderBox || !object.hasSize || !object.attached) {
        return;
      }
      totalHeight += object.size.height;
      measured++;
      if (nearestIndex == null ||
          (index - target).abs() < (nearestIndex! - target).abs()) {
        nearestIndex = index;
        nearestTop =
            pixels + object.localToGlobal(Offset.zero, ancestor: viewport).dy;
      }
    });
    if (measured == 0 || nearestIndex == null) {
      return target * 52.0;
    }
    return nearestTop + (target - nearestIndex!) * (totalHeight / measured);
  }

  @override
  Widget build(BuildContext context) {
    final TextTheme text = Theme.of(context).textTheme;
    final ColorScheme scheme = Theme.of(context).colorScheme;
    final LyricsDoc doc = widget.doc;
    return ListView.builder(
      controller: _scrollController,
      padding: const EdgeInsets.symmetric(vertical: 12),
      itemCount: doc.lines.length,
      itemBuilder: (BuildContext context, int index) {
        final LyricLine line = doc.lines[index];
        final bool active = index == _activeIndex;
        final TextStyle? style = active
            ? text.titleMedium?.copyWith(color: scheme.primary)
            : text.bodyLarge?.copyWith(color: scheme.onSurfaceVariant);
        // The active line carries the filled music-note glyph in a subtle
        // rounded highlight pill (WP5.19b); inactive lines keep the same
        // text inset (an invisible icon slot) so the column never shifts.
        final Widget row = Row(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: <Widget>[
            if (active) ...<Widget>[
              Icon(
                AzuroseIcons.musicNote,
                fill: 1,
                size: 16,
                color: scheme.primary,
              ),
              const SizedBox(width: 8),
            ] else
              const SizedBox(width: 24),
            Expanded(
              child: Text(line.text.isEmpty ? ' ' : line.text, style: style),
            ),
          ],
        );
        return Semantics(
          selected: active,
          child: InkWell(
            onTap: doc.isSynced && line.canSeek
                ? () => widget.onSeekLine(line)
                : null,
            child: Padding(
              key: _keyFor(index),
              padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 4),
              child: active
                  ? DecoratedBox(
                      decoration: BoxDecoration(
                        color: scheme.primaryContainer.withValues(alpha: 0.5),
                        borderRadius: BorderRadius.circular(12),
                      ),
                      child: Padding(
                        padding: const EdgeInsets.symmetric(
                          horizontal: 12,
                          vertical: 8,
                        ),
                        child: row,
                      ),
                    )
                  : Padding(
                      padding: const EdgeInsets.symmetric(
                        horizontal: 12,
                        vertical: 8,
                      ),
                      child: row,
                    ),
            ),
          ),
        );
      },
    );
  }
}
