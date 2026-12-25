/// WP6.5 — the §3.7 / UX_SPEC §5.1 Compact acceptance metrics, measured on
/// the real app widget tree at 390×844 (Compact row: 1× text scale).
///
/// Every journey starts from the running Compact shell and counts the same
/// steps as the Expanded table: taps, picks and drags are steps; typing is
/// reported as `type`; a precondition (building a selection, opening a route)
/// is not counted when the spec says "from an existing …".
///
/// Compact targets (UX_SPEC §5.1):
/// T1 2 · T2 2 + type · T3a 3 · T3b 3 · T3c 2 · T4a 3 (2 with last tab) ·
/// T4b 3 · T4c 4 + Undo · T5 3 · T6 3 · T7 n/a (hardware keyboards §9).
@TestOn('vm')
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:azurose/features/library/presentation/widgets/selection_bar.dart';
import 'package:azurose/features/player/presentation/widgets/mini_player.dart';
import 'package:azurose/features/player/player.dart';
import 'package:azurose/features/search/search.dart';
import 'package:azurose/features/playlists/application/collections_controller.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' hide RepeatMode;

import '../support/fake_bridge.dart';
import '../support/pump_app.dart';

const Size _compact = Size(390, 844);

const AlbumSummary _album = AlbumSummary(
  key: 'Bloom\u001FAster',
  name: 'Bloom',
  artist: 'Aster',
  year: 2024,
  trackCount: 4,
  durationS: 800,
  artistKey: 'aster',
);

const ArtistSummary _artist = ArtistSummary(
  key: 'aster',
  name: 'Aster',
  albumCount: 1,
  trackCount: 4,
  newestAddedAt: 0,
);

TrackRow _track(String title, {int trackNumber = 1}) => TrackRow(
  key: '/music/${title.toLowerCase().replaceAll(' ', '-')}.flac',
  title: title,
  artist: 'Aster',
  album: 'Bloom',
  durationS: 200,
  trackNumber: trackNumber,
  discNumber: 1,
  codec: 'FLAC',
  bitsPerSample: 24,
  sampleRate: 96000,
  year: 2024,
  artistKey: 'aster',
);

final List<TrackRow> _tracks = <TrackRow>[
  _track('Aster One'),
  _track('Aster Two', trackNumber: 2),
  _track('Aster Three', trackNumber: 3),
  _track('Aster Four', trackNumber: 4),
];

const Track _current = Track(
  key: '/music/aster-one.flac',
  title: 'Aster One',
  artist: 'Aster',
  album: 'Bloom',
  durationS: 200,
  albumKey: 'Bloom\u001FAster',
  artistKey: 'aster',
);

Track _queueTrack(String title) => Track(
  key: '/music/${title.toLowerCase().replaceAll(' ', '-')}.flac',
  title: title,
  artist: 'Aster',
  album: 'Bloom',
  durationS: 200,
  albumKey: 'Bloom\u001FAster',
  artistKey: 'aster',
);

AppSnapshot _playingSnapshot({bool playing = true}) => testSnapshot(
  seq: 1,
  current: playing ? _current : null,
  playing: playing,
  durationS: 200,
  albumCount: 1,
  libraryTrackCount: _tracks.length,
  queue: const QueueState(
    revision: 7,
    playNextLen: 1,
    sourceLen: 4,
    playNextPos: 0,
    shuffle: false,
    repeat: RepeatMode.off,
    canNext: true,
    canPrevious: true,
    sourceTitle: 'Bloom',
    sourceCursor: 0,
    upcomingSourceStart: 1,
    currentRef: QueueRef(section: QueueSection.source, index: 0),
  ),
  platform: const PlatformState(
    devices: <DeviceOption>[
      DeviceOption(id: 'usb-dac', label: 'USB DAC', isDirect: true),
      DeviceOption(id: 'speakers', label: 'Speakers', isDirect: false),
    ],
  ),
  audio: const AudioState(
    volume: 0.8,
    muted: false,
    isDirect: false,
    bitPerfectKind: BitPerfect.inactive,
  ),
);

