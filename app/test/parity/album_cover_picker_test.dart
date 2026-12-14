/// WP5.11 parity: the O5 album cover picker (Appendix B "cover picker").
///
/// WP5.6 shipped the dialog without a widget test. These three paths are the
/// ones iced 1.0.0 had: pick an online candidate, pick a local image, and reset
/// to the file's own art.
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

const OnlineCoverCandidate _candidate = OnlineCoverCandidate(
  title: 'Album (Remastered)',
  artist: 'Artist',
  thumbUrl: '',
  fullUrls: <String>['https://covers.example/full.jpg'],
  source: 'iTunes',
);

Future<FakeBridge> _pumpAlbum(WidgetTester tester) async {
  final FakeBridge bridge = await pumpApp(
    tester,
    size: const Size(1200, 900),
    albums: const <AlbumSummary>[_album],
    albumTracks: <String, List<TrackRow>>{
      _album.key: const <TrackRow>[_track],
    },
  );
  bridge.onlineCoverCandidates = const <OnlineCoverCandidate>[_candidate];
  containerOf(tester).read(routerProvider).go(LibraryRoutes.album(_album.key));
  await tester.pumpAndSettle();
  return bridge;
}

Future<void> _openPicker(WidgetTester tester) async {
  await tester.tap(find.byIcon(AzuroseIcons.moreVert).first);
  await tester.pumpAndSettle();
  await tester.tap(find.text('Change cover…'));
  await tester.pumpAndSettle();
}

List<BridgeCall> _calls(FakeBridge bridge, String name) =>
    bridge.calls.where((BridgeCall call) => call.name == name).toList();

void main() {
  testWidgets('a search candidate applies its full URLs', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await _pumpAlbum(tester);
    await _openPicker(tester);

    expect(find.text('Change cover'), findsOneWidget);
    expect(find.text('1 cover found'), findsOneWidget);
    expect(_calls(bridge, 'searchOnlineAlbumCovers'), hasLength(1));

    await tester.tap(find.text('Album (Remastered)'));
    await tester.pumpAndSettle();

    final List<BridgeCall> applied = _calls(bridge, 'setAlbumCoverFromUrls');
    expect(applied, hasLength(1));
    expect(applied.single.argument, _album.key);
    expect(find.text('Change cover'), findsNothing);
  });

  testWidgets('a local image is applied by file path', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await _pumpAlbum(tester);
    bridge.pickedCoverImage = '/covers/custom.png';
    await _openPicker(tester);

    await tester.tap(find.widgetWithText(TextButton, 'Choose image…'));
    await tester.pumpAndSettle();

    final List<BridgeCall> applied = _calls(bridge, 'setAlbumCoverFromFile');
    expect(applied, hasLength(1));
    expect(applied.single.argument, '<album-key:/covers/custom.png>');
    expect(find.text('Change cover'), findsNothing);
  });

  testWidgets('reset drops the cached cover', (WidgetTester tester) async {
    final FakeBridge bridge = await _pumpAlbum(tester);
    await _openPicker(tester);

    await tester.tap(find.widgetWithText(TextButton, 'Reset cover'));
    await tester.pumpAndSettle();

    final List<BridgeCall> reset = _calls(bridge, 'resetAlbumCover');
    expect(reset, hasLength(1));
    expect(reset.single.argument, _album.key);
    expect(find.text('Change cover'), findsNothing);
  });
}
