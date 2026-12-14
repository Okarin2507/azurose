/// Binds the engine's single undo slot to the snackbar that asked for it.
///
/// The bridge send is fire-and-forget, so a command that can be undone first
/// registers its confirmation here. Only when the engine emits
/// `UndoAvailable(token)` does the snackbar appear with an Undo action bound to
/// that exact token. An engine no-op never arms a slot, so no dead Undo button
/// appears; `UndoExpired(token)` dismisses only that token's snackbar.
library;

import 'dart:async';

import 'package:azurose/core/actions/snackbar_service.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

/// A confirmation waiting for the engine's undo token.
final class PendingUndo {
  PendingUndo._({
    required this.kind,
    required this.text,
    required this.actionLabel,
    required this.expiresAt,
  });

  final UndoKind kind;
  final String text;
  final String actionLabel;
  final DateTime expiresAt;
  bool _active = true;

  /// The command failed before the engine could arm a slot; drop it.
  void cancel() => _active = false;

  bool get isActive => _active && !expiresAt.isBefore(DateTime.now());
}

/// Owns pending confirmations and the live undo token.
final class UndoCoordinator {
  UndoCoordinator(this._ref) {
    _listenState = _ref.listen<ProjectionState>(projectionProvider, (
      ProjectionState? previous,
      ProjectionState next,
    ) {
      final UndoAvailable? undo = next.undo;
      if (undo != null && undo.token != previous?.undo?.token) {
        _onAvailable(undo);
      }
      final int? expired = next.undoExpiredToken;
      if (expired != null && expired != previous?.undoExpiredToken) {
        _onExpired(expired);
      }
    });
  }

  final Ref _ref;
  ProviderSubscription<ProjectionState>? _listenState;
  final List<PendingUndo> _pending = <PendingUndo>[];
  UndoAvailable? _active;
  Timer? _pruneTimer;

  /// Registers the confirmation that belongs to the command about to be sent.
  PendingUndo request({
    required UndoKind kind,
    required String text,
    required String actionLabel,
  }) {
    final PendingUndo pending = PendingUndo._(
      kind: kind,
      text: text,
      actionLabel: actionLabel,
      expiresAt: DateTime.now().add(const Duration(seconds: 3)),
    );
    _pending.add(pending);
    _startPruneTimer();
    return pending;
  }

  /// Applies the exact token a snackbar was bound to.
  Future<void> undo(int token) async {
    if (_active?.token != token) {
      return;
    }
    await _ref.read(projectionProvider.notifier).undo(token);
  }

  /// Whether an undoable edit is live (Ctrl+Z, UX_SPEC §9.2).
  bool get canUndo => _active != null;

  /// Ctrl+Z: applies the live token, if any.
  Future<void> undoLast() async {
    final UndoAvailable? active = _active;
    if (active != null) {
      await undo(active.token);
    }
  }

  void _onAvailable(UndoAvailable available) {
    _active = available;
    final int index = _pending.indexWhere(
      (PendingUndo pending) =>
          pending.isActive && pending.kind == available.kind,
    );
    if (index == -1) {
      // The edit did not come through a catalogue confirmation; keep the token
      // for Ctrl+Z but do not invent a snackbar.
      return;
    }
    final PendingUndo pending = _pending.removeAt(index);
    _ref
        .read(actionSnackBarProvider)
        .show(
          SnackMessage(
            text: pending.text,
            actionLabel: pending.actionLabel,
            isUndo: true,
            undoToken: available.token,
            onAction: () => undo(available.token),
          ),
        );
  }

  void _onExpired(int token) {
    if (_active?.token == token) {
      _active = null;
    }
    _ref.read(actionSnackBarProvider).dismissUndo(token);
    _pruneExpired();
  }

  void _startPruneTimer() {
    _pruneTimer ??= Timer.periodic(const Duration(seconds: 1), (_) {
      _pruneExpired();
      if (_pending.isEmpty) {
        _pruneTimer?.cancel();
        _pruneTimer = null;
      }
    });
  }

  void _pruneExpired() {
    _pending.removeWhere((PendingUndo pending) => !pending.isActive);
  }

  void dispose() {
    _pruneTimer?.cancel();
    _listenState?.close();
  }
}

/// The app-wide undo coordinator.
final Provider<UndoCoordinator> undoCoordinatorProvider =
    Provider<UndoCoordinator>((Ref ref) {
      ref.keepAlive();
      final UndoCoordinator coordinator = UndoCoordinator(ref);
      ref.onDispose(coordinator.dispose);
      return coordinator;
    }, name: 'undoCoordinator');
