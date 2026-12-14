/// WP5.11 parity: library maintenance actions (Appendix B "delete albums,
/// resync covers" and "scan folders/files … remove folder, rescan").
///
/// The delete path is the §8.3 confirm dialog plus `DeleteAlbums`; the resync
/// action re-extracts cached covers. Neither had a widget-level test before
/// this audit (only the engine and the fake bridge covered their commands).
@TestOn('vm')
library;

import 'package:azurose/app/router.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/features/library/library.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../support/fake_bridge.dart';
import '../support/pump_app.dart';

const AlbumSummary _album = AlbumSummary(
  key: 'album-key',
  name: 'Album',
  artist: 'Artist',
  year: 2020,
  trackCount: 1,
  durationS: 240,
);

const TrackRow _track = TrackRow(
  key: '/music/one.flac',
  title: 'One',
  artist: 'Artist',
  album: 'Album',
  durationS: 240,
  trackNumber: 1,
  discNumber: 1,
);

List<BridgeCall> _calls(FakeBridge bridge, String name) =>
    bridge.calls.where((BridgeCall call) => call.name == name).toList();

void main() {
  testWidgets('the album menu removes the album after the §8.3 confirm', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(1200, 900),
      albums: const <AlbumSummary>[_album],
      albumTracks: <String, List<TrackRow>>{
        _album.key: const <TrackRow>[_track],
      },
    );
    containerOf(tester)
        .read(routerProvider)
        .go(LibraryRoutes.album(_album.key));
    await tester.pumpAndSettle();

    await tester.tap(find.byIcon(AzuroseIcons.moreVert).first);
    await tester.pumpAndSettle();
    await tester.tap(find.text('Remove from library…'));
    await tester.pumpAndSettle();

    expect(find.text('Remove this album from your library?'), findsOneWidget);
    expect(_calls(bridge, 'deleteAlbums'), isEmpty);

    await tester.tap(find.widgetWithText(TextButton, 'Remove'));
    await tester.pumpAndSettle();

    final List<BridgeCall> deleted = _calls(bridge, 'deleteAlbums');
    expect(deleted, hasLength(1));
    expect(deleted.single.argument, <({String name, String artist})>[
      (name: 'Album', artist: 'Artist'),
    ]);
    expect(find.byType(AlbumDetailPage), findsNothing);
  });

  testWidgets('Settings → Online resyncs covers', (WidgetTester tester) async {
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(1920, 1080),
    );
    containerOf(tester).read(routerProvider).go('/settings/online');
    await tester.pumpAndSettle();

    await tester.tap(find.widgetWithText(FilledButton, 'Resync covers'));
    await tester.pumpAndSettle();

    expect(_calls(bridge, 'resyncCovers'), hasLength(1));
  });
}
