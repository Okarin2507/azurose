/// The album grid controller (I6): a page that arrives after a reload must not overwrite it.
library;

import 'dart:async';

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/bridge/api/bridge_provider.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:azurose/features/library/application/albums_controller.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';

import '../../../support/fake_bridge.dart';

List<AlbumSummary> _albums(int count, {String prefix = 'Album'}) =>
    List<AlbumSummary>.generate(
      count,
      (int i) => AlbumSummary(
        key: '$prefix $i\u001FArtist',
        name: '$prefix $i',
        artist: 'Artist',
        year: 2020,
        trackCount: 1,
        durationS: 60,
      ),
    );

/// Waits for [condition] using microtask turns only.
Future<void> _waitFor(bool Function() condition, String what) async {
  for (int i = 0; i < 200; i++) {
    if (condition()) {
      return;
    }
    await Future<void>.delayed(Duration.zero);
  }
  fail('timed out waiting for $what');
}

void main() {
  test(
    'a generation reload restores the loaded depth beyond page one',
    () async {
      final FakeBridge bridge = FakeBridge(
        currentSnapshot: testSnapshot(libraryGeneration: 1),
        albums: _albums(400),
      );
      addTearDown(bridge.dispose);
      final ProviderContainer container = ProviderContainer(
        overrides: [bridgeProvider.overrideWithValue(bridge)],
      );
      addTearDown(container.dispose);

      await _waitFor(
        () => container.read(libraryGenerationProvider) == 1,
        'the attach snapshot',
      );
      expect(
        await container.read(albumsProvider.future),
        isA<AlbumsState>().having(
          (AlbumsState s) => s.albums.length,
          'albums',
          AlbumsController.pageSize,
        ),
      );
      for (int i = 0; i < 3; i++) {
        await container.read(albumsProvider.notifier).loadMore();
      }
      expect(container.read(albumsProvider).value!.albums, hasLength(400));

      final int beforeReload = bridge.calls.length;
      bridge.setSnapshot(testSnapshot(libraryGeneration: 2, albumCount: 400));
      bridge.emit(
        const ProjectionEvent(
          seq: 2,
          libraryMeta: LibraryMeta(
            generation: 2,
            albumCount: 400,
            trackCount: 400,
            restoredFromBackup: false,
          ),
        ),
      );
      await _waitFor(
        () => container.read(albumsProvider).value?.generation == 2,
        'the generation reload',
      );
      final AlbumsState reloaded = container.read(albumsProvider).value!;
      expect(
        reloaded.albums,
        hasLength(400),
        reason: 'the reload restores the rows that were loaded before it',
      );
      final List<int> offsets = bridge.calls
          .skip(beforeReload)
          .where((BridgeCall call) => call.name == 'albumsPage')
          .map(
            (BridgeCall call) =>
                (call.argument! as Map<String, Object>)['offset']! as int,
          )
          .toList(growable: false);
      expect(offsets, containsAllInOrder(<int>[0, 100, 200, 300]));
    },
  );

  test('a late loadMore does not overwrite a dependency reload', () async {
    final FakeBridge bridge = FakeBridge(
      currentSnapshot: testSnapshot(libraryGeneration: 1),
      albums: _albums(150),
    );
    addTearDown(bridge.dispose);
    final ProviderContainer container = ProviderContainer(
      overrides: [bridgeProvider.overrideWithValue(bridge)],
    );
    addTearDown(container.dispose);
    final subscription = container.listen(
      albumsProvider,
      (AsyncValue<AlbumsState>? previous, AsyncValue<AlbumsState> next) {},
    );
    addTearDown(subscription.close);

    await _waitFor(
      () => container.read(libraryGenerationProvider) == 1,
      'the attach snapshot',
    );
    await container.read(albumsProvider.future);
    bridge.loadMoreGate = Completer<void>();
    final Future<void> latePage = container
        .read(albumsProvider.notifier)
        .loadMore();
    await _waitFor(
      () => bridge.calls.any(
        (BridgeCall call) =>
            call.name == 'albumsPage' &&
            (call.argument as Map<String, Object>)['offset'] == 100,
      ),
      'the late page request',
    );

    // A library generation bump starts a dependency reload (AsyncLoading with the old value
    // still visible). The in-flight page belongs to the old generation and must be dropped.
    bridge.albumPageGate = Completer<void>();
    bridge.albums = _albums(150, prefix: 'Fresh');
    bridge.setSnapshot(testSnapshot(libraryGeneration: 2, albumCount: 150));
    bridge.emit(
      const ProjectionEvent(
        seq: 2,
        libraryMeta: LibraryMeta(
          generation: 2,
          albumCount: 150,
          trackCount: 150,
          restoredFromBackup: false,
        ),
      ),
    );
    await _waitFor(
      () =>
          bridge.calls
              .where(
                (BridgeCall call) =>
                    call.name == 'albumsPage' &&
                    (call.argument as Map<String, Object>)['offset'] == 0,
              )
              .length >=
          2,
      'the reload request',
    );
    expect(container.read(albumsProvider).isLoading, isTrue);

    bridge.loadMoreGate!.complete();
    await latePage;
    expect(
      container.read(albumsProvider).isLoading,
      isTrue,
      reason: 'the stale page must not end the reload with old rows',
    );

    bridge.albumPageGate!.complete();
    await _waitFor(
      () =>
          container.read(albumsProvider).value?.generation == 2 &&
          !container.read(albumsProvider).isLoading,
      'the completed reload',
    );
    final AlbumsState reloaded = container.read(albumsProvider).value!;
    expect(reloaded.albums, hasLength(100));
    expect(reloaded.albums.first.name, startsWith('Fresh'));
  });

  test('a late loadMore does not overwrite a reloaded library', () async {
    final FakeBridge bridge = FakeBridge(
      currentSnapshot: testSnapshot(libraryGeneration: 1),
      albums: _albums(150),
    );
    addTearDown(bridge.dispose);
    final ProviderContainer container = ProviderContainer(
      overrides: [bridgeProvider.overrideWithValue(bridge)],
    );
    addTearDown(container.dispose);

    await _waitFor(
      () => container.read(libraryGenerationProvider) == 1,
      'the attach snapshot',
    );
    final AlbumsState first = await container.read(albumsProvider.future);
    expect(first.albums, hasLength(AlbumsController.pageSize));

    bridge.loadMoreGate = Completer<void>();
    final Future<void> latePage = container
        .read(albumsProvider.notifier)
        .loadMore();
    await _waitFor(
      () => bridge.calls.any(
        (BridgeCall call) =>
            call.name == 'albumsPage' &&
            (call.argument as Map<String, Object>)['offset'] == 100,
      ),
      'the late page request',
    );

    // The library changed (or the user retried): 50 fresh rows replace the list.
    bridge.albums = _albums(50, prefix: 'Fresh');
    await container.read(albumsProvider.notifier).refresh();
    final AlbumsState reloaded = container.read(albumsProvider).value!;
    expect(reloaded.albums, hasLength(50));
    expect(reloaded.albums.first.name, startsWith('Fresh'));

    bridge.loadMoreGate!.complete();
    await latePage;

    final AlbumsState after = container.read(albumsProvider).value!;
    expect(
      after.albums,
      hasLength(50),
      reason: 'the stale page must not be appended',
    );
    expect(after.albums.first.name, startsWith('Fresh'));
  });

  test('two generation bumps during a deep reload leave one fetch chain and the depth', () async {
    final FakeBridge bridge = FakeBridge(
      currentSnapshot: testSnapshot(libraryGeneration: 1),
      albums: _albums(400),
    );
    addTearDown(bridge.dispose);
    final ProviderContainer container = ProviderContainer(
      overrides: [bridgeProvider.overrideWithValue(bridge)],
    );
    addTearDown(container.dispose);
    // Keep the provider awake while the page gates block, as the grid does by watching it.
    final subscription = container.listen(
      albumsProvider,
      (AsyncValue<AlbumsState>? previous, AsyncValue<AlbumsState> next) {},
    );
    addTearDown(subscription.close);

    await _waitFor(
      () => container.read(libraryGenerationProvider) == 1,
      'the attach snapshot',
    );
    await container.read(albumsProvider.future);
    for (int i = 0; i < 3; i++) {
      await container.read(albumsProvider.notifier).loadMore();
    }
    expect(container.read(albumsProvider).value!.albums, hasLength(400));

    int offsetCalls(int offset) => bridge.calls
        .where(
          (BridgeCall call) =>
              call.name == 'albumsPage' &&
              (call.argument! as Map<String, Object>)['offset'] == offset,
        )
        .length;

    final int initial200 = offsetCalls(200);
    final int initial300 = offsetCalls(300);
    bridge.albumPageGate = Completer<void>();
    bridge.loadMoreGate = Completer<void>();

    // Generation 2 starts the deep reload and blocks on its second page.
    bridge.setSnapshot(testSnapshot(libraryGeneration: 2, albumCount: 400));
    bridge.emit(
      const ProjectionEvent(
        seq: 2,
        libraryMeta: LibraryMeta(
          generation: 2,
          albumCount: 400,
          trackCount: 400,
          restoredFromBackup: false,
        ),
      ),
    );
    await _waitFor(() => offsetCalls(0) >= 2, 'the generation-2 build');
    bridge.albumPageGate!.complete();
    await _waitFor(() => offsetCalls(100) >= 1, 'the generation-2 deep page');

    // Two more bumps while that page is in flight: each starts its own build, but neither the
    // generation-2 nor the generation-3 chain may keep fetching after it is superseded.
    bridge.setSnapshot(testSnapshot(libraryGeneration: 3, albumCount: 400));
    bridge.emit(
      const ProjectionEvent(
        seq: 3,
        libraryMeta: LibraryMeta(
          generation: 3,
          albumCount: 400,
          trackCount: 400,
          restoredFromBackup: false,
        ),
      ),
    );
    await _waitFor(() => offsetCalls(100) >= 2, 'the generation-3 deep page');

    bridge.setSnapshot(testSnapshot(libraryGeneration: 4, albumCount: 400));
    bridge.emit(
      const ProjectionEvent(
        seq: 4,
        libraryMeta: LibraryMeta(
          generation: 4,
          albumCount: 400,
          trackCount: 400,
          restoredFromBackup: false,
        ),
      ),
    );
    await _waitFor(() => offsetCalls(100) >= 3, 'the generation-4 deep page');

    bridge.loadMoreGate!.complete();
    await _waitFor(
      () =>
          container.read(albumsProvider).value?.generation == 4 &&
          !container.read(albumsProvider).isLoading,
      'the generation-4 reload',
    );

    final AlbumsState reloaded = container.read(albumsProvider).value!;
    expect(reloaded.albums, hasLength(400));
    expect(
      offsetCalls(200),
      initial200 + 1,
      reason: 'only the newest build continues past the superseded page',
    );
    expect(
      offsetCalls(300),
      initial300 + 1,
      reason: 'a superseded chain must not fetch the rest of the list',
    );

    // The reload still restores the full depth: no outdated build saved a partial row count.
    bridge.setSnapshot(testSnapshot(libraryGeneration: 5, albumCount: 400));
    bridge.emit(
      const ProjectionEvent(
        seq: 5,
        libraryMeta: LibraryMeta(
          generation: 5,
          albumCount: 400,
          trackCount: 400,
          restoredFromBackup: false,
        ),
      ),
    );
    await _waitFor(
      () =>
          container.read(albumsProvider).value?.generation == 5 &&
          !container.read(albumsProvider).isLoading,
      'the generation-5 reload',
    );
    expect(container.read(albumsProvider).value!.albums, hasLength(400));
    expect(offsetCalls(200), initial200 + 2);
    expect(offsetCalls(300), initial300 + 2);
  });

  test('a late failed page does not overwrite a fresh reload', () async {
    final FakeBridge bridge = FakeBridge(
      currentSnapshot: testSnapshot(libraryGeneration: 1),
      albums: _albums(150),
    );
    addTearDown(bridge.dispose);
    final ProviderContainer container = ProviderContainer(
      overrides: [bridgeProvider.overrideWithValue(bridge)],
    );
    addTearDown(container.dispose);

    await _waitFor(
      () => container.read(libraryGenerationProvider) == 1,
      'the attach snapshot',
    );
    await container.read(albumsProvider.future);

    bridge.loadMoreGate = Completer<void>();
    final Future<void> latePage = container
        .read(albumsProvider.notifier)
        .loadMore();
    await _waitFor(
      () => bridge.calls.any(
        (BridgeCall call) =>
            call.name == 'albumsPage' &&
            (call.argument as Map<String, Object>)['offset'] == 100,
      ),
      'the late page request',
    );

    // The user retried: 50 fresh rows replace the list while the old page is still in flight.
    bridge.albums = _albums(50, prefix: 'Fresh');
    await container.read(albumsProvider.notifier).refresh();
    expect(container.read(albumsProvider).value!.albums, hasLength(50));

    bridge.albumsPageError = StateError('the late page failed');
    bridge.loadMoreGate!.complete();
    await latePage;

    final AsyncValue<AlbumsState> after = container.read(albumsProvider);
    expect(after.hasError, isFalse, reason: 'the fresh reload must survive');
    expect(after.value!.albums, hasLength(50));
    expect(after.value!.albums.first.name, startsWith('Fresh'));
  });

  test('a failed page with no reload still surfaces as an error', () async {
    final FakeBridge bridge = FakeBridge(
      currentSnapshot: testSnapshot(libraryGeneration: 1),
      albums: _albums(150),
    );
    addTearDown(bridge.dispose);
    final ProviderContainer container = ProviderContainer(
      overrides: [bridgeProvider.overrideWithValue(bridge)],
    );
    addTearDown(container.dispose);

    await _waitFor(
      () => container.read(libraryGenerationProvider) == 1,
      'the attach snapshot',
    );
    await container.read(albumsProvider.future);

    bridge.albumsPageError = StateError('the page failed');
    await container.read(albumsProvider.notifier).loadMore();

    expect(container.read(albumsProvider).hasError, isTrue);
  });
}
