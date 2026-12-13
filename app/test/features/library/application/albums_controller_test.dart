/// The album grid controller (I6): a page that arrives after a reload must not overwrite it.
library;

import 'dart:async';

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/bridge/bridge_provider.dart';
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
            (call.argument as Map<String, int>)['offset'] == 100,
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
}
