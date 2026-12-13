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

  test(
    'Album exposes Play/Shuffle/Open; WP5.16a entries stay hidden',
    () async {
      final List<UiMenuSection> sections = AlbumActions.menu(
        commands,
        l10n,
        AlbumTarget(albumKey: 'Album\u001FArtist', onOpen: () {}),
      );
      expect(_ids(sections), <String>[
        'album.play',
        'album.shuffle',
        'album.open',
      ]);
      expect(
        sections.first.actions[1].label,
        l10n.playerShuffle,
        reason: 'album shuffle must not reuse the Play next label',
      );
      _action(sections, 'album.shuffle').onSelected();
      await _settle();
      expect(bridge.calls.single.name, 'playAlbum');
      expect(bridge.calls.single.argument, <String, Object>{
        'key': 'Album\u001FArtist',
        'shuffle': true,
      });
    },
  );

  test('Artist exposes only Open while play-all waits for GAP-B1', () {
    final List<UiMenuSection> sections = ArtistActions.menu(
      commands,
      l10n,
      ArtistTarget(name: 'The Lanterns', onOpen: () {}),
    );
    expect(_ids(sections), <String>['artist.open']);
  });

  test('Smart playlist exposes Open and Edit rules only', () {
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
    expect(_ids(sections), <String>['playlist.editRules', 'playlist.open']);
  });

  test('Queue Play now jumps to the row', () async {
    final List<UiMenuSection> sections = QueueActions.menu(
      commands,
      l10n,
      const QueueTarget(
        title: 'First Light',
        section: QueueSection.playNext,
        index: 3,
      ),
    );
    expect(_ids(sections), <String>['queue.playNow']);
    _action(sections, 'queue.playNow').onSelected();
    await _settle();
    expect(bridge.calls.single.name, 'jumpToQueue');
    expect(bridge.calls.single.argument, <String, Object>{
      'section': 'playNext',
      'index': 3,
    });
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
  });
}
