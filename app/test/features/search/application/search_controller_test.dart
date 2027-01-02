/// The global-search controller (WP5.12): debounced type-ahead with
/// cancel-and-replace, grouping and caps, the top hit, activation dispatch
/// and the persisted recent searches.
library;

import 'dart:async';
import 'dart:convert';

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/bridge/api/bridge_provider.dart';
import 'package:azurose/features/search/application/search_activation_controller.dart';
import 'package:azurose/features/search/application/search_controller.dart';
import 'package:azurose/features/search/application/search_focus_controller.dart';
import 'package:flutter/services.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';

import '../../../support/fake_bridge.dart';

const SearchConfirmations _confirmations = (
  playsNext: _playsNext,
  addedToQueue: _added,
);
String _playsNext(int count) => 'plays next $count';
String _added(int count) => 'added $count';

TrackRow _track(
  String title, {
  String artist = 'Aster',
  String album = 'Bloom',
}) => TrackRow(
  key: '/music/$title.flac',
  title: title,
  artist: artist,
  album: album,
  durationS: 200,
  trackNumber: 1,
  discNumber: 1,
);

FakeBridge _bridge({
  List<TrackRow>? tracks,
  List<AlbumSummary>? albums,
  List<ArtistSummary>? artists,
  List<PlaylistHit>? playlists,
}) => FakeBridge(
  currentSnapshot: testSnapshot(libraryGeneration: 1),
  libraryTracks: tracks ?? <TrackRow>[],
  albums: albums ?? <AlbumSummary>[],
  artists: artists ?? <ArtistSummary>[],
  searchPlaylists: playlists ?? <PlaylistHit>[],
);

ProviderContainer _container(FakeBridge bridge, {bool instant = true}) {
  final ProviderContainer container = ProviderContainer(
    overrides: [bridgeProvider.overrideWithValue(bridge)],
  );
  addTearDown(container.dispose);
  if (instant) {
    container.read(searchControllerProvider.notifier).debounceDuration =
        Duration.zero;
  }
  return container;
}

Future<void> _waitFor(bool Function() condition, String what) async {
  for (int i = 0; i < 200; i++) {
    if (condition()) {
      return;
    }
    await Future<void>.delayed(const Duration(milliseconds: 5));
  }
  fail('timed out waiting for $what');
}

List<String> _searchCalls(FakeBridge bridge) => bridge.calls
    .where((BridgeCall call) => call.name == 'search')
    .map((BridgeCall call) => call.argument! as String)
    .toList(growable: false);

Future<SearchState> _search(ProviderContainer container, String query) async {
  container.read(searchControllerProvider.notifier).setQuery(query);
  await _waitFor(
    () =>
        !container.read(searchControllerProvider).pending &&
        container.read(searchControllerProvider).results != null,
    'results for "$query"',
  );
  return container.read(searchControllerProvider);
}

