/// Number, duration and calendar formatting for Stats and Recap (WP5.7).
///
/// Pure formatting only (locale in, string out): the aggregation already happened in Rust
/// (§7.3 rule 6). The shapes mirror the 1.0 stats page: thousands separators, and listening
/// time in minutes below ten hours, whole hours above.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:intl/intl.dart';

/// `1234567` -> `1,234,567` in [locale].
String statsThousands(int value, String locale) =>
    NumberFormat.decimalPattern(locale).format(value);

/// Listening time: minutes, or whole hours from 600 minutes up (1.0 `duration`).
/// The unit words come from ARB; the numbers are grouped for [locale].
String statsListeningDuration(int ms, String locale, AppLocalizations l10n) {
  final int minutes = ms ~/ 60000;
  if (minutes >= 600) {
    return l10n.statsDurationHours(statsThousands(minutes ~/ 60, locale));
  }
  return l10n.statsDurationMinutes(statsThousands(minutes, locale));
}

/// Whole minutes of [ms], grouped (the recap minutes slide's big number).
String statsMinutes(int ms, String locale) =>
    statsThousands(ms ~/ 60000, locale);

/// The signed percent change of [totalMs] against [prevTotalMs], preformatted (`+12%`,
/// `-8%`); null when there is no previous period to compare against.
String? statsDeltaChange(int totalMs, int? prevTotalMs) {
  if (prevTotalMs == null || prevTotalMs <= 0) {
    return null;
  }
  final double pct = (totalMs - prevTotalMs) / prevTotalMs * 100;
  final int rounded = pct.round();
  return '${rounded >= 0 ? '+' : ''}$rounded%';
}

/// Whether the delta of [totalMs] against [prevTotalMs] is a rise (for its colour).
bool statsDeltaIsUp(int totalMs, int? prevTotalMs) =>
    prevTotalMs != null && totalMs >= prevTotalMs;

/// The twelve month names of [locale], January first.
List<String> statsMonthNames(String locale) => <String>[
  for (int month = 1; month <= 12; month++)
    DateFormat.MMMM(locale).format(DateTime(2001, month)),
];

/// One decimal place for the recap minutes slide (`12.4`), locale-aware.
String statsOneDecimal(double value, String locale) =>
    NumberFormat.decimalPattern(locale).format((value * 10).round() / 10);

/// Localised display name for a [ListenSource].
String statsSourceLabel(AppLocalizations l10n, ListenSource source) =>
    switch (source) {
      ListenSource.local => l10n.statsSourceLocal,
      ListenSource.spotify => l10n.statsSourceSpotify,
      ListenSource.appleMusic => l10n.statsSourceAppleMusic,
      ListenSource.lastFm => l10n.statsSourceLastFm,
      ListenSource.listenBrainz => l10n.statsSourceListenBrainz,
      ListenSource.youTubeMusic => l10n.statsSourceYouTubeMusic,
    };
