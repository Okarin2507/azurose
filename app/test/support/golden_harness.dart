/// Shared golden harness (WP4.5).
///
/// Golden tests run on Linux only, at a fixed device pixel ratio of 1.0, with the real bundled
/// fonts loaded: without them Flutter falls back to Ahem and every label is a box. Fonts, sizes
/// and fake bridge data are all fixed, so a golden never depends on the developer's display,
/// font configuration, clock or library.
///
/// Regenerate with `flutter test --update-goldens --tags golden` from `app/` (or
/// `packages/azurose_ui/`), then review the PNGs before committing them.
library;

import 'dart:convert';
import 'dart:io';

import 'package:azurose/app/app.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/bridge/api/bridge_provider.dart';
import 'package:flutter/services.dart';
// Hide the animation RepeatMode enum; the bridge model's is meant here.
import 'package:flutter/widgets.dart' hide RepeatMode;
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';

import 'fake_bridge.dart';
import 'pump_app.dart';

/// The primary desktop size: the owner runs the app maximized on 1920×1080 monitors, and the
/// headless shot harness runs at the same size.
const Size desktopSize = Size(1920, 1080);

/// A smaller desktop, still in the large class (extended rail).
const Size largeSize = Size(1440, 900);

/// The medium class: a labelled rail, single-pane grid.
const Size mediumSize = Size(800, 900);

/// The compact class: bottom navigation and the mini player.
const Size compactSize = Size(400, 800);

/// Albums used by every golden. Names are short enough for the cards at compact width, keys use
/// the engine's U+001F separator, and no cover path is set (covers arrive in P5, and a file path
/// would make the golden depend on the filesystem).
const List<AlbumSummary> goldenAlbums = <AlbumSummary>[
  AlbumSummary(
    key: 'Afterglow\u001FThe Lanterns',
    name: 'Afterglow',
    artist: 'The Lanterns',
    artistKey: 'the lanterns',
    year: 2021,
    trackCount: 6,
    durationS: 1520,
    quality: 'FLAC / 24BIT / 96KHZ',
  ),
  AlbumSummary(
    key: 'Blue Hour\u001FMira Vale',
    name: 'Blue Hour',
    artist: 'Mira Vale',
    artistKey: 'mira vale',
    year: 2019,
    trackCount: 4,
    durationS: 1080,
    quality: 'FLAC / 16BIT / 44.1KHZ',
  ),
  AlbumSummary(
    key: 'Coastlines\u001FNorthern Drift',
    name: 'Coastlines',
    artist: 'Northern Drift',
    artistKey: 'northern drift',
    year: 2023,
    trackCount: 5,
    durationS: 1310,
    quality: 'MP3',
  ),
  AlbumSummary(
    key: 'Dusk Parade\u001FThe Paper Kites',
    name: 'Dusk Parade',
    artist: 'The Paper Kites',
    artistKey: 'the paper kites',
    year: 2018,
    trackCount: 3,
    durationS: 840,
    quality: 'FLAC / 24BIT / 48KHZ',
  ),
  AlbumSummary(
    key: 'Ember\u001FSolstice',
    name: 'Ember',
    artist: 'Solstice',
    artistKey: 'solstice',
    year: 2022,
    trackCount: 7,
    durationS: 1880,
    quality: 'FLAC / 16BIT / 44.1KHZ',
  ),
  AlbumSummary(
    key: 'Fathom\u001FMarina Reef',
    name: 'Fathom',
    artist: 'Marina Reef',
    artistKey: 'marina reef',
    year: 2020,
    trackCount: 4,
    durationS: 990,
    quality: 'AAC',
  ),
  AlbumSummary(
    key: 'Glasshouse\u001FAda Fern',
    name: 'Glasshouse',
    artist: 'Ada Fern',
    artistKey: 'ada fern',
    year: 2017,
    trackCount: 5,
    durationS: 1200,
    quality: 'FLAC / 16BIT / 44.1KHZ',
  ),
  AlbumSummary(
    key: 'Harbour Lights\u001FThe Quays',
    name: 'Harbour Lights',
    artist: 'The Quays',
    artistKey: 'the quays',
    year: 2016,
    trackCount: 4,
    durationS: 1050,
    quality: 'FLAC / 24BIT / 96KHZ',
  ),
];

