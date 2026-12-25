/// WP5.15 — the §3.7 UX acceptance metrics, measured on the real app widget tree.
///
/// Every journey starts from the running app (the Library Albums grid at 1920×1080, the
/// D-25 reference window) and is driven through the same widgets a user touches: real
/// clicks, key chords, drags and typing. Nothing is measured by reading state directly;
/// each task ends by asserting the bridge command the journey must produce.
///
/// Step convention (docs/UX_SPEC.md §1.4 and `docs/UX_AUDIT.md` §6):
/// - one click, tap, key chord or drag is one step;
/// - typing is reported as **type**, not counted as steps;
/// - hovering to reveal a control is not a step (the audit counts "hover ▶, click" as 1);
/// - choosing one entry from a menu, picker or `DropdownMenu` is one **pick** (a dropdown
///   needs one press to open and one to choose; UX_D6 mandates the `DropdownMenu` for the
///   output picker, so the spec's "click the chip, pick the output" is 2). Every pointer
///   press is still counted in `UxSteps.interactions`, so a compound pick is visible in
///   the log and in the handoff.
///
/// Targets come from `docs/UX_SPEC.md` §5.1 (Expanded column) and must also be at or better
/// than the WP4.8 iced 1.0.0 baseline. Every one of the nine journeys now meets its target
/// (WP5.15b added the player-bar (+pl)/like and the hover row (+), the selection-bar picker
/// button and the global catalogue chords; WP5.18 wired the playlist rows), so every test
/// asserts strictly and none is skipped.
///
/// T7 is measured on the real menus of every catalogue surface — tracks, album grid, album
/// detail, artist list, artist detail, playlists (custom + smart), playlist detail, queue
/// row, the pane's clear menu, the full player and the selection bar — each opened with
/// `Shift+F10` (or the focused menu button's `Enter` when the row has no menu key), and the
/// rendered `MenuItemButton` labels are compared with that surface's wired non-gap entries.
/// The coverage assertion is per distinct catalogue action (§3.7 counts actions, the
/// audit's "about 20"): every action has a real keyboard route on at least one surface.
///
/// Run: `cd app && flutter test test/ux_acceptance/`
library;

import 'package:azurose/app/router.dart';
import 'package:azurose/app/shell/title_bar.dart';
import 'package:azurose/core/actions/album_actions.dart';
import 'package:azurose/core/actions/artist_actions.dart';
import 'package:azurose/core/actions/catalogue_action.dart';
import 'package:azurose/core/actions/catalogue_labels.dart';
import 'package:azurose/core/actions/playlist_actions.dart';
import 'package:azurose/core/actions/queue_actions.dart';
import 'package:azurose/core/actions/selection_actions.dart';
import 'package:azurose/core/actions/track_actions.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/features/library/library.dart';
import 'package:azurose/features/library/presentation/sections/album_detail_header_section.dart';
import 'package:azurose/features/library/presentation/sections/artist_list_section.dart';
import 'package:azurose/features/library/presentation/widgets/artist_detail_header.dart';
import 'package:azurose/features/player/presentation/widgets/audio_panel.dart';
import 'package:azurose/features/player/presentation/widgets/full_player_actions.dart';
import 'package:azurose/features/player/presentation/widgets/player_bar.dart';
import 'package:azurose/features/playlists/playlists.dart';
import 'package:azurose/features/playlists/application/collections_controller.dart';
import 'package:azurose/features/playlists/presentation/widgets/playlist_rows.dart';
import 'package:azurose/features/library/presentation/widgets/selection_bar.dart';
import 'package:azurose/features/search/presentation/pages/search_page.dart';
import 'package:azurose/features/settings/settings.dart';
import 'package:azurose/features/tag_editor/presentation/widgets/tag_editor_dialog.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:azurose_ui/widgets/album_card.dart';
import 'package:azurose_ui/widgets/track_row.dart' as ui;
import 'package:flutter/gestures.dart' show PointerDeviceKind;
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' hide RepeatMode;

import '../support/fake_bridge.dart';
import '../support/pump_app.dart';

/// D-25: the owner's 1920×1080 window is the Expanded/Large reference.
const Size _expanded = Size(1920, 1080);

/// The one album every journey starts from.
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

/// A playing snapshot whose source section holds [ _current ] plus three upcoming rows and
/// one user "Play next" row: the T4 and T7 journeys need both sections and a middle row
/// that can move both ways.
AppSnapshot _playingSnapshot() => testSnapshot(
  seq: 1,
  current: _current,
  playing: true,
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
    isDirect: true,
    bitPerfectKind: BitPerfect.perfect,
  ),
);

/// Pumps the real app with a one-album/one-artist library, a playing queue, one custom
/// playlist (with a cover so its Remove cover entry can render) and one smart playlist.
Future<FakeBridge> _pumpAcceptance(
  WidgetTester tester, {
  bool playing = true,
  Size size = _expanded,
}) async {
  final FakeBridge bridge = await pumpApp(
    tester,
    size: size,
    snapshot: playing
        ? _playingSnapshot()
        : testSnapshot(albumCount: 1, libraryTrackCount: _tracks.length),
    albums: const <AlbumSummary>[_album],
    artists: const <ArtistSummary>[_artist],
    libraryTracks: _tracks,
    albumTracks: <String, List<TrackRow>>{_album.key: _tracks},
    artistTracks: <String, List<TrackRow>>{'aster': _tracks},
  );
  // The fake's map is final; fill it before the playlist page reads it.
  bridge.playlistTracks[7] = _tracks;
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
        coverArt: '/tmp/azurose-test/mix-cover.jpg',
      ),
    ],
    smart: <SmartPlaylistData>[
      SmartPlaylistData(
        id: 9,
        name: 'Smart Mix',
        matchAll: true,
        rules: <SmartRuleData>[
          SmartRuleData(field: 'artist', op: 'contains', value: 'Aster'),
        ],
        sort: 'title',
        limit: 0,
      ),
    ],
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

