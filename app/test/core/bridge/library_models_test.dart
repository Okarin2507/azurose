/// WP5.16b: the app-side library query models and the FakeBridge methods feature WPs use.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:flutter_test/flutter_test.dart';

import '../../support/fake_bridge.dart';

TrackRow _row(String title, {String artist = 'Artist'}) => TrackRow(
  key: '/m/$title.flac',
  title: title,
  artist: artist,
  album: 'Album',
  durationS: 180,
  trackNumber: 1,
  discNumber: 1,
  codec: 'FLAC',
  quality: 'FLAC / 16BIT / 44.1KHZ',
  sampleRate: 44100,
  bitsPerSample: 16,
  channels: 2,
  year: 2020,
  addedAt: 1,
);

void main() {
  test('track scopes carry the one key or id their kind needs', () {
    expect(const TrackScope.all().kind, TrackScopeKind.all);
    expect(const TrackScope.all().key, isNull);
    expect(const TrackScope.album('a\u001Fb').key, 'a\u001Fb');
    expect(const TrackScope.artist('ado').key, 'ado');
    expect(const TrackScope.playlist(7).id, 7);
    expect(const TrackScope.liked().kind, TrackScopeKind.liked);
    expect(const TrackScope.smartPlaylist(11).id, 11);
    expect(const AlbumFilter().hasChips, isFalse);
    expect(const AlbumFilter(hiRes: true).hasChips, isTrue);
    expect(const TrackFilter().hasChips, isFalse);
    expect(const TrackFilter(dsd: true).hasChips, isTrue);
  });

  test('fake tracksPage serves every scope and records sort/filter', () async {
    final FakeBridge bridge = FakeBridge(
      currentSnapshot: testSnapshot(),
      libraryTracks: <TrackRow>[_row('All')],
      albumTracks: <String, List<TrackRow>>{
        'album-key': <TrackRow>[_row('Album')],
      },
      artistTracks: <String, List<TrackRow>>{
        'ado': <TrackRow>[_row('Artist')],
      },
      playlistTracks: <int, List<TrackRow>>{
        7: <TrackRow>[_row('Playlist')],
      },
      smartPlaylistTracks: <int, List<TrackRow>>{
        11: <TrackRow>[_row('Smart')],
      },
      likedTracks: <TrackRow>[_row('Liked')],
    );
    addTearDown(bridge.dispose);

    Future<String> title(TrackScope scope) async =>
        (await bridge.tracksPage(
          scope: scope,
          sort: LibrarySort.nameAsc,
          filter: const TrackFilter(text: 'x', favorites: true),
          offset: 0,
          limit: 10,
        )).items.single.title;

    expect(await title(const TrackScope.all()), 'All');
    expect(await title(const TrackScope.album('album-key')), 'Album');
    expect(await title(const TrackScope.artist('ado')), 'Artist');
    expect(await title(const TrackScope.playlist(7)), 'Playlist');
    expect(await title(const TrackScope.smartPlaylist(11)), 'Smart');
    expect(await title(const TrackScope.liked()), 'Liked');
    final BridgeCall call = bridge.calls.last;
    expect(call.name, 'tracksPage');
    final Map<String, Object> argument = call.argument! as Map<String, Object>;
    expect(argument['sort'], LibrarySort.nameAsc);
    expect(
      (argument['filter']! as TrackFilter).favorites,
      isTrue,
    );
  });

  test('fake grids record filters and the artist page pages its rows', () async {
    final FakeBridge bridge = FakeBridge(
      currentSnapshot: testSnapshot(),
      albums: <AlbumSummary>[
        const AlbumSummary(
          key: 'a\u001Fb',
          name: 'A',
          artist: 'B',
          year: 2020,
          trackCount: 1,
          durationS: 180,
        ),
      ],
      artists: <ArtistSummary>[
        const ArtistSummary(
          key: 'b',
          name: 'B',
          albumCount: 1,
          trackCount: 1,
          newestAddedAt: 1,
        ),
      ],
    );
    addTearDown(bridge.dispose);

    final AlbumPage albums = await bridge.albumsPage(
      sort: LibrarySort.yearAsc,
      filter: const AlbumFilter(text: 'a', dsd: true),
      offset: 0,
      limit: 10,
    );
    expect(albums.items.single.name, 'A');
    final Map<String, Object> albumsCall =
        bridge.calls.last.argument! as Map<String, Object>;
    expect(albumsCall['sort'], LibrarySort.yearAsc);
    expect((albumsCall['filter']! as AlbumFilter).dsd, isTrue);

    final ArtistPage artists = await bridge.artistsPage(
      filter: const ArtistFilter(text: 'b'),
      offset: 0,
      limit: 10,
    );
    expect(artists.items.single.name, 'B');
    expect(bridge.calls.last.name, 'artistsPage');
  });

  test('fake scope commands and the album ReplayGain scan are recorded', () async {
    final FakeBridge bridge = FakeBridge(currentSnapshot: testSnapshot());
    addTearDown(bridge.dispose);

    await bridge.playScope(
      const TrackScope.artist('ado'),
      sort: LibrarySort.nameAsc,
      filter: const TrackFilter(text: 'a'),
      start: 1,
      shuffle: true,
    );
    await bridge.playNextScope(const TrackScope.playlist(7));
    await bridge.addScopeToQueue(const TrackScope.smartPlaylist(11));
    await bridge.scanReplayGainAlbum('a\u001Fb');

    expect(
      bridge.calls.map((BridgeCall call) => call.name),
      <String>[
        'playScope',
        'playNextScope',
        'addScopeToQueue',
        'scanReplayGainAlbum',
      ],
    );
    final Map<String, Object?> play =
        bridge.calls.first.argument! as Map<String, Object?>;
    expect((play['scope']! as TrackScope).key, 'ado');
    expect(play['start'], 1);
    expect(play['shuffle'], isTrue);
    expect(bridge.calls.last.argument, 'a\u001Fb');
  });
}
