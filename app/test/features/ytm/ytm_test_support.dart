/// Shared synthetic YouTube Music fixtures and helpers for the WP10.2c tests.
library;

import 'package:azurose/app/router.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/platform/capabilities.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/misc.dart' show Override;
import 'package:flutter_test/flutter_test.dart';

import '../../support/fake_bridge.dart';
import '../../support/pump_app.dart';

const YtmTrack ytmTrack1 = YtmTrack(
  videoId: 'dQw4w9WgXcQ',
  title: 'First Song',
  artist: 'Artist A',
  album: 'Album One',
  durationS: 201,
  artistBrowseId: 'UC_artist_a',
  albumBrowseId: 'MPREb_album_one',
);

const YtmTrack ytmTrack2 = YtmTrack(
  videoId: 'aBcDeFgHiJk',
  title: 'Second Song',
  artist: 'Artist A',
  album: 'Album One',
  durationS: 185,
  artistBrowseId: 'UC_artist_a',
  albumBrowseId: 'MPREb_album_one',
);

const YtmTrack ytmTrack3 = YtmTrack(
  videoId: 'zYxWvUtSrQp',
  title: 'Third Song',
  artist: 'Artist B',
  album: 'Album Two',
  durationS: 222,
);

const YtmAlbumCard ytmAlbumCard = YtmAlbumCard(
  browseId: 'MPREb_album_one',
  title: 'Album One',
  artist: 'Artist A',
  year: '2024',
);

const YtmPlaylistCard ytmPlaylistCard = YtmPlaylistCard(
  browseId: 'VLPL123',
  title: 'Mix Playlist',
  subtitle: '50 songs',
);

const YtmArtistCard ytmArtistCard = YtmArtistCard(
  browseId: 'UC_artist_a',
  name: 'Artist A',
  subtitle: '1.2M subscribers',
);

const YtmFeed ytmHomeFeed = YtmFeed(
  shelves: <YtmShelf>[
    YtmShelf(
      title: 'Made for you',
      items: <YtmShelfItem>[
        YtmShelfItem(kind: YtmShelfItemKind.track, track: ytmTrack1),
        YtmShelfItem(kind: YtmShelfItemKind.album, album: ytmAlbumCard),
        YtmShelfItem(kind: YtmShelfItemKind.artist, artist: ytmArtistCard),
        YtmShelfItem(
          kind: YtmShelfItemKind.playlist,
          playlist: ytmPlaylistCard,
        ),
      ],
    ),
  ],
);

const YtmFeed ytmExploreFeed = YtmFeed(
  shelves: <YtmShelf>[
    YtmShelf(
      title: 'Explore shelf',
      items: <YtmShelfItem>[
        YtmShelfItem(kind: YtmShelfItemKind.track, track: ytmTrack2),
        YtmShelfItem(kind: YtmShelfItemKind.album, album: ytmAlbumCard),
      ],
    ),
  ],
);

const YtmLibrary ytmLibraryFixture = YtmLibrary(
  playlists: <YtmPlaylistCard>[ytmPlaylistCard],
  albums: <YtmAlbumCard>[ytmAlbumCard],
  artists: <YtmArtistCard>[ytmArtistCard],
  likedSongs: <YtmTrack>[ytmTrack1, ytmTrack2],
);

const YtmCollectionDetail ytmAlbumDetail = YtmCollectionDetail(
  browseId: 'MPREb_album_one',
  title: 'Album One',
  subtitle: 'Artist A',
  description: 'An album description',
  year: '2024',
  isAlbum: true,
  artistBrowseId: 'UC_artist_a',
  tracks: <YtmTrack>[ytmTrack1, ytmTrack2],
);

const YtmCollectionDetail ytmPlaylistDetail = YtmCollectionDetail(
  browseId: 'VLPL123',
  title: 'Mix Playlist',
  subtitle: 'Artist A',
  description: 'A playlist description',
  isAlbum: false,
  tracks: <YtmTrack>[ytmTrack1, ytmTrack2],
  continuation: 'playlist-more',
);

const YtmArtistDetail ytmArtistDetail = YtmArtistDetail(
  browseId: 'UC_artist_a',
  name: 'Artist A',
  description: 'An artist biography',
  subscribers: '1.2M subscribers',
  songs: <YtmTrack>[ytmTrack1, ytmTrack2],
  albums: <YtmAlbumCard>[ytmAlbumCard],
  singles: <YtmAlbumCard>[
    YtmAlbumCard(
      browseId: 'MPREs_single',
      title: 'Single One',
      artist: 'Artist A',
      year: '2023',
    ),
  ],
);

const YtmSearchResults ytmSearchFixture = YtmSearchResults(
  tracks: <YtmTrack>[ytmTrack1, ytmTrack2],
  albums: <YtmAlbumCard>[ytmAlbumCard],
  artists: <YtmArtistCard>[ytmArtistCard],
  playlists: <YtmPlaylistCard>[ytmPlaylistCard],
);

/// Pumps the real app with YTM enabled/compiled, configures the fake, then
/// navigates to `/ytm` and settles.
Future<FakeBridge> pumpYtm(
  WidgetTester tester, {
  Size size = const Size(1920, 1080),
  double devicePixelRatio = 1,
  bool signedIn = false,
  String? accountName = 'Listener',
  String? needsReauth,
  AppSettings? settings,
  AppSnapshot? snapshot,
  PlatformCapabilities? capabilities,
  Map<String, String> uiState = const <String, String>{},
  List<Override> overrides = const <Override>[],
  void Function(FakeBridge bridge)? configure,
  String location = '/ytm',
}) async {
  final AppSettings effectiveSettings = (settings ?? AppSettings.defaults())
      .copyWith(ytmEnabled: true);
  final AppSnapshot effectiveSnapshot =
      snapshot ??
      testSnapshot(
        ytmCompiled: true,
        ytmAuth: YtmAuthState(
          signedIn: signedIn,
          accountName: signedIn ? accountName : null,
          needsReauth: needsReauth,
          authEpoch: signedIn || needsReauth != null ? 2 : 1,
        ),
      );
  final FakeBridge bridge = await pumpApp(
    tester,
    size: size,
    devicePixelRatio: devicePixelRatio,
    snapshot: effectiveSnapshot,
    settings: effectiveSettings,
    uiState: uiState,
    overrides: overrides,
    capabilities: capabilities,
  );
  configure?.call(bridge);
  containerOf(tester).read(routerProvider).go(location);
  await tester.pumpAndSettle();
  return bridge;
}