/// The first album's rows, for the detail-page golden.
const List<TrackRow> goldenTracks = <TrackRow>[
  TrackRow(
    key: '/music/afterglow/01-first-light.flac',
    title: 'First Light',
    artist: 'The Lanterns',
    artistKey: 'the lanterns',
    album: 'Afterglow',
    durationS: 232,
    trackNumber: 1,
    discNumber: 1,
    codec: 'FLAC',
    bitsPerSample: 24,
    sampleRate: 96000,
  ),
  TrackRow(
    key: '/music/afterglow/02-paper-moon.flac',
    title: 'Paper Moon',
    artist: 'The Lanterns',
    artistKey: 'the lanterns',
    album: 'Afterglow',
    durationS: 258,
    trackNumber: 2,
    discNumber: 1,
    codec: 'FLAC',
    bitsPerSample: 24,
    sampleRate: 96000,
  ),
  TrackRow(
    key: '/music/afterglow/03-slow-tide.flac',
    title: 'Slow Tide',
    artist: 'The Lanterns',
    artistKey: 'the lanterns',
    album: 'Afterglow',
    durationS: 244,
    trackNumber: 3,
    discNumber: 1,
    codec: 'FLAC',
    bitsPerSample: 24,
    sampleRate: 96000,
  ),
  TrackRow(
    key: '/music/afterglow/04-harbour-road.flac',
    title: 'Harbour Road',
    artist: 'The Lanterns',
    artistKey: 'the lanterns',
    album: 'Afterglow',
    durationS: 301,
    trackNumber: 4,
    discNumber: 1,
    codec: 'FLAC',
    bitsPerSample: 24,
    sampleRate: 96000,
  ),
  TrackRow(
    key: '/music/afterglow/05-night-bus.flac',
    title: 'Night Bus',
    artist: 'The Lanterns',
    artistKey: 'the lanterns',
    album: 'Afterglow',
    durationS: 268,
    trackNumber: 5,
    discNumber: 1,
    codec: 'FLAC',
    bitsPerSample: 24,
    sampleRate: 96000,
  ),
  TrackRow(
    key: '/music/afterglow/06-afterglow.flac',
    title: 'Afterglow',
    artist: 'The Lanterns',
    artistKey: 'the lanterns',
    album: 'Afterglow',
    durationS: 217,
    trackNumber: 6,
    discNumber: 1,
    codec: 'FLAC',
    bitsPerSample: 24,
    sampleRate: 96000,
  ),
];

/// The fake track lists, keyed by album key.
final Map<String, List<TrackRow>> goldenAlbumTracks = <String, List<TrackRow>>{
  goldenAlbums.first.key: goldenTracks,
};

/// The artists of [goldenAlbums], keyed by the folded (lowercase) name.
const List<ArtistSummary> goldenArtists = <ArtistSummary>[
  ArtistSummary(
    key: 'the lanterns',
    name: 'The Lanterns',
    albumCount: 1,
    trackCount: 6,
    newestAddedAt: 0,
  ),
  ArtistSummary(
    key: 'mira vale',
    name: 'Mira Vale',
    albumCount: 1,
    trackCount: 4,
    newestAddedAt: 0,
  ),
  ArtistSummary(
    key: 'northern drift',
    name: 'Northern Drift',
    albumCount: 1,
    trackCount: 5,
    newestAddedAt: 0,
  ),
  ArtistSummary(
    key: 'ada fern',
    name: 'Ada Fern',
    albumCount: 1,
    trackCount: 5,
    newestAddedAt: 0,
  ),
];

/// Per-artist rows for the artist goldens (most-played lists).
final Map<String, List<TrackRow>> goldenArtistTracks = <String, List<TrackRow>>{
  'the lanterns': goldenTracks,
  'mira vale': <TrackRow>[
    const TrackRow(
      key: '/music/blue-hour/01-coast-light.flac',
      title: 'Coast Light',
      artist: 'Mira Vale',
      album: 'Blue Hour',
      durationS: 214,
      trackNumber: 1,
      discNumber: 1,
      codec: 'FLAC',
      bitsPerSample: 16,
      sampleRate: 44100,
    ),
    const TrackRow(
      key: '/music/blue-hour/02-half-past-six.flac',
      title: 'Half Past Six',
      artist: 'Mira Vale',
      album: 'Blue Hour',
      durationS: 187,
      trackNumber: 2,
      discNumber: 1,
      codec: 'FLAC',
      bitsPerSample: 16,
      sampleRate: 44100,
    ),
  ],
  'northern drift': <TrackRow>[
    const TrackRow(
      key: '/music/coastlines/01-ebb.flac',
      title: 'Ebb',
      artist: 'Northern Drift',
      album: 'Coastlines',
      durationS: 198,
      trackNumber: 1,
      discNumber: 1,
      codec: 'MP3',
    ),
  ],
  'ada fern': <TrackRow>[
    const TrackRow(
      key: '/music/glasshouse/01-hothouse.flac',
      title: 'Hothouse',
      artist: 'Ada Fern',
      album: 'Glasshouse',
      durationS: 221,
      trackNumber: 1,
      discNumber: 1,
      codec: 'FLAC',
      bitsPerSample: 16,
      sampleRate: 44100,
    ),
    const TrackRow(
      key: '/music/glasshouse/02-fernhouse.flac',
      title: 'Fernhouse',
      artist: 'Ada Fern',
      album: 'Glasshouse',
      durationS: 176,
      trackNumber: 2,
      discNumber: 1,
      codec: 'FLAC',
      bitsPerSample: 16,
      sampleRate: 44100,
    ),
  ],
};

