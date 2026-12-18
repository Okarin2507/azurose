/// YouTube Music detail pages and playback actions (WP10.2c).
///
/// Loads albums (`ytmAlbumDetail`), playlists (`ytmPlaylistDetail` + continuation)
/// and artists (`ytmArtistDetail`), and dispatches every track/queue/radio/like/
/// browser action through the YTM bridge only — never local library mutations (D-30).
library;

import 'dart:async';

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/bridge/bridge_provider.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:azurose/features/ytm/application/ytm_state.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

/// Opened collections, artists and the playback/like actions.
final class YtmDetailController extends Notifier<YtmDetailState> {
  bool _disposed = false;
  int? _authEpoch;
  final Map<String, YtmCollectionKind> _collectionKinds =
      <String, YtmCollectionKind>{};

  @override
  YtmDetailState build() {
    ref.onDispose(() => _disposed = true);
    _authEpoch = ref.read(projectionProvider).ytmAuth.authEpoch;
    ref.listen<ProjectionState>(projectionProvider, (
      ProjectionState? previous,
      ProjectionState next,
    ) {
      final int epoch = next.ytmAuth.authEpoch;
      if (epoch != _authEpoch) {
        _authEpoch = epoch;
        _onAuthChanged();
      }
    });
    return const YtmDetailState();
  }

  void _onAuthChanged() {
    if (_disposed) {
      return;
    }
    final List<MapEntry<String, YtmCollectionKind>> collections = state
        .collections
        .keys
        .map(
          (String id) => MapEntry<String, YtmCollectionKind>(
            id,
            _collectionKinds[id] ??
                (state.collections[id]!.value?.isAlbum ?? true
                    ? YtmCollectionKind.album
                    : YtmCollectionKind.playlist),
          ),
        )
        .toList(growable: false);
    final List<String> artistIds = state.artists.keys.toList(growable: false);
    state = const YtmDetailState();
    for (final MapEntry<String, YtmCollectionKind> entry in collections) {
      unawaited(openCollection(entry.key, kind: entry.value, refresh: true));
    }
    for (final String id in artistIds) {
      unawaited(openArtist(id, refresh: true));
    }
  }

  /// Loads (or refreshes) one album or playlist page.
  Future<void> openCollection(
    String browseId, {
    required YtmCollectionKind kind,
    bool refresh = false,
  }) async {
    _collectionKinds[browseId] = kind;
    final YtmRemote<YtmCollectionDetail>? existing =
        state.collections[browseId];
    if (!refresh &&
        existing != null &&
        (existing.value != null || existing.loading)) {
      return;
    }
    _setCollection(
      browseId,
      (existing ?? const YtmRemote<YtmCollectionDetail>()).copyWith(
        loading: true,
        clearError: true,
      ),
    );
    try {
      final YtmCollectionDetail detail = kind == YtmCollectionKind.album
          ? await ref.read(bridgeProvider).ytmAlbumDetail(browseId)
          : await ref.read(bridgeProvider).ytmPlaylistDetail(browseId);
      if (_disposed) {
        return;
      }
      _setCollection(
        browseId,
        YtmRemote<YtmCollectionDetail>(
          value: detail,
          continuation: detail.continuation,
        ),
      );
    } on Object catch (error) {
      if (_disposed) {
        return;
      }
      final YtmErrorKind failure = ytmErrorKindOf(error);
      if (isCancelledYtmError(failure)) {
        _setCollection(
          browseId,
          existing?.copyWith(loading: false) ??
              const YtmRemote<YtmCollectionDetail>(),
        );
        return;
      }
      debugPrint('YtmDetailController.collection failed: $error');
      _setCollection(
        browseId,
        YtmRemote<YtmCollectionDetail>(
          value: existing?.value,
          error: failure,
          continuation: existing?.continuation,
        ),
      );
    }
  }

  /// Loads the next continuation page of a playlist.
  Future<void> loadMoreCollection(String browseId) async {
    final YtmRemote<YtmCollectionDetail>? current = state.collections[browseId];
    final YtmCollectionDetail? base = current?.value;
    final YtmCollectionKind kind =
        _collectionKinds[browseId] ??
        (base?.isAlbum == true
            ? YtmCollectionKind.album
            : YtmCollectionKind.playlist);
    if (current == null ||
        base == null ||
        current.loading ||
        !current.hasMore ||
        kind == YtmCollectionKind.album) {
      return;
    }
    _setCollection(browseId, current.copyWith(loading: true, clearError: true));
    try {
      final YtmCollectionDetail page = await ref
          .read(bridgeProvider)
          .ytmPlaylistDetail(browseId, continuation: current.continuation);
      if (_disposed) {
        return;
      }
      _setCollection(
        browseId,
        YtmRemote<YtmCollectionDetail>(
          value: mergeCollectionDetail(base, page),
          continuation: page.continuation,
        ),
      );
    } on Object catch (error) {
      if (_disposed) {
        return;
      }
      final YtmErrorKind kind = ytmErrorKindOf(error);
      if (isCancelledYtmError(kind)) {
        _setCollection(browseId, current.copyWith(loading: false));
        return;
      }
      debugPrint('YtmDetailController.collection more failed: $error');
      _setCollection(browseId, current.copyWith(loading: false, error: kind));
    }
  }

