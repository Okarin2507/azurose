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
    expect(
      const TrackScope.albums(sort: LibrarySort.yearDesc).sort,
      LibrarySort.yearDesc,
    );
    expect(const TrackScope.albumKeys(<String>['a', 'b']).keys, <String>[
      'a',
      'b',
    ]);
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

    Future<String> title(TrackScope scope) async => (await bridge.tracksPage(
      scope: scope,
      sort: LibrarySort.nameAsc,
      filter: const TrackFilter(),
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
    expect(argument['filter'], isA<TrackFilter>());
  });

  test(
    'fake grids record filters and the artist page pages its rows',
    () async {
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
        albumTracks: <String, List<TrackRow>>{
          'a\u001Fb': <TrackRow>[
            const TrackRow(
              key: '/m/dsd.dsf',
              title: 'Dsd',
              artist: 'B',
              album: 'A',
              durationS: 1,
              trackNumber: 1,
              discNumber: 1,
              codec: 'DSD64',
              sampleRate: 2822400,
              bitsPerSample: 1,
            ),
          ],
        },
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
    },
  );

  test(
    'fake scope commands and the album ReplayGain scan are recorded',
    () async {
      final FakeBridge bridge = FakeBridge(
        currentSnapshot: testSnapshot(),
        artistTracks: <String, List<TrackRow>>{
          'ado': <TrackRow>[_row('Track')],
        },
        playlistTracks: <int, List<TrackRow>>{
          7: <TrackRow>[_row('Playlist')],
        },
        smartPlaylistTracks: <int, List<TrackRow>>{
          11: <TrackRow>[_row('Smart')],
        },
        albumTracks: <String, List<TrackRow>>{
          'a': <TrackRow>[_row('Album')],
        },
      );
      addTearDown(bridge.dispose);

      await bridge.playScope(
        const TrackScope.artist('ado'),
        sort: LibrarySort.nameAsc,
        filter: const TrackFilter(text: 'a'),
        start: 0,
        shuffle: true,
      );
      await bridge.playNextScope(const TrackScope.playlist(7));
      await bridge.addScopeToQueue(const TrackScope.smartPlaylist(11));
      await bridge.playNextScope(const TrackScope.albumKeys(<String>['a']));
      await bridge.scanReplayGainAlbum('a\u001Fb');

      expect(bridge.calls.map((BridgeCall call) => call.name), <String>[
        'playScope',
        'playNextScope',
        'addScopeToQueue',
        'playNextScope',
        'scanReplayGainAlbum',
      ]);
      final Map<String, Object?> play =
          bridge.calls.first.argument! as Map<String, Object?>;
      expect((play['scope']! as TrackScope).key, 'ado');
      expect(play['start'], 0);
      expect(play['shuffle'], isTrue);
      expect(bridge.calls.last.argument, 'a\u001Fb');
    },
  );

  test('fake album/artist pages apply filters and sort', () async {
    final FakeBridge bridge = FakeBridge(
      currentSnapshot: testSnapshot(),
      albums: <AlbumSummary>[
        const AlbumSummary(
          key: 'old\u001FArtist',
          name: 'Old',
          artist: 'Artist',
          year: 1999,
          trackCount: 1,
          durationS: 1,
        ),
        const AlbumSummary(
          key: 'new\u001FArtist',
          name: 'New',
          artist: 'Artist',
          year: 2020,
          trackCount: 1,
          durationS: 1,
        ),
      ],
      artists: <ArtistSummary>[
        const ArtistSummary(
          key: 'artist',
          name: 'Artist',
          albumCount: 2,
          trackCount: 2,
          newestAddedAt: 1,
        ),
      ],
    );
    addTearDown(bridge.dispose);

    final AlbumPage albums = await bridge.albumsPage(
      sort: LibrarySort.yearAsc,
      filter: const AlbumFilter(text: 'old'),
      offset: 0,
      limit: 10,
    );
    expect(albums.total, 1);
    expect(albums.items.single.name, 'Old');

    final AlbumPage all = await bridge.albumsPage(
      sort: LibrarySort.yearAsc,
      offset: 0,
      limit: 10,
    );
    expect(all.items.map((AlbumSummary album) => album.name), <String>[
      'Old',
      'New',
    ]);

    final ArtistPage artists = await bridge.artistsPage(
      filter: const ArtistFilter(text: 'art'),
      offset: 0,
      limit: 10,
    );
    expect(artists.items.single.name, 'Artist');
    final ArtistPage none = await bridge.artistsPage(
      filter: const ArtistFilter(text: 'nobody'),
      offset: 0,
      limit: 10,
    );
    expect(none.total, 0);
  });

  test(
    'fake album scope expands matching albums and keeps stored track order',
    () async {
      final FakeBridge bridge = FakeBridge(
        currentSnapshot: testSnapshot(),
        albums: <AlbumSummary>[
          const AlbumSummary(
            key: 'a\u001FArtist',
            name: 'Ten',
            artist: 'Artist',
            year: 2020,
            addedAt: 10,
            trackCount: 2,
            durationS: 1,
          ),
        ],
        albumTracks: <String, List<TrackRow>>{
          'a\u001FArtist': <TrackRow>[_row('B side'), _row('A side')],
        },
        likedTrackKeys: <String>{'/m/B side.flac'},
      );
      addTearDown(bridge.dispose);

      final TrackPage page = await bridge.tracksPage(
        scope: const TrackScope.albums(
          sort: LibrarySort.nameAsc,
          filter: AlbumFilter(favorites: true),
        ),
        offset: 0,
        limit: 10,
      );
      expect(page.total, 2, reason: 'one favorite shows the whole album');
      expect(page.items.map((TrackRow track) => track.title), <String>[
        'B side',
        'A side',
      ], reason: 'stored album order, not title order');
    },
  );

  test('fake scope playback refuses empty scopes and bad starts', () async {
    final FakeBridge bridge = FakeBridge(currentSnapshot: testSnapshot());
    addTearDown(bridge.dispose);

    await expectLater(
      bridge.playScope(const TrackScope.artist('nobody')),
      throwsA(
        isA<FakeBridgeError>().having(
          (FakeBridgeError error) => error.code,
          'code',
          FakeBridgeErrorCode.nothingToPlay,
        ),
      ),
    );
    await expectLater(
      bridge.playNextScope(const TrackScope.albumKeys(<String>['missing'])),
      throwsA(isA<FakeBridgeError>()),
    );
    await expectLater(
      bridge.addScopeToQueue(const TrackScope.playlist(99)),
      throwsA(isA<FakeBridgeError>()),
    );

    final FakeBridge full = FakeBridge(
      currentSnapshot: testSnapshot(),
      albumTracks: <String, List<TrackRow>>{
        'a': <TrackRow>[_row('only')],
      },
    );
    addTearDown(full.dispose);
    await expectLater(
      full.playScope(const TrackScope.album('a'), start: 1),
      throwsA(
        isA<FakeBridgeError>().having(
          (FakeBridgeError error) => error.code,
          'code',
          FakeBridgeErrorCode.invalidArgument,
        ),
      ),
    );
  });
}