/// Library-wide rows for the Tracks tab golden (the first album's tracks).
final List<TrackRow> goldenLibraryTracks = goldenTracks;

/// The golden queue: a 6-track source at its first track, next available.
const QueueState goldenQueue = QueueState(
  revision: 1,
  playNextLen: 0,
  sourceLen: 6,
  playNextPos: 0,
  shuffle: false,
  repeat: RepeatMode.off,
  canNext: true,
  canPrevious: false,
);

/// A playing snapshot: the player bar shows a real track at 17 % progress.
AppSnapshot goldenPlayingSnapshot() => testSnapshot(
  current: const Track(
    key: '/music/afterglow/01-first-light.flac',
    title: 'First Light',
    artist: 'The Lanterns',
    album: 'Afterglow',
    durationS: 232,
  ),
  playing: true,
  positionS: 40,
  durationS: 232,
  libraryGeneration: 1,
  albumCount: goldenAlbums.length,
  queue: goldenQueue,
);

/// The same track, paused.
AppSnapshot goldenPausedSnapshot() => testSnapshot(
  current: const Track(
    key: '/music/afterglow/01-first-light.flac',
    title: 'First Light',
    artist: 'The Lanterns',
    album: 'Afterglow',
    durationS: 232,
  ),
  playing: false,
  positionS: 40,
  durationS: 232,
  libraryGeneration: 1,
  albumCount: goldenAlbums.length,
  queue: goldenQueue,
);

/// A loaded, non-empty library without a current track.
AppSnapshot goldenLibrarySnapshot() =>
    testSnapshot(libraryGeneration: 1, albumCount: goldenAlbums.length);

/// The result of [pumpGoldenApp]: the fake bridge and the screenshot boundary's key.
final class GoldenApp {
  const GoldenApp({required this.bridge, required this.boundaryKey});

  final FakeBridge bridge;
  final GlobalKey boundaryKey;

  /// Settles and compares the whole app against `test/goldens/<path>`.
  Future<void> expectGolden(WidgetTester tester, String path) async {
    await tester.pumpAndSettle();
    await expectLater(find.byKey(boundaryKey), matchesGoldenFile(path));
  }
}

/// Loads the app's real fonts once per test file: Roboto (400/500) and the Material Symbols
/// Rounded subset from `packages/azurose_ui`, plus Flutter's Material Icons font for the few
/// built-in icons official widgets draw (the search field's magnifier).
Future<void> loadGoldenFonts() async {
  TestWidgetsFlutterBinding.ensureInitialized();
  final Directory ui = _packageRoot('azurose_ui');
  await _loadFamily('packages/azurose_ui/Roboto', <File>[
    File('${ui.path}/fonts/roboto/Roboto-Regular.ttf'),
    File('${ui.path}/fonts/roboto/Roboto-Medium.ttf'),
  ]);
  await _loadFamily('packages/azurose_ui/MaterialSymbolsRounded', <File>[
    File('${ui.path}/fonts/material_symbols/MaterialSymbolsRounded.ttf'),
  ]);
  final File? materialIcons = _materialIconsFont();
  if (materialIcons != null) {
    await _loadFamily('MaterialIcons', <File>[materialIcons]);
  }
}

Future<void> _loadFamily(String family, List<File> files) async {
  final FontLoader loader = FontLoader(family);
  for (final File file in files) {
    final Uint8List bytes = await file.readAsBytes();
    loader.addFont(Future<ByteData>.value(ByteData.sublistView(bytes)));
  }
  await loader.load();
}

