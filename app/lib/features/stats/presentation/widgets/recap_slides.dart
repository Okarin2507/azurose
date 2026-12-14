/// The recap story's slides (WP5.7): poster slides built from the summary, in the 1.0
/// story's order, skipping the ones without data. Scheme roles and text styles only
/// (§3.6); ranking slides live in `recap_ranking_slides.dart`, closing slides in
/// `recap_closing_slides.dart`.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose_ui/widgets/cover_image.dart';
import 'package:azurose/features/stats/presentation/widgets/recap_closing_slides.dart';
import 'package:azurose/features/stats/presentation/widgets/recap_ranking_slides.dart';
import 'package:azurose/features/stats/presentation/widgets/stats_format.dart';
import 'package:azurose/features/stats/presentation/widgets/stats_period_text.dart';
import 'package:material_ui/material_ui.dart';

/// One slide of the story.
enum RecapSlideKind {
  intro,
  empty,
  minutes,
  first,
  artist,
  tracks,
  albums,
  months,
  activity,
  clock,
  habits,
  summary,
}

/// The slides worth showing for [summary], in order (1.0 `slides()`; the monthly
/// buckets of a year recap become the month-by-month slide, other periods get the
/// activity chart instead).
/// Whether the habits slide has anything to show.
bool hasRecapHabits(RecapSummary summary) =>
    (summary.busiestDay != null && summary.busiestDay!.ms > 0) ||
    summary.longestStreakDays > 0 ||
    summary.activeDays > 0 ||
    summary.newArtists > 0;

List<RecapSlideKind> recapSlidesFor(RecapSummary summary) {
  if (summary.listens == 0) {
    return const <RecapSlideKind>[RecapSlideKind.empty];
  }
  final List<RecapSlideKind> slides = <RecapSlideKind>[
    RecapSlideKind.intro,
    RecapSlideKind.minutes,
  ];
  if (summary.firstListen != null) {
    slides.add(RecapSlideKind.first);
  }
  if (summary.topArtists.isNotEmpty) {
    slides.add(RecapSlideKind.artist);
  }
  if (summary.topTracks.isNotEmpty) {
    slides.add(RecapSlideKind.tracks);
  }
  if (summary.topAlbums.isNotEmpty) {
    slides.add(RecapSlideKind.albums);
  }
  if (summary.period?.kind == RecapPeriodKind.year &&
      summary.monthlyTop.length >= 2) {
    slides.add(RecapSlideKind.months);
  } else if (summary.buckets.length >= 2 &&
      summary.buckets.any((RecapBucket b) => b.ms > 0)) {
    slides.add(RecapSlideKind.activity);
  }
  if (summary.hours.any((int h) => h > 0)) {
    slides.add(RecapSlideKind.clock);
  }
  if (hasRecapHabits(summary)) {
    slides.add(RecapSlideKind.habits);
  }
  slides.add(RecapSlideKind.summary);
  return slides;
}

/// The body of one slide.
class RecapSlides extends StatelessWidget {
  const RecapSlides({
    required this.kind,
    required this.summary,
    this.coverByTrackId = const <String, String?>{},
    super.key,
  });

  final RecapSlideKind kind;
  final RecapSummary summary;
  final Map<String, String?> coverByTrackId;

  @override
  Widget build(BuildContext context) {
    return switch (kind) {
      RecapSlideKind.intro => _IntroSlide(summary: summary),
      RecapSlideKind.empty => const _EmptySlide(),
      RecapSlideKind.minutes => _MinutesSlide(summary: summary),
      RecapSlideKind.first => _FirstSlide(
        summary: summary,
        coverByTrackId: coverByTrackId,
      ),
      RecapSlideKind.artist => _ArtistSlide(
        summary: summary,
        coverByTrackId: coverByTrackId,
      ),
      RecapSlideKind.tracks => RecapRankingTracksSlide(
        summary: summary,
        coverByTrackId: coverByTrackId,
      ),
      RecapSlideKind.albums => RecapRankingAlbumsSlide(
        summary: summary,
        coverByTrackId: coverByTrackId,
      ),
      RecapSlideKind.months => RecapMonthsSlide(summary: summary),
      RecapSlideKind.activity => RecapActivitySlide(summary: summary),
      RecapSlideKind.clock => RecapClockSlide(summary: summary),
      RecapSlideKind.habits => RecapHabitsSlide(summary: summary),
      RecapSlideKind.summary => RecapSummarySlide(summary: summary),
    };
  }
}

