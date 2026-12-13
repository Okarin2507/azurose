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
        _scrollToActive(refine: true);
      }
    });
  }

  /// Scrolls the active line into view. An off-screen line has no context
  /// yet (the lazy list builds only near the viewport): jump near an
  /// estimated offset first, then refine with `ensureVisible` next frame.
  void _scrollToActive({required bool refine}) {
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
    if (!refine || !_scrollController.hasClients) {
      return;
    }
    final double estimate = _activeIndex * _estimatedLineExtent();
    _scrollController.jumpTo(
      estimate.clamp(0, _scrollController.position.maxScrollExtent),
    );
    SchedulerBinding.instance.addPostFrameCallback((_) {
      if (mounted && _activeIndex >= 0) {
        _scrollToActive(refine: false);
      }
    });
  }

  /// Height of any built line, or a typical line height before one builds.
  double _estimatedLineExtent() {
    for (final GlobalKey key in _lineKeys.values) {
      final RenderBox? box =
          key.currentContext?.findRenderObject() as RenderBox?;
      if (box != null && box.hasSize) {
        return box.size.height;
      }
    }
    return 52;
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
        return Semantics(
          selected: active,
          child: InkWell(
            onTap: doc.isSynced && line.canSeek
                ? () => widget.onSeekLine(line)
                : null,
            child: Padding(
              key: _keyFor(index),
              padding: const EdgeInsets.symmetric(horizontal: 20, vertical: 7),
              child: Text(line.text.isEmpty ? ' ' : line.text, style: style),
            ),
          ),
        );
      },
    );
  }
}
