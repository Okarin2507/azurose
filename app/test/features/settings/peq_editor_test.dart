/// The PEQ editor (UX_SPEC §4.8): graph from Rust curve points, band add/remove/edit,
/// preamp slider, and the debounced live apply back to the engine.
library;

import 'package:azurose/app/router.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/features/settings/application/peq_controller.dart';
import 'package:azurose/features/settings/presentation/widgets/peq_band_editor.dart';
import 'package:azurose/features/settings/presentation/widgets/peq_response_graph.dart';

import 'dart:async' show Completer;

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

  testWidgets('a stale in-flight apply cannot overwrite a newer selection', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await _openEqualizer(tester);
    final PeqController peq = containerOf(tester)
        .read(peqControllerProvider.notifier);
    final Completer<void> staleGate = Completer<void>();
    final Completer<void> selectionGate = Completer<void>();
    bridge.peqApplyGates.addAll(<Completer<void>>[staleGate, selectionGate]);

    // Edit band 2's gain; the debounced apply fires and blocks on the first gate.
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

    // Select HARMAN while the FLAT apply is still in flight (second gate).
    final Future<bool> selecting = peq.selectProfile(fakePresetProfile);
    await tester.pump();
    selectionGate.complete();
    await selecting;
    await tester.pump();

    // Release the stale FLAT apply last: its result must be discarded by token.
    staleGate.complete();
    await tester.pump(const Duration(milliseconds: 50));

    final PeqEditorState state = containerOf(tester)
        .read(peqControllerProvider)
        .value!;
    expect(state.draft.name, 'HARMAN');
    expect(state.draft.bands[0].gain, 5.5);
    double dbAt(double hz) => state.curve
        .reduce(
          (PeqCurvePoint a, PeqCurvePoint b) =>
              (a.freqHz - hz).abs() < (b.freqHz - hz).abs() ? a : b,
        )
        .db;
    expect(
      dbAt(105),
      greaterThan(dbAt(1000)),
      reason: 'the curve is HARMAN (low-shelf peak), not the stale FLAT edit',
    );
  });

  testWidgets('on direct output a band edit is not reverted by Saved events', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await _openEqualizer(tester);
    bridge.peqDirectActive = true;

    final Finder gainField = find
        .descendant(
          of: find.byType(PeqBandEditor).at(1),
          matching: find.byType(TextField),
        )
        .at(2);
    await tester.enterText(gainField, '6');
    await tester.testTextInput.receiveAction(TextInputAction.done);
    await tester.pump();
    // The debounced apply runs; the fake (like the engine on direct output) emits
    // Settings::Saved without storing the profile, and the generation listener fires.
    await tester.pump(const Duration(milliseconds: 250));
    await tester.pumpAndSettle();

    final PeqEditorState state = containerOf(tester)
        .read(peqControllerProvider)
        .value!;
    expect(
      state.draft.bands[1].gain,
      6,
      reason: 'the draft edit must survive the Saved-driven profile refresh',
    );
    expect(
      bridge.peqCurrent.bands[1].gain,
      0,
      reason: 'the engine really did refuse the profile on direct output',
    );
  });

  testWidgets('an external backup import is followed by the editor', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await _openEqualizer(tester);
    final PeqController peq = containerOf(tester)
        .read(peqControllerProvider.notifier);

    // A desktop backup import replaces the live profile and the engine emits Saved.
    bridge.peqCurrent = fakePresetProfile;
    bridge.emitSettingsSaved();
    await tester.pumpAndSettle();

    PeqEditorState state = containerOf(tester)
        .read(peqControllerProvider)
        .value!;
    expect(state.draft.name, 'HARMAN');
    expect(state.draft.bands[0].gain, 5.5);

    // The next edit builds on HARMAN instead of re-applying the stale FLAT draft.
    peq.updateBand(1, state.draft.bands[1].copyWith(gain: 6));
    await tester.pump(const Duration(milliseconds: 250));
    state = containerOf(tester).read(peqControllerProvider).value!;
    expect(bridge.peqCurrent.name, 'HARMAN');
    expect(bridge.peqCurrent.bands[0].gain, 5.5);
    expect(bridge.peqCurrent.bands[1].gain, 6);
  });

  testWidgets('an external change does not replace a pending edit', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await _openEqualizer(tester);
    final PeqController peq = containerOf(tester)
        .read(peqControllerProvider.notifier);
    final PeqProfile flat = containerOf(tester)
        .read(peqControllerProvider)
        .value!
        .draft;

    peq.updateBand(1, flat.bands[1].copyWith(gain: 6));
    bridge.peqCurrent = fakePresetProfile;
    bridge.emitSettingsSaved();
    await tester.pump();
    await tester.pump();

    expect(
      containerOf(tester)
          .read(peqControllerProvider)
          .value!
          .draft
          .bands[1]
          .gain,
      6,
      reason: 'the edit has not reached the engine yet, so it wins',
    );
    await tester.pump(const Duration(milliseconds: 250));
    expect(bridge.peqCurrent.name, flat.name);
    expect(bridge.peqCurrent.bands[1].gain, 6);
  });

  testWidgets('an edit made while an import is in flight survives the reload', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await _openEqualizer(tester);
    final PeqController peq = containerOf(tester)
        .read(peqControllerProvider.notifier);
    final PeqProfile flat = containerOf(tester)
        .read(peqControllerProvider)
        .value!
        .draft;
    final Completer<void> gate = Completer<void>();
    bridge.peqProfileOpGate = gate;

    final Future<bool> importing = peq.importFile('/eq/autoeq.txt');
    await tester.pump();
    peq.updateBand(0, flat.bands[0].copyWith(gain: 7));
    gate.complete();
    expect(await importing, isTrue);
    await tester.pump();

    final PeqEditorState state = containerOf(tester)
        .read(peqControllerProvider)
        .value!;
    expect(
      state.draft.bands,
      hasLength(flat.bands.length),
      reason: 'the reload must not replace a draft whose edit has not applied',
    );
    expect(state.draft.bands[0].gain, 7);
    expect(state.profiles.map((PeqProfile p) => p.name), contains('Imported'));
    await tester.pump(const Duration(milliseconds: 250));
    expect(bridge.peqCurrent.bands[0].gain, 7);
  });

  testWidgets('saving another setting does not cancel a pending band edit', (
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

    // Toggling the Equalizer switch saves settings (the fake emits Saved) while the
    // band edit's debounce is still pending.
    await tester.tap(
      find.descendant(
        of: find.widgetWithText(SwitchListTile, 'Equalizer'),
        matching: find.byType(Switch),
      ),
    );
    await tester.pumpAndSettle();
    await tester.pump(const Duration(milliseconds: 250));

    final PeqEditorState state = containerOf(tester)
        .read(peqControllerProvider)
        .value!;
    expect(state.draft.bands[1].gain, 6);
    expect(
      bridge.peqCurrent.bands[1].gain,
      6,
      reason: 'the pending apply still fired after the unrelated save',
    );
  });

  testWidgets('after removing a band the next band still commits on blur', (
    WidgetTester tester,
  ) async {
    await _openEqualizer(tester);

    await tester.tap(find.byTooltip('Remove band').first);
    await tester.pump();

    // The reused editor State at index 0 now edits the former second band; typing
    // and blurring (Tab) must commit, not be swallowed by the remove's suppress flag.
    final Finder gainField = find
        .descendant(
          of: find.byType(PeqBandEditor).at(0),
          matching: find.byType(TextField),
        )
        .at(2);
    await tester.enterText(gainField, '7');
    // Blur without the done action: dropping focus commits on blur (Tab would land in
    // this band's Q field and not count as leaving the editor).
    FocusManager.instance.primaryFocus?.unfocus();
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 250));

    final PeqEditorState state = containerOf(tester)
        .read(peqControllerProvider)
        .value!;
    expect(state.draft.bands, hasLength(2));
    expect(state.draft.bands[0].gain, 7);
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