class RecapSlideFrame extends StatelessWidget {
  const RecapSlideFrame({required this.kicker, required this.child, super.key});

  final String kicker;
  final Widget child;

  @override
  Widget build(BuildContext context) {
    final TextTheme text = Theme.of(context).textTheme;
    final ColorScheme scheme = Theme.of(context).colorScheme;
    return Center(
      child: ConstrainedBox(
        constraints: const BoxConstraints(maxWidth: 820),
        child: Padding(
          padding: const EdgeInsets.symmetric(horizontal: 32, vertical: 24),
          child: Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: <Widget>[
              Text(
                kicker.toUpperCase(),
                style: text.labelLarge?.copyWith(
                  color: scheme.primary,
                  fontWeight: FontWeight.w600,
                ),
              ),
              const SizedBox(height: 20),
              child,
            ],
          ),
        ),
      ),
    );
  }
}

class RecapSlideBig extends StatelessWidget {
  const RecapSlideBig(this.text, {super.key});

  final String text;

  @override
  Widget build(BuildContext context) {
    final TextTheme textTheme = Theme.of(context).textTheme;
    return Text(
      text,
      style: textTheme.displaySmall?.copyWith(fontWeight: FontWeight.w700),
    );
  }
}

class _IntroSlide extends StatelessWidget {
  const _IntroSlide({required this.summary});

  final RecapSummary summary;

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final String locale = Localizations.localeOf(context).languageCode;
    final String periodLabel = summary.period == null
        ? ''
        : statsPeriodLabel(context, summary.period!);
    return RecapSlideFrame(
      kicker: l10n.statsRecapYourRecap(periodLabel),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        mainAxisSize: MainAxisSize.min,
        children: <Widget>[
          RecapSlideBig(
            l10n.statsRecapIntroBody(
              statsThousands(summary.listens, locale),
              statsThousands(summary.distinctArtists, locale),
              periodLabel,
            ),
          ),
          const SizedBox(height: 16),
          Text(
            l10n.statsRecapTapHint,
            style: Theme.of(context).textTheme.bodyMedium?.copyWith(
              color: Theme.of(context).colorScheme.onSurfaceVariant,
            ),
          ),
        ],
      ),
    );
  }
}

class _EmptySlide extends StatelessWidget {
  const _EmptySlide();

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final TextTheme text = Theme.of(context).textTheme;
    return Center(
      child: Column(
        mainAxisSize: MainAxisSize.min,
        children: <Widget>[
          Text(
            l10n.statsRecapEmptyTitle,
            style: text.headlineSmall?.copyWith(fontWeight: FontWeight.w600),
          ),
          const SizedBox(height: 8),
          Text(l10n.statsRecapEmptyBody),
        ],
      ),
    );
  }
}

class _MinutesSlide extends StatelessWidget {
  const _MinutesSlide({required this.summary});

