/// The recap story frame (UX_SPEC §4.9 S15): a fullscreen-dialog surface with the
/// segmented progress strip, tap zones (right advances, left goes back), keyboard
/// arrows/space/enter/esc, and the last slide's Open stats / Done actions.
///
/// Closing marks the recap seen per the controller's rule (§4.9): leaving the last
/// slide, or closing a finished period — never a mid-story close of a running period.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose_ui/widgets/state_message.dart';
import 'package:azurose/features/stats/application/recap_controller.dart';
import 'package:azurose/features/stats/application/stats_controller.dart';
import 'package:azurose/features/stats/presentation/widgets/recap_slides.dart';
import 'package:azurose/features/stats/stats.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:azurose_ui/widgets/azurose_progress.dart';
import 'package:flutter/services.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';

/// The fullscreen recap story for [period].
class RecapStorySection extends ConsumerStatefulWidget {
  const RecapStorySection({
    required this.period,
    this.fromDue = false,
    super.key,
  });

  final RecapPeriod period;

  /// Opened from the due card on Stats.
  final bool fromDue;

  @override
  ConsumerState<RecapStorySection> createState() => _RecapStorySectionState();
}

class _RecapStorySectionState extends ConsumerState<RecapStorySection> {
  final FocusNode _focus = FocusNode(debugLabel: 'recap-story');

  /// Explicit nodes for the footer controls: the story's Enter/Space guard
  /// (§9.1 focused-widget-wins) needs to tell a focused button from the story
  /// node itself, and tests focus these directly.
  final FocusNode _previousFocus = FocusNode(debugLabel: 'recap-previous');
  final FocusNode _nextFocus = FocusNode(debugLabel: 'recap-next');
  final FocusNode _doneFocus = FocusNode(debugLabel: 'recap-done');
  int _index = 0;
  bool _closing = false;

  RecapController get _controller =>
      ref.read(recapControllerProvider(widget.period).notifier);