/// Unmounts the app and pumps a fresh one: a real menu overlay cannot be dismissed from a
/// widget test (its `MenuAnchor` keeps focus), so each surface starts from a clean tree.
Future<FakeBridge> _restart(WidgetTester tester, {bool playing = true}) async {
  await tester.pumpWidget(const SizedBox.shrink());
  await tester.pumpAndSettle();
  return _pumpAcceptance(tester, playing: playing);
}

List<BridgeCall> _calls(FakeBridge bridge, String name) => bridge.calls
    .where((BridgeCall call) => call.name == name)
    .toList(growable: false);

/// One §3.7 journey's step ledger.
///
/// Every gesture adds one step to [value]; [interactions] counts the pointer presses and
/// key events actually sent, so a compound pick (a `DropdownMenu` opens on one press and
/// chooses on another) is visible without inflating the spec's step count.
final class UxSteps {
  UxSteps(this._tester, this._task);

  final WidgetTester _tester;
  final String _task;
  final List<String> _log = <String>[];

  /// Spec steps (see the library doc comment for the convention).
  int value = 0;

  /// Raw pointer presses + key events sent, including a compound pick's second press.
  int interactions = 0;

  Future<void> tap(Finder finder, {required String label}) async {
    await _tester.tap(finder);
    await _tester.pumpAndSettle();
    _count(label);
  }

  /// A pick inside an open menu or picker: one spec step.
  Future<void> pick(Finder finder, {required String label}) =>
      tap(finder, label: label);

  /// A `DropdownMenu` pick: one spec step, two pointer presses (open + choose).
  Future<void> pickFromDropdown(
    Finder dropdown,
    Finder entry, {
    required String label,
  }) async {
    await _tester.tap(dropdown);
    await _tester.pumpAndSettle();
    interactions++;
    await _tester.tap(entry);
    await _tester.pumpAndSettle();
    _count(label);
  }

  Future<void> key(
    LogicalKeyboardKey key, {
    bool control = false,
    bool shift = false,
    bool alt = false,
    required String label,
  }) async {
    await _chord(_tester, key, control: control, shift: shift, alt: alt);
    _count(label);
  }

  /// Typing is reported as **type**, never as steps (§1.4).
  Future<void> type(Finder field, String text, {Duration? debounce}) async {
    await _tester.enterText(field, text);
    if (debounce != null) {
      await _tester.pump(debounce);
    }
    await _tester.pumpAndSettle();
    _log.add('type  "$text"');
  }

  /// One drag.
  Future<void> drag(Finder from, Offset offset, {required String label}) async {
    final TestGesture gesture = await _tester.startGesture(
      _tester.getCenter(from),
    );
    await _tester.pump(const Duration(milliseconds: 600));
    final int steps = (offset.dy.abs() / 30).ceil().clamp(1, 40);
    for (int step = 0; step < steps; step++) {
      await gesture.moveBy(Offset(offset.dx / steps, offset.dy / steps));
      await _tester.pump();
    }
    await gesture.up();
    await _tester.pumpAndSettle();
    _count(label);
  }

  /// Hover only: reveals the card/row actions, not a step (the audit's hover ▶).
  Future<void> hover(Finder finder, {String label = 'the item'}) async {
    final TestGesture gesture = await _tester.createGesture(
      kind: PointerDeviceKind.mouse,
    );
    await gesture.addPointer(location: Offset.zero);
    addTearDown(gesture.removePointer);
    await gesture.moveTo(_tester.getCenter(finder));
    await _tester.pumpAndSettle();
    _log.add('hover $label');
  }

  void _count(String label) {
    value++;
    interactions++;
    _log.add('$value. $label');
  }

  /// Prints the one-line result the WP5.15 handoff table is built from.
  void report(int target) {
    debugPrint(
      'UX-METRIC $_task | measured=$value target=$target '
      'interactions=$interactions | ${_log.join(' ; ')}',
    );
  }

  /// The strict §3.7 / UX_SPEC §5.1 target. No journey is skipped any more.
  void expectAtMost(int target) {
    report(target);
    expect(
      value,
      lessThanOrEqualTo(target),
      reason: '$_task must stay at or under $target steps',
    );
  }
}

/// Presses one key chord and settles, with the modifier held across the key event.
Future<void> _chord(
  WidgetTester tester,
  LogicalKeyboardKey key, {
  bool control = false,
  bool shift = false,
  bool alt = false,
}) async {
  if (control) {
    await tester.sendKeyDownEvent(LogicalKeyboardKey.controlLeft);
  }
  if (shift) {
    await tester.sendKeyDownEvent(LogicalKeyboardKey.shiftLeft);
  }
  if (alt) {
    await tester.sendKeyDownEvent(LogicalKeyboardKey.altLeft);
  }
  await tester.sendKeyEvent(key);
  if (alt) {
    await tester.sendKeyUpEvent(LogicalKeyboardKey.altLeft);
  }
  if (shift) {
    await tester.sendKeyUpEvent(LogicalKeyboardKey.shiftLeft);
  }
  if (control) {
    await tester.sendKeyUpEvent(LogicalKeyboardKey.controlLeft);
  }
  await tester.pumpAndSettle();
}

