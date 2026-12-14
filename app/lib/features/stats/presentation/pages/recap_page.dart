/// Recap (S15, UX_SPEC §4.9): the fullscreen recap story, opened from Stats or from
/// the due-recap card. The route is a fullscreen dialog page on every size class.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/features/stats/presentation/sections/recap_story_section.dart';
import 'package:material_ui/material_ui.dart';

/// The recap story page; [period] comes from the route (see `StatsRoutes.recapFor`).
class RecapPage extends StatelessWidget {
  const RecapPage({required this.period, this.fromDue = false, super.key});

  final RecapPeriod period;

  /// Opened from the due card on Stats.
  final bool fromDue;

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      body: RecapStorySection(period: period, fromDue: fromDue),
    );
  }
}
