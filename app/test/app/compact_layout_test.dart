/// Compact layout sweep (WP6.5): every main Compact surface must lay out at
/// 390×844 and 360×800 at 100% and 200% text scale with zero overflow.
library;

import 'dart:convert';

import 'package:azurose/app/router.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/state/app_language.dart';
import 'package:azurose/features/library/library.dart';
import 'package:azurose/features/player/application/full_player_controller.dart';
import 'package:azurose/features/player/player.dart';
import 'package:azurose/features/player/presentation/widgets/bar/audio_panel.dart';
import 'package:azurose/features/playlists/application/collections_controller.dart';
import 'package:azurose/features/playlists/playlists.dart';
import 'package:azurose/features/search/application/search_controller.dart';
import 'package:azurose/features/search/search.dart';
import 'package:azurose/features/settings/application/settings_catalog_controller.dart';
import 'package:azurose/features/settings/settings.dart';
import 'package:azurose/features/stats/application/stats_controller.dart';
import 'package:azurose/features/stats/stats.dart';
import 'package:azurose_ui/widgets/album_card.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' hide RepeatMode;

import '../features/stats/stats_fixtures.dart';
import '../support/fake_bridge.dart';
import '../support/pump_app.dart';

const Size _s390 = Size(390, 844);
const Size _s360 = Size(360, 800);
const List<Size> _sizes = <Size>[_s390, _s360];
const List<double> _scales = <double>[1.0, 2.0];

const AlbumSummary _album = AlbumSummary(
  key: 'Bloom\u001FAster',
  name: 'Bloom',
  artist: 'Aster',
  year: 2024,
  trackCount: 2,
  durationS: 400,
  artistKey: 'aster',
);

const ArtistSummary _artist = ArtistSummary(
  key: 'aster',
  name: 'Aster',
  albumCount: 1,
  trackCount: 2,
  newestAddedAt: 0,
);

const TrackRow _trackRow = TrackRow(
  key: '/music/aster-one.flac',
  title: 'Aster One',
  artist: 'Aster',
  album: 'Bloom',
  durationS: 200,
  trackNumber: 1,
  discNumber: 1,
  codec: 'FLAC',
  bitsPerSample: 24,
  sampleRate: 96000,
  year: 2024,
  artistKey: 'aster',
);

const TrackRow _trackRowTwo = TrackRow(
  key: '/music/aster-two.flac',
  title: 'Aster Two',
  artist: 'Aster',
  album: 'Bloom',
  durationS: 200,
  trackNumber: 2,
  discNumber: 1,
  codec: 'FLAC',
  bitsPerSample: 24,
  sampleRate: 96000,
  year: 2024,
  artistKey: 'aster',
);

const Track _current = Track(
  key: '/music/aster-one.flac',
  title: 'Aster One',
  artist: 'Aster',
  album: 'Bloom',
  durationS: 200,
  albumKey: 'Bloom\u001FAster',
  artistKey: 'aster',
);

const QueueState _queue = QueueState(
  revision: 1,
  playNextLen: 1,
  sourceLen: 2,
  playNextPos: 0,
  shuffle: false,
  repeat: RepeatMode.off,
  canNext: true,
  canPrevious: true,
  sourceTitle: 'Bloom',
  sourceCursor: 0,
  upcomingSourceStart: 1,
  currentRef: QueueRef(section: QueueSection.source, index: 0),
);

AppSnapshot _playing() => testSnapshot(
  current: _current,
  playing: true,
  durationS: 200,
  albumCount: 1,
  libraryTrackCount: 2,
  queue: _queue,
);

Future<void> _setScale(WidgetTester tester, double scale) async {
  tester.platformDispatcher.textScaleFactorTestValue = scale;
  addTearDown(tester.platformDispatcher.clearTextScaleFactorTestValue);
  await tester.pumpWidget(const SizedBox.shrink());
  await tester.pumpAndSettle();
}

Future<void> _go(WidgetTester tester, String path) async {
  containerOf(tester).read(routerProvider).go(path);
  await tester.pumpAndSettle();
}

Future<void> _expectClean(WidgetTester tester, String label) async {
  final Object? error = tester.takeException();
  if (error is FlutterError) {
    debugPrint('DETAIL $label:\n${error.toStringDeep()}');
  }
  expect(error, isNull, reason: '$label overflowed: $error');
}