/// Focuses the row or card the way keyboard traversal would, without a pointer press.
/// Returns false when the subtree has no focusable node of its own (a composite header
/// whose buttons sit under an inner focus group); the caller then uses its menu button.
bool _tryFocus(WidgetTester tester, Finder item) {
  final Element element = tester.element(item);
  final List<FocusNode> candidates = <FocusNode>[
    for (final FocusNode candidate
        in FocusManager.instance.rootScope.traversalDescendants)
      if (_inside(candidate, element) && candidate.canRequestFocus) candidate,
  ];
  if (candidates.isEmpty) {
    return false;
  }
  // A card/row labels its own node ("AlbumCard", "TrackRow"); the unlabelled nodes inside
  // it belong to the trailing buttons. Without a labelled node (a plain ListTile row or a
  // menu button) the innermost focusable node is the item's own.
  final List<FocusNode> labelled = candidates
      .where((FocusNode node) => node.debugLabel != null)
      .toList(growable: false);
  final FocusNode node = labelled.isNotEmpty ? labelled.first : candidates.last;
  node.requestFocus();
  return true;
}

void _focus(WidgetTester tester, Finder item) {
  if (!_tryFocus(tester, item)) {
    throw StateError('no focusable node inside the item');
  }
}

bool _inside(FocusNode? node, Element element) {
  final BuildContext? context = node?.context;
  if (context == null) {
    return false;
  }
  bool inside = false;
  context.visitAncestorElements((Element ancestor) {
    if (ancestor == element) {
      inside = true;
      return false;
    }
    return true;
  });
  return inside;
}

/// Whether the primary focus sits inside [finder]'s element.
bool _hasPrimaryFocusWithin(WidgetTester tester, Finder finder) {
  final Element element = tester.element(finder);
  final BuildContext? context = FocusManager.instance.primaryFocus?.context;
  if (context == null) {
    return false;
  }
  if (context == element) {
    return true;
  }
  bool inside = false;
  context.visitAncestorElements((Element ancestor) {
    if (ancestor == element) {
      inside = true;
      return false;
    }
    return true;
  });
  return inside;
}

/// Shift+F10 on the focused item: the spec's keyboard route to every context menu.
Future<void> _openMenuByKeyboard(WidgetTester tester) async {
  await tester.sendKeyDownEvent(LogicalKeyboardKey.shiftLeft);
  await tester.sendKeyEvent(LogicalKeyboardKey.f10);
  await tester.sendKeyUpEvent(LogicalKeyboardKey.shiftLeft);
  await tester.pumpAndSettle();
}

Finder _titleSearchField() => find.descendant(
  of: find.byType(SearchBar),
  matching: find.byType(EditableText),
);

/// The localizations below the app's `MaterialApp` (the player bar is hidden while the
/// full-player layer shows, so the bar is not a reliable context).
AppLocalizations _l10n(WidgetTester tester) =>
    AppLocalizations.of(tester.element(find.byType(Navigator).first));

/// The labels of the menu items currently rendered, the real catalogue menu content.
Set<String> _menuLabels(WidgetTester tester) => tester
    .widgetList<MenuItemButton>(find.byType(MenuItemButton))
    .map((MenuItemButton button) {
      final Widget? child = button.child;
      return child is Text ? child.data ?? '' : '';
    })
    .where((String label) => label.isNotEmpty)
    .toSet();

/// Opens the item's real catalogue menu by keyboard and asserts its rendered labels are
/// exactly the non-gap entries [expected] the surface wires. Adds them to [covered].
///
/// [anchor] is the row's menu button for surfaces whose row does not itself answer
/// `Shift+F10` (a keyboard user tabs to the button and presses `Enter`).
Future<void> _expectSurfaceMenu(
  WidgetTester tester,
  String name, {
  required Finder item,
  Finder? anchor,
  required List<CatalogueAction> definitions,
  required Set<String> expected,
  required Set<String> covered,
}) async {
  if (anchor != null) {
    // A row whose surface has no menu key: a keyboard user tabs to its menu button and
    // activates it with Space (the activation key the focused button consumes).
    _focus(tester, anchor.first);
    await tester.pump();
    await tester.sendKeyEvent(LogicalKeyboardKey.space);
    await tester.pumpAndSettle();
  } else if (_tryFocus(tester, item.first)) {
    // §9.3: Menu / Shift+F10 on the focused item opens its catalogue menu.
    await tester.pump();
    await _openMenuByKeyboard(tester);
    if (find.byType(MenuItemButton).evaluate().isEmpty) {
      // A bare menu button (the selection bar's ⋮) has no menu key of its own: the
      // focused control opens on Space, the keyboard activation key.
      await tester.sendKeyEvent(LogicalKeyboardKey.space);
      await tester.pumpAndSettle();
    }
  }
  final AppLocalizations l10n = _l10n(tester);
  final Map<String, String> labelById = <String, String>{
    for (final CatalogueAction action in definitions)
      if (action.gap == null) action.id: catalogueLabel(l10n, action.labelKey),
  };
  final Set<String> rendered = _menuLabels(tester);
  expect(rendered, isNotEmpty, reason: '$name: its menu opens by keyboard');
  expect(
    rendered,
    equals(<String>{for (final String id in expected) labelById[id]!}),
    reason: '$name renders exactly its wired non-gap catalogue entries',
  );
  covered.addAll(expected);
}

const Set<String> _trackRowMenu = <String>{
  'track.play',
  'track.playNext',
  'track.addToQueue',
  'track.addToFavorites',
  'track.addToPlaylist',
  'track.goToArtist',
  'track.editTags',
};

const Set<String> _albumCardMenu = <String>{
  'album.open',
  'album.play',
  'album.shuffle',
  'album.playNext',
  'album.addToQueue',
  'album.goToArtist',
  'album.changeCover',
  'album.scanReplayGain',
};

