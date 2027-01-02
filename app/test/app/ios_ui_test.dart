/// WP9.7 iOS Flutter UI checks: platform capabilities and AVFoundation format
/// policy, Cupertino back-swipe transitions inside the Material 3 Expressive UI,
/// iPhone/iPad safe areas at 1×/2× text scale, iOS unsupported-format rows,
/// YTM hiding with `ytmCompiled == false`, and the iOS platform-channel flows
/// for onboarding and Settings → Library.
@TestOn('vm')
library;

import 'dart:async';

import 'package:azurose/app/app_theme.dart'
    show AnimationsAwarePageTransitionsBuilder;
import 'package:azurose/app/router.dart';
import 'package:azurose/core/actions/action_targets.dart';
import 'package:azurose/core/actions/catalogue_commands.dart';
import 'package:azurose/core/actions/queue_actions.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/bridge/frb/frb_bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations_en.dart';
import 'package:azurose/core/platform/capabilities.dart';
import 'package:azurose/core/platform/ios_platform.dart';
import 'package:azurose/features/library/application/library_selection_controller.dart';
import 'package:azurose/features/library/library.dart';
import 'package:azurose/features/library/presentation/widgets/artist_track_row.dart';
import 'package:azurose/features/onboarding/onboarding.dart';
import 'package:azurose/features/player/application/full_player_controller.dart';
import 'package:azurose/features/player/player.dart';
import 'package:azurose/features/player/presentation/widgets/bar/desktop_player_bar.dart';
import 'package:azurose/features/player/presentation/widgets/bar/mini_player.dart';
import 'package:azurose/features/playlists/application/collections_controller.dart';
import 'package:azurose/features/playlists/playlists.dart';
import 'package:azurose/features/search/application/search_controller.dart';
import 'package:azurose/features/search/presentation/widgets/search_track_tile.dart';
import 'package:azurose/features/search/search.dart';
import 'package:azurose/features/settings/application/settings_row_text_controller.dart';
import 'package:azurose/features/settings/settings.dart';
import 'package:azurose/features/stats/application/stats_controller.dart';
import 'package:azurose/features/stats/stats.dart';
import 'package:azurose/features/ytm/presentation/widgets/ytm_sign_in_dialog.dart';
import 'package:azurose_ui/widgets/action_menu.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated.dart'
    show ExternalLibrary;
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' hide RepeatMode;

import '../features/stats/stats_fixtures.dart';
import '../support/fake_bridge.dart';
import '../support/pump_app.dart';

const PlatformCapabilities _ios = PlatformCapabilities(HostOs.ios);
const PlatformCapabilities _android = PlatformCapabilities(HostOs.android);
const PlatformCapabilities _linux = PlatformCapabilities(HostOs.linux);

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

const TrackRow _flac = TrackRow(
  key: 'root:music/aster-one.flac',
  title: 'Aster One',
  artist: 'Aster',
  album: 'Bloom',
  durationS: 200,
  trackNumber: 1,
  discNumber: 1,
  codec: 'FLAC',
  quality: 'FLAC 24/96',
  bitsPerSample: 24,
  sampleRate: 96000,
  year: 2024,
  artistKey: 'aster',
);

const TrackRow _ape = TrackRow(
  key: 'root:music/lossy-two.ape',
  title: 'Lossy Two',
  artist: 'Aster',
  album: 'Bloom',
  durationS: 200,
  trackNumber: 2,
  discNumber: 1,
  codec: 'APE',
  quality: 'APE',
  year: 2024,
  artistKey: 'aster',
);

const TrackRow _wavpackNoExtension = TrackRow(
  key: 'root:music/three',
  title: 'WavPack Three',
  artist: 'Aster',
  album: 'Bloom',
  durationS: 200,
  trackNumber: 3,
  discNumber: 1,
  codec: 'WavPack',
  quality: 'WavPack 24/96',
  year: 2024,
  artistKey: 'aster',
);

AppSnapshot _playing() => testSnapshot(
  current: const Track(
    key: 'root:music/aster-one.flac',
    title: 'Aster One',
    artist: 'Aster',
    album: 'Bloom',
    durationS: 200,
  ),
  playing: true,
  durationS: 200,
  albumCount: 1,
  libraryTrackCount: 2,
);

/// Installs the iOS target-platform override and resets it after the test.
void _useIosTargetPlatform(WidgetTester tester) {
  debugDefaultTargetPlatformOverride = TargetPlatform.iOS;
  addTearDown(() => debugDefaultTargetPlatformOverride = null);
}

/// A mutable fake for the `dev.okarin.azurose/platform` iOS method channel.
final class _IosPlatformCalls {
  final List<MethodCall> calls = <MethodCall>[];
  Map<String, Object?> responses = <String, Object?>{
    'ensureEngine': true,
    'pickIosMusicFolders': <String>['root:bookmarked-music'],
    'pickIosMusicFiles': <String>[
      '/var/mobile/Containers/Data/Application/Azurose/Documents/song.flac',
    ],
    'iosAccessibleRoots': <String>['root:documents', 'root:bookmarked-music'],
    'iosDiagnosticsLog':
        '--- Azurose 1.0.0 (1)\nsigning: profile made for this bundle ID\n',
  };

  /// Method names that throw instead of returning a response.
  final Map<String, Object> errors = <String, Object>{};

  void install(WidgetTester tester) {
    tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(
      IosPlatform.channel,
      (MethodCall call) async {
        calls.add(call);
        final Object? error = errors[call.method];
        if (error != null) {
          throw error;
        }
        return responses[call.method];
      },
    );
    addTearDown(
      () => tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(
        IosPlatform.channel,
        null,
      ),
    );
  }

  List<String> get methods =>
      calls.map((MethodCall call) => call.method).toList(growable: false);
}

Future<void> _go(WidgetTester tester, String path) async {
  containerOf(tester).read(routerProvider).go(path);
  await tester.pumpAndSettle();
}

Future<void> _setScale(WidgetTester tester, double scale) async {
  tester.platformDispatcher.textScaleFactorTestValue = scale;
  addTearDown(tester.platformDispatcher.clearTextScaleFactorTestValue);
  await tester.pumpWidget(const SizedBox.shrink());
  await tester.pumpAndSettle();
}

Future<void> _expectClean(WidgetTester tester, String label) async {
  final Object? error = tester.takeException();
  if (error is FlutterError) {
    debugPrint('DETAIL $label:\n${error.toStringDeep()}');
  }
  expect(error, isNull, reason: '$label overflowed: $error');
}

void _installIosInsets(WidgetTester tester, {required bool iphone}) {
  final FakeViewPadding insets = iphone
      ? const FakeViewPadding(top: 59, bottom: 34)
      : const FakeViewPadding(top: 24, bottom: 20);
  tester.view.padding = insets;
  tester.view.viewPadding = insets;
  addTearDown(tester.view.resetPadding);
  addTearDown(tester.view.resetViewPadding);
}

