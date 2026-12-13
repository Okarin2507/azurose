/// The PEQ editor (UX_SPEC §4.8): graph from Rust curve points, band add/remove/edit,
/// preamp slider, and the debounced live apply back to the engine.
library;

import 'package:azurose/app/router.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/features/settings/application/peq_controller.dart';
import 'package:azurose/features/settings/presentation/widgets/peq_band_editor.dart';
import 'package:azurose/features/settings/presentation/widgets/peq_response_graph.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../../support/fake_bridge.dart';
import '../../support/pump_app.dart';

Future<FakeBridge> _openEqualizer(WidgetTester tester) async {
  final FakeBridge bridge = await pumpApp(tester, size: const Size(1920, 1080));
  // Manual preamp so the slider is live (the flat fake profile uses auto preamp).
  bridge.peqCurrent = fakeFlatProfile.copyWith(
    autoPreamp: false,
    effectivePreamp: fakeFlatProfile.preamp,
  );
  containerOf(tester).read(routerProvider).go('/settings/equalizer');
  await tester.pumpAndSettle();
  return bridge;
}

void main() {
  testWidgets('the graph draws the Rust curve and bands render as rows', (
    WidgetTester tester,
  ) async {
    await _openEqualizer(tester);

    expect(find.byType(PeqResponseGraph), findsOneWidget);
    expect(find.byType(CustomPaint), findsWidgets);
    expect(find.text('Band 1'), findsOneWidget);
    expect(find.text('Band 3'), findsOneWidget);

    final PeqEditorState state = containerOf(tester)
        .read(peqControllerProvider)
        .value!;
    expect(state.curve, hasLength(160));
    expect(state.curve.first.freqHz, closeTo(20, 1));
    expect(state.curve.last.freqHz, closeTo(20000, 100));
  });

  testWidgets('add and remove band edit the draft and apply debounced', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await _openEqualizer(tester);

    await tester.tap(find.text('Add band'));
    await tester.pump();
    expect(find.text('Band 4'), findsOneWidget);
    // The apply is debounced: nothing sent yet.
    expect(
      bridge.calls.where((BridgeCall c) => c.name == 'applyPeqProfile'),
      isEmpty,
    );
    await tester.pump(const Duration(milliseconds: 250));
    expect(
      bridge.calls.where((BridgeCall c) => c.name == 'applyPeqProfile'),
      hasLength(1),
    );

    await tester.tap(find.byTooltip('Remove band').first);
    await tester.pump();
    expect(find.text('Band 4'), findsNothing);
    await tester.pump(const Duration(milliseconds: 250));
    final PeqProfile applied = bridge.peqCurrent;
    expect(applied.bands, hasLength(3));
  });

  testWidgets('editing a gain field commits the band', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await _openEqualizer(tester);

    // Inside one band editor the fields are [type dropdown, freq, gain, q];
    // band 2's gain is the third.
    final Finder gainField = find
        .descendant(
          of: find.byType(PeqBandEditor).at(1),
          matching: find.byType(TextField),
        )
        .at(2);
    await tester.enterText(gainField, '6');
    await tester.testTextInput.receiveAction(TextInputAction.done);
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 250));

    final PeqEditorState state = containerOf(tester)
        .read(peqControllerProvider)
        .value!;
    expect(state.draft.bands[1].gain, 6);
    expect(bridge.peqCurrent.bands[1].gain, 6);
  });

  testWidgets('the preamp slider edits the stored preamp', (
    WidgetTester tester,
  ) async {
    await _openEqualizer(tester);

    // Drag from the thumb (value 0 sits two thirds along the -24..12 track).
    final Rect sliderRect = tester.getRect(find.byType(Slider));
    final Offset thumb = Offset(
      sliderRect.left + sliderRect.width * (24 / 36),
      sliderRect.center.dy,
    );
    await tester.dragFrom(thumb, const Offset(80, 0));
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 250));

    final PeqEditorState state = containerOf(tester)
        .read(peqControllerProvider)
        .value!;
    expect(state.draft.preamp, greaterThan(0));
    expect(state.draft.autoPreamp, isFalse);
  });

  testWidgets('auto preamp effective value refreshes after a band edit', (
    WidgetTester tester,
  ) async {
    await _openEqualizer(tester);
    final PeqController peq = containerOf(tester)
        .read(peqControllerProvider.notifier);

    peq.setAutoPreamp(true);
    await tester.pump(const Duration(milliseconds: 250));

    final Finder gainField = find
        .descendant(
          of: find.byType(PeqBandEditor).at(1),
          matching: find.byType(TextField),
        )
        .at(2);
    await tester.enterText(gainField, '6');
    await tester.testTextInput.receiveAction(TextInputAction.done);
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 250));

    PeqEditorState state = containerOf(tester)
        .read(peqControllerProvider)
        .value!;
    expect(state.draft.autoPreamp, isTrue);
    expect(
      state.draft.effectivePreamp,
      -6.0,
      reason: 'the Rust-computed auto preamp replaces the stale draft copy',
    );

    // Turning auto off adopts that effective value as the stored preamp.
    peq.setAutoPreamp(false);
    state = containerOf(tester).read(peqControllerProvider).value!;
    expect(state.draft.preamp, -6.0);
  });

  testWidgets('selecting a profile cancels a pending debounced apply', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await _openEqualizer(tester);

    final Finder gainField = find
        .descendant(
          of: find.byType(PeqBandEditor).at(1),
          matching: find.byType(TextField),
        )
        .at(2);
    await tester.enterText(gainField, '6');
    await tester.testTextInput.receiveAction(TextInputAction.done);
    await tester.pump();
    // The FLAT edit is still inside its debounce window; switch profiles now.
    await tester.tap(find.byType(DropdownMenu<String>));
    await tester.pumpAndSettle();
    await tester.tap(find.text('HARMAN').last);
    await tester.pumpAndSettle();
    await tester.pump(const Duration(milliseconds: 250));

    expect(bridge.peqCurrent.name, 'HARMAN');
    // The debounce may legitimately fire while the menu opens (before the selection),
    // but nothing may apply the stale FLAT draft after HARMAN was applied.
    await tester.pump(const Duration(milliseconds: 300));
    final List<BridgeCall> applies = bridge.calls
        .where((BridgeCall c) => c.name == 'applyPeqProfile')
        .toList(growable: false);
    expect(applies, isNotEmpty);
    expect(
      (applies.last.argument as PeqProfile).name,
      'HARMAN',
      reason: 'the stale debounced apply must not overwrite the selection',
    );
  });

  testWidgets('the equalizer does not overflow at 620 dp', (
    WidgetTester tester,
  ) async {
    await pumpApp(tester, size: const Size(620, 900));
    containerOf(tester).read(routerProvider).go('/settings/equalizer');
    await tester.pumpAndSettle();

    expect(tester.takeException(), isNull);
    // Below the 680 dp breakpoint the bands are cards, not the fixed-width table row.
    expect(find.byType(ExpansionTile), findsWidgets);
  });

  testWidgets('selecting a preset loads and applies it', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await _openEqualizer(tester);

    // The picker is a DropdownMenu labeled Profile; open it and pick HARMAN.
    await tester.tap(find.byType(DropdownMenu<String>));
    await tester.pumpAndSettle();
    await tester.tap(find.text('HARMAN').last);
    await tester.pumpAndSettle();
    await tester.pump(const Duration(milliseconds: 250));

    expect(bridge.peqCurrent.name, 'HARMAN');
    expect(bridge.peqCurrent.bands.first.gain, 5.5);
  });
}
