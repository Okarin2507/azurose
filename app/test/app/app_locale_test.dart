/// The UI language (WP5.17, D-24(10)): `ui.locale` state, the Settings row, the
/// `MaterialApp.locale` wiring and the live re-read on `Settings::Saved`.
library;

import 'dart:async';
import 'dart:convert';

import 'package:azurose/core/state/app_language.dart';
import 'package:azurose/app/router.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/bridge/bridge_provider.dart';
import 'package:azurose/features/settings/application/settings_catalog_controller.dart';
import 'package:azurose/features/settings/presentation/widgets/settings_control_row.dart';
import 'package:azurose/features/settings/presentation/widgets/settings_search_field.dart';
import 'package:azurose/features/settings/settings.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../support/fake_bridge.dart';
import '../support/pump_app.dart';

/// The stored value Settings writes for [code].
String _stored(String code) => jsonEncode(code);

/// One choice in the Language row's segmented button ("System" also labels the
/// theme segment, so the finder is scoped to the row; "Tiếng Việt" marks it in
/// every UI language).
Finder _languageChoice(String label) => find.descendant(
  of: find.ancestor(
    of: find.text('Tiếng Việt'),
    matching: find.byType(SettingsControlRow),
  ),
  matching: find.text(label),
);

void main() {
  group('AppLanguage', () {
    test('maps stored codes, and anything unknown back to System', () {
      expect(AppLanguage.fromStoredCode(null), AppLanguage.system);
      expect(AppLanguage.fromStoredCode(''), AppLanguage.system);
      expect(AppLanguage.fromStoredCode('en'), AppLanguage.english);
      expect(AppLanguage.fromStoredCode('vi'), AppLanguage.vietnamese);
      expect(AppLanguage.fromStoredCode('fr'), AppLanguage.system);
      expect(AppLanguage.system.locale, isNull);
      expect(AppLanguage.english.locale, const Locale('en'));
      expect(AppLanguage.vietnamese.locale, const Locale('vi'));
    });
  });

  testWidgets('no stored language follows the system in English', (
    WidgetTester tester,
  ) async {
    await pumpApp(tester, size: const Size(1000, 800));

    final MaterialApp app = tester.widget<MaterialApp>(
      find.byType(MaterialApp),
    );
    expect(app.locale, isNull);
    expect(find.text('Library'), findsWidgets);
  });

  testWidgets('a stored vi locale renders Vietnamese from the first frame', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(1000, 800),
      uiState: <String, String>{languageUiKey: _stored('vi')},
    );

    final MaterialApp app = tester.widget<MaterialApp>(
      find.byType(MaterialApp),
    );
    expect(app.locale, const Locale('vi'));
    expect(find.text('Thư viện'), findsWidgets);
    expect(bridge.uiStateStore[languageUiKey], _stored('vi'));
  });

  testWidgets('Settings → Appearance switches System, English and Tiếng Việt', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(1920, 1080),
    );
    containerOf(tester)
        .read(routerProvider)
        .go(SettingsRoutes.group(SettingsGroupId.appearance.slug));
    await tester.pumpAndSettle();
    expect(find.text('Language'), findsOneWidget);

    await tester.tap(_languageChoice('Tiếng Việt'));
    await tester.pumpAndSettle();
    expect(bridge.uiStateStore[languageUiKey], _stored('vi'));
    expect(
      tester.widget<MaterialApp>(find.byType(MaterialApp)).locale,
      const Locale('vi'),
    );
    expect(find.text('Thư viện'), findsWidgets);
    expect(find.text('Ngôn ngữ'), findsOneWidget);

    await tester.tap(_languageChoice('English'));
    await tester.pumpAndSettle();
    expect(bridge.uiStateStore[languageUiKey], _stored('en'));
    expect(
      tester.widget<MaterialApp>(find.byType(MaterialApp)).locale,
      const Locale('en'),
    );
    expect(find.text('Library'), findsWidgets);

    // System deletes the key again, so the platform locale applies.
    await tester.tap(_languageChoice('System'));
    await tester.pumpAndSettle();
    expect(find.text('Language'), findsOneWidget);
    expect(bridge.uiStateStore.containsKey(languageUiKey), isFalse);
    expect(tester.widget<MaterialApp>(find.byType(MaterialApp)).locale, isNull);
  });

  testWidgets('the settings search finds the language row', (
    WidgetTester tester,
  ) async {
    await pumpApp(tester, size: const Size(1920, 1080));
    containerOf(tester).read(routerProvider).go('/settings');
    await tester.pumpAndSettle();

    final Finder settingsSearch = find.descendant(
      of: find.byType(SettingsSearchField),
      matching: find.byType(TextField),
    );
    await tester.enterText(settingsSearch, 'vietnamese');
    await tester.pumpAndSettle();

    expect(find.text('Language'), findsWidgets);
  });

  testWidgets('a Settings::Saved from another surface re-reads the language', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(1000, 800),
      snapshot: testSnapshot(current: testTrack, durationS: 240),
      uiState: <String, String>{languageUiKey: _stored('vi')},
    );
    expect(
      tester.widget<MaterialApp>(find.byType(MaterialApp)).locale,
      const Locale('vi'),
    );

    // Another surface (the tray menu, the first-close prompt) saved English.
    bridge.uiStateStore[languageUiKey] = _stored('en');
    bridge.emit(const ProjectionEvent(seq: 2, settingsChanged: true));
    await tester.pumpAndSettle();

    expect(
      tester.widget<MaterialApp>(find.byType(MaterialApp)).locale,
      const Locale('en'),
    );
    expect(find.text('Library'), findsWidgets);
    expect(
      bridge.calls.where((BridgeCall call) => call.name == 'uiState'),
      isNotEmpty,
    );
  });

  test(
    'the controller loads the stored choice once before the first save',
    () async {
      final FakeBridge bridge = FakeBridge(currentSnapshot: testSnapshot());
      bridge.uiStateStore[languageUiKey] = _stored('vi');
      addTearDown(bridge.dispose);
      final ProviderContainer container = ProviderContainer(
        overrides: [bridgeProvider.overrideWithValue(bridge)],
      );
      addTearDown(container.dispose);

      expect(container.read(appLanguageProvider), AppLanguage.system);
      await pumpEventQueue();
      expect(container.read(appLanguageProvider), AppLanguage.vietnamese);
      expect(
        bridge.calls.where((BridgeCall c) => c.name == 'uiState'),
        hasLength(1),
      );
    },
  );

  test('select rolls back to the last confirmed value on failure and ignores superseded errors', () async {
    final FakeBridge bridge = FakeBridge(currentSnapshot: testSnapshot());
    bridge.uiStateStore[languageUiKey] = _stored('vi');
    addTearDown(bridge.dispose);
    final ProviderContainer container = ProviderContainer(
      overrides: [bridgeProvider.overrideWithValue(bridge)],
    );
    addTearDown(container.dispose);

    container.read(appLanguageProvider);
    await pumpEventQueue();
    expect(container.read(appLanguageProvider), AppLanguage.vietnamese);

    // Single failing write rolls back to confirmed Vietnamese.
    final Completer<void> failWrite = Completer<void>();
    bridge.setUiStateGates.add(failWrite);
    final Future<bool> single = container
        .read(appLanguageProvider.notifier)
        .select(AppLanguage.english);
    expect(container.read(appLanguageProvider), AppLanguage.english);
    failWrite.completeError(StateError('disk full'));
    expect(await single, isFalse);
    expect(container.read(appLanguageProvider), AppLanguage.vietnamese);

    // Overlapping writes: older fails after newer succeeds -> newer stays.
    final Completer<void> older = Completer<void>();
    final Completer<void> newer = Completer<void>();
    bridge.setUiStateGates.addAll(<Completer<void>>[older, newer]);
    final Future<bool> first = container
        .read(appLanguageProvider.notifier)
        .select(AppLanguage.system);
    final Future<bool> second = container
        .read(appLanguageProvider.notifier)
        .select(AppLanguage.english);
    newer.complete();
    expect(await second, isTrue);
    older.completeError(StateError('stale write failed'));
    expect(await first, isFalse);
    expect(container.read(appLanguageProvider), AppLanguage.english);
  });

  test('a slow startup read does not overwrite a newer local select', () async {
    final FakeBridge bridge = FakeBridge(currentSnapshot: testSnapshot());
    final Completer<Map<String, String>> slowRead =
        Completer<Map<String, String>>();
    bridge.uiStateGate = slowRead;
    addTearDown(bridge.dispose);
    final ProviderContainer container = ProviderContainer(
      overrides: [bridgeProvider.overrideWithValue(bridge)],
    );
    addTearDown(container.dispose);

    // Trigger startup load (blocked on slowRead).
    container.read(appLanguageProvider);
    expect(
      await container
          .read(appLanguageProvider.notifier)
          .select(AppLanguage.vietnamese),
      isTrue,
    );
    expect(container.read(appLanguageProvider), AppLanguage.vietnamese);

    // Slow startup read finishes with English; must be ignored.
    slowRead.complete(<String, String>{languageUiKey: _stored('en')});
    await pumpEventQueue();
    expect(container.read(appLanguageProvider), AppLanguage.vietnamese);
  });
}
