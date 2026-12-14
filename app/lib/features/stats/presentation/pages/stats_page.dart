/// Stats (S14, UX_SPEC §4.9): the listening statistics destination.
library;

import 'package:azurose/features/stats/presentation/layouts/stats_layout.dart';
import 'package:flutter/widgets.dart';

/// Listening statistics.
class StatsPage extends StatelessWidget {
  const StatsPage({super.key});

  @override
  Widget build(BuildContext context) => const StatsLayout();
}