const Set<String> _albumDetailMenu = <String>{
  'album.play',
  'album.shuffle',
  'album.playNext',
  'album.addToQueue',
  'album.goToArtist',
  'album.editTags',
  'album.changeCover',
  'album.scanReplayGain',
  'album.removeFromLibrary',
};

const Set<String> _artistListMenu = <String>{
  'artist.open',
  'artist.play',
  'artist.shuffle',
  'artist.playNext',
  'artist.addToQueue',
  'artist.resetPicture',
  'artist.refreshPicture',
};

const Set<String> _artistDetailMenu = <String>{
  'artist.play',
  'artist.shuffle',
  'artist.playNext',
  'artist.addToQueue',
  'artist.changePicture',
  'artist.resetPicture',
  'artist.refreshPicture',
};

const Set<String> _playlistCustomMenu = <String>{
  'playlist.open',
  'playlist.play',
  'playlist.shuffle',
  'playlist.playNext',
  'playlist.addToQueue',
  'playlist.rename',
  'playlist.changeCover',
  'playlist.removeCover',
  'playlist.exportM3u8',
  'playlist.exportZip',
  'playlist.delete',
};

const Set<String> _playlistSmartMenu = <String>{
  'playlist.open',
  'playlist.play',
  'playlist.shuffle',
  'playlist.playNext',
  'playlist.addToQueue',
  'playlist.editRules',
  'playlist.exportM3u8',
  'playlist.delete',
};

const Set<String> _playlistDetailRowMenu = <String>{
  'track.play',
  'track.playNext',
  'track.addToQueue',
  'track.addToFavorites',
  'track.addToPlaylist',
  'track.removeFromPlaylist',
  'track.goToArtist',
  'track.editTags',
};

const Set<String> _queueRowMenu = <String>{
  'queue.playNow',
  'queue.remove',
  'queue.moveUp',
  'queue.moveDown',
  'queue.addToPlaylist',
  'queue.goToAlbum',
  'queue.goToArtist',
};

const Set<String> _fullPlayerMenu = <String>{
  'track.play',
  'track.playNext',
  'track.addToQueue',
  'track.addToFavorites',
  'track.addToPlaylist',
  'track.goToAlbum',
  'track.goToArtist',
  'track.editTags',
};

const Set<String> _selectionMenu = <String>{
  'selection.play',
  'selection.playNext',
  'selection.addToQueue',
  'selection.addToFavorites',
  'selection.addToPlaylist',
  'selection.editTags',
};

