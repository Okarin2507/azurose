/// The S5 header imports: Spotify / YouTube Music link import lives in
/// Playlists, while whole-app file/backup import lives exclusively in Settings.
@TestOn('vm')
library;

import 'package:azurose/core/actions/snackbar_service.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/bridge/api/bridge_provider.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/features/playlists/presentation/pages/playlists_page.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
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

Future<(FakeBridge, ProviderContainer)> _pumpPage(
  WidgetTester tester, {
  Size size = const Size(1000, 800),
}) async {
  tester.view.devicePixelRatio = 1;
  tester.view.physicalSize = size;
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

/// Wide Playlists shows the link-import button in its header bar; compact keeps
/// it in the AppBar overflow menu.
Future<void> _tapHeaderAction(WidgetTester tester, String label) async {
  if (find.byType(AppBar).evaluate().isNotEmpty) {
    await tester.tap(
      find.descendant(
        of: find.byType(AppBar),
        matching: find.byTooltip('More options'),
      ),
    );
    await tester.pumpAndSettle();
  }
  final Finder action = find.text(label);
  await tester.ensureVisible(action);
  await tester.pumpAndSettle();
  await tester.tap(action);
  await tester.pumpAndSettle();
}

void main() {
  testWidgets(
    'compact Playlists hides AppBar + and exposes only link import in ⋮',
    (WidgetTester tester) async {
      await _pumpPage(tester, size: const Size(400, 800));

      expect(
        find.descendant(
          of: find.byType(AppBar),
          matching: find.byIcon(AzuroseIcons.add),
        ),
        findsNothing,
      );
      await tester.tap(
        find.descendant(
          of: find.byType(AppBar),
          matching: find.byTooltip('More options'),
        ),
      );
      await tester.pumpAndSettle();

      expect(
        find.text('Import from Spotify or YouTube Music link…'),
        findsOneWidget,
      );
      expect(find.text('Import playlist or backup…'), findsNothing);
      expect(find.text('Backup and restore'), findsNothing);
    },
  );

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

    await _tapHeaderAction(tester, 'Import from Spotify or YouTube Music link…');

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

    await _tapHeaderAction(tester, 'Import from Spotify or YouTube Music link…');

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
