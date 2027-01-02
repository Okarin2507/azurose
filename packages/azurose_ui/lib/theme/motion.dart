import 'package:flutter/physics.dart';
import 'package:material_ui/material_ui.dart';

/// The two official Material motion schemes.
///
/// The standard scheme settles with minimal bounce and suits utilitarian
/// products; the expressive scheme overshoots and suits hero moments
/// (§3.6 rule 1 keeps Azurose on the Expressive variant).
enum AzuroseMotionScheme {
  /// Minimal bounce, suited to utilitarian products.
  standard,

  /// Overshoot and bounce, for hero moments and key interactions.
  expressive,
}

/// The official Material 3 spring tokens, exposed to the widget tree.
///
/// This is a [ThemeExtension], not a component: every value is a
/// [SpringDescription] from `material_ui`'s `Springs` table, and nothing is
/// re-derived or tuned here. Use it with [simulation] and
/// `AnimationController.animateWith`, for example
/// `controller.animateWith(Simulation(...))`, or with [SpringSimulation].
///
/// Durations, curves and state layers are not motion physics; a short fade
/// still uses the component defaults, not a spring.
@immutable
class AzuroseMotion extends ThemeExtension<AzuroseMotion> {
  /// Creates a motion token set from official spring descriptions.
  const AzuroseMotion({
    required this.scheme,
    required this.spatialDefault,
    required this.spatialFast,
    required this.spatialSlow,
    required this.effectsDefault,
    required this.effectsFast,
    required this.effectsSlow,
  });

  /// The standard motion scheme: minimal bounce.
  static const AzuroseMotion standard = AzuroseMotion(
    scheme: AzuroseMotionScheme.standard,
    spatialDefault: Springs.standardDefaultSpatial,
    spatialFast: Springs.standardFastSpatial,
    spatialSlow: Springs.standardSlowSpatial,
    effectsDefault: Springs.standardDefaultEffects,
    effectsFast: Springs.standardFastEffects,
    effectsSlow: Springs.standardSlowEffects,
  );

  /// The expressive motion scheme: overshoot and bounce. The default of
  /// `buildTheme`.
  static const AzuroseMotion expressive = AzuroseMotion(
    scheme: AzuroseMotionScheme.expressive,
    spatialDefault: Springs.expressiveDefaultSpatial,
    spatialFast: Springs.expressiveFastSpatial,
    spatialSlow: Springs.expressiveSlowSpatial,
    effectsDefault: Springs.expressiveDefaultEffects,
    effectsFast: Springs.expressiveFastEffects,
    effectsSlow: Springs.expressiveSlowEffects,
  );

  /// The motion scheme these tokens come from.
  final AzuroseMotionScheme scheme;

  /// Default speed, for movement such as position, size, rotation and radius.
  final SpringDescription spatialDefault;

  /// Fast speed, for small elements in motion.
  final SpringDescription spatialFast;

  /// Slow speed, for large elements in motion.
  final SpringDescription spatialSlow;

  /// Default speed, for properties that must not overshoot (colour, opacity).
  final SpringDescription effectsDefault;

  /// Fast speed for effects.
  final SpringDescription effectsFast;

  /// Slow speed for effects.
  final SpringDescription effectsSlow;

  /// A [SpringSimulation] driven by one of the official spring tokens.
  ///
  /// Pass [start] and [end] in the units of the property being animated (for
  /// example a width, a normalized 0..1 progress, or an opacity).
  SpringSimulation simulation(
    SpringDescription spring, {
    double start = 0,
    double end = 1,
    double velocity = 0,
  }) => SpringSimulation(spring, start, end, velocity);

  /// The official incoming transition curve paired with this motion scheme.
  Curve get emphasizedDecelerate => scheme == AzuroseMotionScheme.expressive
      ? Easing.emphasizedDecelerate
      : Easing.standardDecelerate;

  /// The official outgoing transition curve paired with this motion scheme.
  Curve get emphasizedAccelerate => scheme == AzuroseMotionScheme.expressive
      ? Easing.emphasizedAccelerate
      : Easing.standardAccelerate;

  /// The official standard symmetric easing curve (colour, opacity, fades).
  Curve get standardCurve => Easing.standard;

  /// Micro-interactions (hover tint, pill highlight, small badge shifts).
  Duration get fastDuration => Durations.short3;

  /// Standard control state changes (icons, list tiles, compact transitions).
  Duration get standardDuration => Durations.short4;

  /// Medium transitions (panes, route switches, snackbars, floating cards).
  Duration get mediumDuration => Durations.medium1;

  /// Emphasized hero transitions (full-player route, cover swaps, lyric glide).
  Duration get emphasizedDuration => Durations.medium2;

  /// Long hero transitions (breathing cover scale, slow emphasis).
  Duration get slowDuration => Durations.medium4;

  /// Resolves [duration] to [Duration.zero] when reduced motion is active.
  Duration resolveDuration(BuildContext context, Duration duration) =>
      MediaQuery.disableAnimationsOf(context) ? Duration.zero : duration;

  /// The motion tokens of the ambient theme.
  ///
  /// Returns [expressive] when the theme was not built by `buildTheme`, so a
  /// widget used in isolation still animates with the official tokens.
  static AzuroseMotion of(BuildContext context) {
    final AzuroseMotion? motion = Theme.of(context).extension<AzuroseMotion>();
    assert(
      motion != null,
      'No AzuroseMotion in the ambient theme; build the theme with buildTheme() '
      'from package:azurose_ui.',
    );
    return motion ?? expressive;
  }

  @override
  AzuroseMotion copyWith({
    AzuroseMotionScheme? scheme,
    SpringDescription? spatialDefault,
    SpringDescription? spatialFast,
    SpringDescription? spatialSlow,
    SpringDescription? effectsDefault,
    SpringDescription? effectsFast,
    SpringDescription? effectsSlow,
  }) {
    return AzuroseMotion(
      scheme: scheme ?? this.scheme,
      spatialDefault: spatialDefault ?? this.spatialDefault,
      spatialFast: spatialFast ?? this.spatialFast,
      spatialSlow: spatialSlow ?? this.spatialSlow,
      effectsDefault: effectsDefault ?? this.effectsDefault,
      effectsFast: effectsFast ?? this.effectsFast,
      effectsSlow: effectsSlow ?? this.effectsSlow,
    );
  }

  /// Spring tokens are discrete: a mid-theme-animation value flips at the
  /// halfway point instead of interpolating stiffness and damping.
  @override
  AzuroseMotion lerp(ThemeExtension<AzuroseMotion>? other, double t) {
    if (other is! AzuroseMotion) {
      return this;
    }
    return t < 0.5 ? this : other;
  }
}
