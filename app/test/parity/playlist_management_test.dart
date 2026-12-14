/// WP5.11 parity: custom playlist create and rename (Appendix B "playlists
/// CRUD and rename").
///
/// Delete already has its Undo-only test in `overlays_fixes_test.dart`; these
/// lock in the two other CRUD entries the iced playlist master page had.
@TestOn('vm')
library;

import 'package:azurose/app/router.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/features/playlists/application/collections_controller.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../support/fake_bridge.dart';
import '../support/pump_app.dart';

Future<FakeBridge> _openPlaylists(WidgetTester tester) async {
  final FakeBridge bridge = await pumpApp(tester, size: const Size(1440, 900));
  bridge.collectionsResult = const CollectionsSnapshot(
    generation: 1,
    liked: <String>[],
    playlists: <PlaylistData>[
      PlaylistData(id: 4, name: 'Road trip', trackIds: <String>[]),
    ],
    smart: <SmartPlaylistData>[],
  );
  await containerOf(tester).read(collectionsProvider.notifier).refresh();
  await tester.pumpAndSettle();
  containerOf(tester).read(routerProvider).go('/playlists');
  await tester.pumpAndSettle();
  return bridge;
}

List<BridgeCall> _calls(FakeBridge bridge, String name) =>
    bridge.calls.where((BridgeCall call) => call.name == name).toList();

void main() {
  testWidgets('the new-playlist dialog creates a custom playlist', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await _openPlaylists(tester);

    await tester.tap(find.widgetWithText(TextButton, 'New playlist…').first);
    await tester.pumpAndSettle();
    expect(find.text('New playlist'), findsWidgets);

    await tester.enterText(
      find.descendant(
        of: find.byType(AlertDialog),
        matching: find.byType(TextField),
      ),
      '  Focus  ',
    );
    await tester.tap(find.widgetWithText(TextButton, 'Save'));
    await tester.pumpAndSettle();

    final List<BridgeCall> created = _calls(bridge, 'createPlaylist');
    expect(created, hasLength(1));
    expect(created.single.argument, 'Focus');
  });

  testWidgets('a row rename sends the trimmed name for its id', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await _openPlaylists(tester);

    await tester.tap(
      find.descendant(
        of: find.ancestor(
          of: find.text('Road trip'),
          matching: find.byType(ListTile),
        ),
        matching: find.byIcon(AzuroseIcons.moreVert),
      ),
    );
    await tester.pumpAndSettle();
    await tester.tap(find.text('Rename'));
    await tester.pumpAndSettle();
    expect(find.text('Rename playlist'), findsOneWidget);

    await tester.enterText(
      find.descendant(
        of: find.byType(AlertDialog),
        matching: find.byType(TextField),
      ),
      '  Mountain drive  ',
    );
    await tester.tap(find.widgetWithText(TextButton, 'Save'));
    await tester.pumpAndSettle();

    final List<BridgeCall> renamed = _calls(bridge, 'renamePlaylist');
    expect(renamed, hasLength(1));
    expect(renamed.single.argument, '<4:Mountain drive>');
  });
}
