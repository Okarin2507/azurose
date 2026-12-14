/// WP5.16c: the app-side online models and the FakeBridge online methods the picker/library/
/// playlist feature WPs use (GAP-B2/B3/B4). No FFI, no network.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:flutter_test/flutter_test.dart';

import '../../support/fake_bridge.dart';

void main() {
  late FakeBridge bridge;

  setUp(() {
    bridge = FakeBridge(currentSnapshot: testSnapshot());
  });

  test('lyric candidate helpers count lines and gate applying', () {
    const OnlineLyricCandidate synced = OnlineLyricCandidate(
      id: 'lrclib:1',
      title: 'Song',
      artist: 'Artist',
      album: 'Album',
      source: 'LRCLIB',
      text: '[00:01.00]one\n[00:02.00]two',
      synced: true,
      best: true,
    );
    expect(synced.lineCount, 2);
    expect(synced.canApply, isTrue);

    const OnlineLyricCandidate empty = OnlineLyricCandidate(
      id: 'lrclib:2',
      title: 'Song',
      artist: 'Artist',
      album: 'Album',
      source: 'LRCLIB',
    );
    expect(empty.lineCount, 0);
    expect(empty.canApply, isFalse);
  });

  test(
    'fake searchOnlineLyrics and applyLyrics record and serve fixtures',
    () async {
      bridge.onlineLyricsCandidates = const <OnlineLyricCandidate>[
        OnlineLyricCandidate(
          id: 'lrclib:1',
          title: 'Song',
          artist: 'Artist',
          album: 'Album',
          source: 'LRCLIB',
          text: 'words',
          best: true,
        ),
      ];

      final List<OnlineLyricCandidate> found = await bridge.searchOnlineLyrics(
        title: 'Song',
        artist: 'Artist',
        durationS: 180,
      );
      expect(found, hasLength(1));
      expect(found.single.best, isTrue);

      await bridge.applyLyrics(
        trackId: '/m/song.flac',
        text: 'words',
        target: LyricsSaveTarget.sidecar,
      );
      expect(
        bridge.calls.map((BridgeCall c) => c.name),
        containsAll(<String>['searchOnlineLyrics', 'applyLyrics']),
      );
      expect(
        bridge.calls
            .firstWhere((BridgeCall c) => c.name == 'applyLyrics')
            .argument,
        '/m/song.flac',
      );
    },
  );

  test('fake cover search and set record the album key', () async {
    bridge.onlineCoverCandidates = const <OnlineCoverCandidate>[
      OnlineCoverCandidate(
        title: 'Album',
        artist: 'Artist',
        thumbUrl: 'https://cdn.example/thumb.jpg',
        fullUrls: <String>['https://cdn.example/full.jpg'],
        source: 'iTunes',
        best: true,
      ),
    ];

    final List<OnlineCoverCandidate> covers = await bridge
        .searchOnlineAlbumCovers(artist: 'Artist', album: 'Album');
    expect(covers.single.thumbUrl, endsWith('thumb.jpg'));

    await bridge.setAlbumCoverFromUrls(
      albumKey: 'Album\u001FArtist',
      urls: covers.single.fullUrls,
    );
    expect(
      bridge.calls
          .firstWhere((BridgeCall c) => c.name == 'setAlbumCoverFromUrls')
          .argument,
      'Album\u001FArtist',
    );
  });

  test('fake artist picture query and mutations record the key', () async {
    expect(await bridge.artistPicture('beyoncé'), isNull);

    bridge.artistPictureResult = const ArtistPicture(
      artistKey: 'beyoncé',
      path: '/app/artists/c_ab.jpg',
      custom: true,
    );
    final ArtistPicture? picture = await bridge.artistPicture('Beyoncé');
    expect(picture?.custom, isTrue);

    await bridge.changeArtistPicture(
      artistKey: 'beyoncé',
      imagePath: '/tmp/pic.png',
    );
    await bridge.resetArtistPicture('beyoncé');
    await bridge.refreshArtistPicture(
      artistKey: 'beyoncé',
      artistName: 'Beyoncé',
    );
    await bridge.refreshAllArtistPictures();

    final List<String> names = bridge.calls
        .map((BridgeCall c) => c.name)
        .toList();
    expect(
      names,
      containsAll(<String>[
        'artistPicture',
        'changeArtistPicture',
        'resetArtistPicture',
        'refreshArtistPicture',
        'refreshAllArtistPictures',
      ]),
    );
  });

  test(
    'fake link preview serves the fixture and throws the scripted error',
    () async {
      bridge.linkImportPreview = const RemotePlaylistPreview(
        source: LinkImportSource.spotify,
        name: 'Road Trip',
        matched: <MatchedRemoteTrack>[
          MatchedRemoteTrack(
            remoteTitle: 'Song One',
            remoteArtist: 'Artist A',
            localTrackId: '/m/a1.flac',
            localTitle: 'Song One',
            localArtist: 'Artist A',
          ),
        ],
        unmatched: <UnmatchedRemoteTrack>[
          UnmatchedRemoteTrack(
            title: 'Gone',
            artist: 'Someone',
            album: 'Elsewhere',
          ),
        ],
      );

      final RemotePlaylistPreview preview = await bridge
          .previewPlaylistLinkImport('https://open.spotify.com/playlist/abc');
      expect(preview.name, 'Road Trip');
      expect(preview.source.label, 'Spotify');
      expect(preview.matchedCount, 1);
      expect(preview.unmatchedCount, 1);
      expect(preview.matchedTrackIds, <String>['/m/a1.flac']);

      await bridge.createPlaylistFromLinkImport(
        name: preview.name,
        trackIds: preview.matchedTrackIds,
      );
      expect(
        bridge.calls
            .firstWhere(
              (BridgeCall c) => c.name == 'createPlaylistFromLinkImport',
            )
            .argument,
        'Road Trip',
      );

      bridge.linkImportError = StateError('not a playlist link');
      await expectLater(
        bridge.previewPlaylistLinkImport('nope'),
        throwsStateError,
      );
    },
  );
}
