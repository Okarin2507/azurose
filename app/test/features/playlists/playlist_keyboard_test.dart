/// Keyboard coverage on playlist rows (WP5.18, WP5.15 follow-up; UX_SPEC §9): a focused row
/// opens its menu with `Shift+F10` / `Menu`, renames with `F2`, deletes with `Delete` and edits a
/// smart playlist's rules with `Ctrl+E`.
@TestOn('vm')
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/bridge/api/bridge_provider.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/features/playlists/presentation/pages/playlists_page.dart';
import 'package:flutter/services.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../../support/fake_bridge.dart';

CollectionsSnapshot _collections() => const CollectionsSnapshot(
  generation: 1,
  liked: <String>['/music/one.flac'],
  playlists: <PlaylistData>[
    PlaylistData(
      id: 7,
      name: 'Road trip',
      trackIds: <String>['/music/one.flac'],
    ),
  ],
  smart: <SmartPlaylistData>[
    SmartPlaylistData(
      id: 3,
      name: 'Recently added',
      matchAll: true,
      rules: <SmartRuleData>[
        SmartRuleData(field: 'added', op: 'within', value: '30d'),
      ],
      sort: 'added_desc',
      limit: 50,
    ),
  ],
);

const List<TrackRow> _rows = <TrackRow>[
  TrackRow(
    key: '/music/one.flac',
    title: 'One',
    artist: 'Artist',
    album: 'Album',
    durationS: 200,
    trackNumber: 1,
    discNumber: 1,
  ),
];

Future<(FakeBridge, ProviderContainer)> _pumpPage(WidgetTester tester) async {
  tester.view.devicePixelRatio = 1;
  tester.view.physicalSize = const Size(1000, 800);
  addTearDown(tester.view.reset);
  final FakeBridge bridge = FakeBridge(
    currentSnapshot: testSnapshot(seq: 1),
    playlistTracks: <int, List<TrackRow>>{7: _rows},
    smartPlaylistTracks: <int, List<TrackRow>>{3: _rows},
  );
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

/// Focuses a row the way a keyboard user reaches it: `Tab` traversal until the
/// row's focus node is primary.
Future<void> _focusRow(WidgetTester tester, String name) async {
  for (int step = 0; step < 30; step++) {
    await tester.sendKeyEvent(LogicalKeyboardKey.tab);
    await tester.pumpAndSettle();
    final BuildContext context = tester.element(find.text(name));
    if (Focus.maybeOf(context)?.hasFocus ?? false) {
      return;
    }
  }
  fail('could not focus the "$name" row');
}

void main() {
  testWidgets('Shift+F10 on a focused custom row opens its menu', (
    WidgetTester tester,
  ) async {
    await _pumpPage(tester);
    await _focusRow(tester, 'Road trip');

    await tester.sendKeyDownEvent(LogicalKeyboardKey.shiftLeft);
    await tester.sendKeyEvent(LogicalKeyboardKey.f10);
    await tester.sendKeyUpEvent(LogicalKeyboardKey.shiftLeft);
    await tester.pumpAndSettle();

    expect(find.text('Rename'), findsOneWidget);
  });

  testWidgets('F2 renames a focused custom row', (WidgetTester tester) async {
    final (FakeBridge bridge, _) = await _pumpPage(tester);
    await _focusRow(tester, 'Road trip');

    await tester.sendKeyEvent(LogicalKeyboardKey.f2);
    await tester.pumpAndSettle();
    expect(find.text('Rename playlist'), findsOneWidget);

    await tester.enterText(find.byType(TextField), 'Driving');
    await tester.tap(find.text('Save'));
    await tester.pumpAndSettle();

    expect(_calls(bridge, 'renamePlaylist').single.argument, '<7:Driving>');
  });

  testWidgets('Delete deletes a focused custom row with Undo', (
    WidgetTester tester,
  ) async {
    final (FakeBridge bridge, _) = await _pumpPage(tester);
    await _focusRow(tester, 'Road trip');

    await tester.sendKeyEvent(LogicalKeyboardKey.delete);
    await tester.pumpAndSettle();

    // The engine answers with `UndoAvailable`, which the Undo coordinator turns
    // into the snackbar; the command itself is the assertion here.
    expect(_calls(bridge, 'deletePlaylist').single.argument, 7);
  });

  testWidgets('Ctrl+Enter and Shift+Enter use the key-based playlist scope', (
    WidgetTester tester,
  ) async {
    final (FakeBridge bridge, _) = await _pumpPage(tester);
    await _focusRow(tester, 'Road trip');

    await tester.sendKeyDownEvent(LogicalKeyboardKey.controlLeft);
    await tester.sendKeyEvent(LogicalKeyboardKey.enter);
    await tester.sendKeyUpEvent(LogicalKeyboardKey.controlLeft);
    await tester.pumpAndSettle();
    expect(_calls(bridge, 'playNextScope'), hasLength(1));

    await tester.sendKeyDownEvent(LogicalKeyboardKey.shiftLeft);
    await tester.sendKeyEvent(LogicalKeyboardKey.enter);
    await tester.sendKeyUpEvent(LogicalKeyboardKey.shiftLeft);
    await tester.pumpAndSettle();
    expect(_calls(bridge, 'addScopeToQueue'), hasLength(1));
  });

  testWidgets('a focused row menu carries management actions only', (
    WidgetTester tester,
  ) async {
    await _pumpPage(tester);
    await _focusRow(tester, 'Road trip');

    await tester.sendKeyDownEvent(LogicalKeyboardKey.shiftLeft);
    await tester.sendKeyEvent(LogicalKeyboardKey.f10);
    await tester.sendKeyUpEvent(LogicalKeyboardKey.shiftLeft);
    await tester.pumpAndSettle();

    expect(find.text('Rename'), findsOneWidget);
    expect(find.text('Change cover…'), findsOneWidget);
    expect(find.text('Delete playlist'), findsOneWidget);
    expect(find.text('Export as M3U8'), findsNothing);
    expect(find.text('Play next'), findsNothing);
  });

  testWidgets('Ctrl+E edits a focused smart row rules', (
    WidgetTester tester,
  ) async {
    await _pumpPage(tester);
    await _focusRow(tester, 'Recently added');

    await tester.sendKeyDownEvent(LogicalKeyboardKey.controlLeft);
    await tester.sendKeyEvent(LogicalKeyboardKey.keyE);
    await tester.sendKeyUpEvent(LogicalKeyboardKey.controlLeft);
    await tester.pumpAndSettle();

    expect(find.text('Edit smart playlist'), findsOneWidget);
  });
}
