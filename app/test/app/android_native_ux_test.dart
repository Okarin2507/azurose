/// WP6.5 Android native UX: edge-to-edge + safe areas, the unified back rule,
/// Android permission channel/onboarding, Settings → Library access, the
/// YTM compact-slot wiring, and the manifest back-callback flag.
@TestOn('vm')
library;

import 'dart:io';

import 'package:azurose/app/router.dart';
import 'package:azurose/app/shell/supporting_pane.dart';
import 'package:azurose/app/shell/supporting_pane_controller.dart';
import 'package:azurose/app/system_ui.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations_en.dart';
import 'package:azurose/core/platform/android_platform.dart';
import 'package:azurose/core/platform/capabilities.dart';
import 'package:azurose/core/platform/feature_flags.dart';
import 'package:azurose/features/library/library.dart';
import 'package:azurose/features/library/presentation/widgets/selection_bar.dart';
import 'package:azurose/features/onboarding/application/onboarding_controller.dart';
import 'package:azurose/features/onboarding/onboarding.dart';
import 'package:azurose/features/player/player.dart';
import 'package:azurose/features/player/presentation/widgets/bar/mini_player.dart';
import 'package:azurose/features/player/presentation/sections/full_player_transport_section.dart';
import 'package:azurose/features/search/search.dart';
import 'package:azurose/features/settings/application/settings_catalog_controller.dart';
import 'package:azurose/features/settings/application/settings_row_text_controller.dart';
import 'package:azurose/features/settings/application/settings_search_controller.dart';
import 'package:azurose/features/settings/settings.dart';
import 'package:azurose/features/stats/stats.dart';
import 'package:azurose_ui/widgets/album_card.dart';
import 'package:flutter/services.dart';
import 'package:flutter_riverpod/misc.dart' show Override;
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' hide RepeatMode;

import '../support/fake_bridge.dart';
import '../support/pump_app.dart';

const PlatformCapabilities _android = PlatformCapabilities(HostOs.android);

const AlbumSummary _album = AlbumSummary(
  key: 'Bloom\u001FAster',
  name: 'Bloom',
  artist: 'Aster',
  year: 2024,
  trackCount: 2,
  durationS: 400,
  artistKey: 'aster',
);

const TrackRow _track = TrackRow(
  key: '/music/aster-one.flac',
  title: 'Aster One',
  artist: 'Aster',
  album: 'Bloom',
  durationS: 200,
  trackNumber: 1,
  discNumber: 1,
);

