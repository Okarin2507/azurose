/// The recap story frame (UX_SPEC §4.9 S15): a fullscreen-dialog surface with the
/// segmented progress strip, tap zones (right advances, left goes back), keyboard
/// arrows/space/enter/esc, and the last slide's Open stats / Done actions.
///
/// Closing marks the recap seen per the controller's rule (§4.9): leaving the last
/// slide, or closing a finished period — never a mid-story close of a running period.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/util/state_message.dart';
import 'package:azurose/features/stats/application/recap_controller.dart';
import 'package:azurose/features/stats/application/stats_controller.dart';
import 'package:azurose/features/stats/presentation/widgets/recap_slides.dart';
import 'package:azurose/features/stats/stats.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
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
    super.dispose();
  }

  Future<void> _close({required bool completed}) async {
    if (_closing) {
      return;
    }
    _closing = true;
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
    if (key == LogicalKeyboardKey.arrowRight ||
        key == LogicalKeyboardKey.space ||
        key == LogicalKeyboardKey.enter) {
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
            // Tap zones behind the content: left third back, the rest forward (§4.9).
            Row(
              children: <Widget>[
                Expanded(
                  flex: 1,
                  child: Semantics(
                    button: true,
                    label: l10n.statsRecapPreviousSlide,
                    child: InkWell(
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
                      onTap: slides.isEmpty
                          ? null
                          : () => _next(slides, finish: isLast),
                      child: const SizedBox.expand(),
                    ),
                  ),
                ),
              ],
            ),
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
                        onPressed: _index == 0 ? null : _previous,
                        child: Text(l10n.statsRecapPreviousSlide),
                      ),
                      const Spacer(),
                      if (!isLast)
                        FilledButton(
                          onPressed: slides.isEmpty
                              ? null
                              : () => _next(slides, finish: false),
                          child: Text(l10n.statsRecapNextSlide),
                        )
                      else if (slides.isNotEmpty) ...<Widget>[
                        TextButton(
                          onPressed: () {
                            _close(completed: true);
                          },
                          child: Text(l10n.statsRecapOpenStats),
                        ),
                        const SizedBox(width: 8),
                        FilledButton(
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
            const SizedBox(width: 220, child: LinearProgressIndicator()),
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
                        child: Padding(
                          padding: const EdgeInsets.symmetric(vertical: 24),
                          child: RecapSlides(
                            kind: slides[_index],
                            summary: state.summary!,
                            coverByTrackId: state.coverByTrackId,
                          ),
                        ),
                      ),
                    ),
              ),
    };
  }
}
