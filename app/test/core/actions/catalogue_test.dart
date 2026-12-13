/// The item catalogues: order, gap visibility and command builders (WP5.0).
library;

import 'dart:ui' show Locale;

import 'package:azurose/core/actions/action_targets.dart';
import 'package:azurose/core/actions/album_actions.dart';
import 'package:azurose/core/actions/artist_actions.dart';
import 'package:azurose/core/actions/catalogue_action.dart';
import 'package:azurose/core/actions/catalogue_commands.dart';
import 'package:azurose/core/actions/playlist_actions.dart';
import 'package:azurose/core/actions/queue_actions.dart';
import 'package:azurose/core/actions/snackbar_service.dart';
import 'package:azurose/core/actions/track_actions.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/bridge/bridge_provider.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose_ui/widgets/action_menu.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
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

  test('Track keeps the §7.1 order and hides every gap entry', () {
    expect(TrackActions.definitions.map((CatalogueAction a) => a.id), <String>[
      'track.play',
      'track.playNext',
      'track.addToQueue',
      'track.addToFavorites',
      'track.addToPlaylist',
      'track.removeFromPlaylist',
      'track.removeFromQueue',
      'track.moveUp',
      'track.moveDown',
      'track.goToAlbum',
      'track.goToArtist',
      'track.editTags',
    ]);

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
    const TrackTarget target = TrackTarget(trackKey: '/a.flac', title: 'A');
    final List<UiMenuSection> sections = TrackActions.menu(
      commands,
      l10n,
      target,
    );

    _action(sections, 'track.playNext').onSelected();
    await _settle();
    expect(bridge.calls.last.name, 'insertPlayNext');
    expect(bridge.calls.last.argument, <String>['/a.flac']);
    final ActionSnackBarService snackBar = container.read(
      actionSnackBarProvider,
    );
    expect(snackBar.current.value!.text, l10n.snackPlaysNext(1));

    // The host reports the first message closed before the next one shows.
    snackBar.completed(snackBar.current.value!);
    _action(sections, 'track.addToQueue').onSelected();
    await _settle();
    expect(bridge.calls.last.name, 'addToQueue');
    expect(snackBar.current.value!.text, l10n.snackAddedToQueue(1));
  });

  test(
    'Play uses the album and its start index when the row has one',
    () async {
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
    },
  );

  test(
    'Album exposes Play and Shuffle; the WP5.16a entries stay hidden',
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
      _action(sections, 'album.shuffle').onSelected();
      await _settle();
      expect(bridge.calls.single.name, 'playAlbum');
      expect(bridge.calls.single.argument, <String, Object>{
        'key': 'Album\u001FArtist',
        'shuffle': true,
      });
    },
  );

  test('Artist plays its tracks as an artist source', () async {
    final List<UiMenuSection> sections = ArtistActions.menu(
      commands,
      l10n,
      ArtistTarget(
        name: 'The Lanterns',
        trackKeys: <String>['/1.flac', '/2.flac'],
        onOpen: () {},
      ),
    );

    expect(_ids(sections), <String>[
      'artist.play',
      'artist.shuffle',
      'artist.playNext',
      'artist.addToQueue',
      'artist.open',
    ]);
    _action(sections, 'artist.play').onSelected();
    await _settle();
    expect(bridge.calls.single.name, 'playTracks');
    final Map<String, Object> argument =
        bridge.calls.single.argument! as Map<String, Object>;
    expect(argument['kind'], 'artist');
    expect(argument['title'], 'The Lanterns');
  });

  test('Smart playlists expose Edit rules; rename stays hidden', () async {
    final List<UiMenuSection> sections = PlaylistActions.menu(
      commands,
      l10n,
      PlaylistTarget(
        name: 'Road trip',
        trackKeys: <String>['/1.flac'],
        kind: PlaylistKind.smart,
        playlistId: 4,
        onOpen: () {},
        onEditRules: () {},
      ),
    );

    expect(_ids(sections), <String>[
      'playlist.play',
      'playlist.shuffle',
      'playlist.playNext',
      'playlist.addToQueue',
      'playlist.editRules',
      'playlist.open',
    ]);
    _action(sections, 'playlist.play').onSelected();
    await _settle();
    final Map<String, Object> argument =
        bridge.calls.single.argument! as Map<String, Object>;
    expect(argument['kind'], 'smartPlaylist');
    expect(argument['key'], '4');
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
