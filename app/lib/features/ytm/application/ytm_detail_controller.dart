/// YouTube Music detail pages and playback actions (WP10.2c).
///
/// Loads albums (`ytmAlbumDetail`), playlists (`ytmPlaylistDetail` + continuation)
/// and artists (`ytmArtistDetail`), and dispatches every track/queue/radio/like/
/// browser action through the YTM bridge only — never local library mutations (D-30).
library;

import 'dart:async';

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/bridge/api/bridge_provider.dart';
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
  final Map<String, int> _collectionGenerations = <String, int>{};
  final Map<String, int> _artistGenerations = <String, int>{};

  @override
  YtmDetailState build() {
    ref.onDispose(() {
      _disposed = true;
      _collectionGenerations.clear();
      _artistGenerations.clear();
    });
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

  int _bumpCollectionGeneration(String browseId) {
    final int next = (_collectionGenerations[browseId] ?? 0) + 1;
    _collectionGenerations[browseId] = next;
    return next;
  }

  int _collectionGeneration(String browseId) =>
      _collectionGenerations[browseId] ?? 0;

  int _bumpArtistGeneration(String browseId) {
    final int next = (_artistGenerations[browseId] ?? 0) + 1;
    _artistGenerations[browseId] = next;
    return next;
  }

  int _artistGeneration(String browseId) => _artistGenerations[browseId] ?? 0;

  /// Clears cached account data; mounted detail pages re-trigger through their
  /// auth-epoch listener, while unmounted pages never trigger a network call.
  void _onAuthChanged() {
    if (_disposed) {
      return;
    }
    _collectionKinds.clear();
    _collectionGenerations.clear();
    _artistGenerations.clear();
    state = const YtmDetailState();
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
      _setCollection(browseId, existing);
      return;
    }
    final int? epoch = _authEpoch;
    final int generation = _bumpCollectionGeneration(browseId);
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
      if (_disposed ||
          epoch != _authEpoch ||
          generation != _collectionGeneration(browseId)) {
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
      if (_disposed ||
          epoch != _authEpoch ||
          generation != _collectionGeneration(browseId)) {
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
      debugPrint('YtmDetailController.collection failed: ${failure.name}');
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
    final String? requested = current.continuation;
    final int? epoch = _authEpoch;
    final int generation = _bumpCollectionGeneration(browseId);
    _setCollection(browseId, current.copyWith(loading: true, clearError: true));
    try {
      final YtmCollectionDetail page = await ref
          .read(bridgeProvider)
          .ytmPlaylistDetail(browseId, continuation: requested);
      if (_disposed ||
          epoch != _authEpoch ||
          generation != _collectionGeneration(browseId)) {
        return;
      }
      final String? returned = page.continuation;
      final String? nextContinuation =
          returned == null || returned.isEmpty || returned == requested
          ? null
          : returned;
      _setCollection(
        browseId,
        YtmRemote<YtmCollectionDetail>(
          value: mergeCollectionDetail(base, page),
          continuation: nextContinuation,
        ),
      );
    } on Object catch (error) {
      if (_disposed ||
          epoch != _authEpoch ||
          generation != _collectionGeneration(browseId)) {
        return;
      }
      final YtmErrorKind kind = ytmErrorKindOf(error);
      if (isCancelledYtmError(kind)) {
        _setCollection(browseId, current.copyWith(loading: false));
        return;
      }
      debugPrint('YtmDetailController.collection more failed: ${kind.name}');
      _setCollection(browseId, current.copyWith(loading: false, error: kind));
    }
  }

  /// Loads (or refreshes) one artist page.
  Future<void> openArtist(String browseId, {bool refresh = false}) async {
    final YtmRemote<YtmArtistDetail>? existing = state.artists[browseId];
    if (!refresh &&
        existing != null &&
        (existing.value != null || existing.loading)) {
      _setArtist(browseId, existing);
      return;
    }
    final int? epoch = _authEpoch;
    final int generation = _bumpArtistGeneration(browseId);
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
      if (_disposed ||
          epoch != _authEpoch ||
          generation != _artistGeneration(browseId)) {
        return;
      }
      _setArtist(browseId, YtmRemote<YtmArtistDetail>(value: artist));
    } on Object catch (error) {
      if (_disposed ||
          epoch != _authEpoch ||
          generation != _artistGeneration(browseId)) {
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
      debugPrint('YtmDetailController.artist failed: ${kind.name}');
      _setArtist(
        browseId,
        YtmRemote<YtmArtistDetail>(value: existing?.value, error: kind),
      );
    }
  }

  static const int _maxCachedDetails = 24;

  Map<String, YtmRemote<T>> _putLru<T>(
    Map<String, YtmRemote<T>> existing,
    String key,
    YtmRemote<T> value, {
    void Function(String victim)? onEvict,
  }) {
    final Map<String, YtmRemote<T>> next = <String, YtmRemote<T>>{
      for (final MapEntry<String, YtmRemote<T>> entry in existing.entries)
        if (entry.key != key) entry.key: entry.value,
      key: value,
    };
    while (next.length > _maxCachedDetails) {
      final String? victim = next.entries
          .where((MapEntry<String, YtmRemote<T>> e) => e.key != key && !e.value.loading)
          .map((MapEntry<String, YtmRemote<T>> e) => e.key)
          .firstOrNull;
      if (victim == null) {
        break;
      }
      next.remove(victim);
      onEvict?.call(victim);
    }
    return next;
  }

  void _setCollection(String browseId, YtmRemote<YtmCollectionDetail> remote) {
    if (_disposed) {
      return;
    }
    state = state.copyWith(
      collections: _putLru(
        state.collections,
        browseId,
        remote,
        onEvict: (String victim) {
          _collectionKinds.remove(victim);
          _collectionGenerations.remove(victim);
        },
      ),
    );
  }

  void _setArtist(String browseId, YtmRemote<YtmArtistDetail> remote) {
    if (_disposed) {
      return;
    }
    state = state.copyWith(
      artists: _putLru(
        state.artists,
        browseId,
        remote,
        onEvict: _artistGenerations.remove,
      ),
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
    final int? epoch = _authEpoch;
    final YtmErrorKind? failure = await _run(
      () => ref
          .read(bridgeProvider)
          .ytmSetLikeStatus(videoId: videoId, liked: liked),
    );
    if (failure == null && !_disposed && epoch == _authEpoch) {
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
    final Set<String> next = videoIds.toSet();
    if (next.length != state.likedVideoIds.length ||
        !state.likedVideoIds.containsAll(next)) {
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
      debugPrint('YtmDetailController action failed: ${kind.name}');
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