/// Pumps the real app at [size] inside a screenshot boundary, with fixed fonts and a fake bridge.
Future<GoldenApp> pumpGoldenApp(
  WidgetTester tester, {
  required Size size,
  AppSnapshot? snapshot,
  List<AlbumSummary> albums = const <AlbumSummary>[],
  List<ArtistSummary> artists = const <ArtistSummary>[],
  List<TrackRow> libraryTracks = const <TrackRow>[],
  Map<String, List<TrackRow>> albumTracks = const <String, List<TrackRow>>{},
  Map<String, List<TrackRow>> artistTracks = const <String, List<TrackRow>>{},
  List<PlaylistHit> searchPlaylists = const <PlaylistHit>[],
  ThemeSetup theme = testTheme,
  Map<int, RecapSummary> recapSummaries = const <int, RecapSummary>{},
  int listensTotal = 0,
  AppSettings? appSettings,
  Map<String, String> uiState = const <String, String>{},
}) async {
  final FakeBridge bridge = FakeBridge(
    currentSnapshot: snapshot ?? testSnapshot(),
    albums: albums,
    artists: artists,
    libraryTracks: libraryTracks,
    albumTracks: albumTracks,
    artistTracks: artistTracks,
    searchPlaylists: searchPlaylists,
  );
  bridge.recapSummaries.addAll(recapSummaries);
  bridge.listensTotalValue = listensTotal;
  bridge.uiStateStore.addAll(uiState);
  if (appSettings != null) {
    bridge.appSettings = appSettings;
  }
  addTearDown(bridge.dispose);
  final GlobalKey boundaryKey = await pumpInBoundary(
    tester,
    size: size,
    child: ProviderScope(
      overrides: [
        bridgeProvider.overrideWithValue(bridge),
        bridgeInfoProvider.overrideWithValue(testBridgeInfo),
      ],
      child: AzuroseApp(themeSetup: theme),
    ),
  );
  return GoldenApp(bridge: bridge, boundaryKey: boundaryKey);
}

/// Pumps [child] at [size] in one RepaintBoundary and settles; returns the boundary's key.
Future<GlobalKey> pumpInBoundary(
  WidgetTester tester, {
  required Size size,
  required Widget child,
}) async {
  tester.view.devicePixelRatio = 1;
  tester.view.physicalSize = size;
  addTearDown(tester.view.reset);
  // A focused text field's blinking cursor would make goldens depend on the clock.
  EditableText.debugDeterministicCursor = true;
  addTearDown(() => EditableText.debugDeterministicCursor = false);

  final GlobalKey boundaryKey = GlobalKey(debugLabel: 'golden');
  await tester.pumpWidget(RepaintBoundary(key: boundaryKey, child: child));
  await tester.pumpAndSettle();
  return boundaryKey;
}

/// Compares the boundary [key] against `test/goldens/<path>` from a test under `test/goldens/`.
Future<void> expectGolden(
  WidgetTester tester,
  GlobalKey key,
  String path,
) async {
  await tester.pumpAndSettle();
  await expectLater(find.byKey(key), matchesGoldenFile(path));
}

/// Resolves a package root from the test process's package config, with a walk-up fallback.
Directory _packageRoot(String name) {
  for (final String argument in Platform.executableArguments) {
    const String prefix = '--packages=';
    if (!argument.startsWith(prefix)) {
      continue;
    }
    final File config = File(argument.substring(prefix.length));
    if (!config.existsSync()) {
      continue;
    }
    final Map<String, dynamic> document =
        jsonDecode(config.readAsStringSync()) as Map<String, dynamic>;
    for (final dynamic entry in document['packages'] as List<dynamic>) {
      final Map<String, dynamic> package = entry as Map<String, dynamic>;
      if (package['name'] != name) {
        continue;
      }
      final Directory root = Directory.fromUri(
        config.absolute.uri.resolve(package['rootUri'] as String),
      );
      if (root.existsSync()) {
        return root;
      }
    }
  }
  Directory directory = Directory.current.absolute;
  while (true) {
    for (final String candidate in <String>[
      '${directory.path}/packages/$name',
      '${directory.path}/$name',
    ]) {
      if (File('$candidate/pubspec.yaml').existsSync()) {
        return Directory(candidate);
      }
    }
    final Directory parent = directory.parent;
    if (parent.path == directory.path) {
      throw StateError(
        'Cannot find the $name package root from ${directory.path}',
      );
    }
    directory = parent;
  }
}

/// Flutter's Material Icons font, for built-in official-widget icons in tests.
File? _materialIconsFont() {
  final String? flutterRoot = Platform.environment['FLUTTER_ROOT'];
  if (flutterRoot != null) {
    final File candidate = File(
      '$flutterRoot/bin/cache/artifacts/material_fonts/MaterialIcons-Regular.otf',
    );
    if (candidate.existsSync()) {
      return candidate;
    }
  }
  Directory directory = File(Platform.resolvedExecutable).parent;
  for (int i = 0; i < 8; i++) {
    final File candidate = File(
      '${directory.path}/bin/cache/artifacts/material_fonts/MaterialIcons-Regular.otf',
    );
    if (candidate.existsSync()) {
      return candidate;
    }
    final Directory parent = directory.parent;
    if (parent.path == directory.path) {
      break;
    }
    directory = parent;
  }
  return null;
}