void main() {
  group('§3.7 Expanded acceptance metrics (1920×1080)', () {
    testWidgets('T1 play an album from Library: 1 step', (
      WidgetTester tester,
    ) async {
      final FakeBridge bridge = await _pumpAcceptance(tester, playing: false);
      final AppLocalizations l10n = _l10n(tester);
      final UxSteps steps = UxSteps(tester, 'T1');

      final Finder card = find.byType(AlbumCard).first;
      await steps.hover(card, label: 'the first album card');
      // The card's ▶ appears on hover (WP4.8 baseline: "hover ▶, click" = 1).
      await steps.tap(
        find.descendant(of: card, matching: find.byTooltip(l10n.playerPlay)),
        label: 'click the card\'s hover ▶',
      );

      expect(_calls(bridge, 'playAlbum').single.argument, _album.key);
      steps.expectAtMost(1);
    });

    testWidgets('T2 find and play a track by name: Ctrl+F, type, Enter', (
      WidgetTester tester,
    ) async {
      final FakeBridge bridge = await _pumpAcceptance(tester, playing: false);
      final UxSteps steps = UxSteps(tester, 'T2');

      await steps.key(LogicalKeyboardKey.keyF, control: true, label: 'Ctrl+F');
      expect(find.byType(SearchPage), findsOneWidget);
      // §9.2: the title field owns focus before a single character is typed.
      expect(
        _hasPrimaryFocusWithin(tester, _titleSearchField()),
        isTrue,
        reason: 'Ctrl+F focuses the title-bar search field',
      );
      expect(
        containerOf(tester).read(titleSearchFocusProvider).hasPrimaryFocus,
        isTrue,
        reason: 'the focused node is the title-bar search node',
      );
      await steps.type(
        _titleSearchField(),
        'aster one',
        debounce: const Duration(milliseconds: 300),
      );
      expect(find.text('Aster One'), findsWidgets);
      await steps.key(LogicalKeyboardKey.enter, label: 'Enter');

      final List<BridgeCall> plays = _calls(bridge, 'playTracks');
      expect(plays, hasLength(1), reason: 'Enter plays the top hit');
      expect(
        (plays.single.argument as Map<String, Object>)['kind'],
        PlaySourceKind.search.name,
      );
      steps.expectAtMost(2);
    });

    testWidgets('T3a add the current track to a playlist: 2 steps', (
      WidgetTester tester,
    ) async {
      final FakeBridge bridge = await _pumpAcceptance(tester);
      final AppLocalizations l10n = _l10n(tester);
      final UxSteps steps = UxSteps(tester, 'T3a');

      // UX_SPEC §2.4 item 1 / §5.1: the player bar's (+pl), then pick the playlist.
      await steps.tap(
        find.descendant(
          of: find.byType(PlayerBar),
          matching: find.byTooltip(l10n.actionAddToPlaylist),
        ),
        label: 'click the player bar (+pl)',
      );
      expect(find.byType(AddToPlaylistPicker), findsOneWidget);
      await steps.pick(find.text('Mix').last, label: 'pick playlist "Mix"');

      expect(_calls(bridge, 'togglePlaylistTracks').single.argument, '<7:1>');
      steps.expectAtMost(2);
    });

    testWidgets('T3b add a selected track to a playlist: 2 steps', (
      WidgetTester tester,
    ) async {
      final FakeBridge bridge = await _pumpAcceptance(tester, playing: false);
      final AppLocalizations l10n = _l10n(tester);
      final UxSteps steps = UxSteps(tester, 'T3b');

      // Precondition: the Tracks tab, as in the audit (the baseline starts on a track row).
      await tester.tap(find.text('Tracks'));
      await tester.pumpAndSettle();
      final Finder row = find.byType(ui.TrackRow).first;

      // §4.2 / §5.1: hover the row, click its (+), pick the playlist.
      await steps.hover(row, label: 'the first track row');
      await steps.tap(
        find.descendant(
          of: row,
          matching: find.byTooltip(l10n.actionAddToPlaylist),
        ),
        label: 'click the row\'s hover (+)',
      );
      expect(find.byType(AddToPlaylistPicker), findsOneWidget);
      await steps.pick(find.text('Mix').last, label: 'pick playlist "Mix"');

      expect(_calls(bridge, 'togglePlaylistTracks').single.argument, '<7:1>');
      steps.expectAtMost(2);
    });

    testWidgets('T3c add several tracks from a selection: 2 steps', (
      WidgetTester tester,
    ) async {
      final FakeBridge bridge = await _pumpAcceptance(tester, playing: false);
      final AppLocalizations l10n = _l10n(tester);
      final UxSteps steps = UxSteps(tester, 'T3c');

      // Precondition: the Tracks tab with a two-row selection (the audit counts building
      // it separately: 2 with a Shift-range).
      await tester.tap(find.text('Tracks'));
      await tester.pumpAndSettle();
      final Finder rows = find.byType(ui.TrackRow);
      await tester.tap(rows.at(0));
      await tester.pumpAndSettle();
      await tester.sendKeyDownEvent(LogicalKeyboardKey.shiftLeft);
      await tester.tap(rows.at(1));
      await tester.sendKeyUpEvent(LogicalKeyboardKey.shiftLeft);
      await tester.pumpAndSettle();
      expect(find.text('2 selected'), findsOneWidget);

      // §4.2 / §5.1: the selection bar's "Add to playlist…", then pick.
      await steps.tap(
        find
            .descendant(
              of: find.byType(SelectionBar),
              matching: find.text(l10n.actionAddToPlaylist),
            )
            .last,
        label: 'click "Add to playlist…" in the selection bar',
      );
      expect(find.byType(AddToPlaylistPicker), findsOneWidget);
      await steps.pick(find.text('Mix').last, label: 'pick playlist "Mix"');

      expect(_calls(bridge, 'addTracksToPlaylist').single.argument, '<7:2>');
      steps.expectAtMost(2);
    });

    testWidgets('T4a remove a queue item with the pane open: 1 step + Undo', (
      WidgetTester tester,
    ) async {
      final FakeBridge bridge = await _pumpAcceptance(tester);
      final AppLocalizations l10n = _l10n(tester);
      final UxSteps steps = UxSteps(tester, 'T4a');

      // Precondition: the pane is open (Q costs one step; T4a-closed asserts that variant).
      await tester.sendKeyEvent(LogicalKeyboardKey.keyQ);
      await tester.pumpAndSettle();
      expect(find.text('Play next · 1'), findsOneWidget);

      final Finder row = find
          .byKey(
            const ValueKey<QueueRef>(
              QueueRef(section: QueueSection.playNext, index: 0),
            ),
          )
          .last;
      await steps.hover(row, label: 'the first Play next row');
      await steps.tap(
        find.descendant(
          of: row,
          matching: find.byTooltip(l10n.actionRemoveFromQueue),
        ),
        label: 'click the row\'s hover (x)',
      );

      expect(
        _calls(bridge, 'removeFromQueue').single.argument,
        <String, Object>{'section': 'playNext', 'index': 0},
      );

      // Undo: the engine arms its single slot, the snackbar offers Undo.
      bridge.emit(
        const ProjectionEvent(
          seq: 2,
          undo: UndoAvailable(
            kind: UndoKind.removeFromQueue,
            token: 11,
            expiresAtMs: 8000,
          ),
        ),
      );
      await tester.pumpAndSettle();
      expect(find.widgetWithText(SnackBarAction, 'Undo'), findsOneWidget);
      await tester.tap(find.widgetWithText(SnackBarAction, 'Undo'));
      await tester.pumpAndSettle();
      expect(_calls(bridge, 'undo').single.argument, 11);

      steps.expectAtMost(1);
    });

    testWidgets('T4a-closed remove a queue item from a closed pane: 2 steps', (
      WidgetTester tester,
    ) async {
      final FakeBridge bridge = await _pumpAcceptance(tester);
      final AppLocalizations l10n = _l10n(tester);
      final UxSteps steps = UxSteps(tester, 'T4a-closed');

      await steps.key(LogicalKeyboardKey.keyQ, label: 'Q (open the pane)');
      final Finder row = find
          .byKey(
            const ValueKey<QueueRef>(
              QueueRef(section: QueueSection.playNext, index: 0),
            ),
          )
          .last;
      await steps.hover(row, label: 'the first Play next row');
      await steps.tap(
        find.descendant(
          of: row,
          matching: find.byTooltip(l10n.actionRemoveFromQueue),
        ),
        label: 'click the row\'s hover (x)',
      );
      expect(_calls(bridge, 'removeFromQueue'), hasLength(1));
      // The spec accepts 2 for the closed-pane variant (equal to the iced baseline).
      steps.expectAtMost(2);
    });

    testWidgets('T4b reorder a queue item by drag: 1 drag + Undo', (
      WidgetTester tester,
    ) async {
      final FakeBridge bridge = await _pumpAcceptance(tester);
      final UxSteps steps = UxSteps(tester, 'T4b');

      // Precondition: pane open.
      await tester.sendKeyEvent(LogicalKeyboardKey.keyQ);
      await tester.pumpAndSettle();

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

      bridge.emit(
        const ProjectionEvent(
          seq: 2,
          undo: UndoAvailable(
            kind: UndoKind.moveInQueue,
            token: 12,
            expiresAtMs: 8000,
          ),
        ),
      );
      await tester.pumpAndSettle();
      expect(find.widgetWithText(SnackBarAction, 'Undo'), findsOneWidget);
      await tester.tap(find.widgetWithText(SnackBarAction, 'Undo'));
      await tester.pumpAndSettle();
      expect(_calls(bridge, 'undo').single.argument, 12);

      steps.expectAtMost(1);
    });

    testWidgets('T4c clear the queue with the pane open: 2 steps + Undo', (
      WidgetTester tester,
    ) async {
      final FakeBridge bridge = await _pumpAcceptance(tester);
      final AppLocalizations l10n = _l10n(tester);
      final UxSteps steps = UxSteps(tester, 'T4c');

      // Precondition: pane open.
      await tester.sendKeyEvent(LogicalKeyboardKey.keyQ);
      await tester.pumpAndSettle();

      await steps.tap(
        find.byTooltip(l10n.queueOpenMenu),
        label: 'open the pane ⋮',
      );
      await steps.pick(
        find.text(l10n.actionClearQueue).last,
        label: 'pick "Clear queue"',
      );

      expect(
        _calls(bridge, 'clearQueue').single.argument,
        QueueClearScope.upcoming.name,
      );

      bridge.emit(
        const ProjectionEvent(
          seq: 2,
          undo: UndoAvailable(
            kind: UndoKind.clearQueue,
            token: 13,
            expiresAtMs: 8000,
          ),
        ),
      );
      await tester.pumpAndSettle();
      expect(find.widgetWithText(SnackBarAction, 'Undo'), findsOneWidget);
      await tester.tap(find.widgetWithText(SnackBarAction, 'Undo'));
      await tester.pumpAndSettle();
      expect(_calls(bridge, 'undo').single.argument, 13);

      steps.expectAtMost(2);
    });

    testWidgets('T4c-closed clear the queue from a closed pane: 3 steps', (
      WidgetTester tester,
    ) async {
      final FakeBridge bridge = await _pumpAcceptance(tester);
      final AppLocalizations l10n = _l10n(tester);
      final UxSteps steps = UxSteps(tester, 'T4c-closed');

      await steps.key(LogicalKeyboardKey.keyQ, label: 'Q (open the pane)');
      await steps.tap(
        find.byTooltip(l10n.queueOpenMenu),
        label: 'open the pane ⋮',
      );
      await steps.pick(
        find.text(l10n.actionClearQueue).last,
        label: 'pick "Clear queue"',
      );
      expect(_calls(bridge, 'clearQueue'), hasLength(1));
      // UX_SPEC §5.1 documents this one-step trade-off against iced and accepts it.
      steps.expectAtMost(3);
    });

    testWidgets('T5 switch the output device from the tune button: 2 steps', (
      WidgetTester tester,
    ) async {
      final FakeBridge bridge = await _pumpAcceptance(tester);
      final UxSteps steps = UxSteps(tester, 'T5');

      // WP5.19b: the chip left the bar; its tune button opens the panel
      // in the same single step the chip took.
      await steps.tap(
        find.descendant(
          of: find.byType(PlayerBar),
          matching: find.byIcon(AzuroseIcons.tune),
        ),
        label: 'click the bar tune button',
      );
      expect(find.byType(AudioPanel), findsOneWidget);
      await steps.pickFromDropdown(
        find.byType(DropdownMenu<String>),
        find.text('USB DAC · Bit-perfect').last,
        label: 'pick "USB DAC" (dropdown open + entry)',
      );

      expect(_calls(bridge, 'selectOutput').single.argument, 'usb-dac');
      steps.expectAtMost(2);
    });

    testWidgets('T6 change a setting by name: Ctrl+, type, act = 2 + type', (
      WidgetTester tester,
    ) async {
      final FakeBridge bridge = await _pumpAcceptance(tester, playing: false);
      final UxSteps steps = UxSteps(tester, 'T6');

      await steps.key(
        LogicalKeyboardKey.comma,
        control: true,
        label: 'Ctrl+, (Settings, search focused)',
      );
      expect(find.byType(SettingsPage), findsOneWidget);
      final Finder field = find.widgetWithText(TextField, 'Search settings');
      // §4.8/§9.4: Settings opens on its search field, before a character is typed.
      expect(
        _hasPrimaryFocusWithin(tester, field),
        isTrue,
        reason: 'Settings focuses its search field on open',
      );
      await steps.type(
        field,
        'tray',
        debounce: const Duration(milliseconds: 200),
      );
      expect(find.text('Show a tray icon'), findsWidgets);
      await steps.tap(
        find.byType(Switch).first,
        label: 'toggle the "Show a tray icon" switch',
      );

      final List<BridgeCall> saves = _calls(bridge, 'saveSettings');
      expect(saves, hasLength(1));
      expect((saves.single.argument as AppSettings).enableTray, isFalse);
      steps.expectAtMost(2);
    });

    testWidgets('T7 keyboard coverage of the action catalogue: 100 %', (
      WidgetTester tester,
    ) async {
      final Set<String> covered = <String>{};

      // 1. Track rows: the §9.3 chords actually run the command before any menu opens.
      FakeBridge bridge = await _pumpAcceptance(tester, playing: false);
      await tester.tap(find.text('Tracks'));
      await tester.pumpAndSettle();
      Finder row = find.byType(ui.TrackRow).first;
      for (final (LogicalKeyboardKey key, String call, bool control, bool shift)
          in <(LogicalKeyboardKey, String, bool, bool)>[
            (LogicalKeyboardKey.enter, 'playScope', false, false),
            (LogicalKeyboardKey.enter, 'insertPlayNext', true, false),
            (LogicalKeyboardKey.enter, 'addToQueue', false, true),
            (LogicalKeyboardKey.keyL, 'toggleLikeTracks', true, false),
          ]) {
        _focus(tester, row);
        await tester.pump();
        await _chord(tester, key, control: control, shift: shift);
        expect(
          _calls(bridge, call),
          hasLength(1),
          reason:
              '${control ? 'Ctrl+' : ''}${shift ? 'Shift+' : ''}$key runs $call',
        );
      }
      // Ctrl+E opens the tag editor.
      _focus(tester, row);
      await tester.pump();
      await _chord(tester, LogicalKeyboardKey.keyE, control: true);
      expect(find.byType(TagEditorDialog), findsOneWidget);

      // Ctrl+P opens the picker for the focused track.
      bridge = await _restart(tester, playing: false);
      await tester.tap(find.text('Tracks'));
      await tester.pumpAndSettle();
      row = find.byType(ui.TrackRow).first;
      _focus(tester, row);
      await tester.pump();
      await _chord(tester, LogicalKeyboardKey.keyP, control: true);
      expect(find.byType(AddToPlaylistPicker), findsOneWidget);

      // 2. Global Ctrl+P with no item focused acts on the current track (§9.3 fallback).
      bridge = await _restart(tester);
      await _chord(tester, LogicalKeyboardKey.keyP, control: true);
      expect(find.byType(AddToPlaylistPicker), findsOneWidget);
      await tester.tap(find.text('Mix').last);
      await tester.pumpAndSettle();
      expect(_calls(bridge, 'togglePlaylistTracks').single.argument, '<7:1>');

      // 3. Every catalogue surface's real menu, by keyboard, exactly as it is wired.
      bridge = await _restart(tester, playing: false);
      await tester.tap(find.text('Tracks'));
      await tester.pumpAndSettle();
      await _expectSurfaceMenu(
        tester,
        'Tracks row',
        item: find.byType(ui.TrackRow).first,
        definitions: TrackActions.definitions,
        expected: _trackRowMenu,
        covered: covered,
      );

      bridge = await _restart(tester, playing: false);
      await _expectSurfaceMenu(
        tester,
        'Album grid card',
        item: find.byType(AlbumCard).first,
        definitions: AlbumActions.definitions,
        expected: _albumCardMenu,
        covered: covered,
      );

      bridge = await _restart(tester, playing: false);
      containerOf(tester)
          .read(routerProvider)
          .go(LibraryRoutes.album(_album.key));
      await tester.pumpAndSettle();
      await _expectSurfaceMenu(
        tester,
        'Album detail header',
        item: find.byType(AlbumDetailHeaderSection),
        anchor: find.descendant(
          of: find.byType(AlbumDetailHeaderSection),
          matching: find.byTooltip(_l10n(tester).actionMoreOptions),
        ),
        definitions: AlbumActions.definitions,
        expected: _albumDetailMenu,
        covered: covered,
      );

      bridge = await _restart(tester, playing: false);
      await tester.tap(find.text('Artists'));
      await tester.pumpAndSettle();
      final Finder artistCard = find
          .descendant(
            of: find.byType(ArtistListSection),
            matching: find.byType(AlbumCard),
          )
          .first;
      await _expectSurfaceMenu(
        tester,
        'Artist grid card',
        item: artistCard,
        definitions: ArtistActions.definitions,
        expected: _artistListMenu,
        covered: covered,
      );

      bridge = await _restart(tester, playing: false);
      containerOf(tester)
          .read(routerProvider)
          .go(LibraryRoutes.artist('aster'));
      await tester.pumpAndSettle();
      await _expectSurfaceMenu(
        tester,
        'Artist detail header',
        item: find.byType(ArtistDetailHeader),
        anchor: find.descendant(
          of: find.byType(ArtistDetailHeader),
          matching: find.byTooltip(_l10n(tester).actionMoreOptions),
        ),
        definitions: ArtistActions.definitions,
        expected: _artistDetailMenu,
        covered: covered,
      );

      bridge = await _restart(tester, playing: false);
      containerOf(tester).read(routerProvider).go(PlaylistsRoutes.playlists);
      await tester.pumpAndSettle();
      await _expectSurfaceMenu(
        tester,
        'Custom playlist row',
        item: find.byType(PlaylistCustomRow),
        definitions: PlaylistActions.definitions,
        expected: _playlistCustomMenu,
        covered: covered,
      );

      // F2 renames the focused custom playlist; Delete deletes it (Undo-only, no confirm).
      bridge = await _restart(tester, playing: false);
      containerOf(tester).read(routerProvider).go(PlaylistsRoutes.playlists);
      await tester.pumpAndSettle();
      _focus(tester, find.byType(PlaylistCustomRow));
      await tester.pump();
      await _chord(tester, LogicalKeyboardKey.f2);
      expect(find.text(_l10n(tester).playlistRenameTitle), findsOneWidget);
      bridge = await _restart(tester, playing: false);
      containerOf(tester).read(routerProvider).go(PlaylistsRoutes.playlists);
      await tester.pumpAndSettle();
      _focus(tester, find.byType(PlaylistCustomRow));
      await tester.pump();
      await _chord(tester, LogicalKeyboardKey.delete);
      expect(_calls(bridge, 'deletePlaylist').single.argument, 7);

      bridge = await _restart(tester, playing: false);
      containerOf(tester).read(routerProvider).go(PlaylistsRoutes.playlists);
      await tester.pumpAndSettle();
      await _expectSurfaceMenu(
        tester,
        'Smart playlist row',
        item: find.byType(PlaylistSmartRow),
        definitions: PlaylistActions.definitions,
        expected: _playlistSmartMenu,
        covered: covered,
      );

      bridge = await _restart(tester, playing: false);
      containerOf(tester).read(routerProvider).go(PlaylistsRoutes.custom(7));
      await tester.pumpAndSettle();
      await _expectSurfaceMenu(
        tester,
        'Playlist detail track row',
        item: find.byType(ui.TrackRow).first,
        definitions: TrackActions.definitions,
        expected: _playlistDetailRowMenu,
        covered: covered,
      );

      bridge = await _restart(tester);
      await tester.sendKeyEvent(LogicalKeyboardKey.keyQ);
      await tester.pumpAndSettle();
      final Finder queueRow = find
          .byKey(
            const ValueKey<QueueRef>(
              QueueRef(section: QueueSection.source, index: 2),
            ),
          )
          .last;
      await _expectSurfaceMenu(
        tester,
        'Queue row',
        item: queueRow,
        definitions: QueueActions.definitions,
        expected: _queueRowMenu,
        covered: covered,
      );

      // The pane's own menu carries the catalogue's Clear queue entry.
      bridge = await _restart(tester);
      await tester.sendKeyEvent(LogicalKeyboardKey.keyQ);
      await tester.pumpAndSettle();
      _focus(tester, find.byTooltip(_l10n(tester).queueOpenMenu));
      await tester.pump();
      await tester.sendKeyEvent(LogicalKeyboardKey.enter);
      await tester.pumpAndSettle();
      expect(
        _menuLabels(tester),
        contains(_l10n(tester).actionClearQueue),
        reason: 'the pane menu carries the catalogue Clear queue entry',
      );
      covered.add('queue.clear');

      bridge = await _restart(tester);
      await tester.sendKeyEvent(LogicalKeyboardKey.keyF);
      await tester.pumpAndSettle();
      await _expectSurfaceMenu(
        tester,
        'Full player track menu',
        item: find.byType(FullPlayerActions),
        anchor: find.descendant(
          of: find.byType(FullPlayerActions),
          matching: find.byTooltip(_l10n(tester).actionMoreOptions),
        ),
        definitions: TrackActions.definitions,
        expected: _fullPlayerMenu,
        covered: covered,
      );

      bridge = await _restart(tester, playing: false);
      await tester.tap(find.text('Tracks'));
      await tester.pumpAndSettle();
      final Finder rows = find.byType(ui.TrackRow);
      await tester.tap(rows.at(0));
      await tester.pumpAndSettle();
      await tester.sendKeyDownEvent(LogicalKeyboardKey.shiftLeft);
      await tester.tap(rows.at(1));
      await tester.sendKeyUpEvent(LogicalKeyboardKey.shiftLeft);
      await tester.pumpAndSettle();
      await _expectSurfaceMenu(
        tester,
        'Selection bar',
        item: find.descendant(
          of: find.byType(SelectionBar),
          matching: find.byTooltip(_l10n(tester).actionMoreOptions),
        ),
        definitions: SelectionActions.definitions,
        expected: _selectionMenu,
        covered: covered,
      );

      // 4. Coverage: every non-gap entry is either rendered by a surface or is a duplicate
      // of an action another surface covers (the two queue Go-to entries are unwired —
      // reported in the WP5.15 handoff; their actions are covered by the track menus).
      final Map<String, List<CatalogueAction>> catalogues =
          <String, List<CatalogueAction>>{
            'track': TrackActions.definitions,
            'album': AlbumActions.definitions,
            'artist': ArtistActions.definitions,
            'playlist': PlaylistActions.definitions,
            'queue': QueueActions.definitions,
            'selection': SelectionActions.definitions,
          };
      final List<CatalogueAction> all = <CatalogueAction>[
        for (final List<CatalogueAction> definitions in catalogues.values)
          ...definitions.where((CatalogueAction action) => action.gap == null),
      ];
      final List<CatalogueAction> uncovered = <CatalogueAction>[
        for (final CatalogueAction action in all)
          if (!covered.contains(action.id)) action,
      ];
      final Set<String> coveredActions = <String>{
        for (final CatalogueAction action in all)
          if (covered.contains(action.id)) action.labelKey,
      };
      final Set<String> allActions = <String>{
        for (final CatalogueAction action in all) action.labelKey,
      };
      for (final CatalogueAction action in uncovered) {
        expect(
          coveredActions,
          contains(action.labelKey),
          reason:
              '${action.id} is unwired on its surface; its action must still be '
              'keyboard-reachable on another one',
        );
      }
      expect(coveredActions, equals(allActions));
      debugPrint(
        'UX-METRIC T7 | entries=${all.length - uncovered.length}/${all.length} '
        'menu-covered | distinct actions=${coveredActions.length}/${allActions.length} '
        '(${(100 * coveredActions.length / allActions.length).round()}%) '
        '| unwired entries=${uncovered.map((CatalogueAction a) => a.id).join(',')} '
        '| the chords and every surface menu above ran for real',
      );
    });
  });
}