AppSnapshot _playing() => testSnapshot(
  current: const Track(
    key: '/music/aster-one.flac',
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

/// A mutable fake for the `dev.okarin.azurose/platform` method channel.
final class _PlatformCalls {
  final List<MethodCall> calls = <MethodCall>[];
  Map<String, Object?> responses = <String, Object?>{
    'checkPermissions': <String, bool>{'audio': true, 'notifications': true},
    'requestPermissions': <String, bool>{'audio': true, 'notifications': true},
    'refreshLibraryFeed': true,
    'ensureEngine': true,
  };

  void install(WidgetTester tester) {
    tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(
      AndroidPlatform.channel,
      (MethodCall call) async {
        calls.add(call);
        return responses[call.method];
      },
    );
    addTearDown(
      () => tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(
        AndroidPlatform.channel,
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

Future<bool> _systemBack(WidgetTester tester) async {
  final bool handled = await tester.binding.handlePopRoute();
  await tester.pumpAndSettle();
  return handled;
}

bool _focusedInside(WidgetTester tester, Finder finder) {
  final BuildContext context = tester.element(finder);
  final BuildContext? focus = FocusManager.instance.primaryFocus?.context;
  if (focus == null) {
    return false;
  }
  bool inside = focus == context;
  focus.visitAncestorElements((Element ancestor) {
    if (ancestor == context) {
      inside = true;
      return false;
    }
    return true;
  });
  return inside;
}

void main() {
  group('edge-to-edge and safe areas', () {
    testWidgets('configureAndroidSystemUi selects edge-to-edge mode', (
      WidgetTester tester,
    ) async {
      final List<MethodCall> calls = <MethodCall>[];
      tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(
        SystemChannels.platform,
        (MethodCall call) async {
          calls.add(call);
          return null;
        },
      );
      addTearDown(
        () => tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(
          SystemChannels.platform,
          null,
        ),
      );

      await configureAndroidSystemUi(force: true);
      final MethodCall mode = calls.firstWhere(
        (MethodCall call) =>
            call.method == 'SystemChrome.setEnabledSystemUIMode',
      );
      expect(mode.arguments, SystemUiMode.edgeToEdge.toString());
    });

    testWidgets('overlay style is transparent and follows light/dark theme', (
      WidgetTester tester,
    ) async {
      final SystemUiOverlayStyle light = systemUiOverlayStyleFor(
        Brightness.light,
      );
      expect(light.statusBarColor, const Color(0x00000000));
      expect(light.systemNavigationBarColor, const Color(0x00000000));
      expect(light.statusBarIconBrightness, Brightness.dark);
      expect(light.systemNavigationBarIconBrightness, Brightness.dark);
      final SystemUiOverlayStyle dark = systemUiOverlayStyleFor(
        Brightness.dark,
      );
      expect(dark.statusBarIconBrightness, Brightness.light);
      expect(dark.systemNavigationBarIconBrightness, Brightness.light);

      await pumpApp(tester, size: const Size(390, 844));
      final Iterable<AnnotatedRegion<SystemUiOverlayStyle>> regions = tester
          .widgetList<AnnotatedRegion<SystemUiOverlayStyle>>(
            find.byType(AnnotatedRegion<SystemUiOverlayStyle>),
          );
      expect(
        regions.any(
          (AnnotatedRegion<SystemUiOverlayStyle> region) =>
              region.value.statusBarColor == const Color(0x00000000) &&
              region.value.statusBarIconBrightness == Brightness.dark,
        ),
        isTrue,
      );
    });

    testWidgets(
      'Compact shell and player respect status and navigation insets',
      (WidgetTester tester) async {
        const FakeViewPadding insets = FakeViewPadding(top: 24, bottom: 48);
        tester.view.padding = insets;
        tester.view.viewPadding = insets;
        addTearDown(tester.view.resetPadding);
        addTearDown(tester.view.resetViewPadding);

        await pumpApp(
          tester,
          size: const Size(390, 844),
          snapshot: _playing(),
          albums: const <AlbumSummary>[_album],
          albumTracks: <String, List<TrackRow>>{
            _album.key: const <TrackRow>[_track],
          },
        );

        final Rect title = tester.getRect(find.text('Library').first);
        expect(title.top, greaterThanOrEqualTo(24));

        final Rect nav = tester.getRect(find.byType(NavigationBar));
        expect(nav.bottom, closeTo(844, 0.5));
        expect(nav.height, greaterThanOrEqualTo(80 + 48 - 0.5));

        final Rect mini = tester.getRect(find.byType(CompactMiniPlayer));
        // Floating rounded card: icon row + padding + progress + outer gap.
        expect(mini.height, greaterThanOrEqualTo(64));
        expect(mini.height, lessThanOrEqualTo(84));
        expect(mini.bottom, lessThanOrEqualTo(nav.top + 0.5));

        await _go(tester, PlayerRoutes.fullPlayer);
        final Rect bar = tester.getRect(find.byType(AppBar));
        expect(bar.top, greaterThanOrEqualTo(24));
        await tester.tap(find.text('Up next'));
        await tester.pumpAndSettle();
        final Rect strip = tester.getRect(
          find.byType(FullPlayerTransportSection),
        );
        expect(strip.bottom, lessThanOrEqualTo(844 - 48 + 0.5));
        expect(tester.takeException(), isNull);
      },
    );
  });

  group('unified back rule (Android)', () {
    testWidgets('full player → detail → another tab → Library → exit', (
      WidgetTester tester,
    ) async {
      await pumpApp(
        tester,
        size: const Size(390, 844),
        snapshot: _playing(),
        capabilities: _android,
        albums: const <AlbumSummary>[_album],
        albumTracks: <String, List<TrackRow>>{
          _album.key: const <TrackRow>[_track],
        },
      );

      // Full player route slides up vertically on mobile and closes first on back.
      containerOf(tester).read(routerProvider).push(PlayerRoutes.fullPlayer);
      await tester.pump();
      await tester.pump(const Duration(milliseconds: 50));
      final Finder slideFinder = find.ancestor(
        of: find.byType(FullPlayerPage),
        matching: find.byType(SlideTransition),
      );
      expect(slideFinder, findsWidgets);
      final Offset midOffset = tester
          .widget<SlideTransition>(slideFinder.first)
          .position
          .value;
      expect(midOffset.dx, 0);
      expect(midOffset.dy, greaterThan(0));
      await tester.pumpAndSettle();
      expect(find.byType(FullPlayerPage), findsOneWidget);
      expect(await _systemBack(tester), isTrue);
      expect(find.byType(FullPlayerPage), findsNothing);

      // A detail route pops to its parent.
      await _go(tester, LibraryRoutes.album(_album.key));
      expect(find.text('Bloom'), findsWidgets);
      expect(await _systemBack(tester), isTrue);
      expect(find.byType(LibraryPage), findsOneWidget);

      // Another top-level destination returns to Library.
      await _go(tester, '/playlists');
      expect(find.byType(LibraryPage), findsNothing);
      expect(await _systemBack(tester), isTrue);
      expect(find.byType(LibraryPage), findsOneWidget);

      // Library root lets the system handle back (exit).
      expect(await _systemBack(tester), isFalse);
    });

    testWidgets('selection mode and search focus close before routes', (
      WidgetTester tester,
    ) async {
      await pumpApp(
        tester,
        size: const Size(390, 844),
        snapshot: testSnapshot(
          libraryGeneration: 1,
          albumCount: 1,
          libraryTrackCount: 1,
        ),
        capabilities: _android,
        albums: const <AlbumSummary>[_album],
      );

      await tester.longPress(find.byType(AlbumCard).first);
      await tester.pumpAndSettle();
      expect(find.byType(SelectionBar), findsOneWidget);
      expect(await _systemBack(tester), isTrue);
      expect(find.byType(SelectionBar), findsNothing);
      expect(find.byType(LibraryPage), findsOneWidget);

      await _go(tester, SearchRoutes.search);
      expect(_focusedInside(tester, find.byType(SearchBar)), isTrue);
      expect(await _systemBack(tester), isTrue);
      expect(find.byType(SearchPage), findsOneWidget);
      expect(_focusedInside(tester, find.byType(SearchBar)), isFalse);
      expect(await _systemBack(tester), isTrue);
      expect(find.byType(LibraryPage), findsOneWidget);
    });

    testWidgets('supporting pane closes before exiting on Android tablets', (
      WidgetTester tester,
    ) async {
      await pumpApp(
        tester,
        size: const Size(1000, 800),
        snapshot: _playing(),
        capabilities: _android,
        albums: const <AlbumSummary>[_album],
        albumTracks: <String, List<TrackRow>>{
          _album.key: const <TrackRow>[_track],
        },
      );
      containerOf(tester)
          .read(supportingPaneProvider.notifier)
          .toggle(SupportingPaneTab.upNext);
      await tester.pumpAndSettle();
      expect(find.byType(SupportingPane), findsOneWidget);
      expect(containerOf(tester).read(supportingPaneProvider).isOpen, isTrue);

      expect(await _systemBack(tester), isTrue);
      expect(containerOf(tester).read(supportingPaneProvider).isOpen, isFalse);
      expect(find.byType(SupportingPane), findsNothing);
      expect(find.byType(LibraryPage), findsOneWidget);

      // Only now, at the Library root with no pane, does back exit.
      expect(await _systemBack(tester), isFalse);
    });
  });

  group('Android permissions and onboarding', () {
    testWidgets('fresh install asks for media access and refreshes the feed', (
      WidgetTester tester,
    ) async {
      final _PlatformCalls platform = _PlatformCalls()..install(tester);
      final FakeBridge bridge = await pumpApp(
        tester,
        size: const Size(390, 844),
        snapshot: testSnapshot(libraryFolderCount: 0, libraryTrackCount: 0),
        capabilities: _android,
      );

      expect(find.byType(OnboardingPage), findsOneWidget);
      expect(find.text('Allow access to your music'), findsOneWidget);
      expect(find.text('Allow access'), findsOneWidget);

      await tester.tap(find.text('Allow access'));
      await tester.pumpAndSettle();

      expect(
        platform.methods,
        containsAllInOrder(<String>[
          'requestPermissions',
          'refreshLibraryFeed',
        ]),
      );
      expect(
        bridge.uiStateStore[onboardingAndroidCompletedUiKey],
        'true',
        reason: 'completion persists in the ui. store',
      );
      expect(find.byType(OnboardingPage), findsNothing);
      expect(find.text('Library is empty'), findsOneWidget);
    });

    testWidgets('denied media access keeps onboarding and explains recovery', (
      WidgetTester tester,
    ) async {
      final _PlatformCalls platform = _PlatformCalls()..install(tester);
      platform.responses = <String, Object?>{
        'requestPermissions': <String, bool>{
          'audio': false,
          'notifications': false,
        },
      };
      await pumpApp(
        tester,
        size: const Size(390, 844),
        snapshot: testSnapshot(libraryFolderCount: 0, libraryTrackCount: 0),
        capabilities: _android,
      );

      await tester.tap(find.text('Allow access'));
      await tester.pumpAndSettle();

      expect(find.byType(OnboardingPage), findsOneWidget);
      expect(
        find.text(
          "Azurose can't read your music without permission. "
          'Try again or allow it in Android settings.',
        ),
        findsOneWidget,
      );
      expect(platform.methods, isNot(contains('refreshLibraryFeed')));
    });

    testWidgets('a feed refresh failure keeps onboarding and retries', (
      WidgetTester tester,
    ) async {
      final _PlatformCalls platform = _PlatformCalls()..install(tester);
      platform.responses = <String, Object?>{
        'requestPermissions': <String, bool>{
          'audio': true,
          'notifications': true,
        },
        'refreshLibraryFeed': false,
      };
      final FakeBridge bridge = await pumpApp(
        tester,
        size: const Size(390, 844),
        snapshot: testSnapshot(libraryFolderCount: 0, libraryTrackCount: 0),
        capabilities: _android,
      );

      await tester.tap(find.text('Allow access'));
      await tester.pumpAndSettle();

      expect(find.byType(OnboardingPage), findsOneWidget);
      expect(
        find.text("Azurose couldn't refresh your music library. Try again."),
        findsOneWidget,
      );
      expect(
        bridge.uiStateStore.containsKey(onboardingAndroidCompletedUiKey),
        isFalse,
        reason: 'completion is only persisted after a successful refresh',
      );
      expect(
        platform.methods,
        containsAllInOrder(<String>[
          'requestPermissions',
          'refreshLibraryFeed',
        ]),
      );

      platform.responses['refreshLibraryFeed'] = true;
      await tester.tap(find.text('Allow access'));
      await tester.pumpAndSettle();
      expect(find.byType(OnboardingPage), findsNothing);
      expect(bridge.uiStateStore[onboardingAndroidCompletedUiKey], 'true');
    });

    testWidgets('persisted Android completion suppresses onboarding', (
      WidgetTester tester,
    ) async {
      await pumpApp(
        tester,
        size: const Size(390, 844),
        snapshot: testSnapshot(libraryFolderCount: 0, libraryTrackCount: 0),
        capabilities: _android,
        uiState: <String, String>{onboardingAndroidCompletedUiKey: 'true'},
      );
      expect(find.byType(OnboardingPage), findsNothing);
      expect(find.text('Library is empty'), findsOneWidget);
    });

    testWidgets('Settings → Library requests access and refreshes the feed', (
      WidgetTester tester,
    ) async {
      final _PlatformCalls platform = _PlatformCalls()..install(tester);
      await pumpApp(
        tester,
        size: const Size(390, 844),
        capabilities: _android,
        snapshot: testSnapshot(libraryFolderCount: 1, albumCount: 1),
      );
      await _go(tester, SettingsRoutes.group('library'));

      expect(find.text('Music access'), findsOneWidget);
      await tester.tap(find.text('Allow access'));
      await tester.pumpAndSettle();
      expect(
        platform.methods,
        containsAllInOrder(<String>[
          'requestPermissions',
          'refreshLibraryFeed',
        ]),
      );

      platform.calls.clear();
      await tester.tap(find.text('Rescan library').last);
      await tester.pumpAndSettle();
      expect(platform.methods, contains('refreshLibraryFeed'));
    });

    testWidgets('Settings → Library separates denial from feed failure', (
      WidgetTester tester,
    ) async {
      final _PlatformCalls platform = _PlatformCalls()..install(tester);
      platform.responses = <String, Object?>{
        'requestPermissions': <String, bool>{
          'audio': false,
          'notifications': false,
        },
      };
      await pumpApp(
        tester,
        size: const Size(390, 844),
        capabilities: _android,
        snapshot: testSnapshot(libraryFolderCount: 1, albumCount: 1),
      );
      await _go(tester, SettingsRoutes.group('library'));

      await tester.tap(find.text('Allow access'));
      await tester.pumpAndSettle();
      expect(find.text('Music access was not granted.'), findsOneWidget);
      expect(platform.methods, isNot(contains('refreshLibraryFeed')));

      ScaffoldMessenger.of(tester.element(find.text('Music access')))
          .clearSnackBars();
      await tester.pumpAndSettle();
      platform.calls.clear();
      platform.responses = <String, Object?>{
        'requestPermissions': <String, bool>{
          'audio': true,
          'notifications': false,
        },
        'refreshLibraryFeed': false,
      };
      await tester.tap(find.text('Allow access').last);
      await tester.pumpAndSettle();
      expect(
        find.text("Couldn't refresh the music library. Try again."),
        findsOneWidget,
      );
      expect(
        platform.methods,
        containsAllInOrder(<String>[
          'requestPermissions',
          'refreshLibraryFeed',
        ]),
      );
    });

    testWidgets('desktop rescans stay on the bridge command', (
      WidgetTester tester,
    ) async {
      final _PlatformCalls platform = _PlatformCalls()..install(tester);
      final FakeBridge bridge = await pumpApp(
        tester,
        size: const Size(1000, 800),
        snapshot: testSnapshot(libraryFolderCount: 1, albumCount: 1),
      );
      containerOf(tester).read(routerProvider).go('/settings/library');
      await tester.pumpAndSettle();
      expect(find.text('Music access'), findsNothing);
      await tester.tap(find.text('Rescan library').last);
      await tester.pumpAndSettle();
      expect(
        bridge.calls.where((BridgeCall c) => c.name == 'rescanLibrary'),
        hasLength(1),
      );
      expect(platform.calls, isEmpty);
    });

    testWidgets('Android settings catalogue includes the access row', (
      WidgetTester tester,
    ) async {
      final AppLocalizationsEn l10n = AppLocalizationsEn();
      expect(
        visibleGroups(_android, const PlatformState.empty()),
        contains(SettingsGroupId.library),
      );
      expect(
        searchSettingsRows(
          query: 'access',
          l10n: l10n,
          capabilities: _android,
          platform: const PlatformState.empty(),
        ).map((SettingsRowDef row) => row.id),
        contains('androidPermissions'),
      );
      expect(
        searchSettingsRows(
          query: 'access',
          l10n: l10n,
          capabilities: const PlatformCapabilities(HostOs.linux),
          platform: const PlatformState.empty(),
        ).map((SettingsRowDef row) => row.id),
        isNot(contains('androidPermissions')),
      );
    });
  });

  group('compact YTM slot wiring (D-30)', () {
    testWidgets('adds YT Music alongside Stats in the compact bar', (
      WidgetTester tester,
    ) async {
      await pumpApp(
        tester,
        size: const Size(390, 844),
        snapshot: _playing(),
        overrides: <Override>[ytmEnabledProvider.overrideWithValue(true)],
      );
      final NavigationBar bar = tester.widget(find.byType(NavigationBar));
      expect(bar.destinations, hasLength(5));
      expect(find.text('YT Music'), findsOneWidget);
      final Finder stats = find.descendant(
        of: find.byType(NavigationBar),
        matching: find.text('Stats'),
      );
      expect(stats, findsOneWidget);
      await tester.tap(stats);
      await tester.pumpAndSettle();
      expect(find.byType(StatsPage), findsOneWidget);
    });

    testWidgets('default bar has four destinations including Stats', (
      WidgetTester tester,
    ) async {
      await pumpApp(tester, size: const Size(390, 844));
      final NavigationBar bar = tester.widget(find.byType(NavigationBar));
      expect(bar.destinations, hasLength(4));
      expect(find.byTooltip('Stats'), findsNothing);
      expect(
        find.descendant(
          of: find.byType(NavigationBar),
          matching: find.text('Stats'),
        ),
        findsOneWidget,
      );
    });
  });

  test(
    'Android manifest enables predictive back; plugin declares permissions',
    () {
      final String manifest = File('android/app/src/main/AndroidManifest.xml')
          .readAsStringSync();
      expect(manifest, contains('android:enableOnBackInvokedCallback="true"'));
      expect(manifest, isNot(contains('READ_MEDIA_AUDIO')));
      final String pluginManifest = File(
        '../packages/azurose_platform/android/src/main/AndroidManifest.xml',
      ).readAsStringSync();
      expect(pluginManifest, contains('android.permission.READ_MEDIA_AUDIO'));
      expect(pluginManifest, contains('android.permission.POST_NOTIFICATIONS'));
    },
  );
}