  @override
  void initState() {
    super.initState();
    if (widget.fromDue) {
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (mounted) {
          _controller.markFromDue();
        }
      });
    }
  }

  @override
  void dispose() {
    _focus.dispose();
    _previousFocus.dispose();
    _nextFocus.dispose();
    _doneFocus.dispose();
    super.dispose();
  }

  Future<void> _close({required bool completed, bool openStats = false}) async {
    if (_closing) {
      return;
    }
    _closing = true;
    if (openStats) {
      // "Open stats" (1.0 parity): show this recap's period on the Stats page.
      ref.read(statsControllerProvider.notifier).setPeriod(widget.period);
    }
    await _controller.close(completed: completed);
    if (!mounted) {
      return;
    }
    if (completed && widget.fromDue) {
      ref.read(statsControllerProvider.notifier).completeDue(widget.period);
    }
    if (context.canPop()) {
      context.pop();
    } else {
      context.go(StatsRoutes.stats);
    }
  }

  void _next(List<RecapSlideKind> slides, {required bool finish}) {
    if (_index < slides.length - 1) {
      setState(() => _index++);
    } else if (finish) {
      _close(completed: true);
    }
  }

  void _previous() {
    if (_index > 0) {
      setState(() => _index--);
    }
  }

  KeyEventResult _onKey(FocusNode node, KeyEvent event) {
    if (event is! KeyDownEvent) {
      return KeyEventResult.ignored;
    }
    final RecapState state = ref.read(recapControllerProvider(widget.period));
    final List<RecapSlideKind> slides = state.summary == null
        ? const <RecapSlideKind>[]
        : recapSlidesFor(state.summary!);
    final LogicalKeyboardKey key = event.logicalKey;
    if (key == LogicalKeyboardKey.escape) {
      _close(completed: false);
      return KeyEventResult.handled;
    }
    // Advance/back keys only count on a ready story with slides: while loading
    // or failed, an empty slide list must never read as "finished" (r1
    // important 4). Enter/Space additionally fire only when the story node
    // itself holds primary focus — a focused button (Close, Previous, Done)
    // keeps its own activation, per the focused-widget-wins rule (§9.1).
    final bool ready = state.phase == RecapPhase.ready && slides.isNotEmpty;
    if (!ready) {
      return KeyEventResult.ignored;
    }
    if (key == LogicalKeyboardKey.arrowRight) {
      _next(slides, finish: true);
      return KeyEventResult.handled;
    }
    if (key == LogicalKeyboardKey.space || key == LogicalKeyboardKey.enter) {
      if (!_focus.hasPrimaryFocus) {
        return KeyEventResult.ignored;
      }
      _next(slides, finish: true);
      return KeyEventResult.handled;
    }
    if (key == LogicalKeyboardKey.arrowLeft) {
      _previous();
      return KeyEventResult.handled;
    }
    return KeyEventResult.ignored;
  }

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final RecapState state = ref.watch(recapControllerProvider(widget.period));
    final ColorScheme scheme = Theme.of(context).colorScheme;
    final List<RecapSlideKind> slides = state.summary == null
        ? const <RecapSlideKind>[]
        : recapSlidesFor(state.summary!);
    if (_index >= slides.length && slides.isNotEmpty) {
      _index = slides.length - 1;
    }
    final bool isLast = slides.isNotEmpty && _index == slides.length - 1;

    return Focus(
      focusNode: _focus,
      autofocus: true,
      onKeyEvent: _onKey,
      child: Material(
        color: scheme.surface,
        child: Stack(
          children: <Widget>[
            Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: <Widget>[
                Padding(
                  padding: const EdgeInsets.fromLTRB(16, 12, 8, 0),
                  child: Row(
                    children: <Widget>[
                      Expanded(
                        child: Semantics(
                          label: slides.isEmpty
                              ? ''
                              : l10n.statsRecapProgressLabel(
                                  _index + 1,
                                  slides.length,
                                ),
                          child: Row(
                            children: <Widget>[
                              for (
                                int i = 0;
                                i < slides.length;
                                i++
                              ) ...<Widget>[
                                if (i > 0) const SizedBox(width: 6),
                                Expanded(
                                  child: Container(
                                    height: 4,
                                    decoration: BoxDecoration(
                                      color: i < _index
                                          ? scheme.onSurface
                                          : i == _index
                                          ? scheme.primary
                                          : scheme.onSurfaceVariant.withValues(
                                              alpha: 0.35,
                                            ),
                                      borderRadius: BorderRadius.circular(2),
                                    ),
                                  ),
                                ),
                              ],
                            ],
                          ),
                        ),
                      ),
                      IconButton(
                        tooltip: l10n.statsRecapCloseTooltip,
                        icon: const Icon(AzuroseIcons.close),
                        onPressed: () => _close(completed: false),
                      ),
                    ],
                  ),
                ),
                Expanded(child: _slideBody(state, slides, isLast)),
                Padding(
                  padding: const EdgeInsets.fromLTRB(16, 0, 16, 16),
                  child: Row(
                    children: <Widget>[
                      TextButton(
                        focusNode: _previousFocus,
                        onPressed: _index == 0 ? null : _previous,
                        child: Text(l10n.statsRecapPreviousSlide),
                      ),
                      const Spacer(),
                      if (!isLast)
                        FilledButton(
                          focusNode: _nextFocus,
                          onPressed: slides.isEmpty
                              ? null
                              : () => _next(slides, finish: false),
                          child: Text(l10n.statsRecapNextSlide),
                        )
                      else if (slides.isNotEmpty) ...<Widget>[
                        TextButton(
                          onPressed: () =>
                              _close(completed: true, openStats: true),
                          child: Text(l10n.statsRecapOpenStats),
                        ),
                        const SizedBox(width: 8),
                        FilledButton(
                          focusNode: _doneFocus,
                          onPressed: () => _close(completed: true),
                          child: Text(l10n.statsRecapDone),
                        ),
                      ],
                    ],
                  ),
                ),
              ],
            ),
          ],
        ),
      ),
    );
  }

  Widget _slideBody(
    RecapState state,
    List<RecapSlideKind> slides,
    bool isLast,
  ) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    return switch (state.phase) {
      RecapPhase.loading => Center(
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: <Widget>[
            const SizedBox(width: 220, child: AzuroseLinearProgress()),
            const SizedBox(height: 16),
            Text(l10n.statsRecapPreparing),
          ],
        ),
      ),
      RecapPhase.failed => StateMessage(
        icon: AzuroseIcons.history,
        title: l10n.statsRecapErrorTitle,
        body: l10n.statsRecapErrorBody,
        actionLabel: l10n.libraryRetry,
        onAction: () => _controller.retry(),
        secondaryLabel: l10n.windowClose,
        onSecondary: () => _close(completed: false),
      ),
      RecapPhase.ready =>
        state.summary == null || slides.isEmpty
            ? const SizedBox.shrink()
            : LayoutBuilder(
                builder: (BuildContext context, BoxConstraints constraints) =>
                    SingleChildScrollView(
                      child: ConstrainedBox(
                        constraints: BoxConstraints(
                          minHeight: constraints.maxHeight,
                        ),
                        child: Stack(
                          fit: StackFit.passthrough,
                          children: <Widget>[
                            Padding(
                              padding: const EdgeInsets.symmetric(vertical: 24),
                              child: MediaQuery.disableAnimationsOf(context)
                                  ? RecapSlides(
                                      kind: slides[_index],
                                      summary: state.summary!,
                                      coverByTrackId: state.coverByTrackId,
                                    )
                                  : AnimatedSwitcher(
                                      duration: Durations.medium1,
                                      switchInCurve: const Interval(
                                        0.3,
                                        1.0,
                                        curve: Curves.easeOutCubic,
                                      ),
                                      switchOutCurve: const Interval(
                                        0.7,
                                        1.0,
                                        curve: Curves.easeOut,
                                      ),
                                      transitionBuilder:
                                          (
                                            Widget child,
                                            Animation<double> animation,
                                          ) => FadeTransition(
                                            opacity: animation,
                                            child: SlideTransition(
                                              position: Tween<Offset>(
                                                begin: const Offset(0, 0.025),
                                                end: Offset.zero,
                                              ).animate(animation),
                                              child: child,
                                            ),
                                          ),
                                      child: KeyedSubtree(
                                        key: ValueKey<(RecapSlideKind, int)>((
                                          slides[_index],
                                          _index,
                                        )),
                                        child: RecapSlides(
                                          kind: slides[_index],
                                          summary: state.summary!,
                                          coverByTrackId: state.coverByTrackId,
                                        ),
                                      ),
                                    ),
                            ),
                            // Tap zones over the slide (§4.9): left third
                            // back, the rest forward. Inside the scroll
                            // view so drags and scroll-wheel events reach
                            // SingleChildScrollView, and non-focusable so
                            // Tab goes straight to the footer buttons.
                            Positioned.fill(
                              child: Row(
                                children: <Widget>[
                                  Expanded(
                                    flex: 1,
                                    child: Semantics(
                                      button: true,
                                      label: l10n.statsRecapPreviousSlide,
                                      child: InkWell(
                                        canRequestFocus: false,
                                        onTap: _index == 0 ? null : _previous,
                                        child: const SizedBox.expand(),
                                      ),
                                    ),
                                  ),
                                  Expanded(
                                    flex: 2,
                                    child: Semantics(
                                      button: true,
                                      label: l10n.statsRecapNextSlide,
                                      child: InkWell(
                                        canRequestFocus: false,
                                        onTap: () =>
                                            _next(slides, finish: isLast),
                                        child: const SizedBox.expand(),
                                      ),
                                    ),
                                  ),
                                ],
                              ),
                            ),
                          ],
                        ),
                      ),
                    ),
              ),
    };
  }
}