void main() {
  test('type-ahead is debounced and cancelled-and-replaced', () async {
    final FakeBridge bridge = _bridge(
      tracks: <TrackRow>[_track('Aster'), _track('Asteroid')],
    );
    addTearDown(bridge.dispose);
    final ProviderContainer container = _container(bridge, instant: false);
    final GlobalSearchController controller = container.read(
      searchControllerProvider.notifier,
    );
    controller.debounceDuration = const Duration(milliseconds: 40);

    controller.setQuery('a');
    await Future<void>.delayed(const Duration(milliseconds: 10));
    controller.setQuery('as');
    await Future<void>.delayed(const Duration(milliseconds: 10));
    controller.setQuery('aster');
    await _waitFor(
      () => container.read(searchControllerProvider).results != null,
      'the debounced search',
    );

    expect(_searchCalls(bridge), <String>['aster']);
    expect(
      container.read(searchControllerProvider).results!.tracks,
      hasLength(2),
    );
  });

  test('an empty query returns to idle without a bridge call', () async {
    final FakeBridge bridge = _bridge(tracks: <TrackRow>[_track('Aster')]);
    addTearDown(bridge.dispose);
    final ProviderContainer container = _container(bridge);

    await _search(container, 'aster');
    expect(_searchCalls(bridge), <String>['aster']);

    container.read(searchControllerProvider.notifier).setQuery('  ');
    final SearchState state = container.read(searchControllerProvider);
    expect(state.isIdle, isTrue);
    expect(state.results, isNull);
    expect(state.pending, isFalse);
    expect(_searchCalls(bridge), <String>['aster']);
  });

  test('a stale answer is dropped when the query changes mid-flight', () async {
    final FakeBridge bridge = _bridge(
      tracks: <TrackRow>[_track('One Song'), _track('Two Song')],
    );
    addTearDown(bridge.dispose);
    bridge.searchGate = Completer<void>();
    final ProviderContainer container = _container(bridge);
    final GlobalSearchController controller = container.read(
      searchControllerProvider.notifier,
    );
    controller.progressAfter = const Duration(milliseconds: 20);

    controller.setQuery('one');
    await Future<void>.delayed(const Duration(milliseconds: 30));
    expect(
      container.read(searchControllerProvider).showProgress,
      isTrue,
      reason: 'the progress line shows after 300 ms scaled to the test',
    );
    controller.setQuery('two');
    await Future<void>.delayed(const Duration(milliseconds: 10));
    bridge.searchGate!.complete();
    bridge.searchGate = null;

    await _waitFor(
      () => !container.read(searchControllerProvider).pending,
      'the second search',
    );
    final SearchState state = container.read(searchControllerProvider);
    expect(state.results!.tracks.map((TrackRow t) => t.title), <String>[
      'Two Song',
    ]);
    expect(state.showProgress, isFalse);
  });

  test('grouping caps collapsed groups and expands in place', () async {
    final FakeBridge bridge = _bridge(
      tracks: List<TrackRow>.generate(10, (int i) => _track('Aster $i')),
      albums: List<AlbumSummary>.generate(
        7,
        (int i) => AlbumSummary(
          key: 'Aster Album $i\u001FAster',
          name: 'Aster Album $i',
          artist: 'Aster',
          year: 2024,
          trackCount: 3,
          durationS: 600,
        ),
      ),
      artists: List<ArtistSummary>.generate(
        6,
        (int i) => ArtistSummary(
          key: 'aster $i',
          name: 'Aster $i',
          albumCount: 1,
          trackCount: 2,
          newestAddedAt: 0,
        ),
      ),
      playlists: List<PlaylistHit>.generate(
        6,
        (int i) => PlaylistHit(id: i + 1, name: 'Aster list $i', smart: false),
      ),
    );
    addTearDown(bridge.dispose);
    final ProviderContainer container = _container(bridge);

    final SearchState state = await _search(container, 'aster');
    final List<SearchHitRef> hits = visibleSearchHits(state);
    // Collapsed caps: 8 tracks / 6 albums / 5 artists / 5 playlists.
    expect(
      hits.where((SearchHitRef h) => h.kind == SearchHitKind.track),
      hasLength(8),
    );
    expect(
      hits.where((SearchHitRef h) => h.kind == SearchHitKind.album),
      hasLength(6),
    );
    expect(
      hits.where((SearchHitRef h) => h.kind == SearchHitKind.artist),
      hasLength(5),
    );
    expect(
      hits.where((SearchHitRef h) => h.kind == SearchHitKind.playlist),
      hasLength(5),
    );
    // Group order: Tracks, Albums, Artists, Playlists (§4.5).
    expect(hits.first.kind, SearchHitKind.track);
    expect(hits.last.kind, SearchHitKind.playlist);

    container
        .read(searchControllerProvider.notifier)
        .toggleGroup(SearchHitKind.track);
    expect(
      visibleSearchHits(container.read(searchControllerProvider))
          .where((SearchHitRef h) => h.kind == SearchHitKind.track),
      hasLength(10),
    );

    container
        .read(searchControllerProvider.notifier)
        .setFilter(SearchTypeFilter.albums);
    final List<SearchHitRef> filtered = visibleSearchHits(
      container.read(searchControllerProvider),
    );
    expect(
      filtered.every((SearchHitRef h) => h.kind == SearchHitKind.album),
      isTrue,
    );
    expect(filtered, hasLength(6));
  });

  test('a failed search keeps previous results and retry recovers', () async {
    final FakeBridge bridge = _bridge(tracks: <TrackRow>[_track('Aster')]);
    addTearDown(bridge.dispose);
    final ProviderContainer container = _container(bridge);

    await _search(container, 'aster');
    bridge.searchError = StateError('boom');
    final GlobalSearchController controller = container.read(
      searchControllerProvider.notifier,
    );
    controller.setQuery('asteroid');
    await _waitFor(
      () => container.read(searchControllerProvider).failed,
      'the failed state',
    );
    expect(
      container.read(searchControllerProvider).results!.tracks,
      hasLength(1),
      reason: 'previous results stay (§8.1) behind the error banner',
    );

    bridge.searchError = null;
    await controller.retry();
    final SearchState state = container.read(searchControllerProvider);
    expect(state.failed, isFalse);
    expect(
      state.results!.tracks,
      isEmpty,
      reason: 'the retried query runs and matches nothing',
    );
  });

  test('activation plays the top hit and records the recent search', () async {
    final FakeBridge bridge = _bridge(
      tracks: <TrackRow>[_track('Aster One'), _track('Aster Two')],
      albums: <AlbumSummary>[
        const AlbumSummary(
          key: 'Bloom\u001FAster',
          name: 'Bloom',
          artist: 'Aster',
          year: 2024,
          trackCount: 2,
          durationS: 400,
        ),
      ],
    );
    addTearDown(bridge.dispose);
    final ProviderContainer container = _container(bridge);
    final SearchState state = await _search(container, 'aster');

    expect(
      container.read(searchActivationProvider).topHit(state)?.track?.title,
      'Aster One',
    );
    await container
        .read(searchActivationProvider)
        .activateTopHit(
          state,
          SearchActivation.play,
          confirmations: _confirmations,
        );
    final BridgeCall played = bridge.calls.lastWhere(
      (BridgeCall call) => call.name == 'playTracks',
    );
    final Map<String, Object?> argument =
        played.argument! as Map<String, Object?>;
    expect(argument['kind'], 'search');
    expect(argument['start'], 0);
    expect((argument['keys']! as List<String>), hasLength(2));
    expect(state.recents, isEmpty, reason: 'the pre-activation state');
    expect(container.read(searchControllerProvider).recents, <String>['aster']);

    // Shift+Enter on the album hit queues the whole album in Rust.
    final SearchHitRef albumHit = visibleSearchHits(state)
        .firstWhere((SearchHitRef hit) => hit.kind == SearchHitKind.album);
    await container
        .read(searchActivationProvider)
        .activate(
          albumHit,
          SearchActivation.queue,
          confirmations: _confirmations,
        );
    expect(
      bridge.calls.where((BridgeCall call) => call.name == 'addAlbumToQueue'),
      hasLength(1),
    );
  });

  test(
    'a collections change re-runs the query (playlist hits refresh)',
    () async {
      final FakeBridge bridge = _bridge(
        playlists: const <PlaylistHit>[
          PlaylistHit(id: 7, name: 'Aster Mix', smart: false, trackCount: 3),
        ],
      );
      addTearDown(bridge.dispose);
      final ProviderContainer container = _container(bridge);

      SearchState state = await _search(container, 'aster');
      expect(state.results!.playlists, hasLength(1));

      // The playlist is deleted: the engine bumps the collections generation
      // and the cached answer must re-run (round-1 important).
      bridge.searchPlaylists = const <PlaylistHit>[];
      bridge.emit(const ProjectionEvent(seq: 2, collectionsChanged: true));
      await _waitFor(
        () =>
            container
                .read(searchControllerProvider)
                .results
                ?.playlists
                .isEmpty ??
            false,
        'the refreshed results without the playlist',
      );
      state = container.read(searchControllerProvider);
      expect(state.results!.playlists, isEmpty);
      expect(_searchCalls(bridge), <String>['aster', 'aster']);
    },
  );

  test('field-key classification guards IME and modified arrows', () {
    SearchFieldKeyAction classify(
      LogicalKeyboardKey key, {
      bool shift = false,
      bool control = false,
      bool alt = false,
      bool composing = false,
    }) => classifySearchFieldKey(
      key: key,
      shift: shift,
      control: control,
      alt: alt,
      composing: composing,
    );

    // Plain keys (round-1 coordinator keys: arrows move, Esc acts, Enter
    // activates).
    expect(
      classify(LogicalKeyboardKey.arrowDown),
      SearchFieldKeyAction.moveIntoResults,
    );
    expect(classify(LogicalKeyboardKey.escape), SearchFieldKeyAction.escape);
    expect(
      classify(LogicalKeyboardKey.enter),
      SearchFieldKeyAction.activateTopHit,
    );
    expect(
      classify(LogicalKeyboardKey.enter, shift: true),
      SearchFieldKeyAction.activateTopHit,
      reason: 'Shift+Enter still activates (queue is picked by modifier)',
    );

    // Modified arrows/Escape are text-editing keys: the field keeps them.
    expect(
      classify(LogicalKeyboardKey.arrowDown, shift: true),
      SearchFieldKeyAction.ignore,
    );
    expect(
      classify(LogicalKeyboardKey.arrowDown, control: true),
      SearchFieldKeyAction.ignore,
    );
    expect(
      classify(LogicalKeyboardKey.arrowDown, alt: true),
      SearchFieldKeyAction.ignore,
    );
    expect(
      classify(LogicalKeyboardKey.escape, shift: true),
      SearchFieldKeyAction.ignore,
    );

    // While composing, the IME owns Enter and Escape.
    for (final LogicalKeyboardKey key in <LogicalKeyboardKey>[
      LogicalKeyboardKey.enter,
      LogicalKeyboardKey.escape,
      LogicalKeyboardKey.arrowDown,
    ]) {
      expect(
        classify(key, composing: true),
        SearchFieldKeyAction.ignore,
        reason: '$key during composition',
      );
    }
    expect(
      searchFieldIsComposing(
        const TextEditingValue(
          text: 'aster',
          selection: TextSelection.collapsed(offset: 5),
          composing: TextRange(start: 0, end: 5),
        ),
      ),
      isTrue,
    );
    expect(
      searchFieldIsComposing(
        const TextEditingValue(
          text: 'aster',
          selection: TextSelection.collapsed(offset: 5),
        ),
      ),
      isFalse,
    );
  });

  test('recent searches persist as UI state, capped and deduped', () async {
    final FakeBridge bridge = _bridge();
    addTearDown(bridge.dispose);
    bridge.uiStateStore[GlobalSearchController.recentsKey] = jsonEncode(
      <String>['seeded'],
    );
    final ProviderContainer container = _container(bridge);
    await _waitFor(
      () => container.read(searchControllerProvider).recents.isNotEmpty,
      'the loaded recents',
    );
    final GlobalSearchController controller = container.read(
      searchControllerProvider.notifier,
    );
    expect(container.read(searchControllerProvider).recents, <String>[
      'seeded',
    ]);

    controller.recordRecent('Aster');
    controller.recordRecent('bloom');
    controller.recordRecent('ASTER');
    await _waitFor(
      () => bridge.uiStateStore.containsKey(GlobalSearchController.recentsKey),
      'the persisted recents',
    );
    expect(
      jsonDecode(bridge.uiStateStore[GlobalSearchController.recentsKey]!),
      <String>['ASTER', 'bloom', 'seeded'],
      reason: 'newest first, case-insensitive dedupe keeps the new casing',
    );

    for (int i = 0; i < 12; i++) {
      controller.recordRecent('q$i');
    }
    expect(container.read(searchControllerProvider).recents, hasLength(10));

    controller.removeRecent('Q3');
    expect(
      container.read(searchControllerProvider).recents,
      isNot(contains('q3')),
    );
    controller.clearRecents();
    expect(container.read(searchControllerProvider).recents, isEmpty);
    await _waitFor(
      () => (jsonDecode(
        bridge.uiStateStore[GlobalSearchController.recentsKey]!,
      ) as List).isEmpty,
      'the cleared store',
    );
  });
}
