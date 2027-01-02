/// WP5.6 review r1 regression tests: the findings that need behaviour, not just a build.
@TestOn('vm')
library;

import 'dart:async';

import 'package:azurose/app/router.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:azurose/features/player/application/full_player_controller.dart';
import 'package:azurose/features/player/presentation/widgets/bar/audio_panel.dart';
import 'package:azurose/features/player/presentation/widgets/full_player/full_player_actions.dart';
import 'package:azurose/features/player/presentation/widgets/bar/player_bar.dart';
import 'package:azurose/features/playlists/application/collections_controller.dart';
import 'package:azurose/features/playlists/presentation/widgets/smart_playlist_dialog.dart';
import 'package:azurose/features/settings/presentation/widgets/shortcuts_dialog.dart';
import 'package:azurose/features/tag_editor/presentation/widgets/tag_editor_dialog.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' hide RepeatMode;

import '../../support/fake_bridge.dart';
import '../../support/pump_app.dart';

const Track _trackWithKeys = Track(
  key: '/music/one.flac',
  title: 'One',
  artist: 'Artist',
  album: 'Album',
  durationS: 240,
  albumKey: 'Album\u001fArtist',
  artistKey: 'artist',
);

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

AppSnapshot _playing({AudioState? audio}) => testSnapshot(
  current: _trackWithKeys,
  playing: true,
  positionS: 15,
  durationS: 240,
  queue: _queue,
  audio: audio,
);

List<BridgeCall> _calls(FakeBridge bridge, String name) =>
    bridge.calls.where((BridgeCall call) => call.name == name).toList();

Future<void> _openTagEditor(WidgetTester tester) async {
  containerOf(tester).read(fullPlayerProvider.notifier).openLayer();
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
}

Finder _field(WidgetTester tester, String label) => find.byWidgetPredicate(
  (Widget widget) =>
      widget is TextField && widget.decoration?.labelText == label,
);

