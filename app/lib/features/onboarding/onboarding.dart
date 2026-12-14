/// Onboarding's public surface: its route and entry widget only (§3.8 Dart rule 1).
library;

export 'package:azurose/features/onboarding/presentation/pages/onboarding_page.dart';

/// Onboarding's route (UX_SPEC §3.1 S16).
abstract final class OnboardingRoutes {
  /// The first-run screen; reachable only while no library source exists.
  static const String onboarding = '/welcome';
}
