/// The item catalogues: order, labels/icons, gap visibility and commands.
library;

import 'package:azurose/core/actions/action_targets.dart';
import 'package:azurose/core/actions/album_actions.dart';
import 'package:azurose/core/actions/artist_actions.dart';
import 'package:azurose/core/actions/catalogue_action.dart';
import 'package:azurose/core/actions/catalogue_commands.dart';
import 'package:azurose/core/actions/playlist_actions.dart';
import 'package:azurose/core/actions/queue_actions.dart';
import 'package:azurose/core/actions/selection_actions.dart';
import 'package:azurose/core/actions/snackbar_service.dart';
import 'package:azurose/core/actions/track_actions.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/bridge/bridge_provider.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:azurose_ui/widgets/action_menu.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';

import '../../support/fake_bridge.dart';

List<String> _ids(List<UiMenuSection> sections) => <String>[
  for (final UiMenuSection section in sections)
    for (final UiMenuAction action in section.actions) action.id!,
];

UiMenuAction _action(List<UiMenuSection> sections, String id) => sections
    .expand((UiMenuSection section) => section.actions)
    .firstWhere((UiMenuAction action) => action.id == id);

Future<void> _settle() async {
  await Future<void>.delayed(Duration.zero);
  await Future<void>.delayed(Duration.zero);
}

void _expectEntries(
  List<CatalogueAction> definitions,
  Map<String, (String, IconData)> expected,
) {
  expect(
    definitions.map((CatalogueAction definition) => definition.id).toSet(),
    expected.keys.toSet(),
  );
  for (final CatalogueAction definition in definitions) {
    final (String labelKey, IconData icon) = expected[definition.id]!;
    expect(definition.labelKey, labelKey, reason: definition.id);
    expect(definition.icon, icon, reason: definition.id);
  }
}

void _noop() {}

