/// The Stats one time control (UX-D25, WP5.7): rolling `SegmentedButton` ranges
/// with an empty selection allowed, plus the month/year picker button or the
/// picked-period chip with its steppers. Scrolls horizontally on compact.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/features/stats/application/stats_controller.dart';
import 'package:azurose/features/stats/presentation/widgets/stats_dialogs.dart';
import 'package:azurose/features/stats/presentation/widgets/stats_period_text.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

/// The one time control (UX-D25): rolling `SegmentedButton` ranges with an empty
/// selection allowed, plus the month/year picker button or the picked-period chip with
/// its steppers. Scrolls horizontally on compact.
class StatsPeriodControl extends ConsumerWidget {
  const StatsPeriodControl({required this.state, super.key});

  final StatsState state;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final StatsController controller = ref.read(
      statsControllerProvider.notifier,
    );
    final RecapPeriod period = state.period;
    final bool rolling =
        period.kind == RecapPeriodKind.thisWeek ||
        period.kind == RecapPeriodKind.last4Weeks ||
        period.kind == RecapPeriodKind.last6Months ||
        period.kind == RecapPeriodKind.lifetime;
    final Set<RecapPeriodKind> selected = rolling
        ? <RecapPeriodKind>{period.kind}
        : <RecapPeriodKind>{};
    final DateTime now = DateTime.now();
    final bool canPrev = period.kind == RecapPeriodKind.month
        ? period.year > 2000 || period.month > 1
        : period.year > 2000;
    final bool canNext = period.kind == RecapPeriodKind.month
        ? period.year < now.year ||
              (period.year == now.year && period.month < now.month)
        : period.year < now.year;
    return SingleChildScrollView(
      scrollDirection: Axis.horizontal,
      child: Row(
        children: <Widget>[
          SegmentedButton<RecapPeriodKind>(
            showSelectedIcon: false,
            emptySelectionAllowed: true,
            segments: <ButtonSegment<RecapPeriodKind>>[
              ButtonSegment<RecapPeriodKind>(
                value: RecapPeriodKind.thisWeek,
                label: Text(l10n.statsRangeWeek),
              ),
              ButtonSegment<RecapPeriodKind>(
                value: RecapPeriodKind.last4Weeks,
                label: Text(l10n.statsRange4Weeks),
              ),
              ButtonSegment<RecapPeriodKind>(
                value: RecapPeriodKind.last6Months,
                label: Text(l10n.statsRange6Months),
              ),
              ButtonSegment<RecapPeriodKind>(
                value: RecapPeriodKind.lifetime,
                label: Text(l10n.statsRangeLifetime),
              ),
            ],
            selected: selected,
            onSelectionChanged: (Set<RecapPeriodKind> selection) {
              if (selection.isEmpty) {
                return;
              }
              controller.setPeriod(switch (selection.first) {
                RecapPeriodKind.thisWeek => const RecapPeriod.thisWeek(),
                RecapPeriodKind.last6Months => const RecapPeriod.last6Months(),
                RecapPeriodKind.lifetime => const RecapPeriod.lifetime(),
                _ => const RecapPeriod.last4Weeks(),
              });
            },
          ),
          const SizedBox(width: 12),
          if (period.canRecap) ...<Widget>[
            IconButton(
              tooltip: period.kind == RecapPeriodKind.year
                  ? l10n.statsPreviousYear
                  : l10n.statsPreviousMonth,
              icon: const _ChevronLeft(),
              onPressed: !canPrev
                  ? null
                  : () => controller.setPeriod(
                      period.kind == RecapPeriodKind.year
                          ? RecapPeriod.year(period.year - 1)
                          : period.previousMonth(),
                    ),
            ),
            InputChip(
              label: Text(statsPeriodLabel(context, period)),
              onDeleted: () =>
                  controller.setPeriod(const RecapPeriod.last4Weeks()),
            ),
            IconButton(
              tooltip: period.kind == RecapPeriodKind.year
                  ? l10n.statsNextYear
                  : l10n.statsNextMonth,
              icon: const Icon(AzuroseIcons.chevronRight),
              onPressed: !canNext
                  ? null
                  : () => controller.setPeriod(
                      period.kind == RecapPeriodKind.year
                          ? RecapPeriod.year(period.year + 1)
                          : period.nextMonth(),
                    ),
            ),
          ] else
            OutlinedButton(
              onPressed: () async {
                final RecapPeriod? picked = await showStatsPeriodPicker(
                  context,
                  initial: period,
                );
                if (picked != null) {
                  controller.setPeriod(picked);
                }
              },
              child: Text(l10n.statsPickMonthOrYear),
            ),
        ],
      ),
    );
  }
}

/// A left-pointing chevron (the subset has only the right glyph; the symmetric glyph
/// rotated a half-turn points left).
class _ChevronLeft extends StatelessWidget {
  const _ChevronLeft();

  @override
  Widget build(BuildContext context) {
    return Transform.rotate(
      angle: 3.141592653589793,
      child: const Icon(AzuroseIcons.chevronRight),
    );
  }
}
