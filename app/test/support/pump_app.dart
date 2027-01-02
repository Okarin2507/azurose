/// Shared widget-test harness: the real app against a [FakeBridge].
library;

import 'dart:async';

import 'package:azurose/app/app.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/bridge/api/bridge_provider.dart';
import 'package:azurose/core/platform/capabilities.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_riverpod/misc.dart' show Override;
import 'package:flutter_test/flutter_test.dart';

import 'fake_bridge.dart';

/// A fixed seed and light scheme; the shell tests do not exercise theming.
const ThemeSetup testTheme = ThemeSetup(
  seed: 0x6750A4,
  accentFromCover: false,
  colorScheme: ColorSchemePreference.light,
);

/// The same seed in the dark scheme, for the golden tests.
const ThemeSetup testThemeDark = ThemeSetup(
  seed: 0x6750A4,
  accentFromCover: false,
  colorScheme: ColorSchemePreference.dark,
);

/// One 4-minute track.
const Track testTrack = Track(
  key: '/music/one.flac',
  title: 'One',
  artist: 'Artist',
  album: 'Album',
  durationS: 240,
);

/// The album the grid tests show.
const AlbumSummary testAlbum = AlbumSummary(
  key: 'Album\u001FArtist',
  name: 'Album',
  artist: 'Artist',
  year: 2020,
  trackCount: 2,
  durationS: 240,
);

/// A track row of [testAlbum].
const TrackRow testTrackRow = TrackRow(
  key: '/music/one.flac',
  title: 'One',
  artist: 'Artist',
  album: 'Album',
  durationS: 240,
  trackNumber: 1,
  discNumber: 1,
);

/// Pumps the real app at [size] against a fresh fake bridge.
Future<FakeBridge> pumpApp(
  WidgetTester tester, {
  required Size size,
  AppSnapshot? snapshot,
  List<AlbumSummary> albums = const <AlbumSummary>[],
  List<ArtistSummary> artists = const <ArtistSummary>[],
  List<TrackRow> libraryTracks = const <TrackRow>[],
  Map<String, List<TrackRow>> albumTracks = const <String, List<TrackRow>>{},
  Map<String, List<TrackRow>> artistTracks = const <String, List<TrackRow>>{},
  Set<String> likedTrackKeys = const <String>{},
  List<PlaylistHit> searchPlaylists = const <PlaylistHit>[],
  ThemeSetup theme = testTheme,
  bool startsStopped = false,
  Map<String, String> uiState = const <String, String>{},
  bool hangEvents = false,
  Completer<Map<String, String>>? uiStateGate,
  PlatformCapabilities? capabilities,
  AppSettings? settings,
  double devicePixelRatio = 1,
  List<Override> overrides = const <Override>[],
}) async {
  tester.view.devicePixelRatio = devicePixelRatio;
  tester.view.physicalSize = size * devicePixelRatio;
  addTearDown(tester.view.reset);

  final FakeBridge bridge = FakeBridge(
    currentSnapshot: snapshot ?? testSnapshot(),
    albums: albums,
    artists: artists,
    libraryTracks: libraryTracks,
    albumTracks: albumTracks,
    artistTracks: artistTracks,
    likedTrackKeys: likedTrackKeys,
    searchPlaylists: searchPlaylists,
    startsStopped: startsStopped,
  );
  bridge.uiStateStore.addAll(uiState);
  if (settings != null) {
    bridge.appSettings = settings;
  }
  bridge.hangEvents = hangEvents;
  bridge.uiStateGate = uiStateGate;
  addTearDown(bridge.dispose);
  await tester.pumpWidget(
    ProviderScope(
      overrides: [
        bridgeProvider.overrideWithValue(bridge),
        bridgeInfoProvider.overrideWithValue(testBridgeInfo),
        if (capabilities != null)
          capabilitiesProvider.overrideWithValue(capabilities),
        ...overrides,
      ],
      child: AzuroseApp(themeSetup: theme),
    ),
  );
  await tester.pumpAndSettle();
  return bridge;
}

/// The provider container behind the running app.
ProviderContainer containerOf(WidgetTester tester) =>
    ProviderScope.containerOf(tester.element(find.byType(AzuroseApp)));
