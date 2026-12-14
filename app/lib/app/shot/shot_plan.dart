/// The `AZUROSE_SHOT` screenshot mode's configuration (WP4.5).
///
/// `AZUROSE_SHOT=<dir>` turns the mode on; `AZUROSE_SHOT_STEPS=step[@ms],…` lists the steps.
/// A step without `@ms` waits the default settle time, a step with `@ms` waits that many
/// milliseconds instead. Parsing is pure so the vocabulary and its errors are unit tested; the
/// running app only reads the environment once, in `main.dart`.
///
/// The vocabulary is what the UI can actually do through the router and controllers:
/// `lib` (Library), `detail` (open the first album), `back`, `play` (play the first album),
/// `toggle` (play/pause), `next`, `search`, `light` and `dark` (force the colour scheme),
/// plus the WP5.1 shell states `pane` (supporting pane on Up next), `pane-lyrics`
/// (Lyrics tab) and `player` (full-player route), the WP5.5 settings states
/// `settings` (Settings index) and `settings-eq` (Equalizer group), plus the WP5.2
/// library tabs `lib-artists`/`lib-tracks` and the first artist's detail (`artist`), plus
/// WP5.13's `onboarding` (the first-run welcome screen; needs a fresh app dir
/// with no library folders and no tracks, or the router gate sends it back), plus
/// WP5.7's `stats` (the Stats destination) and `stats-recap` (last year's recap story).
/// Window-size steps are not offered: the Linux runner has no resize channel yet (WP4.3 only
/// sizes the GTK window once), so the goldens cover the size classes instead.
library;

/// One step of the shot script.
final class ShotStep {
  const ShotStep(this.name, {this.settle});

  /// The step name, one of [shotStepNames].
  final String name;

  /// How long to let the UI settle after the step, or null for the default.
  final Duration? settle;
}

/// The shot mode configuration.
final class ShotPlan {
  const ShotPlan({required this.directory, required this.steps});

  /// The directory the PNGs are written to, exactly as given in `AZUROSE_SHOT`.
  final String directory;

  /// The steps to walk, in order.
  final List<ShotStep> steps;

  /// The settle time of a step without `@ms`.
  static const Duration defaultSettle = Duration(milliseconds: 1500);

  /// The environment variable that turns the mode on.
  static const String directoryVariable = 'AZUROSE_SHOT';

  /// The environment variable that lists the steps.
  static const String stepsVariable = 'AZUROSE_SHOT_STEPS';

  /// Reads the environment; null when the mode is off.
  ///
  /// An unset or whitespace-only `AZUROSE_SHOT` disables the mode, while an invalid step list
  /// throws [FormatException] so a typo can never silently capture the wrong screens. An unset
  /// step list captures the initial state once (`lib`), which keeps `AZUROSE_SHOT=out` useful on
  /// its own.
  static ShotPlan? fromEnvironment(Map<String, String> environment) {
    final String? directory = environment[directoryVariable];
    if (directory == null || directory.trim().isEmpty) {
      return null;
    }
    return ShotPlan(
      directory: directory,
      steps: parseShotSteps(environment[stepsVariable] ?? 'lib'),
    );
  }

  /// The settle time for [step]: its own `@ms`, or [defaultSettle].
  static Duration settleFor(ShotStep step) => step.settle ?? defaultSettle;
}

/// The steps the P4 UI implements.
const Set<String> shotStepNames = <String>{
  'lib',
  'detail',
  'back',
  'play',
  'toggle',
  'next',
  'search',
  'light',
  'dark',
  'pane',
  'pane-lyrics',
  'player',
  'settings',
  'settings-eq',
  'lib-artists',
  'lib-tracks',
  'artist',
  'onboarding',
  'stats',
  'stats-recap',
};

/// Parses `AZUROSE_SHOT_STEPS` (`step,step@ms,…`).
///
/// A missing or empty step list is a [FormatException]: the caller decides whether that is an
/// error, and the shell default is the single `lib` step. An unknown name or an invalid `@ms`
/// fails loudly, naming the offending token.
List<ShotStep> parseShotSteps(String spec) {
  final List<String> tokens = spec.split(',');
  if (tokens.length == 1 && tokens.first.trim().isEmpty) {
    throw const FormatException('the step list is empty');
  }
  final List<ShotStep> steps = <ShotStep>[];
  for (final String raw in tokens) {
    final String token = raw.trim();
    if (token.isEmpty) {
      throw FormatException('empty step in "$spec"');
    }
    final int at = token.indexOf('@');
    final String name = at < 0 ? token : token.substring(0, at);
    if (!shotStepNames.contains(name)) {
      throw FormatException(
        'unknown step "$name"; known steps: ${shotStepNames.join(', ')}',
      );
    }
    Duration? settle;
    if (at >= 0) {
      final String value = token.substring(at + 1);
      final int? milliseconds = int.tryParse(value);
      if (milliseconds == null || milliseconds < 0) {
        throw FormatException(
          'invalid settle time "$value" in step "$token"; use @<milliseconds>',
        );
      }
      settle = Duration(milliseconds: milliseconds);
    }
    steps.add(ShotStep(name, settle: settle));
  }
  return steps;
}
