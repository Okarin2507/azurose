/// The host that turns [ActionSnackBarService] messages into official
/// `SnackBar`s (WP5.0, UX_SPEC §10.4, O12).
///
/// One at a time, 4 s without an action and 6 s with one, above the player bar
/// or mini player, paused while hovered or focused, and held while an error is
/// showing in an unfocused window. material_ui 1.13 persists an Undo bar by
/// default; this host owns the timer and dismisses it.
library;

import 'dart:async';

import 'package:azurose/core/actions/snackbar_service.dart';
import 'package:azurose/core/actions/undo_coordinator.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

/// Hosts the queue above [child].
class ActionSnackBarHost extends ConsumerStatefulWidget {
  const ActionSnackBarHost({
    required this.child,
    this.bottomInset = 8,
    super.key,
  });

  final Widget child;

  /// Space kept free at the bottom so the bar sits above the player bar or
  /// mini player, never over it (UX_SPEC §10.4 rule 2).
  final double bottomInset;

  @override
  ConsumerState<ActionSnackBarHost> createState() => _ActionSnackBarHostState();
}

class _ActionSnackBarHostState extends ConsumerState<ActionSnackBarHost>
    with WidgetsBindingObserver {
  ActionSnackBarService? _service;
  SnackMessage? _showing;
  Timer? _timer;
  bool _hovered = false;
  bool _focused = false;
  AppLifecycleState _lifecycle = AppLifecycleState.resumed;

  bool get _paused => _hovered || _focused;

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addObserver(this);
    _service = ref.read(actionSnackBarProvider);
    // Ensure the coordinator is alive before the first catalogue command.
    ref.read(undoCoordinatorProvider);
    _service!.current.addListener(_onMessage);
    // A message queued before this host mounted still appears (remount case).
    _onMessage();
  }

  @override
  void dispose() {
    WidgetsBinding.instance.removeObserver(this);
    _timer?.cancel();
    _service?.current.removeListener(_onMessage);
    // Always advance the queue: an unmount must not strand the next
    // message. Deferred to a microtask (WP5.3 review round 2, fix 3):
    // completing synchronously here notified listeners mid-tree-lock
    // when a route host unmounted during a pop. The app now mounts one
    // host, but the deferral keeps any future short-lived host safe.
    final SnackMessage? showing = _showing;
    _showing = null;
    if (showing != null) {
      final service = _service;
      scheduleMicrotask(() => service?.completed(showing));
    }
    super.dispose();
  }

  @override
  void didChangeAppLifecycleState(AppLifecycleState state) {
    _lifecycle = state;
    final SnackMessage? showing = _showing;
    if (showing != null &&
        showing.isError &&
        state != AppLifecycleState.resumed) {
      _timer?.cancel();
      return;
    }
    _restartTimer();
  }

  void _onMessage() {
    final ActionSnackBarService? service = _service;
    if (!mounted || service == null) {
      return;
    }
    final SnackMessage? message = service.current.value;
    if (message == null) {
      if (_showing != null) {
        _hovered = false;
        _focused = false;
        setState(() => _showing = null);
      }
      _timer?.cancel();
      return;
    }
    if (identical(message, _showing)) {
      return;
    }
    setState(() => _showing = message);
    _restartTimer();
  }

  Duration _durationFor(SnackMessage message) =>
      Duration(seconds: message.actionLabel == null ? 4 : 6);

  void _restartTimer() {
    _timer?.cancel();
    final SnackMessage? message = _showing;
    if (message == null ||
        _paused ||
        (message.isError && _lifecycle != AppLifecycleState.resumed)) {
      return;
    }
    _timer = Timer(_durationFor(message), _dismiss);
  }

  void _applyPause() {
    if (_paused) {
      _timer?.cancel();
    } else {
      _restartTimer();
    }
  }

  void _dismiss() {
    _timer?.cancel();
    final SnackMessage? message = _showing;
    if (message == null) {
      return;
    }
    // The next message must not inherit a latch from this one's pointer or
    // focus state.
    _hovered = false;
    _focused = false;
    setState(() => _showing = null);
    _service?.completed(message);
  }

  @override
  Widget build(BuildContext context) {
    final SnackMessage? message = _showing;
    return Stack(
      children: <Widget>[
        widget.child,
        if (message != null)
          Positioned(
            left: 16,
            right: 16,
            bottom: widget.bottomInset,
            child: SafeArea(
              top: false,
              child: Align(
                alignment: Alignment.bottomCenter,
                child: ConstrainedBox(
                  constraints: const BoxConstraints(maxWidth: 640),
                  child: MouseRegion(
                    onEnter: (_) {
                      _hovered = true;
                      _applyPause();
                    },
                    onExit: (_) {
                      _hovered = false;
                      _applyPause();
                    },
                    child: Focus(
                      onFocusChange: (bool focused) {
                        _focused = focused;
                        _applyPause();
                      },
                      // WP5.1 (WP5.0 carry-over): the bar animates in with a
                      // short fade-and-rise instead of popping. The SnackBar's
                      // own animation stays stopped (the host owns timing);
                      // the wrapper is keyed by message so each new bar
                      // animates once. Reduced-motion users get no travel.
                      child: TweenAnimationBuilder<double>(
                        key: ObjectKey(message),
                        tween: Tween<double>(begin: 0, end: 1),
                        duration: MediaQuery.disableAnimationsOf(context)
                            ? Duration.zero
                            : const Duration(milliseconds: 200),
                        curve: Curves.easeOut,
                        builder:
                            (BuildContext context, double t, Widget? child) =>
                                Opacity(
                                  opacity: t.clamp(0.0, 1.0).toDouble(),
                                  child: Transform.translate(
                                    offset: Offset(0, 8 * (1 - t)),
                                    child: child,
                                  ),
                                ),
                        child: SnackBar(
                          // The host owns dismissal; the default Dismissible
                          // needs a ScaffoldMessenger this widget does not use.
                          dismissDirection: DismissDirection.none,
                          // material_ui 1.13 persists an action bar by default;
                          // the host timer is the only thing that dismisses it.
                          persist: true,
                          duration: _durationFor(message),
                          animation: const AlwaysStoppedAnimation<double>(1),
                          behavior: SnackBarBehavior.floating,
                          margin: EdgeInsets.zero,
                          content: Text(message.text),
                          action: message.actionLabel == null
                              ? null
                              : SnackBarAction(
                                  label: message.actionLabel!,
                                  onPressed: () {
                                    message.onAction?.call();
                                    _dismiss();
                                  },
                                ),
                        ),
                      ),
                    ),
                  ),
                ),
              ),
            ),
          ),
      ],
    );
  }
}