  /// Loads (or refreshes) one artist page.
  Future<void> openArtist(String browseId, {bool refresh = false}) async {
    final YtmRemote<YtmArtistDetail>? existing = state.artists[browseId];
    if (!refresh &&
        existing != null &&
        (existing.value != null || existing.loading)) {
      return;
    }
    _setArtist(
      browseId,
      (existing ?? const YtmRemote<YtmArtistDetail>()).copyWith(
        loading: true,
        clearError: true,
      ),
    );
    try {
      final YtmArtistDetail artist = await ref
          .read(bridgeProvider)
          .ytmArtistDetail(browseId);
      if (_disposed) {
        return;
      }
      _setArtist(browseId, YtmRemote<YtmArtistDetail>(value: artist));
    } on Object catch (error) {
      if (_disposed) {
        return;
      }
      final YtmErrorKind kind = ytmErrorKindOf(error);
      if (isCancelledYtmError(kind)) {
        _setArtist(
          browseId,
          existing?.copyWith(loading: false) ??
              const YtmRemote<YtmArtistDetail>(),
        );
        return;
      }
      debugPrint('YtmDetailController.artist failed: $error');
      _setArtist(
        browseId,
        YtmRemote<YtmArtistDetail>(value: existing?.value, error: kind),
      );
    }
  }

  void _setCollection(String browseId, YtmRemote<YtmCollectionDetail> remote) {
    if (_disposed) {
      return;
    }
    state = state.copyWith(
      collections: <String, YtmRemote<YtmCollectionDetail>>{
        ...state.collections,
        browseId: remote,
      },
    );
  }

  void _setArtist(String browseId, YtmRemote<YtmArtistDetail> remote) {
    if (_disposed) {
      return;
    }
    state = state.copyWith(
      artists: <String, YtmRemote<YtmArtistDetail>>{
        ...state.artists,
        browseId: remote,
      },
    );
  }

  // ---- Playback and action catalogues -------------------------------------------------------

  Future<YtmErrorKind?> playTracks(
    List<YtmTrack> tracks, {
    int startIndex = 0,
    required String sourceTitle,
  }) {
    if (tracks.isEmpty) {
      return Future<YtmErrorKind?>.value(null);
    }
    return _run(
      () => ref
          .read(bridgeProvider)
          .ytmPlayTracks(
            tracks: tracks,
            startIndex: startIndex.clamp(0, tracks.length - 1),
            sourceTitle: sourceTitle,
          ),
    );
  }

  Future<YtmErrorKind?> playNext(YtmTrack track) =>
      _run(() => ref.read(bridgeProvider).ytmPlayNext(track));

  Future<YtmErrorKind?> addToQueue(YtmTrack track) =>
      _run(() => ref.read(bridgeProvider).ytmAddToQueue(track));

  Future<YtmErrorKind?> startRadio(YtmTrack track) =>
      _run(() => ref.read(bridgeProvider).ytmStartRadio(track));

  Future<YtmErrorKind?> openInBrowser(YtmTrack track) =>
      _run(() => ref.read(bridgeProvider).ytmOpenInBrowser(track.videoId));

  /// Toggles the like state for [track] using the locally known state.
  Future<YtmErrorKind?> toggleLike(YtmTrack track) => setLikeStatus(
    track.videoId,
    !state.likedVideoIds.contains(track.videoId),
  );

  Future<YtmErrorKind?> setLikeStatus(String videoId, bool liked) async {
    final YtmErrorKind? failure = await _run(
      () => ref
          .read(bridgeProvider)
          .ytmSetLikeStatus(videoId: videoId, liked: liked),
    );
    if (failure == null && !_disposed) {
      final Set<String> next = <String>{...state.likedVideoIds};
      if (liked) {
        next.add(videoId);
      } else {
        next.remove(videoId);
      }
      state = state.copyWith(likedVideoIds: next);
    }
    return failure;
  }

  /// Replaces the locally known liked ids from the signed-in library page.
  void seedLikedVideoIds(Iterable<String> videoIds) {
    if (_disposed) {
      return;
    }
    final Set<String> next = <String>{...state.likedVideoIds, ...videoIds};
    if (next.length != state.likedVideoIds.length) {
      state = state.copyWith(likedVideoIds: next);
    }
  }

  Future<YtmErrorKind?> _run(Future<void> Function() action) async {
    try {
      await action();
      return null;
    } on Object catch (error) {
      final YtmErrorKind kind = ytmErrorKindOf(error);
      if (isCancelledYtmError(kind)) {
        return null;
      }
      debugPrint('YtmDetailController action failed: $error');
      return kind;
    }
  }
}

/// The YouTube Music detail/action controller.
final NotifierProvider<YtmDetailController, YtmDetailState>
ytmDetailControllerProvider =
    NotifierProvider<YtmDetailController, YtmDetailState>(
      YtmDetailController.new,
      name: 'ytmDetail',
    );
