/// The catalogue chords' current-track fallback (UX_SPEC §9.3, WP5.15b).
///
/// `Ctrl+P` / `Ctrl+L` / `Ctrl+E` normally act on the focused catalogue row or
/// card: `CatalogueKeyShortcuts` sits deeper in the focus chain and consumes
/// the key first. When no item did, the event reaches the global map and this
/// class acts on the loaded track — the "same" target §9.3 names.
///
/// Split out of `shortcut_handlers.dart` for the §3.8 size limit; the guards
/// are the shared [notInTextField] / [modalLayerOpen] rules.
library;

import 'dart:async';

import 'package:azurose/app/router.dart';
import 'package:azurose/core/actions/catalogue_commands.dart';
import 'package:azurose/core/actions/focus_guards.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/state/projection_providers.dart';
import 'package:azurose/features/playlists/playlists.dart';
import 'package:azurose/features/tag_editor/tag_editor.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

/// Keyboard actions on the current track (UX_SPEC §9.3 fallback).
final class CatalogueShortcutHandlers {
  CatalogueShortcutHandlers(this._ref);

  final WidgetRef _ref;

  /// The loaded current track, or null when nothing is playing.
  Track? get _currentTrack => _ref.read(snapshotProvider)?.playback.current;

  /// A focused row or card handles the chord first, so reaching here means no
  /// item consumed it. A text field or an open modal layer keeps its own keys,
  /// and nothing runs without a track.
  bool fallbackEnabled() =>
      notInTextField() && !modalLayerOpen() && _currentTrack != null;

  /// Ctrl+E only edits local files; a stream has no tags to edit.
  bool editTagsEnabled() =>
      fallbackEnabled() && (_currentTrack?.isLocal ?? false);

  /// Ctrl+P: the picker for the current track.
  void addCurrentToPlaylist() {
    final Track? track = _currentTrack;
    // The handler's context sits above the Navigator, so dialogs open through
    // the router's navigator key.
    final BuildContext? navigatorContext = appNavigatorKey.currentContext;
    if (track == null || navigatorContext == null) {
      return;
    }
    unawaited(
      showAddToPlaylist(navigatorContext, _ref, trackKeys: <String>[track.key]),
    );
  }

  /// Ctrl+L: toggle the current track in Favorites.
  void toggleCurrentFavorite() {
    final Track? track = _currentTrack;
    if (track == null) {
      return;
    }
    _ref.read(catalogueCommandsProvider).toggleLikeTracks(<String>[
      track.key,
    ]).ignore();
  }

  /// Ctrl+E: the O5 tag editor for the current local track.
  void editCurrentTags() {
    final Track? track = _currentTrack;
    final BuildContext? navigatorContext = appNavigatorKey.currentContext;
    if (track == null || navigatorContext == null) {
      return;
    }
    unawaited(
      showTagEditor(
        navigatorContext,
        paths: <String>[track.key],
        albumKey: track.albumKey,
        seed: TagEditorSeed(
          title: track.title,
          artist: track.artist,
          album: track.album,
        ),
      ),
    );
  }
}
