/// The synced/plain lyrics list (WP5.4, UX_SPEC §4.6 S10).
///
/// The one custom widget §3.6 allows where Material has no component. It
/// listens to the position notifier itself (§7.3 rule 4): a tick that stays
/// inside the current line rebuilds nothing; crossing a line boundary
/// smoothly animates that line's highlight pill, typography, scale, opacity,
/// and Material `music_note_2` indicator while gliding it into view. Auto-scroll
/// cooperates with Lenis smooth scrolling and touch drags by yielding briefly
/// while the user is manually scrolling. Tapping a synced line seeks (the
/// caller sends the command); plain lines have no timestamps and never seek.
library;

import 'dart:async';

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:azurose_ui/theme/motion.dart';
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

/// Scrolling synced lyrics with click-to-seek and expressive line transitions.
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
  static const Duration _lineAnimDuration = Duration(milliseconds: 320);
  static const Duration _scrollGlideDuration = Duration(milliseconds: 420);
  static const Duration _manualScrollHold = Duration(milliseconds: 2400);

  final ScrollController _scrollController = ScrollController();
  final Map<int, GlobalKey> _lineKeys = <int, GlobalKey>{};
  int _activeIndex = -2;
  bool _scrollQueued = false;
  bool _programmaticScroll = false;
  bool _manualHold = false;
  Timer? _manualHoldTimer;

  @override
  void initState() {
    super.initState();
    widget.positionListenable.addListener(_onPosition);
    _activeIndex = activeLyricLine(widget.doc, widget.positionListenable.value);
    // Opened mid-song (e.g. paused at 120 s): land on the active line
    // instead of line 0 (WP5.4 review round 2).
    _queueScroll(force: true);
  }

  @override
  void didUpdateWidget(covariant SyncedLyricsView oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (!identical(oldWidget.positionListenable, widget.positionListenable)) {
      oldWidget.positionListenable.removeListener(_onPosition);
      widget.positionListenable.addListener(_onPosition);
    }
    if (oldWidget.doc != widget.doc) {
      _clearManualHold();
      _lineKeys.clear();
      _activeIndex = activeLyricLine(
        widget.doc,
        widget.positionListenable.value,
      );
      _queueScroll(force: true);
    }
  }

  @override
  void dispose() {
    _manualHoldTimer?.cancel();
    _manualHoldTimer = null;
    widget.positionListenable.removeListener(_onPosition);
    _scrollController.dispose();
    super.dispose();
  }

  void _clearManualHold() {
    _manualHoldTimer?.cancel();
    _manualHoldTimer = null;
    _manualHold = false;
  }

  void _engageManualHold() {
    _manualHold = true;
    _manualHoldTimer?.cancel();
    _manualHoldTimer = Timer(_manualScrollHold, () {
      _manualHoldTimer = null;
      _manualHold = false;
    });
  }

  bool _onScrollNotification(ScrollNotification notification) {
    if (notification.depth != 0 || _programmaticScroll) {
      return false;
    }
    if (notification is ScrollStartNotification ||
        notification is ScrollUpdateNotification ||
        notification is UserScrollNotification) {
      _engageManualHold();
    }
    return false;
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

  void _queueScroll({bool force = false}) {
    if (_scrollQueued || _activeIndex < 0) {
      return;
    }
    if (!force && _manualHold) {
      return;
    }
    _scrollQueued = true;
    SchedulerBinding.instance.addPostFrameCallback((_) {
      _scrollQueued = false;
      if (mounted && _activeIndex >= 0 && (force || !_manualHold)) {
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
      final AzuroseMotion motion =
          Theme.of(context).extension<AzuroseMotion>() ??
          AzuroseMotion.expressive;
      _programmaticScroll = true;
      Scrollable.ensureVisible(
        lineContext,
        alignment: 0.35,
        duration: reduceMotion ? Duration.zero : _scrollGlideDuration,
        curve: motion.emphasizedDecelerate,
      ).whenComplete(() {
        _programmaticScroll = false;
      });
      return;
    }
    if (passesLeft <= 0 || !_scrollController.hasClients) {
      return;
    }
    final ScrollPosition position = _scrollController.position;
    final double estimate = _estimatedOffset(_activeIndex);
    _programmaticScroll = true;
    position.jumpTo(
      estimate.clamp(position.minScrollExtent, position.maxScrollExtent),
    );
    _programmaticScroll = false;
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
    final AzuroseMotion motion =
        Theme.of(context).extension<AzuroseMotion>() ??
        AzuroseMotion.expressive;
    final bool reduceMotion = MediaQuery.disableAnimationsOf(context);
    final Duration animDuration = reduceMotion
        ? Duration.zero
        : _lineAnimDuration;
    final TextStyle activeStyle =
        (text.titleMedium ?? const TextStyle(fontSize: 16)).copyWith(
          color: scheme.primary,
          fontWeight: FontWeight.w600,
        );
    final TextStyle inactiveStyle =
        (text.bodyLarge ?? const TextStyle(fontSize: 16)).copyWith(
          color: scheme.onSurfaceVariant,
        );
    final Color pillColor = scheme.primaryContainer.withValues(alpha: 0.5);
    final LyricsDoc doc = widget.doc;
    return NotificationListener<ScrollNotification>(
      onNotification: _onScrollNotification,
      child: ListView.builder(
        controller: _scrollController,
        addAutomaticKeepAlives: false,
        padding: const EdgeInsets.symmetric(vertical: 12),
        itemCount: doc.lines.length,
        itemBuilder: (BuildContext context, int index) {
          final LyricLine line = doc.lines[index];
          final bool active = index == _activeIndex;
          return _AnimatedLyricRow(
            key: ValueKey<int>(index),
            lineKey: _keyFor(index),
            text: line.text.isEmpty ? ' ' : line.text,
            active: active,
            isSynced: doc.isSynced,
            canSeek: doc.isSynced && line.canSeek,
            activeStyle: activeStyle,
            inactiveStyle: inactiveStyle,
            pillColor: pillColor,
            iconColor: scheme.primary,
            duration: animDuration,
            curve: motion.emphasizedDecelerate,
            reduceMotion: reduceMotion,
            onTap: () {
              _clearManualHold();
              widget.onSeekLine(line);
            },
          );
        },
      ),
    );
  }
}

/// One lyric row with smooth typography, pill, scale, opacity and note-badge
/// animations driven by a single 0..1 progress tween.
class _AnimatedLyricRow extends StatelessWidget {
  const _AnimatedLyricRow({
    required this.lineKey,
    required this.text,
    required this.active,
    required this.isSynced,
    required this.canSeek,
    required this.activeStyle,
    required this.inactiveStyle,
    required this.pillColor,
    required this.iconColor,
    required this.duration,
    required this.curve,
    required this.reduceMotion,
    required this.onTap,
    super.key,
  });

  final GlobalKey lineKey;
  final String text;
  final bool active;
  final bool isSynced;
  final bool canSeek;
  final TextStyle activeStyle;
  final TextStyle inactiveStyle;
  final Color pillColor;
  final Color iconColor;
  final Duration duration;
  final Curve curve;
  final bool reduceMotion;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final Widget noteSlot = SizedBox(
      width: 28,
      child: Align(
        alignment: AlignmentDirectional.centerStart,
        child: reduceMotion
            ? (active
                  ? Icon(
                      AzuroseIcons.musicNote2,
                      fill: 1,
                      size: 20,
                      color: iconColor,
                    )
                  : const SizedBox(width: 20, height: 20))
            : AnimatedSwitcher(
                duration: const Duration(milliseconds: 240),
                reverseDuration: Duration.zero,
                switchInCurve: Curves.easeOutBack,
                switchOutCurve: Curves.linear,
                transitionBuilder:
                    (Widget child, Animation<double> animation) =>
                        FadeTransition(
                          opacity: animation,
                          child: ScaleTransition(
                            scale: Tween<double>(
                              begin: 0.6,
                              end: 1.0,
                            ).animate(animation),
                            child: child,
                          ),
                        ),
                child: active
                    ? Icon(
                        AzuroseIcons.musicNote2,
                        key: const ValueKey<bool>(true),
                        fill: 1,
                        size: 20,
                        color: iconColor,
                      )
                    : const SizedBox(
                        key: ValueKey<bool>(false),
                        width: 20,
                        height: 20,
                      ),
              ),
      ),
    );

    return Semantics(
      selected: active,
      child: InkWell(
        onTap: canSeek ? onTap : null,
        borderRadius: BorderRadius.circular(12),
        child: Padding(
          key: lineKey,
          padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 4),
          child: TweenAnimationBuilder<double>(
            tween: Tween<double>(end: active ? 1.0 : 0.0),
            duration: duration,
            curve: curve,
            builder: (BuildContext context, double t, Widget? _) {
              final double clamped = t.clamp(0.0, 1.0);
              final TextStyle resolvedStyle =
                  TextStyle.lerp(inactiveStyle, activeStyle, clamped) ??
                  (active ? activeStyle : inactiveStyle);
              final Color background =
                  Color.lerp(Colors.transparent, pillColor, clamped) ??
                  Colors.transparent;
              final double scale = isSynced ? 0.97 + 0.03 * clamped : 1.0;
              final double opacity = isSynced ? 0.72 + 0.28 * clamped : 1.0;
              return Opacity(
                opacity: opacity,
                child: Transform.scale(
                  scale: scale,
                  alignment: AlignmentDirectional.centerStart,
                  child: DecoratedBox(
                    decoration: BoxDecoration(
                      color: background,
                      borderRadius: BorderRadius.circular(12),
                    ),
                    child: Padding(
                      padding: const EdgeInsets.symmetric(
                        horizontal: 12,
                        vertical: 8,
                      ),
                      child: Row(
                        crossAxisAlignment: CrossAxisAlignment.center,
                        children: <Widget>[
                          noteSlot,
                          Expanded(child: Text(text, style: resolvedStyle)),
                        ],
                      ),
                    ),
                  ),
                ),
              );
            },
          ),
        ),
      ),
    );
  }
}
