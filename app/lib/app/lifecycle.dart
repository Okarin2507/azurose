/// App lifecycle → `SetPlaybackTickMode` (plan §3.2 tick throttling, §3.8 `app/lifecycle.dart`).
///
/// Focused: four ticks a second at most. Unfocused: one a second. Hidden or minimised: none. The
/// engine keeps its own throttle; the app only says which mode it is in, and only when it changes.
library;

import 'package:azurose/app/shell/window_controls.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/bridge/api/bridge_provider.dart';
import 'package:azurose/core/platform/wallpaper_accent.dart';
import 'package:azurose/features/player/player.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

/// Sends [TickMode] changes as the window gains/loses focus and the app is hidden,
/// exposes visibility via [isVisibleOf] (folded into `MediaQuery.disableAnimations`
/// so animations stop without pausing Riverpod 3 `ref.watch` subscriptions under
/// `TickerMode`), and evicts decoded images so background audio stays light on RAM.
class AppLifecycleObserver extends ConsumerStatefulWidget {
  const AppLifecycleObserver({required this.child, super.key});

  final Widget child;

  /// True while the app is neither backgrounded nor minimised/hidden to tray.
  static bool isVisibleOf(BuildContext context) =>
      context
          .dependOnInheritedWidgetOfExactType<_AppVisibilityScope>()
          ?.visible ??
      true;

  @override
  ConsumerState<AppLifecycleObserver> createState() =>
      _AppLifecycleObserverState();
}

class _AppVisibilityScope extends InheritedWidget {
  const _AppVisibilityScope({required this.visible, required super.child});

  final bool visible;

  @override
  bool updateShouldNotify(_AppVisibilityScope oldWidget) =>
      visible != oldWidget.visible;
}

class _AppLifecycleObserverState extends ConsumerState<AppLifecycleObserver>
    with WidgetsBindingObserver {
  TickMode? _lastSent;
  bool _lifecycleVisible = true;
  bool _windowVisible = true;
  WindowControls? _windowControls;

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addObserver(this);
    _windowControls = ref.read(windowControlsProvider);
    _windowVisible = _windowControls!.visible.value;
    _windowControls!.visible.addListener(_onWindowVisibilityChanged);
    _apply(WidgetsBinding.instance.lifecycleState, fromInit: true);
    if (!_windowVisible) {
      ref.read(videoTextureControllerProvider.notifier).setWindowVisible(false);
    }
  }

  @override
  void dispose() {
    _windowControls?.visible.removeListener(_onWindowVisibilityChanged);
    WidgetsBinding.instance.removeObserver(this);
    super.dispose();
  }

  @override
  void didChangeAppLifecycleState(AppLifecycleState state) =>
      _apply(state, fromInit: false);

  void _onWindowVisibilityChanged() {
    final bool next = _windowControls?.visible.value ?? true;
    if (next == _windowVisible) {
      return;
    }
    if (!next) {
      _clearImageCache();
    }
    ref.read(videoTextureControllerProvider.notifier).setWindowVisible(next);
    setState(() => _windowVisible = next);
  }

  void _clearImageCache() {
    final ImageCache cache = PaintingBinding.instance.imageCache;
    cache.clear();
    cache.clearLiveImages();
  }

  void _apply(AppLifecycleState? state, {required bool fromInit}) {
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
    if (mode != _lastSent) {
      _lastSent = mode;
      ref.read(bridgeProvider).setTickMode(mode).ignore();
    }
    if (state == AppLifecycleState.resumed && !fromInit) {
      ref.read(wallpaperAccentProvider.notifier).refreshIfActive();
    }

    // Treat null (early startup / widget tests) as visible so tickers keep running.
    final bool isBackgrounded =
        state == AppLifecycleState.hidden ||
        state == AppLifecycleState.paused ||
        state == AppLifecycleState.detached;
    final bool nextVisible = !isBackgrounded;
    if (isBackgrounded && _lifecycleVisible && !fromInit) {
      _clearImageCache();
    }
    if (nextVisible != _lifecycleVisible) {
      if (fromInit) {
        _lifecycleVisible = nextVisible;
      } else {
        setState(() => _lifecycleVisible = nextVisible);
      }
    }
  }

  @override
  Widget build(BuildContext context) => _AppVisibilityScope(
    visible: _lifecycleVisible && _windowVisible,
    child: widget.child,
  );
}
