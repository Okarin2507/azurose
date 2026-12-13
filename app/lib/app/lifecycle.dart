/// App lifecycle → `SetPlaybackTickMode` (plan §3.2 tick throttling, §3.8 `app/lifecycle.dart`).
///
/// Focused: four ticks a second at most. Unfocused: one a second. Hidden or minimised: none. The
/// engine keeps its own throttle; the app only says which mode it is in, and only when it changes.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/bridge/bridge_provider.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

/// Sends [TickMode] changes as the window gains/loses focus and the app is hidden.
class AppLifecycleObserver extends ConsumerStatefulWidget {
  const AppLifecycleObserver({required this.child, super.key});

  final Widget child;

  @override
  ConsumerState<AppLifecycleObserver> createState() =>
      _AppLifecycleObserverState();
}

class _AppLifecycleObserverState extends ConsumerState<AppLifecycleObserver>
    with WidgetsBindingObserver {
  TickMode? _lastSent;

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addObserver(this);
    _apply(WidgetsBinding.instance.lifecycleState);
  }

  @override
  void dispose() {
    WidgetsBinding.instance.removeObserver(this);
    super.dispose();
  }

  @override
  void didChangeAppLifecycleState(AppLifecycleState state) => _apply(state);

  void _apply(AppLifecycleState? state) {
    final TickMode mode = switch (state) {
      // Desktop reports `inactive` while another window has focus, which is exactly
      // `Unfocused`'s once-a-second tick.
      AppLifecycleState.resumed => TickMode.active,
      AppLifecycleState.inactive => TickMode.unfocused,
      AppLifecycleState.hidden ||
      AppLifecycleState.paused ||
      AppLifecycleState.detached ||
      null => TickMode.paused,
    };
    if (mode == _lastSent) {
      return;
    }
    _lastSent = mode;
    ref.read(bridgeProvider).setTickMode(mode).ignore();
  }

  @override
  Widget build(BuildContext context) => widget.child;
}
