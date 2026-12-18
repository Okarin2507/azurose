/// The compact/Android system-back stack (UX_SPEC §2.3).
///
/// Routes and modals are handled by the router and Navigator; widgets that own a
/// transient layer not expressed as a route (multi-selection, search-field focus)
/// register a handler here while the layer is open. The shell asks this controller
/// before popping a detail route or navigating to Library, so Android system back
/// always closes the top-most transient layer first.
library;

import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

/// Handles back for one transient layer; true means it consumed the press.
typedef TransientBackHandler = bool Function();

/// The LIFO stack of transient back handlers.
final class TransientBackController extends ChangeNotifier {
  final Map<Object, TransientBackHandler> _handlers =
      <Object, TransientBackHandler>{};
  bool _notifyScheduled = false;
  bool _disposed = false;

  /// Number of registered layers (the shell listens to this to update `canPop`).
  int get count => _handlers.length;

  /// Registers or replaces [owner]'s handler; notifies only when the count changes.
  ///
  /// Notification is deferred to a microtask because widgets call this during
  /// `build` (selection state derives from build inputs); the map itself is
  /// updated synchronously so `handleBack` sees the new layer immediately.
  void register(Object owner, TransientBackHandler onBack) {
    final bool added = !_handlers.containsKey(owner);
    _handlers[owner] = onBack;
    if (added) {
      _scheduleNotify();
    }
  }

  /// Removes [owner]'s handler.
  void unregister(Object owner) {
    if (_handlers.remove(owner) != null) {
      _scheduleNotify();
    }
  }

  void _scheduleNotify() {
    if (_notifyScheduled || _disposed) {
      return;
    }
    _notifyScheduled = true;
    scheduleMicrotask(() {
      _notifyScheduled = false;
      if (!_disposed) {
        notifyListeners();
      }
    });
  }

  /// Runs the most recently registered handler; true when one consumed the press.
  bool handleBack() {
    for (final TransientBackHandler handler
        in _handlers.values.toList(growable: false).reversed) {
      if (handler()) {
        return true;
      }
    }
    return false;
  }

  @override
  void dispose() {
    _disposed = true;
    _handlers.clear();
    super.dispose();
  }
}

/// The app's transient back layers.
final Provider<TransientBackController> transientBackProvider =
    Provider<TransientBackController>((Ref ref) {
      final TransientBackController controller = TransientBackController();
      ref.onDispose(controller.dispose);
      return controller;
    }, name: 'transientBack');