  final RecapSummary summary;

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final String locale = Localizations.localeOf(context).languageCode;
    final ColorScheme scheme = Theme.of(context).colorScheme;
    final TextTheme text = Theme.of(context).textTheme;
    final double days = summary.totalMs / 86400000;
    final String? delta = statsDeltaChange(
      summary.totalMs,
      summary.prevTotalMs,
    );
    final TextStyle muted = text.bodyMedium!.copyWith(
      color: scheme.onSurfaceVariant,
    );
    return RecapSlideFrame(
      kicker: l10n.statsRecapMinutesLabel,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        mainAxisSize: MainAxisSize.min,
        children: <Widget>[
          RecapSlideBig(statsMinutes(summary.totalMs, locale)),
          const SizedBox(height: 8),
          Text(
            days >= 1
                ? l10n.statsRecapDaysOfMusic(statsOneDecimal(days, locale))
                : l10n.statsRecapHoursOfMusic(
                    statsOneDecimal(summary.totalMs / 3600000, locale),
                  ),
            style: muted,
          ),
          const SizedBox(height: 16),
          Text(
            '${l10n.statsPlaysLine(summary.listens, statsListeningDuration(summary.totalMs, locale))}'
            ' · ${l10n.statsRecapDifferentTracks(statsThousands(summary.distinctTracks, locale))}',
            style: text.bodyLarge,
          ),
          if (delta != null)
            Text(
              l10n.statsDeltaVsPrevious(delta),
              style: text.bodyMedium?.copyWith(
                color: statsDeltaIsUp(summary.totalMs, summary.prevTotalMs)
                    ? scheme.primary
                    : scheme.error,
              ),
            ),
        ],
      ),
    );
  }
}

class RecapSlideCoverTile extends StatelessWidget {
  const RecapSlideCoverTile({
    required this.path,
    required this.letter,
    this.size = 160,
    super.key,
  });

  final String? path;
  final String letter;
  final double size;

  @override
  Widget build(BuildContext context) {
    return ClipRRect(
      borderRadius: BorderRadius.circular(12),
      child: SizedBox(
        width: size,
        height: size,
        child: CoverImage(path: path, letter: letter),
      ),
    );
  }
}

class _FirstSlide extends StatelessWidget {
  const _FirstSlide({required this.summary, required this.coverByTrackId});

  final RecapSummary summary;
  final Map<String, String?> coverByTrackId;

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final String locale = Localizations.localeOf(context).languageCode;
    final RankedTrack first = summary.firstListen!;
    final TextTheme text = Theme.of(context).textTheme;
    final ColorScheme scheme = Theme.of(context).colorScheme;
    return RecapSlideFrame(
      kicker: l10n.statsRecapFirstListenKicker,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        mainAxisSize: MainAxisSize.min,
        children: <Widget>[
          if (first.id != null && coverByTrackId[first.id] != null) ...<Widget>[
            RecapSlideCoverTile(
              path: coverByTrackId[first.id],
              letter: first.title.isEmpty ? '' : first.title[0].toUpperCase(),
            ),
            const SizedBox(height: 20),
          ],
          RecapSlideBig(first.title),
          const SizedBox(height: 8),
          Text(
            '${first.artist} · ${l10n.statsPlaysLine(first.plays, statsListeningDuration(first.ms, locale))}',
            style: text.bodyLarge,
          ),
          if (summary.firstListenTs != null)
            Text(
              statsShortDate(context, summary.firstListenTs!),
              style: text.bodyMedium?.copyWith(color: scheme.onSurfaceVariant),
            ),
        ],
      ),
    );
  }
}

class _ArtistSlide extends StatelessWidget {
  const _ArtistSlide({required this.summary, required this.coverByTrackId});

  final RecapSummary summary;
  final Map<String, String?> coverByTrackId;

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final String locale = Localizations.localeOf(context).languageCode;
    final RankedArtist artist = summary.topArtists.first;
    final TextTheme text = Theme.of(context).textTheme;
    return RecapSlideFrame(
      kicker: l10n.statsRecapTopArtistKicker,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        mainAxisSize: MainAxisSize.min,
        children: <Widget>[
          if (artist.sampleId != null &&
              coverByTrackId[artist.sampleId] != null) ...<Widget>[
            RecapSlideCoverTile(
              path: coverByTrackId[artist.sampleId],
              letter: artist.name.isEmpty ? '' : artist.name[0].toUpperCase(),
            ),
            const SizedBox(height: 20),
          ],
          RecapSlideBig(artist.name),
          const SizedBox(height: 8),
          Text(
            l10n.statsPlaysLine(
              artist.plays,
              statsListeningDuration(artist.ms, locale),
            ),
            style: text.bodyLarge,
          ),
        ],
      ),
    );
  }
}