void main() {
  testWidgets('finding 1: an unrelated event never completes a stale save', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(1440, 900),
      snapshot: _playing(),
    );
    // First save, completed by its own Tags::Saved.
    await _openTagEditor(tester);
    await tester.enterText(_field(tester, 'Title').first, 'First');
    await tester.tap(find.widgetWithText(FilledButton, 'Save'));
    await tester.pump();
    int seq = containerOf(tester).read(projectionProvider).snapshot!.seq;
    bridge.emit(
      ProjectionEvent(
        seq: seq + 1,
        tagSaved: const TagSaved(written: 1, failed: <String>[]),
      ),
    );
    await tester.pumpAndSettle();
    expect(find.byType(TagEditorDialog), findsNothing);

    // Second save: an unrelated event must not replay the first report.
    await _openTagEditor(tester);
    await tester.enterText(_field(tester, 'Title').first, 'Second');
    await tester.tap(find.widgetWithText(FilledButton, 'Save'));
    await tester.pump();
    seq = containerOf(tester).read(projectionProvider).snapshot!.seq;
    bridge.emit(ProjectionEvent(seq: seq + 1, settingsChanged: true));
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 100));
    expect(find.byType(TagEditorDialog), findsOneWidget);

    bridge.emit(
      ProjectionEvent(
        seq: seq + 2,
        tagSaved: const TagSaved(written: 1, failed: <String>[]),
      ),
    );
    await tester.pumpAndSettle();
    expect(find.byType(TagEditorDialog), findsNothing);
  });

  testWidgets(
    'finding 5: numeric fields validate, and unchanged ones are not sent',
    (WidgetTester tester) async {
      final FakeBridge bridge = await pumpApp(
        tester,
        size: const Size(1440, 900),
        snapshot: _playing(),
      );
      await _openTagEditor(tester);
      await tester.enterText(_field(tester, 'Year').first, '0');
      await tester.tap(find.widgetWithText(FilledButton, 'Save'));
      await tester.pumpAndSettle();
      expect(find.text('Enter a whole number.'), findsOneWidget);
      expect(bridge.savedTagEdits, isEmpty);

      await tester.enterText(_field(tester, 'Year').first, '');
      await tester.enterText(_field(tester, 'Title').first, 'Changed');
      await tester.tap(find.widgetWithText(FilledButton, 'Save'));
      await tester.pump();
      expect(bridge.savedTagEdits, hasLength(1));
      expect(bridge.savedTagEdits.single.title, 'Changed');
      expect(bridge.savedTagEdits.single.year, isNull);
    },
  );

  testWidgets('finding 6: system back asks before discarding edits', (
    WidgetTester tester,
  ) async {
    await pumpApp(tester, size: const Size(1440, 900), snapshot: _playing());
    await _openTagEditor(tester);
    await tester.enterText(_field(tester, 'Title').first, 'Edited');
    await tester.pump();
    final NavigatorState navigator = Navigator.of(
      tester.element(find.byType(TagEditorDialog)),
    );
    await navigator.maybePop();
    await tester.pumpAndSettle();
    expect(find.text('Discard your changes?'), findsOneWidget);
    await tester.tap(find.text('Keep editing'));
    await tester.pumpAndSettle();
    expect(find.byType(TagEditorDialog), findsOneWidget);
  });

  testWidgets('finding 2: value-less smart rules survive a save', (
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
    await tester.enterText(_field(tester, 'Name').first, 'No plays');

    // Switch the artist rule to a value-less one: Played -> never.
    await tester.tap(
      find.byWidgetPredicate(
        (Widget widget) =>
            widget is DropdownMenu<String> &&
            widget.initialSelection == 'artist',
      ),
    );
    await tester.pumpAndSettle();
    await tester.tap(find.text('Last played').last);
    await tester.pumpAndSettle();
    await tester.tap(
      find.byWidgetPredicate(
        (Widget widget) =>
            widget is DropdownMenu<String> &&
            widget.initialSelection == 'within',
      ),
    );
    await tester.pumpAndSettle();
    await tester.tap(find.text('never').last);
    await tester.pumpAndSettle();

    await tester.tap(find.widgetWithText(FilledButton, 'Create'));
    await tester.pumpAndSettle();
    expect(bridge.savedSmartPlaylists, hasLength(1));
    final SmartPlaylistData saved = bridge.savedSmartPlaylists.single;
    expect(saved.rules.single.op, 'never');
    expect(saved.rules.single.value, isEmpty);
  });

  testWidgets('finding 8: deleting a playlist is Undo-only, with no confirm', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(1440, 900),
    );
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

    await tester.tap(
      find.descendant(
        of: find.widgetWithText(ListTile, 'Road trip'),
        matching: find.byIcon(AzuroseIcons.moreVert),
      ),
    );
    await tester.pumpAndSettle();
    await tester.tap(find.text('Delete playlist'));
    await tester.pumpAndSettle();

    expect(find.byType(AlertDialog), findsNothing);
    expect(_calls(bridge, 'deletePlaylist'), hasLength(1));
  });

  testWidgets('finding 4: Go to album closes the wide layer first', (
    WidgetTester tester,
  ) async {
    await pumpApp(tester, size: const Size(1440, 900), snapshot: _playing());
    await tester.sendKeyDownEvent(LogicalKeyboardKey.keyF);
    await tester.sendKeyUpEvent(LogicalKeyboardKey.keyF);
    await tester.pumpAndSettle();
    expect(containerOf(tester).read(fullPlayerProvider).layerOpen, isTrue);

    await tester.tap(
      find.descendant(
        of: find.byType(FullPlayerActions),
        matching: find.byIcon(AzuroseIcons.moreVert),
      ),
    );
    await tester.pumpAndSettle();
    await tester.tap(find.text('Go to album'));
    await tester.pumpAndSettle();
    expect(containerOf(tester).read(fullPlayerProvider).layerOpen, isFalse);
  });

  testWidgets('finding 10: unchecking a single track flips immediately', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(1440, 900),
      snapshot: _playing(),
    );
    bridge.collectionsResult = const CollectionsSnapshot(
      generation: 1,
      liked: <String>[],
      playlists: <PlaylistData>[
        PlaylistData(
          id: 1,
          name: 'Has one',
          trackIds: <String>['/music/one.flac'],
        ),
      ],
      smart: <SmartPlaylistData>[],
    );
    containerOf(tester).read(fullPlayerProvider.notifier).openLayer();
    await tester.pumpAndSettle();
    // WP5.19b: the wide header's primary actions folded into the ⋮
    // catalogue menu (the compact route keeps its +pl button).
    await tester.tap(
      find.descendant(
        of: find.byType(FullPlayerActions),
        matching: find.byIcon(AzuroseIcons.moreVert),
      ),
    );
    await tester.pumpAndSettle();
    await tester.tap(find.text('Add to playlist…'));
    await tester.pumpAndSettle();

    CheckboxListTile checkbox = tester.widget<CheckboxListTile>(
      find.byType(CheckboxListTile),
    );
    expect(checkbox.value, isTrue);
    await tester.tap(find.byType(CheckboxListTile));
    await tester.pump();
    checkbox = tester.widget<CheckboxListTile>(find.byType(CheckboxListTile));
    expect(checkbox.value, isFalse);
    expect(_calls(bridge, 'togglePlaylistTracks'), hasLength(1));
  });

  testWidgets('finding 12: direct output disables crossfade in the panel', (
    WidgetTester tester,
  ) async {
    await pumpApp(
      tester,
      size: const Size(1440, 900),
      snapshot: _playing(
        audio: const AudioState(
          volume: 1,
          muted: false,
          isDirect: true,
          bitPerfectKind: BitPerfect.direct,
          outputLabel: 'Direct DAC',
          bitPerfectReasons: <BitPerfectReason>[BitPerfectReason.volume],
        ),
      ),
    );
    // WP5.19b: the bar's tune button replaced the output chip as the
    // panel's entry point.
    await tester.tap(
      find.descendant(
        of: find.byType(PlayerBar),
        matching: find.byIcon(AzuroseIcons.tune),
      ),
    );
    await tester.pumpAndSettle();
    expect(find.byType(AudioPanel), findsOneWidget);
    final DropdownMenu<int> crossfade = tester.widget<DropdownMenu<int>>(
      find.byType(DropdownMenu<int>),
    );
    expect(crossfade.enabled, isFalse);
    expect(find.text('Not available with direct output.'), findsOneWidget);
  });

  testWidgets('findings 9/14: compact dialogs lay out at 390 dp', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await pumpApp(tester, size: const Size(390, 800));
    bridge.collectionsResult = const CollectionsSnapshot(
      generation: 1,
      liked: <String>[],
      playlists: <PlaylistData>[
        PlaylistData(id: 1, name: 'A', trackIds: <String>[]),
      ],
      smart: <SmartPlaylistData>[],
    );
    containerOf(tester).read(routerProvider).go('/playlists');
    await tester.pumpAndSettle();
    await tester.tap(find.text('New smart playlist…').first);
    await tester.pumpAndSettle();
    expect(find.byType(SmartPlaylistDialog), findsOneWidget);

    await tester.tap(
      find.descendant(
        of: find.byType(SmartPlaylistDialog),
        matching: find.byTooltip('Close'),
      ),
    );
    await tester.pumpAndSettle();
    containerOf(tester).read(routerProvider).go('/settings/about');
    await tester.pumpAndSettle();
    await tester.tap(find.text('Keyboard shortcuts'));
    await tester.pumpAndSettle();
    expect(find.byType(ShortcutsDialog), findsOneWidget);
  });

  testWidgets(
    'r2 fix: seeded unchanged numeric tag fields are omitted on save',
    (WidgetTester tester) async {
      final FakeBridge bridge = await pumpApp(
        tester,
        size: const Size(1440, 900),
        snapshot: _playing(),
      );

      final BuildContext ctx = tester.element(find.byType(Navigator).first);
      unawaited(
        showTagEditor(
          ctx,
          paths: const <String>['/m/seeded.flac'],
          seed: const TagEditorSeed(
            title: 'Old Title',
            year: 2020,
            track: 3,
            disc: 1,
          ),
        ),
      );
      await tester.pumpAndSettle();

      // Edit only title; seeded year/track/disc must stay null in TagEditDraft.
      await tester.enterText(_field(tester, 'Title').first, 'New Title');
      await tester.pump();
      await tester.tap(find.widgetWithText(FilledButton, 'Save'));
      await tester.pump();

      expect(bridge.savedTagEdits, hasLength(1));
      final TagEditDraft draft = bridge.savedTagEdits.single;
      expect(draft.title, 'New Title');
      expect(draft.year, isNull);
      expect(draft.track, isNull);
      expect(draft.disc, isNull);
    },
  );

  testWidgets(
    'r2 fix: AudioPanel merges output status and omits output reason chips',
    (WidgetTester tester) async {
      await pumpApp(
        tester,
        size: const Size(1440, 900),
        snapshot: _playing(
          audio: const AudioState(
            volume: 0.5,
            muted: false,
            isDirect: true,
            bitPerfectKind: BitPerfect.notPerfect,
            bitPerfectReasons: <BitPerfectReason>[
              BitPerfectReason.volume,
              BitPerfectReason.equalizer,
            ],
            outputLabel: 'USB DAC',
          ),
        ),
      );

      final BuildContext ctx = tester.element(find.byType(Navigator).first);
      unawaited(showAudioPanel(ctx));
      await tester.pumpAndSettle();

      final Finder panel = find.byType(AudioPanel);
      expect(
        find.descendant(of: panel, matching: find.text('Not bit-perfect')),
        findsOneWidget,
      );
      expect(
        find.descendant(of: panel, matching: find.text('· USB DAC')),
        findsOneWidget,
      );
      expect(
        find.descendant(
          of: panel,
          matching: find.byTooltip('Refresh devices'),
        ),
        findsOneWidget,
      );
      expect(
        find.descendant(
          of: panel,
          matching: find.text('Open the equalizer'),
        ),
        findsOneWidget,
      );
      expect(
        find.descendant(
          of: panel,
          matching: find.text('Bit-perfect status'),
        ),
        findsNothing,
      );
      expect(
        find.descendant(of: panel, matching: find.text('Audio settings')),
        findsNothing,
      );
      expect(
        find.descendant(
          of: panel,
          matching: find.text('Volume is applied digitally'),
        ),
        findsNothing,
      );
      expect(
        find.descendant(of: panel, matching: find.text('Equalizer is active')),
        findsNothing,
      );
    },
  );
}
