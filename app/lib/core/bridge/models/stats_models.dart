/// Listening-history models (WP5.7): the periods, rankings and summaries the Stats page and
/// the recap story draw, plus the history events the projection store folds.
///
/// These mirror the engine's `RecapSummary` (aggregated off-thread in Rust, §7.3 rule 6) with
/// the bridge's arrays-instead-of-tuples shape; Dart only formats them.
library;

/// A recap period. `kind` decides which of [year] / [month] matter.
enum RecapPeriodKind {
  month,
  year,
  thisWeek,
  last4Weeks,
  last6Months,
  lifetime,
}

/// One period a stats page or recap can cover.
final class RecapPeriod {
  const RecapPeriod(this.kind, {this.year = 0, this.month = 0});

  const RecapPeriod.month(this.year, this.month) : kind = RecapPeriodKind.month;

  const RecapPeriod.year(this.year) : kind = RecapPeriodKind.year, month = 0;

  const RecapPeriod.thisWeek()
    : kind = RecapPeriodKind.thisWeek,
      year = 0,
      month = 0;

  const RecapPeriod.last4Weeks()
    : kind = RecapPeriodKind.last4Weeks,
      year = 0,
      month = 0;

  const RecapPeriod.last6Months()
    : kind = RecapPeriodKind.last6Months,
      year = 0,
      month = 0;

  const RecapPeriod.lifetime()
    : kind = RecapPeriodKind.lifetime,
      year = 0,
      month = 0;

  final RecapPeriodKind kind;

  /// The calendar year; meaningful for [RecapPeriodKind.month] and [RecapPeriodKind.year].
  final int year;

  /// `1..=12`, only for [RecapPeriodKind.month].
  final int month;

  /// Whether a recap story can be opened for this period (finished or running month/year;
  /// legacy `can_recap`).
  bool get canRecap =>
      kind == RecapPeriodKind.month || kind == RecapPeriodKind.year;

  /// The month before this one (month periods only; a January steps to last December).
  RecapPeriod previousMonth() {
    if (month <= 1) {
      return RecapPeriod.month(year - 1, 12);
    }
    return RecapPeriod.month(year, month - 1);
  }

  /// The month after this one (month periods only).
  RecapPeriod nextMonth() {
    if (month >= 12) {
      return RecapPeriod.month(year + 1, 1);
    }
    return RecapPeriod.month(year, month + 1);
  }

  /// Whether this period has ended by [now] (a manual look at the running month must not
  /// mark it seen; the engine compares the same bounds).
  bool hasEnded(DateTime now) => switch (kind) {
    RecapPeriodKind.month => DateTime(year, month + 1).isAfter(now) == false,
    RecapPeriodKind.year => DateTime(year + 1).isAfter(now) == false,
    _ => false,
  };

  /// The route segment for `/stats/recap/:period` (see `StatsRoutes.recap`).
  String get routeSegment => switch (kind) {
    RecapPeriodKind.month => 'm$year-${month.toString().padLeft(2, '0')}',
    RecapPeriodKind.year => 'y$year',
    RecapPeriodKind.thisWeek => 'week',
    RecapPeriodKind.last4Weeks => '4w',
    RecapPeriodKind.last6Months => '6m',
    RecapPeriodKind.lifetime => 'lifetime',
  };

  /// Parses a [routeSegment]; null for anything unrecognised.
  static RecapPeriod? fromRouteSegment(String segment) {
    if (segment == 'week') {
      return const RecapPeriod.thisWeek();
    }
    if (segment == '4w') {
      return const RecapPeriod.last4Weeks();
    }
    if (segment == '6m') {
      return const RecapPeriod.last6Months();
    }
    if (segment == 'lifetime') {
      return const RecapPeriod.lifetime();
    }
    if (segment.startsWith('y')) {
      final int? year = int.tryParse(segment.substring(1));
      return year == null ? null : RecapPeriod.year(year);
    }
    if (segment.startsWith('m')) {
      final List<String> parts = segment.substring(1).split('-');
      if (parts.length != 2) {
        return null;
      }
      final int? year = int.tryParse(parts[0]);
      final int? month = int.tryParse(parts[1]);
      if (year == null || month == null || month < 1 || month > 12) {
        return null;
      }
      return RecapPeriod.month(year, month);
    }
    return null;
  }

  @override
  bool operator ==(Object other) =>
      other is RecapPeriod &&
      kind == other.kind &&
      year == other.year &&
      month == other.month;

  @override
  int get hashCode => Object.hash(kind, year, month);

  @override
  String toString() => 'RecapPeriod($kind, $year-$month)';
}

/// Where a listen came from.
enum ListenSource {
  local,
  spotify,
  appleMusic,
  lastFm,
  listenBrainz,
  youTubeMusic,
}

/// The listener persona the engine derives from a period's habits.
enum Persona { nightOwl, earlyBird, loyalist, explorer, marathoner, eclectic }

/// One ranked track of a period.
final class RankedTrack {
  const RankedTrack({
    required this.title,
    required this.artist,
    required this.album,
    this.id,
    required this.plays,
    required this.ms,
  });

