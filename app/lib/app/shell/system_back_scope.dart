/// The compact/Android system-back rule (UX_SPEC §2.3, WP6.5).
///
/// Order: top transient layer (selection, search focus, wide full-player layer,
/// supporting pane) → pop a detail route → go to Library from another top-level
/// destination → exit on Android at the Library root (do nothing on desktop/iOS).
/// Modals, popups and the full-player route are Navigator routes, so Flutter pops
/// them before this handler runs.
library;

import 'package:azurose/app/shell/supporting_pane_controller.dart';
import 'package:azurose/core/platform/capabilities.dart';
import 'package:azurose/core/state/transient_back_controller.dart';
import 'package:azurose/features/player/application/full_player_controller.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';

/// Wraps the shell in a `PopScope` implementing the one back rule.
class SystemBackScope extends ConsumerWidget {
  const SystemBackScope({
    required this.location,
    required this.child,
    super.key,
  });

  /// The current shell location path (e.g. `/library`, `/playlists`, `/settings`).
  final String location;
  final Widget child;

  bool get _atLibraryRoot {
    final String path = Uri.tryParse(location)?.path ?? location;
    return path == '/library' || path.isEmpty;
  }

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final PlatformCapabilities caps = ref.watch(capabilitiesProvider);
    final TransientBackController transient = ref.watch(transientBackProvider);
    final double width = MediaQuery.sizeOf(context).width;
    // iOS has no system back button: detail and full-player routes pop through
    // the native Cupertino left-edge swipe, which a shell-level PopScope with
    // canPop: false would block (WP9.7). Keep the interception for Android
    // (predictive back + exit) and compact non-iOS hosts only.
    final bool enabled = caps.isAndroid || (width < 600 && !caps.isIos);
    if (!enabled) {
      return child;
    }
    final bool supportingPaneVisible =
        width >= 840 &&
        ref.watch(
          supportingPaneProvider.select((SupportingPaneState s) => s.isOpen),
        );
    return ListenableBuilder(
      listenable: transient,
      builder: (BuildContext context, Widget? _) {
        final GoRouter router = GoRouter.of(context);
        final bool layerVisible = fullPlayerLayerVisible(
          ref.watch(fullPlayerProvider),
          width,
        );
        final bool hasTransient =
            transient.count > 0 || layerVisible || supportingPaneVisible;
        final bool canExit =
            caps.isAndroid &&
            _atLibraryRoot &&
            !hasTransient &&
            !router.canPop();
        return PopScope<Object?>(
          canPop: canExit,
          onPopInvokedWithResult: (bool didPop, Object? result) {
            if (didPop) {
              return;
            }
            _handleBack(
              context: context,
              ref: ref,
              router: router,
              transient: transient,
              layerVisible: layerVisible,
              supportingPaneVisible: supportingPaneVisible,
              caps: caps,
            );
          },
          child: child,
        );
      },
    );
  }

  void _handleBack({
    required BuildContext context,
    required WidgetRef ref,
    required GoRouter router,
    required TransientBackController transient,
    required bool layerVisible,
    required bool supportingPaneVisible,
    required PlatformCapabilities caps,
  }) {
    // 1. Close the top-most transient layer.
    if (transient.handleBack()) {
      return;
    }
    if (layerVisible) {
      ref.read(fullPlayerProvider.notifier).closeLayer();
      return;
    }
    if (supportingPaneVisible && ref.read(supportingPaneProvider).isOpen) {
      ref.read(supportingPaneProvider.notifier).close();
      return;
    }
    // 2. Pop a detail route to its parent.
    if (router.canPop()) {
      router.pop();
      return;
    }
    // 3. A top-level destination other than Library goes to Library.
    final String path = Uri.tryParse(location)?.path ?? location;
    if (path != '/library' && path.isNotEmpty) {
      router.go('/library');
      return;
    }
    // 4. Library root: Android exits (handled by `canPop` above); desktop/iOS
    // do nothing.
  }
}