void main() {
  group('iOS platform capabilities and FRB bridge', () {
    test('formats: AVFoundation allow-list vs unsupported list', () {
      expect(_ios.isIos, isTrue);
      expect(_ios.isMobile, isTrue);
      expect(_ios.isDesktop, isFalse);
      expect(_ios.supportsMiniPlayerWindow, isFalse);
      expect(_ios.supportsDirectOutput, isFalse);

      for (final String path in <String>[
        'root:music/song.flac',
        'root:music/song.alac',
        'root:music/song.aac',
        'root:music/song.m4a',
        'root:music/song.mp3',
        'root:music/song.wav',
        'root:music/song.aiff',
        'root:music/song.aif',
        'root:music/song.ogg',
        'root:music/song.oga',
        'root:music/song.OGG',
        'root:music/song.opus',
        'root:music/song.OPUS',
        'root:music/song.dsf',
        'root:music/song.dff',
        'root:music/song.dsd',
        'SONG.FLAC',
      ]) {
        expect(_ios.supportsAudioFormat(path), isTrue, reason: path);
      }
      expect(_ios.supportsAudioFormat('FLAC'), isTrue);
      expect(_ios.supportsAudioFormat('ALAC'), isTrue);
      expect(_ios.supportsAudioFormat('Ogg Vorbis'), isTrue);
      expect(_ios.supportsAudioFormat('Opus'), isTrue);
      expect(_ios.supportsAudioFormat('DSD64'), isTrue);

      for (final String path in <String>[
        'root:music/song.ape',
        'root:music/song.wv',
        'root:music/song.wma',
        'root:music/song.mpc',
        'root:music/song.tak',
        'root:music/song.tta',
        'root:music/song.APE',
        'root:music/song.WMA',
      ]) {
        expect(_ios.supportsAudioFormat(path), isFalse, reason: path);
      }
      expect(_ios.supportsAudioFormat('WavPack'), isFalse);
      expect(_ios.supportsAudioFormat('Windows Media Audio'), isFalse);
      expect(_ios.supportsAudioFormat('WMA'), isFalse);
      expect(_ios.supportsAudioFormat('Musepack'), isFalse);
      expect(_ios.supportsAudioFormat('TAK'), isFalse);
      expect(_ios.supportsAudioFormat('True Audio'), isFalse);
      expect(
        _ios.supportsAudioFormat(
          'root:music/four',
          codec: 'Windows Media Audio',
        ),
        isFalse,
      );

      // Extensionless iOS track keys fall back to the codec label.
      expect(
        _ios.supportsAudioFormat('root:music/three', codec: 'DSD64'),
        isTrue,
      );
      expect(
        _ios.supportsAudioFormat('root:music/three', codec: 'WavPack'),
        isFalse,
      );
      expect(
        _ios.supportsAudioFormat('root:music/three', codec: 'FLAC'),
        isTrue,
      );
      for (final String name in <String>[
        'foggy',
        'octopus',
        'aperture',
        'monkeys',
      ]) {
        expect(
          _ios.supportsAudioFormat('root:music/$name', codec: 'FLAC'),
          isTrue,
          reason: 'extensionless filename $name is not a codec label',
        );
      }
      expect(
        _ios.supportsAudioFormat('root:music/flac_test', codec: 'APE'),
        isFalse,
        reason: 'extensionless filename is not a FLAC extension',
      );
      expect(_ios.supportsAudioFormat(null), isTrue);
      expect(_ios.supportsAudioFormat(''), isTrue);

      for (final PlatformCapabilities other in <PlatformCapabilities>[
        _linux,
        _android,
        const PlatformCapabilities(HostOs.windows),
      ]) {
        expect(other.isIos, isFalse);
        for (final String path in <String>[
          'song.ogg',
          'song.opus',
          'song.dsf',
          'song.ape',
          'song.wv',
        ]) {
          expect(other.supportsAudioFormat(path), isTrue, reason: path);
        }
      }
      expect(_android.isMobile, isTrue);
      expect(_linux.isMobile, isFalse);
    });

    testWidgets('HostOs.detect follows debugDefaultTargetPlatformOverride', (
      WidgetTester tester,
    ) async {
      _useIosTargetPlatform(tester);
      expect(HostOs.detect(), HostOs.ios);
      expect(PlatformCapabilities(HostOs.detect()).isIos, isTrue);
    });

    testWidgets('FRB external library is process() on iOS only', (
      WidgetTester tester,
    ) async {
      final ExternalLibrary ios = frbExternalLibraryFor(isIos: true)!;
      expect(ios.debugInfo, contains('process()'));
      expect(frbExternalLibraryFor(isIos: false), isNull);
    });
  });

  group('Cupertino transitions and iOS back swipe', () {
    testWidgets('iOS theme builder and edge-swipe pop detail routes', (
      WidgetTester tester,
    ) async {
      _useIosTargetPlatform(tester);
      await pumpApp(
        tester,
        size: const Size(390, 844),
        snapshot: _playing(),
        capabilities: _ios,
        albums: const <AlbumSummary>[_album],
        albumTracks: <String, List<TrackRow>>{
          _album.key: const <TrackRow>[_flac],
        },
      );

      final ThemeData theme = Theme.of(
        tester.element(find.byType(LibraryPage)),
      );
      expect(theme.platform, TargetPlatform.iOS);
      expect(
        theme.pageTransitionsTheme.builders[TargetPlatform.iOS],
        same(const PageTransitionsTheme().builders[TargetPlatform.iOS]),
      );
      expect(
        theme.pageTransitionsTheme.builders[TargetPlatform.iOS]!.runtimeType
            .toString(),
        'CupertinoPageTransitionsBuilder',
      );
      expect(
        theme.pageTransitionsTheme.builders[TargetPlatform.linux],
        isA<AnimationsAwarePageTransitionsBuilder>(),
      );
      expect(
        theme.pageTransitionsTheme.builders[TargetPlatform.android],
        isA<AnimationsAwarePageTransitionsBuilder>(),
      );

      await _go(tester, LibraryRoutes.album(_album.key));
      expect(find.byType(AlbumDetailPage), findsOneWidget);

      await tester.dragFrom(const Offset(5, 300), const Offset(300, 0));
      await tester.pumpAndSettle();
      expect(find.byType(AlbumDetailPage), findsNothing);
      expect(find.byType(LibraryPage), findsOneWidget);
    });
  });

  group('iPhone and iPad safe areas', () {
    for (final bool iphone in <bool>[true, false]) {
      for (final double scale in <double>[1.0, 2.0]) {
        final String host = iphone ? 'iPhone' : 'iPad';
        testWidgets('$host safe areas and pages at ${scale}x', (
          WidgetTester tester,
        ) async {
          _useIosTargetPlatform(tester);
          final Size size = iphone
              ? const Size(390, 844)
              : const Size(820, 1180);
          final double topInset = iphone ? 59 : 24;
          final double bottomInset = iphone ? 34 : 20;
          _installIosInsets(tester, iphone: iphone);
          await _setScale(tester, scale);

          final FakeBridge bridge = await pumpApp(
            tester,
            size: size,
            snapshot: testSnapshot(
              current: const Track(
                key: 'root:music/aster-one.flac',
                title: 'Aster One',
                artist: 'Aster',
                album: 'Bloom',
                durationS: 200,
              ),
              playing: true,
              durationS: 200,
              libraryGeneration: 1,
              albumCount: 1,
              libraryTrackCount: 2,
            ),
            capabilities: _ios,
            albums: const <AlbumSummary>[_album],
            artists: const <ArtistSummary>[_artist],
            libraryTracks: const <TrackRow>[_flac, _ape],
            albumTracks: <String, List<TrackRow>>{
              _album.key: const <TrackRow>[_flac, _ape],
            },
            artistTracks: <String, List<TrackRow>>{
              'aster': const <TrackRow>[_flac, _ape],
            },
            searchPlaylists: const <PlaylistHit>[
              PlaylistHit(
                id: 7,
                name: 'Aster Mix',
                smart: false,
                trackCount: 2,
              ),
            ],
          );

          final Rect title = tester.getRect(find.text('Library').first);
          expect(title.top, greaterThanOrEqualTo(topInset - 0.5));
          if (iphone) {
            final Rect nav = tester.getRect(find.byType(NavigationBar));
            expect(nav.bottom, closeTo(size.height, 0.5));
            expect(nav.height, greaterThanOrEqualTo(80 + bottomInset - 0.5));
            final Rect mini = tester.getRect(find.byType(CompactMiniPlayer));
            // Floating rounded card: icon row + padding + progress + outer gap.
            expect(mini.height, greaterThanOrEqualTo(64));
            expect(mini.height, lessThanOrEqualTo(84));
            expect(mini.bottom, lessThanOrEqualTo(nav.top + 0.5));
          } else {
            expect(find.byType(NavigationRail), findsOneWidget);
            expect(find.byType(NavigationBar), findsNothing);
            final Rect bar = tester.getRect(find.byType(DesktopPlayerBar));
            expect(
              bar.bottom,
              lessThanOrEqualTo(size.height - bottomInset + 0.5),
            );
            expect(
              tester.getRect(find.byType(PlayerBar)).bottom,
              closeTo(size.height, 0.5),
            );
          }
          await _expectClean(tester, '$host shell @ $scale');

          await _go(tester, LibraryRoutes.libraryTab('artists'));
          await _expectClean(tester, '$host artists @ $scale');
          await _go(tester, LibraryRoutes.libraryTab('tracks'));
          await _expectClean(tester, '$host tracks @ $scale');
          await _go(tester, LibraryRoutes.album(_album.key));
          await _expectClean(tester, '$host album @ $scale');
          await _go(tester, LibraryRoutes.artist('aster'));
          await _expectClean(tester, '$host artist @ $scale');

          bridge.playlistTracks[7] = const <TrackRow>[_flac, _ape];
          bridge.collectionsResult = const CollectionsSnapshot(
            generation: 1,
            liked: <String>['root:music/aster-one.flac'],
            playlists: <PlaylistData>[
              PlaylistData(
                id: 7,
                name: 'Road trip',
                trackIds: <String>[
                  'root:music/aster-one.flac',
                  'root:music/lossy-two.ogg',
                ],
              ),
            ],
            smart: <SmartPlaylistData>[],
          );
          await containerOf(tester)
              .read(collectionsProvider.notifier)
              .refresh();
          await tester.pumpAndSettle();
          await _go(tester, PlaylistsRoutes.playlists);
          await _expectClean(tester, '$host playlists @ $scale');
          await _go(tester, PlaylistsRoutes.custom(7));
          await _expectClean(tester, '$host playlist detail @ $scale');

          await _go(tester, SearchRoutes.search);
          containerOf(tester)
              .read(searchControllerProvider.notifier)
              .setQuery('a');
          await tester.pump(const Duration(milliseconds: 300));
          await tester.pumpAndSettle();
          await _expectClean(tester, '$host search @ $scale');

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
          for (final StatsTab tab in <StatsTab>[
            StatsTab.tracks,
            StatsTab.artists,
            StatsTab.albums,
            StatsTab.history,
          ]) {
            containerOf(tester)
                .read(statsControllerProvider.notifier)
                .setTab(tab);
            await tester.pumpAndSettle();
            await _expectClean(tester, '$host stats ${tab.name} @ $scale');
          }

          await _go(tester, SettingsRoutes.settings);
          await _expectClean(tester, '$host settings @ $scale');
          await _go(tester, SettingsRoutes.group('library'));
          await _expectClean(tester, '$host settings library @ $scale');

          await _go(tester, PlayerRoutes.fullPlayer);
          expect(find.byType(FullPlayerPage), findsOneWidget);
          final Rect playerTitle = tester.getRect(
            find.descendant(
              of: find.byType(AppBar),
              matching: find.text('Now playing'),
            ),
          );
          expect(playerTitle.top, greaterThanOrEqualTo(topInset - 0.5));
          await _expectClean(tester, '$host player playing @ $scale');
          for (final FullPlayerTab tab in <FullPlayerTab>[
            FullPlayerTab.upNext,
            FullPlayerTab.lyrics,
            FullPlayerTab.audio,
          ]) {
            containerOf(tester)
                .read(fullPlayerProvider.notifier)
                .selectTab(tab);
            await tester.pumpAndSettle();
            if (tab == FullPlayerTab.upNext) {
              final Finder transportSlider = find
                  .descendant(
                    of: find.byType(FullPlayerPage),
                    matching: find.byType(Slider),
                  )
                  .first;
              expect(
                tester.getRect(transportSlider).bottom,
                lessThanOrEqualTo(size.height - bottomInset + 0.5),
              );
            }
            await _expectClean(tester, '$host player ${tab.name} @ $scale');
          }
        });
      }
    }

    testWidgets('iPad body meets the PlayerBar without a double bottom inset', (
      WidgetTester tester,
    ) async {
      _useIosTargetPlatform(tester);
      const double bottomInset = 20;
      _installIosInsets(tester, iphone: false);
      await pumpApp(
        tester,
        size: const Size(820, 1180),
        snapshot: _playing(),
        capabilities: _ios,
        albums: const <AlbumSummary>[_album],
        libraryTracks: const <TrackRow>[_flac],
      );
      final Rect page = tester.getRect(find.byType(LibraryPage));
      final Rect bar = tester.getRect(find.byType(PlayerBar));
      final Rect content = tester.getRect(find.byType(DesktopPlayerBar));
      expect(
        content.bottom,
        closeTo(bar.bottom - bottomInset, 0.5),
        reason: 'the PlayerBar applies the bottom safe-area inset once',
      );
      expect(
        page.bottom,
        closeTo(bar.top, 0.5),
        reason: 'the body adds no second bottom inset above the PlayerBar',
      );
    });
  });

  group('iOS unsupported format rows', () {
    testWidgets('tracks, album and playlist rows grey out on iOS', (
      WidgetTester tester,
    ) async {
      final FakeBridge bridge = await pumpApp(
        tester,
        size: const Size(390, 844),
        snapshot: testSnapshot(
          libraryGeneration: 1,
          albumCount: 1,
          libraryTrackCount: 3,
        ),
        capabilities: _ios,
        albums: const <AlbumSummary>[_album],
        libraryTracks: const <TrackRow>[_flac, _ape, _wavpackNoExtension],
        albumTracks: <String, List<TrackRow>>{
          _album.key: const <TrackRow>[_flac, _ape, _wavpackNoExtension],
        },
      );
      await _go(tester, LibraryRoutes.libraryTab('tracks'));
      expect(find.byTooltip('Not supported on iOS'), findsNWidgets(2));
      expect(find.textContaining('Not supported on iOS'), findsNWidgets(2));

      ListTile tileOf(String text) => tester.widget<ListTile>(
        find.ancestor(of: find.text(text), matching: find.byType(ListTile)),
      );
      expect(tileOf('Aster One').onTap, isNotNull);
      expect(tileOf('Lossy Two').onTap, isNull);
      expect(tileOf('WavPack Three').onTap, isNull);
      final Iterable<Opacity> opacities = tester
          .widgetList<Opacity>(
            find.ancestor(
              of: find.text('Lossy Two'),
              matching: find.byType(Opacity),
            ),
          )
          .where((Opacity o) => o.opacity < 1);
      expect(opacities, isNotEmpty);

      await tester.tap(find.text('Lossy Two'));
      await tester.pump(const Duration(milliseconds: 50));
      await tester.tap(find.text('Lossy Two'));
      await tester.pumpAndSettle();
      expect(
        bridge.calls.where((BridgeCall c) => c.name == 'playScope'),
        isEmpty,
      );

      await tester.tap(find.text('Aster One'));
      await tester.pump(const Duration(milliseconds: 50));
      await tester.tap(find.text('Aster One'));
      await tester.pumpAndSettle();
      expect(
        bridge.calls.where((BridgeCall c) => c.name == 'playScope'),
        hasLength(1),
      );

      bridge.calls.clear();
      await _go(tester, LibraryRoutes.album(_album.key));
      await tester.tap(find.text('Lossy Two'));
      await tester.pumpAndSettle();
      expect(
        bridge.calls.where((BridgeCall c) => c.name == 'playAlbum'),
        isEmpty,
      );
      await tester.tap(find.text('Aster One'));
      await tester.pumpAndSettle();
      expect(
        bridge.calls.where((BridgeCall c) => c.name == 'playAlbum'),
        hasLength(1),
      );

      bridge.playlistTracks[7] = const <TrackRow>[_flac, _ape];
      bridge.collectionsResult = const CollectionsSnapshot(
        generation: 1,
        liked: <String>[],
        playlists: <PlaylistData>[
          PlaylistData(
            id: 7,
            name: 'Road trip',
            trackIds: <String>[
              'root:music/aster-one.flac',
              'root:music/lossy-two.ape',
            ],
          ),
        ],
        smart: <SmartPlaylistData>[],
      );
      await containerOf(tester).read(collectionsProvider.notifier).refresh();
      await tester.pumpAndSettle();
      bridge.calls.clear();
      await _go(tester, PlaylistsRoutes.custom(7));
      await tester.tap(find.text('Lossy Two'));
      await tester.pumpAndSettle();
      expect(
        bridge.calls.where(
          (BridgeCall c) => c.name == 'playScope' || c.name == 'playAlbum',
        ),
        isEmpty,
      );
      await tester.tap(find.text('Aster One'));
      await tester.pumpAndSettle();
      expect(
        bridge.calls.where((BridgeCall c) => c.name != 'rescanLibrary'),
        isNotEmpty,
      );
    });

    for (final PlatformCapabilities caps in <PlatformCapabilities>[
      _linux,
      _android,
    ]) {
      testWidgets('${caps.os.name} keeps unsupported formats playable', (
        WidgetTester tester,
      ) async {
        final FakeBridge bridge = await pumpApp(
          tester,
          size: const Size(390, 844),
          snapshot: testSnapshot(libraryGeneration: 1, libraryTrackCount: 2),
          capabilities: caps,
          libraryTracks: const <TrackRow>[_flac, _ape],
        );
        await _go(tester, LibraryRoutes.libraryTab('tracks'));
        expect(find.byTooltip('Not supported on iOS'), findsNothing);
        final ListTile tile = tester.widget<ListTile>(
          find.ancestor(
            of: find.text('Lossy Two'),
            matching: find.byType(ListTile),
          ),
        );
        expect(tile.onTap, isNotNull);
        await tester.tap(find.text('Lossy Two'));
        await tester.pump(const Duration(milliseconds: 50));
        await tester.tap(find.text('Lossy Two'));
        await tester.pumpAndSettle();
        expect(
          bridge.calls.where((BridgeCall c) => c.name == 'playScope'),
          hasLength(1),
        );
      });
    }

    testWidgets('unsupported row overflow menu hides play actions on iOS', (
      WidgetTester tester,
    ) async {
      await pumpApp(
        tester,
        size: const Size(390, 844),
        snapshot: testSnapshot(
          libraryGeneration: 1,
          albumCount: 1,
          libraryTrackCount: 2,
        ),
        capabilities: _ios,
        albums: const <AlbumSummary>[_album],
        libraryTracks: const <TrackRow>[_flac, _ape],
      );
      await _go(tester, LibraryRoutes.libraryTab('tracks'));

      Finder rowMenu(String title) => find.descendant(
        of: find
            .ancestor(of: find.text(title), matching: find.byType(ListTile))
            .first,
        matching: find.byType(ActionMenuButton),
      );

      Finder menuText(String text) => find.descendant(
        of: find.byType(BottomSheet),
        matching: find.text(text),
      );

      await tester.tap(rowMenu('Lossy Two'));
      await tester.pumpAndSettle();
      expect(menuText('Add to favorites'), findsOneWidget);
      expect(menuText('Play'), findsNothing);
      expect(menuText('Play next'), findsNothing);
      expect(menuText('Add to queue'), findsNothing);
      await tester.tapAt(const Offset(20, 20));
      await tester.pumpAndSettle();

      await tester.tap(rowMenu('Aster One'));
      await tester.pumpAndSettle();
      expect(menuText('Play'), findsOneWidget);
      expect(menuText('Play next'), findsOneWidget);
      expect(menuText('Add to queue'), findsOneWidget);
    });

    testWidgets('artist track rows and search tiles grey out on iOS', (
      WidgetTester tester,
    ) async {
      await pumpApp(
        tester,
        size: const Size(390, 844),
        snapshot: testSnapshot(
          libraryGeneration: 1,
          albumCount: 1,
          libraryTrackCount: 2,
        ),
        capabilities: _ios,
        albums: const <AlbumSummary>[_album],
        artists: const <ArtistSummary>[_artist],
        libraryTracks: const <TrackRow>[_flac, _ape],
        albumTracks: <String, List<TrackRow>>{
          _album.key: const <TrackRow>[_flac, _ape],
        },
        artistTracks: <String, List<TrackRow>>{
          'aster': const <TrackRow>[_flac, _ape],
        },
      );

      await _go(tester, LibraryRoutes.artist('aster'));
      expect(find.byType(ArtistTrackRow), findsNWidgets(2));
      expect(
        tester
            .widget<ListTile>(
              find
                  .ancestor(
                    of: find.text('Aster One'),
                    matching: find.byType(ListTile),
                  )
                  .first,
            )
            .onTap,
        isNotNull,
      );
      expect(
        tester
            .widget<ListTile>(
              find
                  .ancestor(
                    of: find.text('Lossy Two'),
                    matching: find.byType(ListTile),
                  )
                  .first,
            )
            .onTap,
        isNull,
      );
      expect(find.byTooltip('Not supported on iOS'), findsOneWidget);
      expect(find.textContaining('Not supported on iOS'), findsOneWidget);
      expect(
        tester
            .widgetList<Opacity>(
              find.ancestor(
                of: find.text('Lossy Two'),
                matching: find.byType(Opacity),
              ),
            )
            .where((Opacity o) => o.opacity < 1),
        isNotEmpty,
      );

      await _go(tester, SearchRoutes.search);
      containerOf(tester)
          .read(searchControllerProvider.notifier)
          .setQuery('aster');
      await tester.pump(const Duration(milliseconds: 300));
      await tester.pumpAndSettle();
      expect(find.byType(SearchTrackTile), findsNWidgets(2));
      expect(
        tester
            .widget<ListTile>(
              find
                  .ancestor(
                    of: find.text('Aster One'),
                    matching: find.byType(ListTile),
                  )
                  .first,
            )
            .onTap,
        isNotNull,
      );
      expect(
        tester
            .widget<ListTile>(
              find
                  .ancestor(
                    of: find.text('Lossy Two'),
                    matching: find.byType(ListTile),
                  )
                  .first,
            )
            .onTap,
        isNull,
      );
      expect(find.byTooltip('Not supported on iOS'), findsOneWidget);
      expect(find.textContaining('Not supported on iOS'), findsOneWidget);
      expect(
        tester
            .widgetList<Opacity>(
              find.ancestor(
                of: find.text('Lossy Two'),
                matching: find.byType(Opacity),
              ),
            )
            .where((Opacity o) => o.opacity < 1),
        isNotEmpty,
      );
    });
  });

  group('iOS YTM hiding and platform channel flows', () {
    testWidgets(
      'YTM destination and Settings rows hide on iOS when not compiled',
      (WidgetTester tester) async {
        await pumpApp(
          tester,
          size: const Size(390, 844),
          snapshot: testSnapshot(ytmCompiled: false),
          capabilities: _ios,
        );
        expect(find.text('YT Music'), findsNothing);
        final NavigationBar bar = tester.widget(find.byType(NavigationBar));
        expect(bar.destinations, hasLength(4));
        expect(
          find.descendant(
            of: find.byType(NavigationBar),
            matching: find.text('Stats'),
          ),
          findsOneWidget,
        );

        final AppLocalizationsEn l10n = AppLocalizationsEn();
        expect(
          searchSettingsRows(
            query: 'youtube',
            l10n: l10n,
            capabilities: _ios,
            platform: const PlatformState.empty(),
            ytmCompiled: false,
          ),
          isEmpty,
        );
        await _go(tester, SettingsRoutes.group('online'));
        expect(find.textContaining('YouTube Music'), findsNothing);
      },
    );

    testWidgets('IosPlatform methods are soft on a missing plugin', (
      WidgetTester tester,
    ) async {
      await tester.runAsync(() async {
        final _IosPlatformCalls platform = _IosPlatformCalls()..install(tester);
        expect(await IosPlatform.ensureEngine(), isTrue);
        expect(await IosPlatform.pickIosMusicFolders(), <String>[
          'root:bookmarked-music',
        ]);
        await IosPlatform.forgetIosMusicFolder('root:bookmarked-music');
        expect(platform.calls.last.arguments, <String, Object>{
          'folder': 'root:bookmarked-music',
        });
        expect(await IosPlatform.iosAccessibleRoots(), <String>[
          'root:documents',
          'root:bookmarked-music',
        ]);
        expect(platform.methods, <String>[
          'ensureEngine',
          'pickIosMusicFolders',
          'forgetIosMusicFolder',
          'iosAccessibleRoots',
        ]);

        tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(
          IosPlatform.channel,
          null,
        );
        expect(await IosPlatform.ensureEngine(), isNull);
        expect(await IosPlatform.pickIosMusicFolders(), isNull);
        await IosPlatform.forgetIosMusicFolder('root:bookmarked-music');
        expect(await IosPlatform.iosAccessibleRoots(), isNull);
      });
    });

    testWidgets('iOS onboarding shows Files guidance and scans picked roots', (
      WidgetTester tester,
    ) async {
      _useIosTargetPlatform(tester);
      final _IosPlatformCalls platform = _IosPlatformCalls()..install(tester);
      final FakeBridge bridge = await pumpApp(
        tester,
        size: const Size(390, 844),
        snapshot: testSnapshot(libraryFolderCount: 0, libraryTrackCount: 0),
        capabilities: _ios,
      );
      expect(find.byType(OnboardingPage), findsOneWidget);
      expect(find.text('Add your music'), findsOneWidget);
      expect(find.textContaining('Files app'), findsOneWidget);
      expect(find.text('Choose folder…'), findsOneWidget);

      await tester.tap(find.text('Choose folder…'));
      await tester.pumpAndSettle();
      expect(platform.methods, contains('pickIosMusicFolders'));
      expect(
        bridge.calls.any(
          (BridgeCall c) =>
              c.name == 'scanFolders' &&
              c.argument is List<String> &&
              (c.argument! as List<String>).single == 'root:bookmarked-music',
        ),
        isTrue,
      );
      expect(find.byType(OnboardingPage), findsNothing);
      expect(find.text('Library is empty'), findsOneWidget);
    });

    testWidgets('PlatformException keeps onboarding retry enabled on iOS', (
      WidgetTester tester,
    ) async {
      _useIosTargetPlatform(tester);
      final _IosPlatformCalls platform = _IosPlatformCalls()..install(tester);
      platform.errors['pickIosMusicFolders'] = PlatformException(
        code: 'transient',
        message: 'picker busy',
      );
      final FakeBridge bridge = await pumpApp(
        tester,
        size: const Size(390, 844),
        snapshot: testSnapshot(libraryFolderCount: 0, libraryTrackCount: 0),
        capabilities: _ios,
      );
      expect(find.byType(OnboardingPage), findsOneWidget);
      expect(find.text('Choose folder…'), findsOneWidget);

      await tester.tap(find.text('Choose folder…'));
      await tester.pumpAndSettle();

      expect(platform.methods, contains('pickIosMusicFolders'));
      expect(find.byType(OnboardingPage), findsOneWidget);
      expect(
        find.text(
          "Azurose couldn't open the folder picker. Try again. (transient)",
        ),
        findsOneWidget,
      );
      expect(find.text('Choose folder…'), findsOneWidget);
      expect(find.textContaining("isn't available here"), findsNothing);
      expect(find.text('Skip for now'), findsOneWidget);
      expect(
        bridge.calls.where((BridgeCall c) => c.name == 'scanFolders'),
        isEmpty,
      );

      platform.errors.clear();
      await tester.tap(find.text('Choose folder…'));
      await tester.pumpAndSettle();
      expect(find.byType(OnboardingPage), findsNothing);
      expect(find.byType(LibraryPage), findsOneWidget);
      expect(
        bridge.calls.any((BridgeCall c) => c.name == 'scanFolders'),
        isTrue,
      );
    });

    testWidgets('iOS onboarding adds single files and scans Documents', (
      WidgetTester tester,
    ) async {
      _useIosTargetPlatform(tester);
      final _IosPlatformCalls platform = _IosPlatformCalls()..install(tester);
      final FakeBridge bridge = await pumpApp(
        tester,
        size: const Size(390, 844),
        snapshot: testSnapshot(libraryFolderCount: 0, libraryTrackCount: 0),
        capabilities: _ios,
      );
      Iterable<BridgeCall> scans() =>
          bridge.calls.where((BridgeCall c) => c.name == 'scanFolders');

      platform.errors['pickIosMusicFiles'] = PlatformException(
        code: 'import_failed',
      );
      await tester.tap(find.text('Add files…'));
      await tester.pumpAndSettle();
      expect(
        find.text(
          "Azurose couldn't add those files. Try again. (import_failed)",
        ),
        findsOneWidget,
      );
      expect(scans(), isEmpty);

      platform.errors.clear();
      await tester.tap(find.text('Add files…'));
      await tester.pumpAndSettle();
      expect(scans().single.argument, <String>['root:documents']);
      expect(find.byType(OnboardingPage), findsNothing);
    });

    testWidgets('a pick iOS never answered does not block onboarding', (
      WidgetTester tester,
    ) async {
      _useIosTargetPlatform(tester);
      final _IosPlatformCalls platform = _IosPlatformCalls()..install(tester);
      final FakeBridge bridge = await pumpApp(
        tester,
        size: const Size(390, 844),
        snapshot: testSnapshot(libraryFolderCount: 0, libraryTrackCount: 0),
        capabilities: _ios,
      );
      final Completer<List<String>> lost = Completer<List<String>>();
      platform.responses['pickIosMusicFolders'] = lost.future;
      await tester.tap(find.text('Choose folder…'));
      await tester.pump();
      expect(find.byType(LinearProgressIndicator), findsOneWidget);

      // Still on screen: the plugin refuses, and the screen says nothing.
      platform.errors['pickIosMusicFiles'] = PlatformException(
        code: 'picker_busy',
      );
      await tester.tap(find.text('Add files…'));
      await tester.pump();
      expect(find.textContaining('Try again'), findsNothing);
      expect(find.byType(LinearProgressIndicator), findsOneWidget);

      // Closed without an answer: the next pick goes through.
      platform.errors.clear();
      await tester.tap(find.text('Add files…'));
      await tester.pump();
      await tester.pumpAndSettle();
      expect(find.byType(OnboardingPage), findsNothing);

      lost.completeError(PlatformException(code: 'picker_no_answer'));
      await tester.pumpAndSettle();
      expect(find.byType(OnboardingPage), findsNothing);
      expect(
        bridge.calls.where((BridgeCall c) => c.name == 'scanFolders'),
        hasLength(1),
      );
    });

    testWidgets('empty iOS Library Add music uses the iOS folder picker', (
      WidgetTester tester,
    ) async {
      _useIosTargetPlatform(tester);
      final _IosPlatformCalls platform = _IosPlatformCalls()..install(tester);
      final FakeBridge bridge = await pumpApp(
        tester,
        size: const Size(390, 844),
        snapshot: testSnapshot(libraryFolderCount: 1, libraryTrackCount: 0),
        capabilities: _ios,
      );
      expect(find.text('Library is empty'), findsOneWidget);

      await tester.tap(find.text('Add music'));
      await tester.pumpAndSettle();
      await tester.tap(find.text('Choose folder…'));
      await tester.pumpAndSettle();

      expect(platform.methods, contains('pickIosMusicFolders'));
      expect(
        bridge.calls.where((BridgeCall c) => c.name == 'pickMusicFolders'),
        isEmpty,
      );
      final List<BridgeCall> scans = bridge.calls
          .where((BridgeCall c) => c.name == 'scanFolders')
          .toList(growable: false);
      expect(scans, hasLength(1));
      expect(scans.single.argument, <String>['root:bookmarked-music']);
    });

    testWidgets('empty iOS Library Add files scans the Documents folder', (
      WidgetTester tester,
    ) async {
      _useIosTargetPlatform(tester);
      final _IosPlatformCalls platform = _IosPlatformCalls()..install(tester);
      final FakeBridge bridge = await pumpApp(
        tester,
        size: const Size(390, 844),
        snapshot: testSnapshot(libraryFolderCount: 1, libraryTrackCount: 0),
        capabilities: _ios,
      );
      Iterable<BridgeCall> scans() =>
          bridge.calls.where((BridgeCall c) => c.name == 'scanFolders');

      // Dismissing the source sheet opens no picker.
      await tester.tap(find.text('Add music'));
      await tester.pumpAndSettle();
      await tester.tapAt(const Offset(195, 40));
      await tester.pumpAndSettle();
      expect(platform.methods, isNot(contains('pickIosMusicFiles')));

      // Files that could not be stored are reported, not swallowed.
      platform.errors['pickIosMusicFiles'] = PlatformException(
        code: 'import_failed',
      );
      await tester.tap(find.text('Add music'));
      await tester.pumpAndSettle();
      await tester.tap(find.text('Add files…'));
      await tester.pumpAndSettle();
      expect(
        find.text(
          "Azurose couldn't add those files. Try again. (import_failed)",
        ),
        findsOneWidget,
      );
      expect(scans(), isEmpty);

      platform.errors.clear();
      await tester.tap(find.text('Add music'));
      await tester.pumpAndSettle();
      await tester.tap(find.text('Add files…'));
      await tester.pumpAndSettle();
      expect(scans().single.argument, <String>['root:documents']);
    });

    testWidgets('a pick iOS never answered does not block Add files', (
      WidgetTester tester,
    ) async {
      _useIosTargetPlatform(tester);
      final _IosPlatformCalls platform = _IosPlatformCalls()..install(tester);
      final FakeBridge bridge = await pumpApp(
        tester,
        size: const Size(390, 844),
        snapshot: testSnapshot(libraryFolderCount: 1, libraryTrackCount: 0),
        capabilities: _ios,
      );
      Future<void> addFiles() async {
        await tester.tap(find.text('Add music'));
        await tester.pumpAndSettle();
        await tester.tap(find.text('Add files…'));
        await tester.pumpAndSettle();
      }

      int picks() =>
          platform.methods.where((String m) => m == 'pickIosMusicFiles').length;

      final Completer<Object?> lost = Completer<Object?>();
      platform.responses['pickIosMusicFiles'] = lost.future;
      await addFiles();
      expect(picks(), 1);

      // The picker is still on screen: iOS refuses the second one, which is not an error.
      platform.errors['pickIosMusicFiles'] = PlatformException(
        code: 'picker_busy',
      );
      await addFiles();
      expect(picks(), 2);
      expect(find.byType(SnackBar), findsNothing);

      // Its sheet is gone: the next pick works although the first never ended.
      platform.errors.clear();
      platform.responses['pickIosMusicFiles'] = <String>['/song.flac'];
      await addFiles();
      expect(picks(), 3);
      expect(
        bridge.calls.where((BridgeCall c) => c.name == 'scanFolders'),
        hasLength(1),
      );
      lost.complete(<String>[]);
      await tester.pumpAndSettle();
    });

    testWidgets('files shared from another iOS app are scanned', (
      WidgetTester tester,
    ) async {
      _useIosTargetPlatform(tester);
      final _IosPlatformCalls platform = _IosPlatformCalls()..install(tester);
      platform.responses['takeIosSharedFiles'] = <String>['/song.flac'];
      final FakeBridge bridge = await pumpApp(
        tester,
        size: const Size(390, 844),
        snapshot: _playing(),
        capabilities: _ios,
      );
      int scans() =>
          bridge.calls.where((BridgeCall c) => c.name == 'scanFolders').length;
      Future<void> share() async {
        await tester.binding.defaultBinaryMessenger.handlePlatformMessage(
          IosPlatform.channel.name,
          IosPlatform.channel.codec.encodeMethodCall(
            const MethodCall('iosSharedFilesImported'),
          ),
          (_) {},
        );
        await tester.pumpAndSettle();
      }

      // The app was started by sharing a file with it.
      expect(scans(), 1);

      await share();
      expect(scans(), 2);

      platform.errors['takeIosSharedFiles'] = PlatformException(
        code: 'unsupported_files',
      );
      await share();
      expect(scans(), 2);
      expect(
        find.text("Azurose couldn't add those files. Try again."),
        findsOneWidget,
      );
    });

    testWidgets('iOS rescan registers the Documents folder once', (
      WidgetTester tester,
    ) async {
      _useIosTargetPlatform(tester);
      _IosPlatformCalls().install(tester);
      final FakeBridge bridge = await pumpApp(
        tester,
        size: const Size(390, 844),
        snapshot: testSnapshot(libraryFolderCount: 1, libraryTrackCount: 0),
        capabilities: _ios,
      );
      int count(String name) =>
          bridge.calls.where((BridgeCall c) => c.name == name).length;

      await tester.tap(find.text('Rescan library'));
      await tester.pumpAndSettle();
      expect(count('scanFolders'), 1);
      expect(count('rescanLibrary'), 0);

      await tester.tap(find.text('Rescan library'));
      await tester.pumpAndSettle();
      expect(count('scanFolders'), 1);
      expect(count('rescanLibrary'), 1);
    });

    testWidgets('a tap outside the search field hides the iOS keyboard', (
      WidgetTester tester,
    ) async {
      _useIosTargetPlatform(tester);
      _IosPlatformCalls().install(tester);
      await pumpApp(tester, size: const Size(390, 844), capabilities: _ios);
      await _go(tester, '/search');
      final Finder field = find.byType(EditableText);
      await tester.tap(field);
      await tester.pumpAndSettle();
      expect(tester.testTextInput.isVisible, isTrue);

      // The clear button belongs to the field: it keeps the keyboard.
      await tester.enterText(field, 'zzz');
      await tester.pumpAndSettle();
      await tester.tap(
        find.descendant(
          of: find.byType(SearchBar),
          matching: find.byType(IconButton),
        ),
      );
      await tester.pumpAndSettle();
      expect(tester.widget<EditableText>(field).controller.text, isEmpty);
      expect(tester.testTextInput.isVisible, isTrue);

      await tester.tapAt(const Offset(195, 420));
      await tester.pumpAndSettle();
      expect(tester.testTextInput.isVisible, isFalse);
    });

    testWidgets('iOS Settings → Library adds picked folders and guides Files', (
      WidgetTester tester,
    ) async {
      _useIosTargetPlatform(tester);
      final _IosPlatformCalls platform = _IosPlatformCalls()..install(tester);
      final FakeBridge bridge = await pumpApp(
        tester,
        size: const Size(390, 844),
        capabilities: _ios,
        snapshot: testSnapshot(libraryFolderCount: 1, albumCount: 1),
      );
      await _go(tester, SettingsRoutes.group('library'));
      expect(find.text('Library folders'), findsOneWidget);
      expect(find.textContaining('On My iPhone'), findsOneWidget);

      await tester.tap(find.text('Add files…'));
      await tester.pumpAndSettle();
      expect(platform.methods, contains('pickIosMusicFiles'));
      expect(find.text('Azurose folder in the Files app'), findsOneWidget);

      await tester.tap(find.text('Choose folder…'));
      await tester.pumpAndSettle();
      expect(platform.methods, contains('pickIosMusicFolders'));
      expect(
        bridge.calls.any(
          (BridgeCall c) =>
              c.name == 'scanFolders' &&
              c.argument is List<String> &&
              (c.argument! as List<String>).contains('root:bookmarked-music'),
        ),
        isTrue,
      );
      expect(find.text('bookmarked-music'), findsOneWidget);

      // Only the picked folder can be removed, and iOS then gives up its access too.
      expect(bridge.appSettings.libraryFolders, <String>[
        'root:documents',
        'root:bookmarked-music',
      ]);
      await tester.tap(find.byTooltip('Remove folder'));
      await tester.pumpAndSettle();
      expect(find.text('bookmarked-music'), findsNothing);
      expect(bridge.appSettings.libraryFolders, <String>['root:documents']);
      final MethodCall forgetCall = platform.calls.lastWhere(
        (MethodCall c) => c.method == 'forgetIosMusicFolder',
      );
      expect(forgetCall.arguments, <String, Object>{
        'folder': 'root:bookmarked-music',
      });
      expect(find.byTooltip('Remove folder'), findsNothing);
      String? copied;
      tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(
        SystemChannels.platform,
        (MethodCall call) async {
          if (call.method == 'Clipboard.setData') {
            copied =
                (call.arguments as Map<Object?, Object?>)['text'] as String?;
          }
          return null;
        },
      );
      addTearDown(
        () => tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(
          SystemChannels.platform,
          null,
        ),
      );
      expect(find.text('Copy import log'), findsOneWidget);
      await tester.tap(find.text('Copy import log'));
      await tester.pumpAndSettle();
      expect(platform.methods, contains('iosDiagnosticsLog'));
      expect(copied, contains('profile made for this bundle ID'));
      expect(find.text('Import log copied.'), findsOneWidget);
    });

    testWidgets('desktop Library settings keep the desktop folder buttons', (
      WidgetTester tester,
    ) async {
      final _IosPlatformCalls platform = _IosPlatformCalls();
      await pumpApp(
        tester,
        size: const Size(1000, 800),
        capabilities: _linux,
        snapshot: testSnapshot(libraryFolderCount: 1, albumCount: 1),
      );
      await _go(tester, SettingsRoutes.group('library'));
      expect(find.text('Add folders…'), findsOneWidget);
      expect(find.text('Add files…'), findsOneWidget);
      expect(find.text('Copy import log'), findsNothing);
      expect(find.textContaining('On My iPhone'), findsNothing);
      expect(platform.calls, isEmpty);
    });

    testWidgets(
      'ensureEngine is soft on PlatformException while pickIosMusicFolders propagates',
      (WidgetTester tester) async {
        await tester.runAsync(() async {
          final _IosPlatformCalls platform = _IosPlatformCalls()
            ..install(tester);
          platform.errors['ensureEngine'] = PlatformException(
            code: 'init_failed',
            message: 'audio session unavailable',
          );
          platform.errors['pickIosMusicFolders'] = PlatformException(
            code: 'transient',
            message: 'picker busy',
          );
          expect(await IosPlatform.ensureEngine(), isNull);
          await expectLater(
            IosPlatform.pickIosMusicFolders(),
            throwsA(isA<PlatformException>()),
          );
        });
      },
    );

    test(
      'supportsAudioFormat handles versioned codecs, bare names and dotfiles',
      () {
        expect(
          _ios.supportsAudioFormat('root:music/track', codec: 'Ogg Vorbis 1.3'),
          isTrue,
        );
        expect(
          _ios.supportsAudioFormat('root:music/track', codec: 'Vorbis 1.3.7'),
          isTrue,
        );
        expect(
          _ios.supportsAudioFormat('root:music/track', codec: 'Opus 1.4'),
          isTrue,
        );
        expect(
          _ios.supportsAudioFormat('root:music/track', codec: 'APE 3.99'),
          isFalse,
        );
        expect(
          _ios.supportsAudioFormat('root:music/track', codec: 'DSD 2.8'),
          isTrue,
        );
        expect(_ios.supportsAudioFormat('Ogg Vorbis 1.3'), isTrue);
        expect(_ios.supportsAudioFormat('Opus 1.4'), isTrue);
        expect(_ios.supportsAudioFormat('foggy', codec: 'FLAC'), isTrue);
        expect(
          _ios.supportsAudioFormat('root:music/.ape', codec: 'FLAC'),
          isTrue,
        );
      },
    );

    test(
      'LibrarySelection selectAll and rangeTo respect isSelectable filter',
      () {
        bool isPlayable(int i) => i != 1;
        const LibrarySelection initial = LibrarySelection();
        final LibrarySelection all = initial.selectAll(
          3,
          isSelectable: isPlayable,
        );
        expect(all.ordered, <int>[0, 2]);
        final LibrarySelection range = initial
            .selectOnly(0)
            .rangeTo(2, isSelectable: isPlayable);
        expect(range.ordered, <int>[0, 2]);
      },
    );

    testWidgets('QueueActions hides Play now when playable is false', (
      WidgetTester tester,
    ) async {
      await pumpApp(
        tester,
        size: const Size(390, 844),
        capabilities: _ios,
        snapshot: _playing(),
      );
      final CatalogueCommands commands = containerOf(tester)
          .read(catalogueCommandsProvider);
      final AppLocalizationsEn l10n = AppLocalizationsEn();
      final List<UiMenuSection> disabled = QueueActions.menu(
        commands,
        l10n,
        const QueueTarget(
          title: 'Lossy Two',
          section: QueueSection.source,
          index: 1,
          playable: false,
        ),
      );
      final List<String?> disabledIds = <String?>[
        for (final UiMenuSection s in disabled)
          for (final UiMenuAction a in s.actions) a.id,
      ];
      expect(disabledIds, isNot(contains(QueueActions.playNow.id)));
      expect(disabledIds, contains(QueueActions.removeFromQueue.id));

      final List<String?> enabled = <String?>[
        for (final UiMenuSection s in QueueActions.menu(
          commands,
          l10n,
          const QueueTarget(
            title: 'Aster One',
            section: QueueSection.source,
            index: 0,
          ),
        ))
          for (final UiMenuAction a in s.actions) a.id,
      ];
      expect(enabled, contains(QueueActions.playNow.id));
    });

    testWidgets(
      'iOS Settings → Library shows non-retryable snackbar on PickerUnavailable',
      (WidgetTester tester) async {
        _useIosTargetPlatform(tester);
        tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(
          IosPlatform.channel,
          (MethodCall call) async => throw MissingPluginException(),
        );
        addTearDown(
          () => tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(
            IosPlatform.channel,
            null,
          ),
        );
        await pumpApp(
          tester,
          size: const Size(390, 844),
          capabilities: _ios,
          snapshot: testSnapshot(libraryFolderCount: 1, albumCount: 1),
        );
        await _go(tester, SettingsRoutes.group('library'));
        await tester.tap(find.text('Choose folder…'));
        await tester.pumpAndSettle();
        expect(find.textContaining("isn't available here"), findsOneWidget);
        expect(find.text('Retry'), findsNothing);
      },
    );

    testWidgets(
      'iOS Settings → Online shows responsibility disclaimer before enabling YouTube Music',
      (WidgetTester tester) async {
        _useIosTargetPlatform(tester);
        _IosPlatformCalls().install(tester);
        final FakeBridge bridge = await pumpApp(
          tester,
          size: const Size(390, 844),
          capabilities: _ios,
          settings: AppSettings.defaults().copyWith(ytmEnabled: false),
          snapshot: testSnapshot(ytmCompiled: true),
        );
        await _go(tester, SettingsRoutes.group('online'));

        final Finder ytmLabel = find.text('Enable YouTube Music');
        await tester.scrollUntilVisible(
          ytmLabel,
          200,
          scrollable: find.byType(Scrollable).first,
        );
        await tester.pumpAndSettle();
        final Finder ytmSwitch = find.descendant(
          of: find.ancestor(
            of: ytmLabel,
            matching: find.byType(SwitchListTile),
          ),
          matching: find.byType(Switch),
        );
        await tester.tap(
          ytmSwitch.evaluate().isNotEmpty ? ytmSwitch : ytmLabel,
        );
        await tester.pumpAndSettle();

        expect(find.text('Enable YouTube Music?'), findsOneWidget);
        expect(find.textContaining('full responsibility'), findsOneWidget);

        // Cancelling leaves YouTube Music disabled.
        await tester.tap(find.text('Cancel'));
        await tester.pumpAndSettle();
        expect(bridge.appSettings.ytmEnabled, isFalse);

        // Confirming accepts responsibility and enables YouTube Music.
        await tester.tap(
          ytmSwitch.evaluate().isNotEmpty ? ytmSwitch : ytmLabel,
        );
        await tester.pumpAndSettle();
        await tester.tap(find.text('I understand, enable'));
        await tester.pumpAndSettle();
        expect(bridge.appSettings.ytmEnabled, isTrue);
      },
    );

    testWidgets(
      'iOS Settings → Library flags expired bookmarks and offers Reconnect',
      (WidgetTester tester) async {
        _useIosTargetPlatform(tester);
        final _IosPlatformCalls platform = _IosPlatformCalls()..install(tester);
        platform.responses['iosLostRoots'] = <String>['root:bookmarked-music'];
        await pumpApp(
          tester,
          size: const Size(390, 844),
          capabilities: _ios,
          settings: AppSettings.defaults().copyWith(
            libraryFolders: <String>['root:documents', 'root:bookmarked-music'],
          ),
          snapshot: testSnapshot(libraryFolderCount: 2, albumCount: 1),
        );
        await _go(tester, SettingsRoutes.group('library'));

        expect(
          find.text('Access expired — choose this folder again to reconnect.'),
          findsOneWidget,
        );
        expect(find.text('Reconnect'), findsOneWidget);

        await tester.tap(find.text('Reconnect'));
        await tester.pumpAndSettle();
        expect(platform.methods, contains('pickIosMusicFolders'));
      },
    );

    testWidgets(
      'iOS YtmSignInDialog offers embedded WebView sign-in and forwards cookies',
      (WidgetTester tester) async {
        _useIosTargetPlatform(tester);
        final _IosPlatformCalls platform = _IosPlatformCalls()..install(tester);
        platform.responses['signInYtm'] = 'SAPISID=test_cookie_value';
        final FakeBridge bridge = await pumpApp(
          tester,
          size: const Size(390, 844),
          capabilities: _ios,
          settings: AppSettings.defaults().copyWith(ytmEnabled: true),
          snapshot: testSnapshot(ytmCompiled: true),
        );
        final BuildContext context = tester.element(find.byType(LibraryPage));
        unawaited(showYtmSignInDialog(context));
        await tester.pumpAndSettle();

        expect(find.text('Sign in with YouTube Music'), findsOneWidget);
        await tester.tap(find.text('Sign in with YouTube Music'));
        await tester.pumpAndSettle();

        expect(platform.methods, contains('signInYtm'));
        expect(
          bridge.calls.any(
            (BridgeCall c) => c.name == 'ytmImportCookiesHeader',
          ),
          isTrue,
        );
      },
    );

    testWidgets(
      'iOS cold start registers and scans Documents when audio files exist',
      (WidgetTester tester) async {
        _useIosTargetPlatform(tester);
        final _IosPlatformCalls platform = _IosPlatformCalls()..install(tester);
        platform.responses['iosDocumentsHasAudio'] = true;
        final FakeBridge bridge = await pumpApp(
          tester,
          size: const Size(390, 844),
          capabilities: _ios,
          settings: AppSettings.defaults(),
          snapshot: testSnapshot(libraryFolderCount: 0, albumCount: 0),
        );
        await tester.pumpAndSettle();

        expect(platform.methods, contains('iosDocumentsHasAudio'));
        final List<BridgeCall> scans = bridge.calls
            .where((BridgeCall c) => c.name == 'scanFolders')
            .toList();
        expect(scans, hasLength(1));
        expect(scans.single.argument, <String>['root:documents']);
      },
    );

    testWidgets(
      'iOS cold start does not register Documents when it has no audio files',
      (WidgetTester tester) async {
        _useIosTargetPlatform(tester);
        final _IosPlatformCalls platform = _IosPlatformCalls()..install(tester);
        platform.responses['iosDocumentsHasAudio'] = false;
        final FakeBridge bridge = await pumpApp(
          tester,
          size: const Size(390, 844),
          capabilities: _ios,
          settings: AppSettings.defaults(),
          snapshot: testSnapshot(libraryFolderCount: 0, albumCount: 0),
        );
        await tester.pumpAndSettle();

        expect(
          bridge.calls.where((BridgeCall c) => c.name == 'scanFolders'),
          isEmpty,
        );
      },
    );

    testWidgets(
      'iOS Documents foreground change registers when files appear and ignores empty unregistered folder',
      (WidgetTester tester) async {
        _useIosTargetPlatform(tester);
        final _IosPlatformCalls platform = _IosPlatformCalls()..install(tester);
        platform.responses['iosDocumentsHasAudio'] = false;
        final FakeBridge bridge = await pumpApp(
          tester,
          size: const Size(390, 844),
          capabilities: _ios,
          settings: AppSettings.defaults().copyWith(
            libraryFolders: <String>['root:bookmarked-music'],
          ),
          snapshot: testSnapshot(libraryFolderCount: 1, albumCount: 1),
        );
        await tester.pumpAndSettle();

        // Emptying an unregistered Documents folder must not register or rescan.
        await tester.binding.defaultBinaryMessenger.handlePlatformMessage(
          IosPlatform.channel.name,
          IosPlatform.channel.codec.encodeMethodCall(
            const MethodCall(
              'iosDocumentsChanged',
              <String, Object>{'hasFiles': false},
            ),
          ),
          (_) {},
        );
        await tester.pumpAndSettle();
        expect(
          bridge.calls.where(
            (BridgeCall c) =>
                c.name == 'scanFolders' || c.name == 'rescanLibrary',
          ),
          isEmpty,
        );

        // Copying audio into Documents registers root:documents and scans it.
        await tester.binding.defaultBinaryMessenger.handlePlatformMessage(
          IosPlatform.channel.name,
          IosPlatform.channel.codec.encodeMethodCall(
            const MethodCall(
              'iosDocumentsChanged',
              <String, Object>{'hasFiles': true},
            ),
          ),
          (_) {},
        );
        await tester.pumpAndSettle();
        final List<BridgeCall> scans = bridge.calls
            .where((BridgeCall c) => c.name == 'scanFolders')
            .toList();
        expect(scans, hasLength(1));
        expect(scans.single.argument, <String>['root:documents']);

        // Emptying an already-registered Documents folder triggers a rescan.
        await tester.binding.defaultBinaryMessenger.handlePlatformMessage(
          IosPlatform.channel.name,
          IosPlatform.channel.codec.encodeMethodCall(
            const MethodCall(
              'iosDocumentsChanged',
              <String, Object>{'hasFiles': false},
            ),
          ),
          (_) {},
        );
        await tester.pumpAndSettle();
        expect(
          bridge.calls.where((BridgeCall c) => c.name == 'rescanLibrary'),
          hasLength(1),
        );
      },
    );
  });
}