void main() {
  late FakeBridge bridge;
  late ProviderContainer container;
  late CatalogueCommands commands;
  late AppLocalizations l10n;

  setUp(() {
    bridge = FakeBridge(currentSnapshot: testSnapshot());
    container = ProviderContainer(
      overrides: [bridgeProvider.overrideWithValue(bridge)],
    );
    commands = container.read(catalogueCommandsProvider);
    l10n = lookupAppLocalizations(const Locale('en'));
  });

  tearDown(() {
    container.dispose();
    bridge.dispose();
  });

  test('every catalogue entry matches UX_SPEC §7.1 labels and icons', () {
    _expectEntries(TrackActions.definitions, <String, (String, IconData)>{
      'track.play': ('playerPlay', AzuroseIcons.playArrow),
      'track.playNext': ('actionPlayNext', AzuroseIcons.skipNext),
      'track.addToQueue': ('actionAddToQueue', AzuroseIcons.queueMusic),
      'track.addToFavorites': ('actionAddToFavorites', AzuroseIcons.favorite),
      'track.addToPlaylist': ('actionAddToPlaylist', AzuroseIcons.playlistPlay),
      'track.removeFromPlaylist': (
        'actionRemoveFromPlaylist',
        AzuroseIcons.close,
      ),
      'track.removeFromQueue': ('actionRemoveFromQueue', AzuroseIcons.close),
      'track.moveUp': ('actionMoveUp', AzuroseIcons.sort),
      'track.moveDown': ('actionMoveDown', AzuroseIcons.sort),
      'track.goToAlbum': ('actionGoToAlbum', AzuroseIcons.album),
      'track.goToArtist': ('actionGoToArtist', AzuroseIcons.person),
      'track.editTags': ('actionEditTags', AzuroseIcons.tune),
    });
    _expectEntries(AlbumActions.definitions, <String, (String, IconData)>{
      'album.play': ('playerPlay', AzuroseIcons.playArrow),
      'album.shuffle': ('playerShuffle', AzuroseIcons.shuffle),
      'album.playNext': ('actionPlayNext', AzuroseIcons.skipNext),
      'album.addToQueue': ('actionAddToQueue', AzuroseIcons.queueMusic),
      'album.addAllToFavorites': (
        'actionAddToFavorites',
        AzuroseIcons.favorite,
      ),
      'album.addToPlaylist': ('actionAddToPlaylist', AzuroseIcons.playlistPlay),
      'album.goToArtist': ('actionGoToArtist', AzuroseIcons.person),
      'album.editTags': ('actionEditAlbumTags', AzuroseIcons.tune),
      'album.changeCover': ('actionChangeCover', AzuroseIcons.album),
      'album.scanReplayGain': ('actionScanReplayGain', AzuroseIcons.equalizer),
      'album.open': ('actionOpen', AzuroseIcons.chevronRight),
      'album.removeFromLibrary': (
        'actionRemoveFromLibrary',
        AzuroseIcons.close,
      ),
    });
    _expectEntries(ArtistActions.definitions, <String, (String, IconData)>{
      'artist.open': ('actionOpen', AzuroseIcons.chevronRight),
      'artist.play': ('playerPlay', AzuroseIcons.playArrow),
      'artist.shuffle': ('playerShuffle', AzuroseIcons.shuffle),
      'artist.playNext': ('actionPlayNext', AzuroseIcons.skipNext),
      'artist.addToQueue': ('actionAddToQueue', AzuroseIcons.queueMusic),
      'artist.changePicture': ('actionChangePicture', AzuroseIcons.person),
      'artist.resetPicture': ('actionResetPicture', AzuroseIcons.close),
      'artist.refreshPicture': ('actionRefreshPicture', AzuroseIcons.person),
    });
    _expectEntries(PlaylistActions.definitions, <String, (String, IconData)>{
      'playlist.new': ('actionNewPlaylist', AzuroseIcons.add),
      'playlist.newSmart': ('actionNewSmartPlaylist', AzuroseIcons.add),
      'playlist.open': ('actionOpen', AzuroseIcons.chevronRight),
      'playlist.play': ('playerPlay', AzuroseIcons.playArrow),
      'playlist.shuffle': ('playerShuffle', AzuroseIcons.shuffle),
      'playlist.playNext': ('actionPlayNext', AzuroseIcons.skipNext),
      'playlist.addToQueue': ('actionAddToQueue', AzuroseIcons.queueMusic),
      'playlist.rename': ('actionRename', AzuroseIcons.tune),
      'playlist.changeCover': ('actionChangeCover', AzuroseIcons.album),
      'playlist.removeCover': ('actionRemoveCover', AzuroseIcons.close),
      'playlist.editRules': ('actionEditRules', AzuroseIcons.tune),
      'playlist.exportM3u8': ('actionExportM3U8', AzuroseIcons.fullscreen),
      'playlist.exportZip': ('actionExportZip', AzuroseIcons.folderOpen),
      'playlist.delete': ('actionDeletePlaylist', AzuroseIcons.close),
    });
    _expectEntries(QueueActions.definitions, <String, (String, IconData)>{
      'queue.playNow': ('actionPlayNow', AzuroseIcons.playArrow),
      'queue.remove': ('actionRemoveFromQueue', AzuroseIcons.close),
      'queue.moveUp': ('actionMoveUp', AzuroseIcons.sort),
      'queue.moveDown': ('actionMoveDown', AzuroseIcons.sort),
      'queue.goToAlbum': ('actionGoToAlbum', AzuroseIcons.album),
      'queue.goToArtist': ('actionGoToArtist', AzuroseIcons.person),
      'queue.clear': ('actionClearQueue', AzuroseIcons.close),
      'queue.favorite': ('actionAddToFavorites', AzuroseIcons.favorite),
      'queue.addToPlaylist': ('actionAddToPlaylist', AzuroseIcons.playlistPlay),
      'queue.editTags': ('actionEditTags', AzuroseIcons.tune),
    });
    _expectEntries(SelectionActions.definitions, <String, (String, IconData)>{
      'selection.play': ('playerPlay', AzuroseIcons.playArrow),
      'selection.playNext': ('actionPlayNext', AzuroseIcons.skipNext),
      'selection.addToQueue': ('actionAddToQueue', AzuroseIcons.queueMusic),
      'selection.addToFavorites': (
        'actionAddToFavorites',
        AzuroseIcons.favorite,
      ),
      'selection.addToPlaylist': (
        'actionAddToPlaylist',
        AzuroseIcons.playlistPlay,
      ),
      'selection.editTags': ('actionEditTags', AzuroseIcons.tune),
      'selection.removeFromLibrary': (
        'actionRemoveFromLibrary',
        AzuroseIcons.close,
      ),
    });
  });

  test('Track hides every gap entry and keeps the play group order', () {
    final List<UiMenuSection> sections = TrackActions.menu(
      commands,
      l10n,
      const TrackTarget(trackKey: '/a.flac', title: 'A'),
    );
    expect(_ids(sections), <String>[
      'track.play',
      'track.playNext',
      'track.addToQueue',
      'track.addToFavorites',
    ]);
    expect(sections.first.actions.first.label, l10n.playerPlay);
  });

  test('Play next and Add to queue call the bridge and confirm', () async {
    final List<UiMenuSection> sections = TrackActions.menu(
      commands,
      l10n,
      const TrackTarget(trackKey: '/a.flac', title: 'A'),
    );

    _action(sections, 'track.playNext').onSelected();
    await _settle();
    expect(bridge.calls.last.name, 'insertPlayNext');
    expect(bridge.calls.last.argument, <String>['/a.flac']);
    final ActionSnackBarService snackBar = container.read(
      actionSnackBarProvider,
    );
    expect(snackBar.current.value!.text, l10n.snackPlaysNext(1));
    snackBar.completed(snackBar.current.value!);

    _action(sections, 'track.addToQueue').onSelected();
    await _settle();
    expect(bridge.calls.last.name, 'addToQueue');
    expect(snackBar.current.value!.text, l10n.snackAddedToQueue(1));
  });

  test('Track Play uses the album and its start index', () async {
    final List<UiMenuSection> sections = TrackActions.menu(
      commands,
      l10n,
      const TrackTarget(
        trackKey: '/a.flac',
        title: 'A',
        albumKey: 'Album\u001FArtist',
        albumStart: 2,
      ),
    );
    _action(sections, 'track.play').onSelected();
    await _settle();
    expect(bridge.calls.single.name, 'playAlbum');
    expect(bridge.calls.single.argument, <String, Object>{
      'key': 'Album\u001FArtist',
      'start': 2,
    });
  });

  test('Album exposes Play/Shuffle/Play next/Add to queue/Open', () async {
    final List<UiMenuSection> sections = AlbumActions.menu(
      commands,
      l10n,
      AlbumTarget(albumKey: 'Album\u001FArtist', trackCount: 4, onOpen: () {}),
    );
    expect(_ids(sections), <String>[
      'album.play',
      'album.shuffle',
      'album.playNext',
      'album.addToQueue',
      'album.scanReplayGain',
      'album.open',
    ]);
    expect(
      sections.first.actions[1].label,
      l10n.playerShuffle,
      reason: 'album shuffle must not reuse the Play next label',
    );
    _action(sections, 'album.playNext').onSelected();
    await _settle();
    expect(bridge.calls.last.name, 'insertPlayNextAlbum');
    expect(bridge.calls.last.argument, 'Album\u001FArtist');
    final ActionSnackBarService snackBar = container.read(
      actionSnackBarProvider,
    );
    expect(snackBar.current.value!.text, l10n.snackPlaysNext(4));
    snackBar.completed(snackBar.current.value!);
    _action(sections, 'album.addToQueue').onSelected();
    await _settle();
    expect(bridge.calls.last.name, 'addAlbumToQueue');
    _action(sections, 'album.scanReplayGain').onSelected();
    await _settle();
    expect(bridge.calls.last.name, 'scanReplayGainAlbum');
    expect(bridge.calls.last.argument, 'Album\u001FArtist');
  });

  test('Artist without a key exposes only Open', () {
    final List<UiMenuSection> sections = ArtistActions.menu(
      commands,
      l10n,
      ArtistTarget(name: 'The Lanterns', onOpen: () {}),
    );
    expect(_ids(sections), <String>['artist.open']);
  });

  test('Artist with a key plays its scope and manages its picture', () async {
    final List<UiMenuSection> sections = ArtistActions.menu(
      commands,
      l10n,
      const ArtistTarget(
        name: 'The Lanterns',
        artistKey: 'the lanterns',
        trackCount: 6,
        onOpen: null,
      ),
    );
    expect(_ids(sections), <String>[
      'artist.play',
      'artist.shuffle',
      'artist.playNext',
      'artist.addToQueue',
      'artist.resetPicture',
      'artist.refreshPicture',
    ]);
    _action(sections, 'artist.play').onSelected();
    await _settle();
    expect(bridge.calls.last.name, 'playScope');
    final Map<String, Object?> playArgument =
        bridge.calls.last.argument! as Map<String, Object?>;
    final TrackScope scope = playArgument['scope']! as TrackScope;
    expect(scope.kind, TrackScopeKind.artist);
    expect(scope.key, 'the lanterns');
    expect(playArgument['sort'], isNull);

    _action(sections, 'artist.resetPicture').onSelected();
    await _settle();
    expect(bridge.calls.last.name, 'resetArtistPicture');
    _action(sections, 'artist.refreshPicture').onSelected();
    await _settle();
    expect(bridge.calls.last.name, 'refreshArtistPicture');
  });

  test(
    'Smart playlist exposes Edit rules, Open and Delete with Undo',
    () async {
      final List<UiMenuSection> sections = PlaylistActions.menu(
        commands,
        l10n,
        PlaylistTarget(
          name: 'Road trip',
          kind: PlaylistKind.smart,
          playlistId: 4,
          onOpen: () {},
          onEditRules: () {},
        ),
      );
      expect(_ids(sections), <String>[
        'playlist.editRules',
        'playlist.open',
        'playlist.delete',
      ]);
      _action(sections, 'playlist.delete').onSelected();
      await _settle();
      expect(bridge.calls.last.name, 'deleteSmartPlaylist');
      expect(bridge.calls.last.argument, 4);
      final ActionSnackBarService snackBar = container.read(
        actionSnackBarProvider,
      );
      // The bridge send is fire-and-forget: no Undo until the engine arms one.
      expect(snackBar.current.value, isNull);

      container.read(projectionProvider);
      await _settle();
      bridge.emit(
        const ProjectionEvent(
          seq: 2,
          undo: UndoAvailable(
            kind: UndoKind.deletePlaylist,
            token: 4,
            expiresAtMs: 1000,
          ),
        ),
      );
      await _settle();
      expect(
        snackBar.current.value!.text,
        l10n.snackDeletedPlaylist('Road trip'),
      );
      expect(snackBar.current.value!.actionLabel, l10n.snackUndo);
      expect(snackBar.current.value!.undoToken, 4);
    },
  );

  test('Custom playlist delete uses the custom bridge call', () async {
    final List<UiMenuSection> sections = PlaylistActions.menu(
      commands,
      l10n,
      const PlaylistTarget(
        name: 'Road trip',
        kind: PlaylistKind.custom,
        playlistId: 5,
        onOpen: _noop,
      ),
    );
    _action(sections, 'playlist.delete').onSelected();
    await _settle();
    expect(bridge.calls.last.name, 'deletePlaylist');
    expect(bridge.calls.last.argument, 5);
  });

  test('Queue exposes Play now, Remove and Move with Undo', () async {
    final List<UiMenuSection> sections = QueueActions.menu(
      commands,
      l10n,
      const QueueTarget(
        title: 'First Light',
        section: QueueSection.playNext,
        index: 1,
      ),
    );
    expect(_ids(sections), <String>[
      'queue.playNow',
      'queue.remove',
      'queue.moveUp',
      'queue.moveDown',
    ]);
    _action(sections, 'queue.playNow').onSelected();
    await _settle();
    expect(bridge.calls.last.name, 'jumpToQueue');

    _action(sections, 'queue.moveUp').onSelected();
    await _settle();
    expect(bridge.calls.last.name, 'moveInQueue');
    expect(bridge.calls.last.argument, <String, Object>{
      'fromSection': 'playNext',
      'fromIndex': 1,
      'toSection': 'playNext',
      'toIndex': 0,
    });

    _action(sections, 'queue.remove').onSelected();
    await _settle();
    expect(bridge.calls.last.name, 'removeFromQueue');
    final ActionSnackBarService snackBar = container.read(
      actionSnackBarProvider,
    );
    // Never an Undo button before the engine announces its token.
    expect(snackBar.current.value, isNull);

    container.read(projectionProvider);
    await _settle();
    bridge.emit(
      const ProjectionEvent(
        seq: 2,
        undo: UndoAvailable(
          kind: UndoKind.removeFromQueue,
          token: 42,
          expiresAtMs: 1000,
        ),
      ),
    );
    await _settle();
    expect(container.read(undoAvailableProvider)?.token, 42);
    expect(snackBar.current.value!.actionLabel, l10n.snackUndo);
    expect(snackBar.current.value!.undoToken, 42);
    snackBar.current.value!.onAction!();
    await _settle();
    expect(bridge.calls.last.name, 'undo');
    expect(bridge.calls.last.argument, 42);
  });

  test('an engine no-op never shows a dead Undo button', () async {
    final List<UiMenuSection> sections = QueueActions.clearMenu(commands, l10n);
    _action(sections, 'queue.clear').onSelected();
    await _settle();
    expect(bridge.calls.last.name, 'clearQueue');
    // Nothing upcoming: the engine emits no UndoAvailable, so no Undo appears.
    await Future<void>.delayed(const Duration(milliseconds: 30));
    expect(container.read(actionSnackBarProvider).current.value, isNull);
  });

  test('back-to-back edits bind Undo to the newest token', () async {
    final List<UiMenuSection> sections = QueueActions.menu(
      commands,
      l10n,
      const QueueTarget(
        title: 'First Light',
        section: QueueSection.playNext,
        index: 0,
      ),
    );
    final ActionSnackBarService snackBar = container.read(
      actionSnackBarProvider,
    );

    _action(sections, 'queue.remove').onSelected();
    await _settle();
    container.read(projectionProvider);
    await _settle();
    bridge.emit(
      const ProjectionEvent(
        seq: 2,
        undo: UndoAvailable(
          kind: UndoKind.removeFromQueue,
          token: 1,
          expiresAtMs: 1000,
        ),
      ),
    );
    await _settle();
    expect(snackBar.current.value!.undoToken, 1);

    // The second edit replaces the engine slot: UndoExpired(1) arrives before
    // UndoAvailable(2). It must not swallow the new confirmation.
    _action(sections, 'queue.remove').onSelected();
    await _settle();
    bridge.emit(const ProjectionEvent(seq: 3, undoExpiredToken: 1));
    await _settle();
    expect(snackBar.current.value, isNull);
    bridge.emit(
      const ProjectionEvent(
        seq: 4,
        undo: UndoAvailable(
          kind: UndoKind.removeFromQueue,
          token: 2,
          expiresAtMs: 1000,
        ),
      ),
    );
    await _settle();
    expect(snackBar.current.value!.undoToken, 2);
    snackBar.current.value!.onAction!();
    await _settle();
    expect(bridge.calls.last.name, 'undo');
    expect(bridge.calls.last.argument, 2);
  });

  test('Clear queue sends Upcoming and offers Undo when armed', () async {
    final List<UiMenuSection> sections = QueueActions.clearMenu(commands, l10n);
    expect(_ids(sections), <String>['queue.clear']);
    _action(sections, 'queue.clear').onSelected();
    await _settle();
    expect(bridge.calls.last.name, 'clearQueue');
    expect(bridge.calls.last.argument, 'upcoming');
    final ActionSnackBarService snackBar = container.read(
      actionSnackBarProvider,
    );
    expect(snackBar.current.value, isNull);

    container.read(projectionProvider);
    await _settle();
    bridge.emit(
      const ProjectionEvent(
        seq: 2,
        undo: UndoAvailable(
          kind: UndoKind.clearQueue,
          token: 7,
          expiresAtMs: 1000,
        ),
      ),
    );
    await _settle();
    expect(snackBar.current.value!.text, l10n.snackClearedQueue);
    expect(snackBar.current.value!.undoToken, 7);
  });

  test('Selection Play sends all keys as one library source', () async {
    final List<UiMenuSection> sections = SelectionActions.menu(
      commands,
      l10n,
      const SelectionTarget(trackKeys: <String>['/1.flac', '/2.flac']),
    );
    expect(_ids(sections), <String>[
      'selection.play',
      'selection.playNext',
      'selection.addToQueue',
    ]);
    _action(sections, 'selection.play').onSelected();
    await _settle();
    expect(bridge.calls.single.name, 'playTracks');
    final Map<String, Object> argument =
        bridge.calls.single.argument! as Map<String, Object>;
    expect(argument['keys'], <String>['/1.flac', '/2.flac']);
  });

  test('Album selection Play uses the albumKeys scope', () async {
    bridge.albumTracks['Album\u001FArtist'] = const <TrackRow>[
      TrackRow(
        key: '/1.flac',
        title: 'One',
        artist: 'Artist',
        album: 'Album',
        durationS: 60,
        trackNumber: 1,
        discNumber: 1,
      ),
    ];
    final List<UiMenuSection> sections = SelectionActions.albumMenu(
      commands,
      l10n,
      const SelectionTarget(
        trackKeys: <String>[],
        albumKeys: <String>['Album\u001FArtist', 'Other\u001FArtist'],
        albumTrackCount: 9,
      ),
    );
    expect(_ids(sections), <String>[
      'selection.play',
      'selection.playNext',
      'selection.addToQueue',
    ]);
    _action(sections, 'selection.playNext').onSelected();
    await _settle();
    expect(bridge.calls.last.name, 'playNextScope');
    final Map<String, Object?> argument =
        bridge.calls.last.argument! as Map<String, Object?>;
    final TrackScope scope = argument['scope']! as TrackScope;
    expect(scope.kind, TrackScopeKind.albumKeys);
    expect(scope.keys, <String>['Album\u001FArtist', 'Other\u001FArtist']);
    final ActionSnackBarService snackBar = container.read(
      actionSnackBarProvider,
    );
    expect(snackBar.current.value!.text, l10n.snackPlaysNext(9));
  });

  test('UndoAvailable opens the slot and UndoExpired closes it', () async {
    container.read(projectionProvider);
    await _settle();
    bridge.emit(
      const ProjectionEvent(
        seq: 2,
        undo: UndoAvailable(
          kind: UndoKind.deletePlaylist,
          token: 7,
          expiresAtMs: 1000,
        ),
      ),
    );
    await _settle();
    expect(container.read(undoAvailableProvider)?.token, 7);

    bridge.emit(const ProjectionEvent(seq: 3, undoExpiredToken: 7));
    await _settle();
    expect(container.read(undoAvailableProvider), isNull);
  });

  test('the snackbar service shows one message at a time', () {
    final ActionSnackBarService service = container.read(
      actionSnackBarProvider,
    );
    const SnackMessage first = SnackMessage(text: 'one');
    const SnackMessage second = SnackMessage(text: 'two');
    service.show(first);
    service.show(second);
    expect(service.current.value, first);
    service.completed(first);
    expect(service.current.value, second);
    service.completed(second);
    expect(service.current.value, isNull);

    service.show(
      const SnackMessage(
        text: 'Removed',
        actionLabel: 'Undo',
        isUndo: true,
        undoToken: 42,
      ),
    );
    service.dismissUndo(42);
    expect(service.current.value, isNull);
  });
}
