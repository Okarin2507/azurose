/// The `AZUROSE_SHOT` step parser (WP4.5): a pure function, so its vocabulary and its loud
/// failures are tested without an engine or a window.
library;

import 'package:azurose/app/shot/shot_plan.dart';
import 'package:flutter_test/flutter_test.dart';

void main() {
  test('parses steps with and without a settle time', () {
    final List<ShotStep> steps = parseShotSteps('lib,detail@2500,play@0');

    expect(steps.map((ShotStep step) => step.name), <String>[
      'lib',
      'detail',
      'play',
    ]);
    expect(steps[0].settle, isNull);
    expect(steps[1].settle, const Duration(milliseconds: 2500));
    expect(steps[2].settle, Duration.zero);
    expect(ShotPlan.settleFor(steps[0]), ShotPlan.defaultSettle);
    expect(ShotPlan.settleFor(steps[1]), const Duration(milliseconds: 2500));
  });

  test('trims whitespace around steps', () {
    final List<ShotStep> steps = parseShotSteps(' lib , dark@10 ');

    expect(steps.map((ShotStep step) => step.name), <String>['lib', 'dark']);
    expect(steps[1].settle, const Duration(milliseconds: 10));
  });

  test('every documented step is accepted', () {
    for (final String name in shotStepNames) {
      expect(parseShotSteps(name).single.name, name);
    }
  });

  test('an unknown step fails loudly and names the token', () {
    expect(
      () => parseShotSteps('lib,window'),
      throwsA(
        isA<FormatException>().having(
          (FormatException error) => error.message,
          'message',
          contains('unknown step "window"'),
        ),
      ),
    );
  });

  test('an invalid settle time fails loudly', () {
    for (final String spec in <String>['lib@abc', 'lib@-1', 'lib@']) {
      expect(
        () => parseShotSteps(spec),
        throwsA(isA<FormatException>()),
        reason: spec,
      );
    }
  });

  test('an empty step list fails instead of capturing nothing', () {
    for (final String spec in <String>['', ' ', ',', 'lib,,play']) {
      expect(
        () => parseShotSteps(spec),
        throwsA(isA<FormatException>()),
        reason: '"$spec"',
      );
    }
  });

  test('an unset AZUROSE_SHOT turns the mode off', () {
    expect(ShotPlan.fromEnvironment(<String, String>{}), isNull);
    expect(
      ShotPlan.fromEnvironment(<String, String>{'AZUROSE_SHOT': '  '}),
      isNull,
    );
  });

  test('AZUROSE_SHOT alone captures the initial library once', () {
    final ShotPlan plan = ShotPlan.fromEnvironment(<String, String>{
      'AZUROSE_SHOT': 'out',
    })!;

    expect(plan.directory, 'out');
    expect(plan.steps.single.name, 'lib');
    expect(plan.steps.single.settle, isNull);
  });

  test('reads the directory and the step list from the environment', () {
    final ShotPlan plan = ShotPlan.fromEnvironment(<String, String>{
      'AZUROSE_SHOT': '/tmp/shots',
      'AZUROSE_SHOT_STEPS': 'lib,detail@2000,play',
    })!;

    expect(plan.directory, '/tmp/shots');
    expect(plan.steps.map((ShotStep step) => step.name), <String>[
      'lib',
      'detail',
      'play',
    ]);
  });

  test('parses the WP5.1 shell steps', () {
    final List<ShotStep> steps = parseShotSteps('lib,pane,pane-lyrics,player');
    expect(steps.map((ShotStep step) => step.name), <String>[
      'lib',
      'pane',
      'pane-lyrics',
      'player',
    ]);
  });

  test('parses the WP5.2 library steps', () {
    final List<ShotStep> steps = parseShotSteps(
      'lib-artists,lib-tracks,artist',
    );
    expect(steps.map((ShotStep step) => step.name), <String>[
      'lib-artists',
      'lib-tracks',
      'artist',
    ]);
  });

  test('keeps repeated steps (a toggle pair captures both states)', () {
    expect(
      parseShotSteps('toggle,toggle').map((ShotStep step) => step.name),
      <String>['toggle', 'toggle'],
    );
  });
}