  final String title;
  final String artist;
  final String album;

  /// The local track id (its key) when the listen maps to a library track.
  final String? id;
  final int plays;
  final int ms;
}

/// One ranked artist of a period.
final class RankedArtist {
  const RankedArtist({
    required this.name,
    required this.plays,
    required this.ms,
    this.sampleId,
    required this.sampleTitle,
    required this.sampleAlbum,
  });

  final String name;
  final int plays;
  final int ms;

  /// Metadata of this artist's most-played track (cover lookup source).
  final String? sampleId;
  final String sampleTitle;
  final String sampleAlbum;
}

/// One ranked album of a period.
final class RankedAlbum {
  const RankedAlbum({
    required this.title,
    required this.artist,
    this.id,
    required this.plays,
    required this.ms,
  });

  final String title;
  final String artist;

  /// A track id of this album when known (cover lookup source).
  final String? id;
  final int plays;
  final int ms;
}

/// Listening time in one time bucket of a period (a day, month or year by granularity).
final class RecapBucket {
  const RecapBucket({
    required this.startMs,
    required this.ms,
    required this.plays,
  });

  /// Epoch ms of the bucket's local start.
  final int startMs;
  final int ms;
  final int plays;
}

/// The top track of one month (`1..=12`) of a yearly recap.
final class RecapMonthTop {
  const RecapMonthTop({required this.month, required this.track});

  final int month;
  final RankedTrack track;
}

/// How many listens one source contributed to a period.
final class RecapSourceCount {
  const RecapSourceCount({required this.source, required this.listens});

  final ListenSource source;
  final int listens;
}

/// One recorded listen, as the History tab lists it.
final class ListenEntry {
  const ListenEntry({
    required this.ts,
    required this.ms,
    required this.title,
    required this.artist,
    required this.album,
    required this.dur,
    this.id,
    this.vid,
    required this.source,
  });

  /// Epoch ms of the listen's start (UTC).
  final int ts;

  /// Milliseconds actually heard (0 = unknown).
  final int ms;
  final String title;
  final String artist;
  final String album;

  /// Track length in ms (0 = unknown).
  final int dur;
  final String? id;
  final String? vid;
  final ListenSource source;
}

/// The aggregated summary of one period: everything the Stats page and recap story draw.
final class RecapSummary {
  const RecapSummary({
    this.period,
    required this.fromMs,
    required this.toMs,
    required this.listens,
    required this.totalMs,
    required this.distinctTracks,
    required this.distinctArtists,
    required this.distinctAlbums,
    required this.topTracks,
    required this.topArtists,
    required this.topAlbums,
    required this.hours,
    required this.weekdays,
    required this.buckets,
    this.busiestDay,
    required this.activeDays,
    required this.longestStreakDays,
    required this.newArtists,
    this.firstListen,
    this.firstListenTs,
    required this.monthlyTop,
    this.prevTotalMs,
    required this.persona,
    required this.sources,
    required this.recent,
  });

  final RecapPeriod? period;
  final int fromMs;
  final int toMs;
  final int listens;
  final int totalMs;
  final int distinctTracks;
  final int distinctArtists;
  final int distinctAlbums;
  final List<RankedTrack> topTracks;
  final List<RankedArtist> topArtists;
  final List<RankedAlbum> topAlbums;

  /// Milliseconds per local hour of day (24 entries).
  final List<int> hours;

  /// Milliseconds per weekday, Monday first (7 entries).
  final List<int> weekdays;
  final List<RecapBucket> buckets;
  final RecapBucket? busiestDay;
  final int activeDays;
  final int longestStreakDays;
  final int newArtists;
  final RankedTrack? firstListen;

  /// Epoch ms of the period's first listen.
  final int? firstListenTs;
  final List<RecapMonthTop> monthlyTop;
  final int? prevTotalMs;
  final Persona persona;
  final List<RecapSourceCount> sources;

  /// The period's most recent listens, newest first (capped by the engine).
  final List<ListenEntry> recent;
}

/// `History::ListensChanged`: the history store changed ([version] is its counter, [count]
/// its length).
final class ListensChanged {
  const ListensChanged({required this.version, required this.count});

  final int version;
  final int count;
}

/// `History::RecapReady`: a `ComputeRecap` request finished; read it with `recapSummary`.
final class RecapReady {
  const RecapReady({required this.request, required this.period});

  final int request;
  final RecapPeriod period;
}

/// One imported history file's outcome.
final class ImportFileReport {
  const ImportFileReport({
    required this.name,
    this.format,
    required this.listens,
    required this.skipped,
    this.error,
  });

  final String name;
  final String? format;
  final int listens;
  final int skipped;
  final String? error;
}

/// `History::ListenImportDone`: one import run's report.
final class ListenImportDone {
  const ListenImportDone({
    required this.files,
    required this.added,
    required this.duplicates,
    required this.matched,
  });

  final List<ImportFileReport> files;
  final int added;
  final int duplicates;
  final int matched;
}
