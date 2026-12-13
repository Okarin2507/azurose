/// One-snackbar-at-a-time service with Undo (WP5.0, UX_SPEC §10.4, UX-D33).
///
/// The UI owns the confirmation of a user action, so it can carry Undo; the
/// engine's notices are separate. The host widget shows one official `SnackBar`
/// at a time: 4 s without an action, 6 s with one, queued in order.
library;

import 'dart:collection';

import 'package:flutter/foundation.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

/// One queued snackbar.
@immutable
final class SnackMessage {
  const SnackMessage({
    required this.text,
    this.actionLabel,
    this.onAction,
    this.isError = false,
    this.isUndo = false,
    this.undoToken,
  });

  final String text;

  /// The single action label, normally "Undo" (UX_SPEC §10.4 rule 3).
  final String? actionLabel;
  final VoidCallback? onAction;

  /// Errors do not auto-dismiss while the window is unfocused; the host reads it.
  final bool isError;

  /// This message carries the Undo action; `UndoExpired` dismisses it.
  final bool isUndo;

  /// The exact engine token this Undo action restores.
  final int? undoToken;
}

/// The queue behind [ActionSnackBarHost].
final class ActionSnackBarService {
  /// The message currently shown, or null.
  final ValueNotifier<SnackMessage?> current = ValueNotifier<SnackMessage?>(
    null,
  );

  final ListQueue<SnackMessage> _pending = ListQueue<SnackMessage>();
  bool _disposed = false;

  /// Shows [message] now, or queues it behind the one on screen.
  void show(SnackMessage message) {
    if (_disposed) {
      return;
    }
    if (current.value == null) {
      current.value = message;
    } else {
      _pending.add(message);
    }
  }

  /// Withdraws only the Undo message bound to [token].
  void dismissUndo(int token) {
    if (_disposed) {
      return;
    }
    if (current.value?.undoToken == token) {
      current.value = _pending.isEmpty ? null : _pending.removeFirst();
    }
    _pending.removeWhere((SnackMessage message) => message.undoToken == token);
  }

  /// The host finished showing [message]; advance to the next one, if any.
  void completed(SnackMessage message) {
    if (_disposed || !identical(current.value, message)) {
      return;
    }
    current.value = _pending.isEmpty ? null : _pending.removeFirst();
  }

  /// Drops the queue (the host is going away).
  void dispose() {
    _disposed = true;
    _pending.clear();
    current.dispose();
  }
}

/// The app-wide snackbar queue.
final Provider<ActionSnackBarService> actionSnackBarProvider =
    Provider<ActionSnackBarService>((Ref ref) {
      final ActionSnackBarService service = ActionSnackBarService();
      ref.onDispose(service.dispose);
      return service;
    }, name: 'actionSnackBar');