void main() {
  testWidgets('compact library screens fit 390/360 at 1x and 2x', (
    WidgetTester tester,
  ) async {
    for (final Size size in _sizes) {
      for (final double scale in _scales) {
        await _setScale(tester, scale);
        await pumpApp(
          tester,
          size: size,
          snapshot: testSnapshot(
            libraryGeneration: 1,
            albumCount: 1,
            libraryTrackCount: 2,
          ),
          albums: const <AlbumSummary>[_album],
          artists: const <ArtistSummary>[_artist],
          libraryTracks: const <TrackRow>[_trackRow, _trackRowTwo],
          albumTracks: <String, List<TrackRow>>{
            _album.key: const <TrackRow>[_trackRow, _trackRowTwo],
          },
          artistTracks: <String, List<TrackRow>>{
            'aster': const <TrackRow>[_trackRow, _trackRowTwo],
          },
        );
        await _go(tester, LibraryRoutes.library);
        expect(find.byType(AlbumCard), findsWidgets);
        await _expectClean(tester, 'library albums ${size.width} @ $scale');

        await _go(tester, LibraryRoutes.libraryTab('artists'));
        await _expectClean(tester, 'library artists ${size.width} @ $scale');

        await _go(tester, LibraryRoutes.libraryTab('tracks'));
        await _expectClean(tester, 'library tracks ${size.width} @ $scale');

        await _go(tester, LibraryRoutes.album(_album.key));
        await _expectClean(tester, 'album detail ${size.width} @ $scale');

        await _go(tester, LibraryRoutes.artist('aster'));
        await _expectClean(tester, 'artist detail ${size.width} @ $scale');
      }
    }
  });

  testWidgets('compact playlists list and detail fit 390/360 at 1x and 2x', (
    WidgetTester tester,
  ) async {
    for (final Size size in _sizes) {
      for (final double scale in _scales) {
        await _setScale(tester, scale);
        final FakeBridge bridge = await pumpApp(
          tester,
          size: size,
          albums: const <AlbumSummary>[_album],
          libraryTracks: const <TrackRow>[_trackRow, _trackRowTwo],
        );
        bridge.playlistTracks[7] = const <TrackRow>[_trackRow, _trackRowTwo];
        bridge.collectionsResult = const CollectionsSnapshot(
          generation: 1,
          liked: <String>['/music/aster-one.flac'],
          playlists: <PlaylistData>[
            PlaylistData(
              id: 7,
              name: 'Road trip',
              trackIds: <String>[
                '/music/aster-one.flac',
                '/music/aster-two.flac',
              ],
            ),
          ],
          smart: <SmartPlaylistData>[
            SmartPlaylistData(
              id: 3,
              name: 'Recently added',
              matchAll: true,
              rules: <SmartRuleData>[
                SmartRuleData(field: 'added', op: 'within', value: '30d'),
              ],
              sort: 'added_desc',
              limit: 50,
            ),
          ],
        );
        await containerOf(tester).read(collectionsProvider.notifier).refresh();
        await tester.pumpAndSettle();
        await _go(tester, PlaylistsRoutes.playlists);
        await _expectClean(tester, 'playlists ${size.width} @ $scale');

        await _go(tester, PlaylistsRoutes.custom(7));
        await _expectClean(tester, 'playlist detail ${size.width} @ $scale');

        bridge.smartPlaylistTracks[3] = const <TrackRow>[_trackRow];
        await _go(tester, PlaylistsRoutes.smart(3));
        await _expectClean(tester, 'smart detail ${size.width} @ $scale');
      }
    }
  });

  testWidgets('compact search results fit 390/360 at 1x and 2x', (
    WidgetTester tester,
  ) async {
    for (final Size size in _sizes) {
      for (final double scale in _scales) {
        await _setScale(tester, scale);
        await pumpApp(
          tester,
          size: size,
          albums: const <AlbumSummary>[_album],
          artists: const <ArtistSummary>[_artist],
          libraryTracks: const <TrackRow>[_trackRow, _trackRowTwo],
          searchPlaylists: const <PlaylistHit>[
            PlaylistHit(id: 7, name: 'Aster Mix', smart: false, trackCount: 2),
          ],
        );
        await _go(tester, SearchRoutes.search);
        containerOf(tester)
            .read(searchControllerProvider.notifier)
            .setQuery('a');
        await tester.pump(const Duration(milliseconds: 300));
        await tester.pumpAndSettle();
        await _expectClean(tester, 'search ${size.width} @ $scale');
      }
    }
  });

  testWidgets('compact stats and ranked lists fit 390/360 at 1x and 2x', (
    WidgetTester tester,
  ) async {
    for (final Size size in _sizes) {
      for (final double scale in _scales) {
        await _setScale(tester, scale);
        final FakeBridge bridge = await pumpApp(
          tester,
          size: size,
          snapshot: testSnapshot(
            libraryGeneration: 1,
            albumCount: 1,
            libraryTrackCount: 2,
          ),
          albums: const <AlbumSummary>[_album],
          artists: const <ArtistSummary>[_artist],
          libraryTracks: const <TrackRow>[_trackRow, _trackRowTwo],
        );
        bridge.listensTotalValue = 340;
        containerOf(tester).read(routerProvider).go(StatsRoutes.stats);
        for (int i = 0; i < 50; i++) {
          await tester.pump(const Duration(milliseconds: 10));
          if (bridge.calls.any((BridgeCall c) => c.name == 'computeRecap')) {
            break;
          }
        }
        bridge.answerLastRecap(fixtureSummary());
        await tester.pumpAndSettle();
        await _expectClean(tester, 'stats overview ${size.width} @ $scale');
        for (final StatsTab tab in <StatsTab>[
          StatsTab.tracks,
          StatsTab.artists,
          StatsTab.albums,
          StatsTab.history,
        ]) {
          containerOf(tester).read(statsControllerProvider.notifier).setTab(tab);
          await tester.pumpAndSettle();
          await _expectClean(
            tester,
            'stats ${tab.name} ${size.width} @ $scale',
          );
        }
      }
    }
  });

  testWidgets('compact settings index and groups fit 390/360 at 1x and 2x', (
    WidgetTester tester,
  ) async {
    for (final Size size in _sizes) {
      for (final double scale in _scales) {
        await _setScale(tester, scale);
        await pumpApp(tester, size: size);
        await _go(tester, SettingsRoutes.settings);
        await _expectClean(tester, 'settings index ${size.width} @ $scale');
        for (final SettingsGroupId group in SettingsGroupId.values) {
          await _go(tester, SettingsRoutes.group(group.slug));
          await _expectClean(
            tester,
            'settings ${group.slug} ${size.width} @ $scale',
          );
        }
      }
    }
  });

  testWidgets('compact player and tabs fit 390/360 at 1x and 2x', (
    WidgetTester tester,
  ) async {
    for (final Size size in _sizes) {
      for (final double scale in _scales) {
        await _setScale(tester, scale);
        await pumpApp(
          tester,
          size: size,
          snapshot: _playing(),
          albums: const <AlbumSummary>[_album],
          albumTracks: <String, List<TrackRow>>{
            _album.key: const <TrackRow>[_trackRow, _trackRowTwo],
          },
        );
        await _expectClean(tester, 'shell music ${size.width} @ $scale');
        await _go(tester, PlayerRoutes.fullPlayer);
        await _expectClean(tester, 'player playing ${size.width} @ $scale');
        for (final FullPlayerTab tab in <FullPlayerTab>[
          FullPlayerTab.upNext,
          FullPlayerTab.lyrics,
          FullPlayerTab.audio,
        ]) {
          containerOf(tester).read(fullPlayerProvider.notifier).selectTab(tab);
          await tester.pumpAndSettle();
          await _expectClean(
            tester,
            'player ${tab.name} ${size.width} @ $scale',
          );
        }
        final Future<void> panel = showAudioPanel(
          tester.element(find.byType(FullPlayerPage)),
        );
        await tester.pumpAndSettle();
        expect(find.byType(AudioPanel), findsOneWidget);
        await _expectClean(tester, 'audio panel ${size.width} @ $scale');
        Navigator.of(tester.element(find.byType(AudioPanel))).pop();
        await tester.pumpAndSettle();
        await panel;
      }
    }
  });

  testWidgets('compact Vietnamese screens fit 360x800 at 2x', (
    WidgetTester tester,
  ) async {
    await _setScale(tester, 2.0);
    final FakeBridge bridge = await pumpApp(
      tester,
      size: _s360,
      snapshot: testSnapshot(
        current: _current,
        playing: true,
        durationS: 200,
        libraryGeneration: 1,
        albumCount: 1,
        libraryTrackCount: 2,
        queue: _queue,
      ),
      uiState: <String, String>{languageUiKey: jsonEncode('vi')},
      albums: const <AlbumSummary>[_album],
      artists: const <ArtistSummary>[_artist],
      libraryTracks: const <TrackRow>[_trackRow, _trackRowTwo],
      albumTracks: <String, List<TrackRow>>{
        _album.key: const <TrackRow>[_trackRow, _trackRowTwo],
      },
      artistTracks: <String, List<TrackRow>>{
        'aster': const <TrackRow>[_trackRow, _trackRowTwo],
      },
      searchPlaylists: const <PlaylistHit>[
        PlaylistHit(id: 7, name: 'Aster Mix', smart: false, trackCount: 2),
      ],
    );
    expect(
      tester.widget<MaterialApp>(find.byType(MaterialApp)).locale,
      const Locale('vi'),
    );

    await _go(tester, LibraryRoutes.library);
    await _expectClean(tester, 'vi library albums');
    await _go(tester, LibraryRoutes.libraryTab('artists'));
    await _expectClean(tester, 'vi library artists');
    await _go(tester, LibraryRoutes.libraryTab('tracks'));
    await _expectClean(tester, 'vi library tracks');
    await _go(tester, LibraryRoutes.album(_album.key));
    await _expectClean(tester, 'vi album detail');
    await _go(tester, LibraryRoutes.artist('aster'));
    await _expectClean(tester, 'vi artist detail');

    bridge.collectionsResult = const CollectionsSnapshot(
      generation: 1,
      liked: <String>['/music/aster-one.flac'],
      playlists: <PlaylistData>[
        PlaylistData(
          id: 7,
          name: 'Road trip',
          trackIds: <String>['/music/aster-one.flac', '/music/aster-two.flac'],
        ),
      ],
      smart: <SmartPlaylistData>[],
    );
    bridge.playlistTracks[7] = const <TrackRow>[_trackRow, _trackRowTwo];
    await containerOf(tester).read(collectionsProvider.notifier).refresh();
    await tester.pumpAndSettle();
    await _go(tester, PlaylistsRoutes.playlists);
    await _expectClean(tester, 'vi playlists');
    await _go(tester, PlaylistsRoutes.custom(7));
    await _expectClean(tester, 'vi playlist detail');

    await _go(tester, SearchRoutes.search);
    containerOf(tester).read(searchControllerProvider.notifier).setQuery('a');
    await tester.pump(const Duration(milliseconds: 300));
    await tester.pumpAndSettle();
    await _expectClean(tester, 'vi search');

    await _go(tester, SettingsRoutes.settings);
    await _expectClean(tester, 'vi settings index');
    for (final SettingsGroupId group in SettingsGroupId.values) {
      await _go(tester, SettingsRoutes.group(group.slug));
      await _expectClean(tester, 'vi settings ${group.slug}');
    }

    await _go(tester, PlayerRoutes.fullPlayer);
    await _expectClean(tester, 'vi player playing');
    for (final FullPlayerTab tab in <FullPlayerTab>[
      FullPlayerTab.upNext,
      FullPlayerTab.lyrics,
      FullPlayerTab.audio,
    ]) {
      containerOf(tester).read(fullPlayerProvider.notifier).selectTab(tab);
      await tester.pumpAndSettle();
      await _expectClean(tester, 'vi player ${tab.name}');
    }
    final Future<void> panel = showAudioPanel(
      tester.element(find.byType(FullPlayerPage)),
    );
    await tester.pumpAndSettle();
    expect(find.byType(AudioPanel), findsOneWidget);
    await _expectClean(tester, 'vi audio panel');
    Navigator.of(tester.element(find.byType(AudioPanel))).pop();
    await tester.pumpAndSettle();
    await panel;
  });
}
