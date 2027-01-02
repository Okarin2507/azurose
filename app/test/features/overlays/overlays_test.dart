/// WP5.6 overlay tests: the O9 missing-files banner and Review dialog, the O5 tag editor save
/// path, and the S7 smart-playlist editor.
@TestOn('vm')
library;

import 'package:azurose/app/router.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:azurose/features/player/presentation/widgets/full_player/full_player_actions.dart';
import 'package:azurose/features/tag_editor/presentation/widgets/tag_editor_dialog.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' hide RepeatMode;

import '../../support/fake_bridge.dart';
import '../../support/pump_app.dart';

const QueueState _queue = QueueState(
  revision: 1,
  playNextLen: 0,
  sourceLen: 3,
  playNextPos: 0,
  shuffle: false,
  repeat: RepeatMode.off,
  canNext: true,
  canPrevious: true,
);

AppSnapshot _playing() => testSnapshot(
  current: testTrack,
  playing: true,
  positionS: 15,
  durationS: 240,
  queue: _queue,
);

List<BridgeCall> _calls(FakeBridge bridge, String name) =>
    bridge.calls.where((BridgeCall call) => call.name == name).toList();

void main() {
  testWidgets(
    'O9: missing tracks banner reviews and prunes the reported roots',
    (WidgetTester tester) async {
      final FakeBridge bridge = await pumpApp(
        tester,
        size: const Size(1440, 900),
      );
      final int seq = containerOf(tester)
          .read(projectionProvider)
          .snapshot!
          .seq;
      bridge.emit(
        ProjectionEvent(
          seq: seq + 1,
          missingTracks: const MissingTracks(
            count: 3,
            roots: <String>['/music', '/mnt/offline'],
          ),
        ),
      );
      await tester.pumpAndSettle();

      expect(
        find.text('3 tracks are missing from your folders'),
        findsOneWidget,
      );
      await tester.tap(find.text('Review'));
      await tester.pumpAndSettle();
      expect(find.text('Remove missing tracks?'), findsOneWidget);
      expect(find.textContaining('/mnt/offline'), findsOneWidget);

      await tester.tap(find.widgetWithText(TextButton, 'Remove'));
      await tester.pumpAndSettle();
      final List<BridgeCall> prune = _calls(bridge, 'pruneMissing');
      expect(prune, hasLength(1));
      expect(prune.single.argument, <String>['/music', '/mnt/offline']);
      expect(find.text('3 tracks are missing from your folders'), findsNothing);
    },
  );

  testWidgets('O9: Dismiss hides the banner without touching the library', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(1440, 900),
    );
    final int seq = containerOf(tester).read(projectionProvider).snapshot!.seq;
    bridge.emit(
      ProjectionEvent(
        seq: seq + 1,
        missingTracks: const MissingTracks(count: 1, roots: <String>['/m']),
      ),
    );
    await tester.pumpAndSettle();
    expect(find.text('1 track is missing from your folders'), findsOneWidget);

    await tester.tap(find.widgetWithText(TextButton, 'Dismiss'));
    await tester.pumpAndSettle();
    expect(find.text('1 track is missing from your folders'), findsNothing);
    expect(_calls(bridge, 'pruneMissing'), isEmpty);
  });

  testWidgets('O5: the full player overflow opens the tag editor and saves', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(1440, 900),
      snapshot: _playing(),
    );
    await tester.sendKeyDownEvent(LogicalKeyboardKey.keyF);
    await tester.sendKeyUpEvent(LogicalKeyboardKey.keyF);
    await tester.pumpAndSettle();

    await tester.tap(
      find.descendant(
        of: find.byType(FullPlayerActions),
        matching: find.byIcon(AzuroseIcons.moreVert),
      ),
    );
    await tester.pumpAndSettle();
    await tester.tap(find.text('Edit tags…'));
    await tester.pumpAndSettle();
    expect(find.byType(TagEditorDialog), findsOneWidget);

    await tester.enterText(
      find
          .descendant(
            of: find.byType(TagEditorDialog),
            matching: find.byType(TextField),
          )
          .first,
      'Edited title',
    );
    await tester.tap(find.widgetWithText(FilledButton, 'Save'));
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 50));
    expect(_calls(bridge, 'saveTags'), hasLength(1));

    // The engine's Tags::Saved closes the dialog.
    final int seq = containerOf(tester).read(projectionProvider).snapshot!.seq;
    bridge.emit(
      ProjectionEvent(
        seq: seq + 1,
        tagSaved: const TagSaved(written: 1, failed: <String>[]),
      ),
    );
    await tester.pumpAndSettle();
    expect(find.byType(TagEditorDialog), findsNothing);
  });

  testWidgets('S7: the smart playlist editor needs a name and saves', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(1440, 900),
    );
    containerOf(tester).read(routerProvider).go('/playlists');
    await tester.pumpAndSettle();

    await tester.tap(find.text('New smart playlist…').first);
    await tester.pumpAndSettle();
    expect(find.text('New smart playlist'), findsOneWidget);

    // Save stays enabled; an empty name explains itself instead of disabling.
    await tester.tap(find.widgetWithText(FilledButton, 'Create'));
    await tester.pumpAndSettle();
    expect(find.text('Enter a name'), findsOneWidget);

    await tester.enterText(
      find.byWidgetPredicate(
        (Widget widget) =>
            widget is TextField && widget.decoration?.labelText == 'Name',
      ),
      'Miles',
    );
    await tester.enterText(
      find.byWidgetPredicate(
        (Widget widget) =>
            widget is TextField && widget.decoration?.labelText == 'Value',
      ),
      'Miles Davis',
    );
    await tester.tap(find.widgetWithText(FilledButton, 'Create'));
    await tester.pumpAndSettle();

    expect(bridge.savedSmartPlaylists, hasLength(1));
    final SmartPlaylistData saved = bridge.savedSmartPlaylists.single;
    expect(saved.name, 'Miles');
    expect(saved.rules.single.value, 'Miles Davis');
  });
}