Future<FakeBridge> _pumpAcceptance(
  WidgetTester tester, {
  bool playing = true,
}) async {
  tester.view.devicePixelRatio = 1;
  tester.view.physicalSize = _compact;
  addTearDown(tester.view.reset);
  final FakeBridge bridge = await pumpApp(
    tester,
    size: _compact,
    snapshot: _playingSnapshot(playing: playing),
    albums: const <AlbumSummary>[_album],
    artists: const <ArtistSummary>[_artist],
    libraryTracks: _tracks,
    albumTracks: <String, List<TrackRow>>{_album.key: _tracks},
    artistTracks: <String, List<TrackRow>>{'aster': _tracks},
  );
  bridge.collectionsResult = const CollectionsSnapshot(
    generation: 1,
    liked: <String>[],
    playlists: <PlaylistData>[
      PlaylistData(
        id: 7,
        name: 'Mix',
        trackIds: <String>[
          '/music/aster-one.flac',
          '/music/aster-two.flac',
          '/music/aster-three.flac',
          '/music/aster-four.flac',
        ],
      ),
    ],
    smart: <SmartPlaylistData>[],
  );
  await containerOf(tester).read(collectionsProvider.notifier).refresh();
  await tester.pumpAndSettle();
  bridge.playNextQueueTracks = <Track>[_queueTrack('User One')];
  bridge.sourceQueueTracks = <Track>[
    _current,
    _queueTrack('Aster Two'),
    _queueTrack('Aster Three'),
    _queueTrack('Aster Four'),
  ];
  return bridge;
}

List<BridgeCall> _calls(FakeBridge bridge, String name) => bridge.calls
    .where((BridgeCall call) => call.name == name)
    .toList(growable: false);

/// One Compact journey's step ledger.
final class CompactSteps {
  CompactSteps(this._tester, this._task);

  final WidgetTester _tester;
  final String _task;
  final List<String> _log = <String>[];
  int value = 0;

  Future<void> tap(Finder finder, {required String label}) async {
    await _tester.tap(finder);
    await _tester.pumpAndSettle();
    value++;
    _log.add('$value. $label');
  }

  /// A pick from an open sheet/menu adds one step.
  Future<void> pick(Finder finder, {required String label}) =>
      tap(finder, label: label);

  /// One `DropdownMenu` pick (open + entry) is one spec step.
  Future<void> pickFromDropdown(
    Finder dropdown,
    Finder entry, {
    required String label,
  }) async {
    await _tester.tap(dropdown);
    await _tester.pumpAndSettle();
    await _tester.tap(entry);
    await _tester.pumpAndSettle();
    value++;
    _log.add('$value. $label');
  }

  Future<void> type(Finder field, String text) async {
    await _tester.enterText(field, text);
    await _tester.pump(const Duration(milliseconds: 300));
    await _tester.pumpAndSettle();
    _log.add('type "$text"');
  }

  Future<void> swipe(
    Finder finder,
    Offset offset, {
    required String label,
  }) async {
    await _tester.drag(finder, offset);
    await _tester.pumpAndSettle();
    value++;
    _log.add('$value. $label');
  }

  Future<void> drag(
    Finder finder,
    Offset offset, {
    required String label,
  }) async {
    final TestGesture gesture = await _tester.startGesture(
      _tester.getCenter(finder),
    );
    await _tester.pump(const Duration(milliseconds: 600));
    final int steps = (offset.distance / 30).ceil().clamp(1, 40);
    for (int i = 0; i < steps; i++) {
      await gesture.moveBy(Offset(offset.dx / steps, offset.dy / steps));
      await _tester.pump();
    }
    await gesture.up();
    await _tester.pumpAndSettle();
    value++;
    _log.add('$value. $label');
  }

  void report(int target) {
    debugPrint(
      'UX-COMPACT $_task | measured=$value target=$target | ${_log.join(' ; ')}',
    );
  }

  void expectAtMost(int target) {
    report(target);
    expect(
      value,
      lessThanOrEqualTo(target),
      reason: 'Compact $_task must stay at or under $target steps',
    );
  }
}

Finder _navItem(String label) =>
    find.descendant(of: find.byType(NavigationBar), matching: find.text(label));

