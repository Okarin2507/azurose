/// Localized period labels for Stats and Recap (WP5.7).
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/features/stats/presentation/widgets/stats_format.dart';
import 'package:intl/intl.dart';
import 'package:material_ui/material_ui.dart';

/// The one-line name of [period] ("March 2026", "2026", "Last 4 weeks", …).
String statsPeriodLabel(BuildContext context, RecapPeriod period) {
  final AppLocalizations l10n = AppLocalizations.of(context);
  final String locale = Localizations.localeOf(context).languageCode;
  return switch (period.kind) {
    RecapPeriodKind.month =>
      '${statsMonthNames(locale)[period.month - 1]} ${period.year}',
    RecapPeriodKind.year => '${period.year}',
    RecapPeriodKind.thisWeek => l10n.statsPeriodThisWeek,
    RecapPeriodKind.last4Weeks => l10n.statsPeriodLast4Weeks,
    RecapPeriodKind.last6Months => l10n.statsPeriodLast6Months,
    RecapPeriodKind.lifetime => l10n.statsRangeLifetime,
  };
}

/// A short date for chart semantics (`3 Mar 2026`), locale-aware.
String statsShortDate(BuildContext context, int ms) {
  final String locale = Localizations.localeOf(context).languageCode;
  return DateFormat.yMMMd(locale)
      .format(DateTime.fromMillisecondsSinceEpoch(ms));
}
