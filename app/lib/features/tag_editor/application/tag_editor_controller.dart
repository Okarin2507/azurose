/// The tag editor's engine calls (O5, WP5.6).
///
/// Save is one `Tags::Save` command for one file or a whole album; the outcome arrives as
/// `Tags::Saved`, which the projection store keeps so the dialog lists per-file failures instead
/// of a toast. The cover picker supplies a local image path; the bridge enforces the size limits.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/bridge/api/bridge_provider.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

/// The tag editor operations.
final class TagEditorActions {
  TagEditorActions(this._ref);

  final Ref _ref;

  Bridge get _bridge => _ref.read(bridgeProvider);

  /// Writes [edit] into [paths]; false when the command itself was refused.
  Future<bool> save({
    required List<String> paths,
    String? albumKey,
    required TagEditDraft edit,
  }) async {
    try {
      await _bridge.saveTags(paths: paths, albumKey: albumKey, edit: edit);
      return true;
    } on Object catch (error) {
      debugPrint('TagEditorActions.save failed: $error');
      return false;
    }
  }

  /// Opens the native image picker; null when cancelled. No portal throws
  /// [PickerUnavailable] so the editor can offer the typed-path fallback.
  Future<String?> pickCoverImage() async {
    try {
      return await _bridge.pickCoverImage();
    } on Object catch (error) {
      if (isFolderPickerUnavailable(error)) {
        throw const PickerUnavailable();
      }
      debugPrint('TagEditorActions.pickCoverImage failed: $error');
      return null;
    }
  }
}

/// The tag editor actions.
final Provider<TagEditorActions> tagEditorActionsProvider =
    Provider<TagEditorActions>(
      TagEditorActions.new,
      // Engine commands are not idempotent: never retry them.
      retry: (int retryCount, Object error) => null,
      name: 'tagEditorActions',
    );