Finder _inPlayer(Finder finder) =>
    find.descendant(of: find.byType(FullPlayerPage), matching: finder);

void main() {
  group('§3.7 Compact acceptance metrics (390×844)', () {
    testWidgets('T1 play an album from Library: 2 steps', (
      WidgetTester tester,
    ) async {
      final FakeBridge bridge = await _pumpAcceptance(tester, playing: false);
      final CompactSteps steps = CompactSteps(tester, 'T1');

      await steps.tap(find.text('Bloom').first, label: 'tap the album card');
      await steps.tap(find.text('Play').first, label: 'tap Play');

      expect(_calls(bridge, 'playAlbum').single.argument, _album.key);
      steps.expectAtMost(2);
    });

    testWidgets(
      'T2 find and play a track: Search button, type, tap = 2 + type',
      (WidgetTester tester) async {
        final FakeBridge bridge = await _pumpAcceptance(tester);
        final CompactSteps steps = CompactSteps(tester, 'T2');

        await steps.tap(
          find.byTooltip('Search'),
          label: 'tap the Search button',
        );
        final Finder field = find.byType(SearchBar);
        final EditableText editable = tester.widget<EditableText>(
          find.descendant(of: field, matching: find.byType(EditableText)),
        );
        expect(
          editable.focusNode.hasFocus,
          isTrue,
          reason: 'the compact Search field is focused on arrival',
        );
        await steps.type(field, 'aster one');
        await steps.tap(
          find.descendant(
            of: find.byType(SearchPage),
            matching: find.text('Aster One'),
          ),
          label: 'tap the track result',
        );

        final List<BridgeCall> plays = _calls(bridge, 'playTracks');
        expect(plays, hasLength(1));
        expect(
          (plays.single.argument! as Map<String, Object>)['kind'],
          PlaySourceKind.search.name,
        );
        steps.expectAtMost(2);
      },
    );

    testWidgets(
      'T3a add the current track: mini player, ⋮ menu, Add to playlist, pick = 4',
      (WidgetTester tester) async {
        final FakeBridge bridge = await _pumpAcceptance(tester);
        final CompactSteps steps = CompactSteps(tester, 'T3a');
        final AppLocalizations l10n = AppLocalizations.of(
          tester.element(find.byType(Navigator).first),
        );

        await steps.tap(
          find.byType(CompactMiniPlayer),
          label: 'tap the mini player',
        );
        await steps.tap(
          _inPlayer(find.byTooltip(l10n.actionMoreOptions)),
          label: 'open the full-player header ⋮ menu',
        );
        await steps.pick(
          find.text(l10n.actionAddToPlaylist).last,
          label: 'tap Add to playlist',
        );
        await steps.pick(find.text('Mix').last, label: 'pick playlist "Mix"');

        expect(_calls(bridge, 'togglePlaylistTracks').single.argument, '<7:1>');
        steps.expectAtMost(4);
      },
    );

    testWidgets(
      'T3b add a selected track: row menu, Add to playlist, pick = 3',
      (WidgetTester tester) async {
        final FakeBridge bridge = await _pumpAcceptance(tester);
        final CompactSteps steps = CompactSteps(tester, 'T3b');
        final AppLocalizations l10n = AppLocalizations.of(
          tester.element(find.byType(Navigator).first),
        );

        // Precondition: the Tracks tab (the journey starts on a track row).
        await tester.tap(find.text('Tracks').first);
        await tester.pumpAndSettle();
        await steps.tap(
          find.byTooltip(l10n.actionMoreOptions).first,
          label: 'open the first track row ⋮ menu',
        );
        await steps.pick(
          find.text(l10n.actionAddToPlaylist).last,
          label: 'tap Add to playlist',
        );
        await steps.pick(find.text('Mix').last, label: 'pick playlist "Mix"');

        expect(_calls(bridge, 'togglePlaylistTracks').single.argument, '<7:1>');
        steps.expectAtMost(3);
      },
    );

    testWidgets('T3c add several tracks from a selection: bar, pick = 2', (
      WidgetTester tester,
    ) async {
      final FakeBridge bridge = await _pumpAcceptance(tester);
      final CompactSteps steps = CompactSteps(tester, 'T3c');
      final AppLocalizations l10n = AppLocalizations.of(
        tester.element(find.byType(Navigator).first),
      );

      // Precondition: Tracks tab with two selected rows (long-press + tap).
      await tester.tap(find.text('Tracks').first);
      await tester.pumpAndSettle();
      await tester.longPress(find.text('Aster One').first);
      await tester.pumpAndSettle();
      await tester.tap(find.text('Aster Two').first);
      await tester.pumpAndSettle();
      expect(find.text('2 selected'), findsOneWidget);

      await steps.tap(
        find.descendant(
          of: find.byType(SelectionBar),
          matching: find.text(l10n.actionAddToPlaylist),
        ),
        label: 'tap Add to playlist in the selection bar',
      );
      await steps.pick(find.text('Mix').last, label: 'pick playlist "Mix"');

      expect(_calls(bridge, 'addTracksToPlaylist').single.argument, '<7:2>');
      steps.expectAtMost(2);
    });

    testWidgets('T4a remove a queue item: expand, Up next, swipe = 3 + Undo', (
      WidgetTester tester,
    ) async {
      final FakeBridge bridge = await _pumpAcceptance(tester);
      final CompactSteps steps = CompactSteps(tester, 'T4a');

      await steps.tap(
        find.byType(CompactMiniPlayer),
        label: 'tap the mini player',
      );
      await steps.tap(_inPlayer(find.text('Up next')), label: 'tap Up next');
      expect(find.text('User One'), findsOneWidget);
      await steps.swipe(
        find.text('User One'),
        const Offset(-400, 0),
        label: 'swipe the Play next row away',
      );

      expect(
        _calls(bridge, 'removeFromQueue').single.argument,
        <String, Object>{'section': 'playNext', 'index': 0},
      );
      await _verifyUndo(tester, bridge, UndoKind.removeFromQueue, 11);
      steps.expectAtMost(3);
    });

    testWidgets('T4b reorder a queue row: expand, Up next, drag = 3 + Undo', (
      WidgetTester tester,
    ) async {
      final FakeBridge bridge = await _pumpAcceptance(tester);
      final CompactSteps steps = CompactSteps(tester, 'T4b');

      await steps.tap(
        find.byType(CompactMiniPlayer),
        label: 'tap the mini player',
      );
      await steps.tap(_inPlayer(find.text('Up next')), label: 'tap Up next');
      const QueueRef first = QueueRef(section: QueueSection.source, index: 1);
      const QueueRef second = QueueRef(section: QueueSection.source, index: 2);
      final Finder handle = find.descendant(
        of: find.byKey(const ValueKey<QueueRef>(first)).last,
        matching: find.byIcon(AzuroseIcons.menu),
      );
      final double rowHeight =
          tester
              .getCenter(find.byKey(const ValueKey<QueueRef>(second)).last)
              .dy -
          tester.getCenter(find.byKey(const ValueKey<QueueRef>(first)).last).dy;
      await steps.drag(
        handle,
        Offset(0, rowHeight * 0.6),
        label: 'drag the first source row one place down',
      );

      final List<BridgeCall> moves = _calls(bridge, 'moveInQueue');
      expect(moves, hasLength(1));
      expect(moves.single.argument, <String, Object>{
        'fromSection': 'source',
        'fromIndex': 1,
        'toSection': 'source',
        'toIndex': 2,
      });
      await _verifyUndo(tester, bridge, UndoKind.moveInQueue, 12);
      steps.expectAtMost(3);
    });

    testWidgets(
      'T4c clear the queue: expand, Up next, menu, Clear = 4 + Undo',
      (WidgetTester tester) async {
        final FakeBridge bridge = await _pumpAcceptance(tester);
        final CompactSteps steps = CompactSteps(tester, 'T4c');
        final AppLocalizations l10n = AppLocalizations.of(
          tester.element(find.byType(Navigator).first),
        );

        await steps.tap(
          find.byType(CompactMiniPlayer),
          label: 'tap the mini player',
        );
        await steps.tap(_inPlayer(find.text('Up next')), label: 'tap Up next');
        await steps.tap(
          _inPlayer(find.byTooltip(l10n.queueOpenMenu)),
          label: 'open the queue ⋮ menu',
        );
        await steps.pick(
          find.text(l10n.actionClearQueue).last,
          label: 'pick "Clear queue"',
        );

        expect(
          _calls(bridge, 'clearQueue').single.argument,
          QueueClearScope.upcoming.name,
        );
        await _verifyUndo(tester, bridge, UndoKind.clearQueue, 13);
        steps.expectAtMost(4);
      },
    );

    testWidgets('T5 switch output device: expand, audio button, pick = 3', (
      WidgetTester tester,
    ) async {
      final FakeBridge bridge = await _pumpAcceptance(tester);
      final CompactSteps steps = CompactSteps(tester, 'T5');
      final AppLocalizations l10n = AppLocalizations.of(
        tester.element(find.byType(Navigator).first),
      );

      await steps.tap(
        find.byType(CompactMiniPlayer),
        label: 'tap the mini player',
      );
      await steps.tap(
        _inPlayer(find.byTooltip(l10n.playerAudio)),
        label: 'tap the top-right volume/audio button',
      );
      expect(find.text('Output device'), findsWidgets);
      await steps.pickFromDropdown(
        find.byType(DropdownMenu<String>),
        find.text('USB DAC · Bit-perfect').last,
        label: 'pick "USB DAC" (dropdown open + entry)',
      );

      expect(_calls(bridge, 'selectOutput').single.argument, 'usb-dac');
      steps.expectAtMost(3);
    });

    testWidgets('T6 change a setting: Settings, group, control = 3', (
      WidgetTester tester,
    ) async {
      final FakeBridge bridge = await _pumpAcceptance(tester);
      final CompactSteps steps = CompactSteps(tester, 'T6');

      await steps.tap(_navItem('Settings'), label: 'tap the Settings tab');
      await steps.tap(find.text('Playback').first, label: 'tap Playback');
      final Finder target = find.text('Track').first;
      expect(target, findsOneWidget, reason: 'the control is on screen');
      await steps.tap(target, label: 'tap ReplayGain "Track"');

      expect(
        _calls(bridge, 'setReplayGain').single.argument,
        ReplayGainMode.track,
      );
      steps.expectAtMost(3);
    });

    testWidgets('T6 with search: Settings, field, type, act = 3 + type', (
      WidgetTester tester,
    ) async {
      final FakeBridge bridge = await _pumpAcceptance(tester);
      final CompactSteps steps = CompactSteps(tester, 'T6-search');

      await steps.tap(_navItem('Settings'), label: 'tap the Settings tab');
      final Finder field = find.widgetWithText(TextField, 'Search settings');
      await steps.tap(field, label: 'tap the Search settings field');
      await steps.type(field, 'crossfade');
      expect(find.text('Crossfade'), findsWidgets);
      final Finder dropdown = find.byType(DropdownMenu<int>);
      expect(dropdown, findsOneWidget);
      await tester.ensureVisible(dropdown);
      await tester.pumpAndSettle();
      await steps.pickFromDropdown(
        dropdown,
        find.text('4 s').last,
        label: 'pick Crossfade "4 s"',
      );

      expect(_calls(bridge, 'setCrossfadeSeconds').single.argument, 4);
      steps.expectAtMost(3);
    });
  });
}

Future<void> _verifyUndo(
  WidgetTester tester,
  FakeBridge bridge,
  UndoKind kind,
  int token,
) async {
  final int seq = containerOf(tester).read(projectionProvider).snapshot!.seq;
  bridge.emit(
    ProjectionEvent(
      seq: seq + 1,
      undo: UndoAvailable(kind: kind, token: token, expiresAtMs: 8000),
    ),
  );
  await tester.pumpAndSettle();
  final Finder undo = find.widgetWithText(SnackBarAction, 'Undo');
  expect(undo, findsOneWidget);
  await tester.tap(undo);
  await tester.pumpAndSettle();
  expect(_calls(bridge, 'undo').single.argument, token);
}
