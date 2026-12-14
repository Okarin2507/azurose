/// Chart series preparation for Stats and Recap (WP5.7): bucket ticks by period
/// granularity, mirroring the 1.0 chart rules (the period dictates the grain, never the
/// data). Pure value shaping; the painter lives in `stats_bar_chart.dart`.
library;

import 'package:azurose/core/bridge/bridge.dart';

/// Bucket granularity of an activity chart.
enum StatsGrain { week, day, month, year }

/// The grain a period dictates (1.0 `Grain::of`).
StatsGrain statsGrainFor(RecapPeriod? period) => switch (period?.kind) {
  RecapPeriodKind.thisWeek => StatsGrain.week,
  RecapPeriodKind.year || RecapPeriodKind.last6Months => StatsGrain.month,
  RecapPeriodKind.lifetime => StatsGrain.year,
  _ => StatsGrain.day,
};

/// The values of a bucket series, in order.
List<int> statsBucketValues(List<RecapBucket> buckets) => <int>[
  for (final RecapBucket bucket in buckets) bucket.ms,
];

/// Tick labels under activity bars; empty means "no label here". [monthAbbrs] is the
/// locale's short month names (January first), [weekdayAbbrs] the short weekday names
/// (Monday first). At most about ten labels survive the thinning.
List<String> statsBucketTickLabels(
  List<RecapBucket> buckets,
  StatsGrain grain, {
  required List<String> monthAbbrs,
  required List<String> weekdayAbbrs,
}) {
  final int count = buckets.length;
  final int step = count == 0 ? 1 : (count / 10).ceil().clamp(1, count);
  final List<String> labels = <String>[];
  for (int i = 0; i < count; i++) {
    final DateTime at = DateTime.fromMillisecondsSinceEpoch(buckets[i].startMs);
    final bool stepped = i % step == 0;
    final String label = switch (grain) {
      StatsGrain.week =>
        stepped ? '${weekdayAbbrs[(at.weekday + 6) % 7]} ${at.day}' : '',
      StatsGrain.day =>
        (at.day == 1 || i == 0)
            ? '${at.day} ${monthAbbrs[at.month - 1]}'
            : (stepped ? at.day.toString() : ''),
      StatsGrain.month => stepped ? monthAbbrs[at.month - 1] : '',
      StatsGrain.year => stepped ? '${at.year}' : '',
    };
    labels.add(label);
  }
  return labels;
}

/// Tick labels under the 24 listening-clock bars: every third hour, two-digit.
List<String> statsHourTickLabels() => <String>[
  for (int h = 0; h < 24; h++)
    if (h % 3 == 0) h.toString().padLeft(2, '0') else '',
];

/// The busiest bucket's index, or -1 for an all-zero/empty series.
int statsPeakBucket(List<RecapBucket> buckets) {
  int peak = -1;
  int best = 0;
  for (int i = 0; i < buckets.length; i++) {
    if (buckets[i].ms > best) {
      best = buckets[i].ms;
      peak = i;
    }
  }
  return peak;
}

/// The busiest slot of a plain hour/weekday series, or -1 when all zero.
int statsPeakSlot(List<int> values) {
  int peak = -1;
  int best = 0;
  for (int i = 0; i < values.length; i++) {
    if (values[i] > best) {
      best = values[i];
      peak = i;
    }
  }
  return peak;
}
