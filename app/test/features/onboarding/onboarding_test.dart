/// Onboarding (WP5.13, UX_SPEC §4.10 S16 + §8.1): first-run detection from
/// the projection (no folders, no tracks), the folder pick starting a scan,
/// Skip persisting, and the empty-library scanning variant (§4.10).
library;

import 'package:azurose/app/router.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/features/onboarding/application/onboarding_controller.dart';
import 'package:azurose/features/onboarding/onboarding.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';

import '../../support/fake_bridge.dart';
import '../../support/pump_app.dart';

/// A fresh install: no folders configured, empty library, generation loaded.
AppSnapshot _fresh() =>
    testSnapshot(libraryFolderCount: 0, libraryTrackCount: 0);

BridgeCall? _call(FakeBridge bridge, String name) {
  for (final BridgeCall call in bridge.calls) {
    if (call.name == name) {
      return call;
    }
  }
  return null;
}

void main() {
  testWidgets('a fresh install shows onboarding and gates other routes', (
    WidgetTester tester,
  ) async {
    await pumpApp(tester, size: const Size(1000, 800), snapshot: _fresh());

    expect(find.byType(OnboardingPage), findsOneWidget);
    expect(find.text('Add your music'), findsOneWidget);
    expect(find.text('Choose folders'), findsOneWidget);
    expect(find.text('Skip for now'), findsOneWidget);
    expect(containerOf(tester).read(onboardingRequiredProvider), isTrue);

    containerOf(tester).read(routerProvider).go('/settings');
    await tester.pumpAndSettle();
    expect(
      find.byType(OnboardingPage),
      findsOneWidget,
      reason: 'no destination is reachable while first run is required',
    );
  });

  testWidgets('an upgraded install with folders never shows onboarding', (
    WidgetTester tester,
  ) async {
    await pumpApp(
      tester,
      size: const Size(1000, 800),
      snapshot: testSnapshot(libraryFolderCount: 2, libraryTrackCount: 0),
    );

    expect(find.byType(OnboardingPage), findsNothing);
    expect(find.text('Library is empty'), findsOneWidget);
    expect(containerOf(tester).read(onboardingRequiredProvider), isFalse);
  });

  testWidgets('folders without tracks yet still show the empty state only', (
    WidgetTester tester,
  ) async {
    await pumpApp(
      tester,
      size: const Size(1000, 800),
      snapshot: testSnapshot(libraryFolderCount: 0, libraryTrackCount: 6),
    );

    expect(find.byType(OnboardingPage), findsNothing);
    expect(find.text('Library is empty'), findsOneWidget);
  });

  testWidgets('Skip lands in Library and is not repeated next launch', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(1000, 800),
      snapshot: _fresh(),
    );

    await tester.tap(find.text('Skip for now'));
    await tester.pumpAndSettle();

    expect(find.byType(OnboardingPage), findsNothing);
    expect(find.text('Library is empty'), findsOneWidget);
    expect(
      bridge.uiStateStore[onboardingSkippedUiKey],
      'true',
      reason: 'the skip persists in the ui. store, not a new file',
    );
    expect(_call(bridge, 'setUiState'), isNotNull);
    expect(containerOf(tester).read(onboardingRequiredProvider), isFalse);
  });

  testWidgets('a persisted skip suppresses onboarding on a fresh snapshot', (
    WidgetTester tester,
  ) async {
    await pumpApp(
      tester,
      size: const Size(1000, 800),
      snapshot: _fresh(),
      uiState: <String, String>{onboardingSkippedUiKey: 'true'},
    );

    expect(find.byType(OnboardingPage), findsNothing);
    expect(find.text('Library is empty'), findsOneWidget);
  });

  testWidgets('choosing folders sends ScanFolders and leaves onboarding', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(1000, 800),
      snapshot: _fresh(),
    );
    bridge.pickedFolders = <String>['/music'];

    await tester.tap(find.text('Choose folders'));
    await tester.pumpAndSettle();

    expect(_call(bridge, 'pickMusicFolders'), isNotNull);
    expect(_call(bridge, 'scanFolders')?.argument, <String>[
      '/music',
    ], reason: 'the picked folders start the library scan');
    expect(find.byType(OnboardingPage), findsNothing);
    expect(find.text('Library is empty'), findsOneWidget);
    expect(containerOf(tester).read(onboardingRequiredProvider), isFalse);
  });

  testWidgets('cancelling the picker stays on onboarding without scanning', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(1000, 800),
      snapshot: _fresh(),
    );
    bridge.pickedFolders = const <String>[];

    await tester.tap(find.text('Choose folders'));
    await tester.pumpAndSettle();

    expect(find.byType(OnboardingPage), findsOneWidget);
    expect(_call(bridge, 'scanFolders'), isNull);
  });

  testWidgets('a picker failure is shown inline and can be retried', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(1000, 800),
      snapshot: _fresh(),
    );
    bridge.pickFoldersError = StateError('portal unavailable');

    await tester.tap(find.text('Choose folders'));
    await tester.pumpAndSettle();

    expect(find.byType(OnboardingPage), findsOneWidget);
    expect(
      find.text("Azurose couldn't open the folder picker. Try again."),
      findsOneWidget,
    );
    expect(_call(bridge, 'scanFolders'), isNull);

    bridge.pickFoldersError = null;
    bridge.pickedFolders = <String>['/music'];
    await tester.tap(find.text('Choose folders'));
    await tester.pumpAndSettle();
    expect(find.byType(OnboardingPage), findsNothing);
  });

  testWidgets("the empty library's Add music opens the picker and scans", (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(1000, 800),
    );
    bridge.pickedFolders = <String>['/more-music'];

    expect(find.text('Library is empty'), findsOneWidget);
    await tester.tap(find.text('Add music'));
    await tester.pumpAndSettle();

    expect(_call(bridge, 'scanFolders')?.argument, <String>['/more-music']);
  });

  testWidgets(
    'while scanning the empty library shows Scanning, then Add music',
    (WidgetTester tester) async {
      final FakeBridge bridge = await pumpApp(
        tester,
        size: const Size(1000, 800),
      );
      expect(find.text('Add music'), findsOneWidget);

      bridge.emit(
        const ProjectionEvent(
          seq: 2,
          scanProgress: ScanProgress(phase: 'scanning', scanned: 1, total: 4),
        ),
      );
      await tester.pumpAndSettle();

      expect(find.text('Scanning'), findsOneWidget);
      expect(
        find.text('Your music appears here as the scan finds it.'),
        findsOneWidget,
      );
      expect(find.text('Add music'), findsNothing);
      // The banner is non-blocking: it is there too, with its Cancel action.
      expect(find.text('Cancel scan'), findsOneWidget);

      bridge.emit(const ProjectionEvent(seq: 3, scanFinishedCancelled: false));
      await tester.pumpAndSettle();

      expect(find.text('Scanning'), findsNothing);
      expect(find.text('Add music'), findsOneWidget);
    },
  );
}
