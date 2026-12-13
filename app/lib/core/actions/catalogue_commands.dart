/// The catalogue's command layer (WP5.0, UX_SPEC §7).
///
/// Menus never touch the bridge: they call this object, which owns every
/// engine command and the confirmation/Undo snackbar. Undoable edits carry the
/// engine token from `UndoAvailable`; `UndoExpired` dismisses the snackbar. Entries
/// without bridge support stay marked in each catalogue with their GAP id.
library;

import 'package:azurose/core/actions/snackbar_service.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/bridge/bridge_provider.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

/// Runs catalogue commands and posts their confirmations.
final class CatalogueCommands {
  CatalogueCommands(this._ref);

  final Ref _ref;

  Bridge get _bridge => _ref.read(bridgeProvider);
  ActionSnackBarService get _snackBar => _ref.read(actionSnackBarProvider);

  Future<void> playAlbum(String albumKey, {int? start, bool shuffle = false}) =>
      _guard(
        () => _bridge.playAlbum(albumKey, start: start, shuffle: shuffle),
        'playAlbum',
      );

  Future<void> playTracks({
    required List<String> trackKeys,
    PlaySourceKind kind = PlaySourceKind.library,
    String? title,
    String? key,
    int? start,
    bool shuffle = false,
  }) => _guard(
    () => _bridge.playTracks(
      trackKeys: trackKeys,
      kind: kind,
      title: title,
      key: key,
      start: start,
      shuffle: shuffle,
    ),
    'playTracks',
  );

  /// Play next, then its confirmation (UX_SPEC §10.4).
  Future<void> playNext(
    List<String> trackKeys, {
    required String confirmation,
  }) async {
    if (await _guard(
      () => _bridge.insertPlayNext(trackKeys),
      'insertPlayNext',
    )) {
      _snackBar.show(SnackMessage(text: confirmation));
    }
  }

  /// Add to queue, then its confirmation (UX_SPEC §10.4).
  Future<void> addToQueue(
    List<String> trackKeys, {
    required String confirmation,
  }) async {
    if (await _guard(() => _bridge.addToQueue(trackKeys), 'addToQueue')) {
      _snackBar.show(SnackMessage(text: confirmation));
    }
  }

  Future<void> insertPlayNextAlbum(
    String albumKey, {
    required String confirmation,
  }) async {
    if (await _guard(
      () => _bridge.insertPlayNextAlbum(albumKey),
      'insertPlayNextAlbum',
    )) {
      _snackBar.show(SnackMessage(text: confirmation));
    }
  }

  Future<void> addAlbumToQueue(
    String albumKey, {
    required String confirmation,
  }) async {
    if (await _guard(
      () => _bridge.addAlbumToQueue(albumKey),
      'addAlbumToQueue',
    )) {
      _snackBar.show(SnackMessage(text: confirmation));
    }
  }

  Future<void> jumpToQueue({
    required QueueSection section,
    required int index,
  }) => _guard(
    () => _bridge.jumpToQueue(section: section, index: index),
    'jumpToQueue',
  );

  Future<void> moveInQueue({
    required QueueSection fromSection,
    required int fromIndex,
    required QueueSection toSection,
    required int toIndex,
  }) => _guard(
    () => _bridge.moveInQueue(
      fromSection: fromSection,
      fromIndex: fromIndex,
      toSection: toSection,
      toIndex: toIndex,
    ),
    'moveInQueue',
  );

  /// Removes a queue row and offers the engine's undo token.
  Future<void> removeFromQueue({
    required QueueSection section,
    required int index,
    required String confirmation,
    required String undoLabel,
  }) async {
    if (await _guard(
      () => _bridge.removeFromQueue(section: section, index: index),
      'removeFromQueue',
    )) {
      _showUndo(confirmation, undoLabel);
    }
  }

  Future<void> clearQueue(
    QueueClearScope scope, {
    required String confirmation,
    required String undoLabel,
  }) async {
    if (await _guard(() => _bridge.clearQueue(scope), 'clearQueue')) {
      _showUndo(confirmation, undoLabel);
    }
  }

  Future<void> deletePlaylist(
    int id, {
    required bool smart,
    required String confirmation,
    required String undoLabel,
  }) async {
    final bool ok = smart
        ? await _guard(
            () => _bridge.deleteSmartPlaylist(id),
            'deleteSmartPlaylist',
          )
        : await _guard(() => _bridge.deletePlaylist(id), 'deletePlaylist');
    if (ok) {
      _showUndo(confirmation, undoLabel);
    }
  }

  void _showUndo(String text, String undoLabel) {
    _snackBar.show(
      SnackMessage(
        text: text,
        actionLabel: undoLabel,
        isUndo: true,
        onAction: () => _ref.read(projectionProvider.notifier).undo(),
      ),
    );
  }

  /// The current undo slot token; exposed for tests and `Ctrl+Z`.
  Future<void> undo() => _ref.read(projectionProvider.notifier).undo();

  /// Shows a message the caller already localised.
  void notify(SnackMessage message) => _snackBar.show(message);

  Future<bool> _guard(Future<void> Function() action, String name) async {
    try {
      await action();
      return true;
    } on Object catch (error) {
      // A failed command must not crash the UI; WP5.1 turns this into an error
      // snackbar once the engine reports coded errors (GAP-E6).
      debugPrint('CatalogueCommands.$name failed: $error');
      return false;
    }
  }
}

/// The catalogue command runner.
final Provider<CatalogueCommands> catalogueCommandsProvider =
    Provider<CatalogueCommands>(
      CatalogueCommands.new,
      // Engine commands are not idempotent: never retry them behind the user's back.
      retry: (int retryCount, Object error) => null,
      name: 'catalogueCommands',
    );
