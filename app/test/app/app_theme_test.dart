/// Live-theme tests (WP5.1, D-13): the cover accent re-seeds the running
/// app, saved colour preferences re-theme it, and a stale palette never
/// outlives its track.
library;

import 'package:azurose/app/app_theme.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose_ui/theme/build_theme.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' hide RepeatMode;

import '../support/fake_bridge.dart';
import '../support/pump_app.dart';

/// The scheme colour the app actually built for [seed] in light.
Color _primaryFor(int seed) => buildTheme(
  seed: Color(0xFF000000 | seed),
  brightness: Brightness.light,
).colorScheme.primary;

ThemeData _appTheme(WidgetTester tester) =>
    tester.widget<MaterialApp>(find.byType(MaterialApp)).theme!;

void main() {
  group('seedForAccent (Rust scheme_seed mirror)', () {
    test('no accent reported yet keeps the current seed', () {
      expect(
        seedForAccent(
          accent: null,
          currentTrackKey: '/music/one.flac',
          accentFromCover: true,
        ),
        isNull,
      );
    });

    test('a vivid palette for the current track wins', () {
      expect(
        seedForAccent(
          accent: const AccentState(
            palette: CoverPalette(accent: 0x112233, glow: 0, vivid: true),
            trackId: '/music/one.flac',
          ),
          currentTrackKey: '/music/one.flac',
          accentFromCover: true,
        ),
        0x112233,
      );
    });

    test('a grayscale palette falls back to the default accent', () {
      expect(
        seedForAccent(
          accent: const AccentState(
            palette: CoverPalette(accent: 0x112233, glow: 0, vivid: false),
            trackId: '/music/one.flac',
          ),
          currentTrackKey: '/music/one.flac',
          accentFromCover: true,
        ),
        defaultAccentSeed,
      );
    });

    test('a palette for another track holds the current seed until replaced', () {
      expect(
        seedForAccent(
          accent: const AccentState(
            palette: CoverPalette(accent: 0x112233, glow: 0, vivid: true),
            trackId: '/music/previous.flac',
          ),
          currentTrackKey: '/music/one.flac',
          accentFromCover: true,
        ),
        isNull,
      );
    });

    test('accent-from-cover off always means the default accent', () {
      expect(
        seedForAccent(
          accent: const AccentState(
            palette: CoverPalette(accent: 0x112233, glow: 0, vivid: true),
            trackId: '/music/one.flac',
          ),
          currentTrackKey: '/music/one.flac',
          accentFromCover: false,
        ),
        defaultAccentSeed,
      );
    });
  });

  testWidgets('the cover accent re-seeds the running app live', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(1000, 800),
      snapshot: testSnapshot(current: testTrack, durationS: 240),
      theme: const ThemeSetup(
        seed: 0x6750A4,
        accentFromCover: true,
        colorScheme: ColorSchemePreference.light,
      ),
    );
    // The bootstrap re-read at first sync pulled the fake's defaults; save
    // the matching preferences the way Settings would, then the accent.
    bridge.preferences = const ColorPreferences(
      accentFromCover: true,
      colorScheme: ColorSchemePreference.light,
    );
    bridge.emit(const ProjectionEvent(seq: 2, settingsChanged: true));
    await tester.pumpAndSettle();

    bridge.emit(
      const ProjectionEvent(
        seq: 3,
        accent: AccentState(
          palette: CoverPalette(accent: 0x112233, glow: 0x445566, vivid: true),
          trackId: '/music/one.flac',
        ),
      ),
    );
    await tester.pumpAndSettle();

    expect(_appTheme(tester).colorScheme.primary, _primaryFor(0x112233));
  });

  testWidgets('saving dark preferences re-themes without a restart', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(1000, 800),
      snapshot: testSnapshot(current: testTrack, durationS: 240),
    );
    bridge.preferences = const ColorPreferences(
      accentFromCover: false,
      colorScheme: ColorSchemePreference.dark,
    );
    bridge.emit(const ProjectionEvent(seq: 2, settingsChanged: true));
    await tester.pumpAndSettle();

    final MaterialApp app = tester.widget<MaterialApp>(
      find.byType(MaterialApp),
    );
    expect(app.themeMode, ThemeMode.dark);
    expect(
      bridge.calls.where((BridgeCall call) => call.name == 'colorPreferences'),
      isNotEmpty,
    );
  });

  testWidgets('the initial snapshot never overwrites the bootstrap theme', (
    WidgetTester tester,
  ) async {
    // Review WP5.1 I7: the fake's saved preferences disagree with the
    // bootstrap setup (system/false vs the harness-forced light). Before
    // the fix, the first snapshot's generation check re-read prefs and
    // clobbered the forced light theme (and issued a redundant call).
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(1000, 800),
      snapshot: testSnapshot(current: testTrack, durationS: 240),
      theme: const ThemeSetup(
        seed: 0x6750A4,
        accentFromCover: false,
        colorScheme: ColorSchemePreference.light,
      ),
    );
    await tester.pumpAndSettle();

    MaterialApp app = tester.widget<MaterialApp>(find.byType(MaterialApp));
    expect(app.themeMode, ThemeMode.light);
    expect(
      bridge.calls.where((BridgeCall call) => call.name == 'colorPreferences'),
      isEmpty,
      reason: 'seeding the generation must not re-read preferences',
    );

    // An actual save afterwards still re-reads exactly once.
    bridge.preferences = const ColorPreferences(
      accentFromCover: false,
      colorScheme: ColorSchemePreference.dark,
    );
    bridge.emit(const ProjectionEvent(seq: 2, settingsChanged: true));
    await tester.pumpAndSettle();

    app = tester.widget<MaterialApp>(find.byType(MaterialApp));
    expect(app.themeMode, ThemeMode.dark);
    expect(
      bridge.calls.where((BridgeCall call) => call.name == 'colorPreferences'),
      hasLength(1),
    );
  });

  testWidgets('the system preference follows the reported dark mode', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(1000, 800),
      snapshot: testSnapshot(platform: const PlatformState(systemDark: true)),
      theme: const ThemeSetup(
        seed: 0x6750A4,
        accentFromCover: false,
        colorScheme: ColorSchemePreference.system,
      ),
    );
    await tester.pumpAndSettle();

    MaterialApp app = tester.widget<MaterialApp>(find.byType(MaterialApp));
    expect(app.themeMode, ThemeMode.dark);

    bridge.emit(const ProjectionEvent(seq: 2, systemDark: false));
    await tester.pumpAndSettle();
    app = tester.widget<MaterialApp>(find.byType(MaterialApp));
    expect(app.themeMode, ThemeMode.light);
  });
}
