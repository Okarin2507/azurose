/// The S5 header imports (WP5.18, UX_SPEC §4.4, §6.2 group 9, GAP-B4/B5): an M3U/M3U8 file, a
/// single-playlist ZIP, a full backup (Merge/Replace) and a Spotify / YouTube Music link.
@TestOn('vm')
library;

import 'package:azurose/core/actions/snackbar_service.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/bridge/bridge_provider.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/features/playlists/presentation/pages/playlists_page.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../../support/fake_bridge.dart';

CollectionsSnapshot _collections() => const CollectionsSnapshot(
  generation: 1,
  liked: <String>[],
  playlists: <PlaylistData>[
    PlaylistData(id: 7, name: 'Road trip', trackIds: <String>[]),
  ],
  smart: <SmartPlaylistData>[],
);

ZipArchiveSummary _summary({bool single = false}) => ZipArchiveSummary(
  playlists: single ? 1 : 2,
  liked: single ? 0 : 5,
  smart: 0,
  statsTracks: 0,
  listenFiles: 0,
  hasCollections: true,
  hasStats: false,
  hasSettings: false,
  isSinglePlaylistExport: single,
);

Future<(FakeBridge, ProviderContainer)> _pumpPage(WidgetTester tester) async {
  tester.view.devicePixelRatio = 1;
  tester.view.physicalSize = const Size(1000, 800);
  addTearDown(tester.view.reset);
  final FakeBridge bridge = FakeBridge(currentSnapshot: testSnapshot(seq: 1));
  bridge.collectionsResult = _collections();
  addTearDown(bridge.dispose);
  final ProviderContainer container = ProviderContainer(
    overrides: [bridgeProvider.overrideWithValue(bridge)],
  );
  addTearDown(container.dispose);
  await tester.pumpWidget(
    UncontrolledProviderScope(
      container: container,
      child: const MaterialApp(
        localizationsDelegates: AppLocalizations.localizationsDelegates,
        supportedLocales: AppLocalizations.supportedLocales,
        home: PlaylistsPage(),
      ),
    ),
  );
  await tester.pumpAndSettle();
  return (bridge, container);
}

List<BridgeCall> _calls(FakeBridge bridge, String name) =>
    bridge.calls.where((BridgeCall call) => call.name == name).toList();

Future<void> _openHeaderMenu(WidgetTester tester) async {
  await tester.tap(
    find.descendant(
      of: find.byType(AppBar),
      matching: find.byTooltip('More options'),
    ),
  );
  await tester.pumpAndSettle();
}

void main() {
  testWidgets('an M3U8 file imports as a playlist', (
    WidgetTester tester,
  ) async {
    final (FakeBridge bridge, ProviderContainer container) = await _pumpPage(
      tester,
    );
    bridge.pickedImportFile = '/tmp/list.m3u8';

    await _openHeaderMenu(tester);
    await tester.tap(find.text('Import playlist or backup…'));
    await tester.pumpAndSettle();

    expect(
      _calls(bridge, 'importPlaylistM3u').single.argument,
      '/tmp/list.m3u8',
    );
    expect(
      container.read(actionSnackBarProvider).current.value!.text,
      'Importing…',
    );
  });

  testWidgets('a single-playlist ZIP imports without a choice', (
    WidgetTester tester,
  ) async {
    final (FakeBridge bridge, _) = await _pumpPage(tester);
    bridge.pickedImportFile = '/tmp/list.zip';
    bridge.backupZipSummary = _summary(single: true);

    await _openHeaderMenu(tester);
    await tester.tap(find.text('Import playlist or backup…'));
    await tester.pumpAndSettle();

    expect(find.text('Import this backup?'), findsNothing);
    expect(_calls(bridge, 'importBackupZip').single.argument, <String, Object>{
      'path': '/tmp/list.zip',
      'replace': false,
    });
  });

  testWidgets('a full backup merges', (WidgetTester tester) async {
    final (FakeBridge bridge, _) = await _pumpPage(tester);
    bridge.pickedImportFile = '/tmp/backup.zip';
    bridge.backupZipSummary = _summary();

    await _openHeaderMenu(tester);
    await tester.tap(find.text('Import playlist or backup…'));
    await tester.pumpAndSettle();

    expect(find.text('Import this backup?'), findsOneWidget);
    await tester.tap(find.text('Merge'));
    await tester.pumpAndSettle();

    expect(_calls(bridge, 'importBackupZip').single.argument, <String, Object>{
      'path': '/tmp/backup.zip',
      'replace': false,
    });
  });

  testWidgets('a full backup replaces after the §8.3 confirmation', (
    WidgetTester tester,
  ) async {
    final (FakeBridge bridge, _) = await _pumpPage(tester);
    bridge.pickedImportFile = '/tmp/backup.zip';
    bridge.backupZipSummary = _summary();

    await _openHeaderMenu(tester);
    await tester.tap(find.text('Import playlist or backup…'));
    await tester.pumpAndSettle();

    await tester.tap(find.text('Replace'));
    await tester.pumpAndSettle();
    expect(
      find.text('Replace your favorites and playlists with the backup?'),
      findsOneWidget,
    );

    await tester.tap(find.text('Replace').last);
    await tester.pumpAndSettle();

    expect(_calls(bridge, 'importBackupZip').single.argument, <String, Object>{
      'path': '/tmp/backup.zip',
      'replace': true,
    });
  });

  testWidgets('a link preview creates the matched playlist', (
    WidgetTester tester,
  ) async {
    final (FakeBridge bridge, ProviderContainer container) = await _pumpPage(
      tester,
    );
    bridge.linkImportPreview = const RemotePlaylistPreview(
      source: LinkImportSource.spotify,
      name: 'Road mix',
      matched: <MatchedRemoteTrack>[
        MatchedRemoteTrack(
          remoteTitle: 'One',
          remoteArtist: 'Artist',
          localTrackId: '/music/one.flac',
          localTitle: 'One',
          localArtist: 'Artist',
        ),
      ],
      unmatched: <UnmatchedRemoteTrack>[],
    );

    await _openHeaderMenu(tester);
    await tester.tap(find.text('Import from Spotify or YouTube Music link…'));
    await tester.pumpAndSettle();

    expect(find.text('Import from a link'), findsOneWidget);
    await tester.enterText(
      find.byType(TextField).first,
      'https://open.spotify.com/playlist/abc',
    );
    await tester.tap(find.text('Import'));
    await tester.pumpAndSettle();

    expect(
      _calls(bridge, 'previewPlaylistLinkImport').single.argument,
      'https://open.spotify.com/playlist/abc',
    );
    expect(
      _calls(bridge, 'createPlaylistFromLinkImport').single.argument,
      'Road mix',
    );
    expect(
      container.read(actionSnackBarProvider).current.value!.text,
      'Added to “Road mix”',
    );
  });

  testWidgets('a failed link keeps the dialog open with a reason', (
    WidgetTester tester,
  ) async {
    final (FakeBridge bridge, _) = await _pumpPage(tester);
    bridge.linkImportError = FakeBridgeError(
      FakeBridgeErrorCode.invalidArgument,
      'not a playlist link',
    );

    await _openHeaderMenu(tester);
    await tester.tap(find.text('Import from Spotify or YouTube Music link…'));
    await tester.pumpAndSettle();

    await tester.enterText(
      find.byType(TextField).first,
      'https://example.com/nope',
    );
    await tester.tap(find.text('Import'));
    await tester.pumpAndSettle();

    expect(find.text("Couldn't import from this link"), findsOneWidget);
    expect(_calls(bridge, 'createPlaylistFromLinkImport'), isEmpty);
  });
}
