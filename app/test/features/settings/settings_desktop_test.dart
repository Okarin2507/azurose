/// Desktop Settings parity (WP-DESK-3): 252 dp group sidebar with rounded
/// active pill, tonal section card, group-switch transition with animations on
/// and with `MediaQuery.disableAnimations` on.
library;

import 'package:azurose/app/router.dart';
import 'package:azurose/features/settings/application/settings_catalog_controller.dart';
import 'package:azurose/features/settings/presentation/layouts/settings_wide_layout.dart';
import 'package:azurose/features/settings/presentation/widgets/settings_group_list.dart';
import 'package:azurose/features/settings/presentation/widgets/settings_group_section.dart';
import 'package:azurose/features/settings/presentation/widgets/settings_pane_switcher.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../../support/pump_app.dart';

Future<void> _openSettings(WidgetTester tester) async {
  await pumpApp(tester, size: const Size(1920, 1080));
  containerOf(tester).read(routerProvider).go('/settings');
  await tester.pumpAndSettle();
}

void main() {
  testWidgets('wide settings has the 252 dp pill sidebar and tonal card', (
    WidgetTester tester,
  ) async {
    await _openSettings(tester);

    expect(find.byType(SettingsWideLayout), findsOneWidget);
    expect(
      tester.getSize(find.byType(SettingsGroupList)).width,
      closeTo(252, 0.5),
    );

    final ThemeData theme = Theme.of(
      tester.element(find.byType(SettingsGroupList)),
    );
    final List<AnimatedContainer> pills = tester
        .widgetList<AnimatedContainer>(
          find.descendant(
            of: find.byType(SettingsGroupList),
            matching: find.byType(AnimatedContainer),
          ),
        )
        .toList(growable: false);
    final List<AnimatedContainer> selectedPills = pills
        .where(
          (AnimatedContainer pill) =>
              pill.decoration is ShapeDecoration &&
              (pill.decoration! as ShapeDecoration).color ==
                  theme.colorScheme.secondaryContainer,
        )
        .toList(growable: false);
    expect(selectedPills, hasLength(1));
    expect(selectedPills.single.duration, greaterThan(Duration.zero));

    expect(
      find.descendant(
        of: find.byType(SettingsPaneSwitcher),
        matching: find.byWidgetPredicate(
          (Widget w) => w is AnimatedSwitcher && w.duration == Durations.short4,
        ),
      ),
      findsOneWidget,
    );

    final Card card = tester.widget(
      find
          .ancestor(
            of: find.byType(SettingsGroupSection),
            matching: find.byType(Card),
          )
          .first,
    );
    expect(card.color, theme.colorScheme.surfaceContainerLow);
  });

  testWidgets('switching groups transitions and updates the section', (
    WidgetTester tester,
  ) async {
    await _openSettings(tester);
    expect(
      tester
          .widget<SettingsGroupSection>(find.byType(SettingsGroupSection))
          .group,
      SettingsGroupId.playback,
    );

    await tester.tap(find.text('Appearance').first);
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 40));

    // Mid-transition, the outgoing Playback section must ignore pointer/focus
    // and pause its TickerMode so it can never ghost or accept stray input.
    final Finder outgoing = find.byWidgetPredicate(
      (Widget w) =>
          w is SettingsGroupSection && w.group == SettingsGroupId.playback,
    );
    expect(outgoing, findsOneWidget);
    expect(
      find.ancestor(
        of: outgoing,
        matching: find.byWidgetPredicate(
          (Widget w) => w is IgnorePointer && w.ignoring,
        ),
      ),
      findsWidgets,
    );
    expect(
      find.ancestor(
        of: outgoing,
        matching: find.byWidgetPredicate(
          (Widget w) => w is ExcludeFocus && w.excluding,
        ),
      ),
      findsWidgets,
    );
    expect(
      find.ancestor(
        of: outgoing,
        matching: find.byWidgetPredicate(
          (Widget w) => w is TickerMode && !w.enabled,
        ),
      ),
      findsWidgets,
    );

    await tester.pumpAndSettle();
    expect(
      tester
          .widget<SettingsGroupSection>(find.byType(SettingsGroupSection))
          .group,
      SettingsGroupId.appearance,
    );
    expect(find.text('Theme'), findsWidgets);
  });

  testWidgets('disableAnimations snaps the group switch and pill highlight', (
    WidgetTester tester,
  ) async {
    tester.binding.platformDispatcher.accessibilityFeaturesTestValue =
        const FakeAccessibilityFeatures(disableAnimations: true);
    addTearDown(
      tester.binding.platformDispatcher.clearAccessibilityFeaturesTestValue,
    );
    await _openSettings(tester);

    expect(
      find.descendant(
        of: find.byType(SettingsPaneSwitcher),
        matching: find.byWidgetPredicate(
          (Widget w) => w is AnimatedSwitcher && w.duration == Durations.short4,
        ),
      ),
      findsNothing,
      reason: 'disableAnimations bypasses the transition entirely',
    );
    final Iterable<AnimatedContainer> pills = tester
        .widgetList<AnimatedContainer>(
          find.descendant(
            of: find.byType(SettingsGroupList),
            matching: find.byType(AnimatedContainer),
          ),
        );
    expect(
      pills.every((AnimatedContainer pill) => pill.duration == Duration.zero),
      isTrue,
    );

    await tester.tap(find.text('Appearance').first);
    await tester.pumpAndSettle();
    expect(
      tester
          .widget<SettingsGroupSection>(find.byType(SettingsGroupSection))
          .group,
      SettingsGroupId.appearance,
    );
  });
}
