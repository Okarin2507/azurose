/// Canned recap summaries for the Stats tests and goldens (WP5.7): one rich period with
/// every ranking populated, deterministic numbers, synthetic names only.
library;

import 'package:azurose/core/bridge/bridge.dart';

/// Epoch ms of 2026-03-03 12:00 local time, for bucket starts and recent listens.
int statsFixtureMs(int month, int day, [int hour = 12]) =>
    DateTime(2026, month, day, hour).millisecondsSinceEpoch;

/// One ranked track of the fixture period.
RankedTrack fixtureTrack(int i) => RankedTrack(
  title: 'Fixture Track $i',
  artist: 'Fixture Artist ${(i % 3) + 1}',
  album: 'Fixture Album ${(i % 2) + 1}',
  id: '/music/fixture/track-$i.flac',
  plays: 42 - i * 3,
  ms: (42 - i * 3) * 190000,
);

/// One ranked artist of the fixture period.
RankedArtist fixtureArtist(int i) => RankedArtist(
  name: 'Fixture Artist ${i + 1}',
  plays: 120 - i * 15,
  ms: (120 - i * 15) * 200000,
  sampleId: '/music/fixture/artist-${i + 1}.flac',
  sampleTitle: 'Fixture Track ${i + 1}',
  sampleAlbum: 'Fixture Album 1',
);

/// One ranked album of the fixture period.
RankedAlbum fixtureAlbum(int i) => RankedAlbum(
  title: 'Fixture Album ${i + 1}',
  artist: 'Fixture Artist ${(i % 3) + 1}',
  id: '/music/fixture/album-${i + 1}.flac',
  plays: 80 - i * 10,
  ms: (80 - i * 10) * 200000,
);

/// A rich summary: 340 listens over 28 days, every panel populated.
RecapSummary fixtureSummary({
  RecapPeriod period = const RecapPeriod.last4Weeks(),
}) {
  final List<RecapBucket> buckets = <RecapBucket>[
    for (int day = 1; day <= 28; day++)
      RecapBucket(
        startMs: statsFixtureMs(3, day),
        ms: (day * 37 % 11 + 2) * 3600000,
        plays: day * 3 % 17 + 1,
      ),
  ];
  final List<int> hours = List<int>.generate(24, (int h) {
    // Peak in the evening (21:00), quiet at night.
    return (h == 21
            ? 26
            : h >= 8 && h <= 22
            ? 4 + h % 3
            : 1) *
        3600000;
  });
  final List<int> weekdays = <int>[
    20 * 3600000,
    26 * 3600000,
    18 * 3600000,
    22 * 3600000,
    24 * 3600000,
    12 * 3600000,
    9 * 3600000,
  ];
  return RecapSummary(
    period: period,
    fromMs: statsFixtureMs(3, 1),
    toMs: statsFixtureMs(3, 29),
    listens: 340,
    totalMs: 12 * 3600000,
    distinctTracks: 128,
    distinctArtists: 41,
    distinctAlbums: 33,
    topTracks: <RankedTrack>[for (int i = 0; i < 6; i++) fixtureTrack(i)],
    topArtists: <RankedArtist>[for (int i = 0; i < 6; i++) fixtureArtist(i)],
    topAlbums: <RankedAlbum>[for (int i = 0; i < 6; i++) fixtureAlbum(i)],
    hours: hours,
    weekdays: weekdays,
    buckets: buckets,
    busiestDay: RecapBucket(
      startMs: statsFixtureMs(3, 14),
      ms: 5 * 3600000,
      plays: 31,
    ),
    activeDays: 21,
    longestStreakDays: 9,
    newArtists: 7,
    firstListen: fixtureTrack(5),
    firstListenTs: statsFixtureMs(3, 1, 9),
    monthlyTop: <RecapMonthTop>[
      for (int month = 1; month <= 12; month++)
        RecapMonthTop(month: month, track: fixtureTrack(month % 6)),
    ],
    prevTotalMs: 10 * 3600000,
    persona: Persona.nightOwl,
    sources: const <RecapSourceCount>[
      RecapSourceCount(source: ListenSource.local, listens: 300),
      RecapSourceCount(source: ListenSource.spotify, listens: 40),
    ],
    recent: <ListenEntry>[
      ListenEntry(
        ts: statsFixtureMs(3, 28, 21),
        ms: 200000,
        title: 'Fixture Track 1',
        artist: 'Fixture Artist 1',
        album: 'Fixture Album 1',
        dur: 210000,
        id: '/music/fixture/track-1.flac',
        source: ListenSource.local,
      ),
      ListenEntry(
        ts: statsFixtureMs(3, 27, 20),
        ms: 180000,
        title: 'Imported Tune',
        artist: 'Fixture Artist 2',
        album: '',
        dur: 0,
        source: ListenSource.spotify,
      ),
    ],
  );
}

/// A year summary (monthly-top slide populated).
RecapSummary fixtureYearSummary() =>
    fixtureSummary(period: const RecapPeriod.year(2026));

/// A lifetime summary's all-time sources (review r1 blocker 3): Spotify has 400
/// listens all-time but only 40 in the fixture period above; Last.fm appears only
/// all-time.
List<RecapSourceCount> fixtureLifetimeSources() => const <RecapSourceCount>[
  RecapSourceCount(source: ListenSource.local, listens: 5000),
  RecapSourceCount(source: ListenSource.spotify, listens: 400),
  RecapSourceCount(source: ListenSource.lastFm, listens: 25),
];

/// The lifetime summary whose sources the History tab's per-source rows use.
RecapSummary fixtureLifetimeSummary() {
  final RecapSummary rich = fixtureSummary(
    period: const RecapPeriod.lifetime(),
  );
  return RecapSummary(
    period: rich.period,
    fromMs: rich.fromMs,
    toMs: rich.toMs,
    listens: rich.listens,
    totalMs: rich.totalMs,
    distinctTracks: rich.distinctTracks,
    distinctArtists: rich.distinctArtists,
    distinctAlbums: rich.distinctAlbums,
    topTracks: rich.topTracks,
    topArtists: rich.topArtists,
    topAlbums: rich.topAlbums,
    hours: rich.hours,
    weekdays: rich.weekdays,
    buckets: rich.buckets,
    busiestDay: rich.busiestDay,
    activeDays: rich.activeDays,
    longestStreakDays: rich.longestStreakDays,
    newArtists: rich.newArtists,
    firstListen: rich.firstListen,
    firstListenTs: rich.firstListenTs,
    monthlyTop: rich.monthlyTop,
    prevTotalMs: rich.prevTotalMs,
    persona: rich.persona,
    sources: fixtureLifetimeSources(),
    recent: rich.recent,
  );
}

/// A one-listen summary for the plural-form tests.
RecapSummary fixtureSingularSummary() {
  final RecapSummary rich = fixtureSummary(
    period: const RecapPeriod.year(2026),
  );
  return RecapSummary(
    period: rich.period,
    fromMs: rich.fromMs,
    toMs: rich.toMs,
    listens: 1,
    totalMs: 200000,
    distinctTracks: 1,
    distinctArtists: 1,
    distinctAlbums: 1,
    topTracks: rich.topTracks.take(1).toList(),
    topArtists: rich.topArtists.take(1).toList(),
    topAlbums: rich.topAlbums.take(1).toList(),
    hours: rich.hours,
    weekdays: rich.weekdays,
    buckets: rich.buckets,
    busiestDay: rich.busiestDay,
    activeDays: 1,
    longestStreakDays: 1,
    newArtists: 0,
    firstListen: rich.firstListen,
    firstListenTs: rich.firstListenTs,
    monthlyTop: rich.monthlyTop,
    prevTotalMs: null,
    persona: rich.persona,
    sources: const <RecapSourceCount>[
      RecapSourceCount(source: ListenSource.local, listens: 1),
    ],
    recent: rich.recent.take(1).toList(),
  );
}

/// An empty summary: the period holds no listens.
RecapSummary fixtureEmptySummary({
  RecapPeriod period = const RecapPeriod.last4Weeks(),
}) => RecapSummary(
  period: period,
  fromMs: statsFixtureMs(3, 1),
  toMs: statsFixtureMs(3, 29),
  listens: 0,
  totalMs: 0,
  distinctTracks: 0,
  distinctArtists: 0,
  distinctAlbums: 0,
  topTracks: const <RankedTrack>[],
  topArtists: const <RankedArtist>[],
  topAlbums: const <RankedAlbum>[],
  hours: List<int>.filled(24, 0),
  weekdays: List<int>.filled(7, 0),
  buckets: const <RecapBucket>[],
  busiestDay: null,
  activeDays: 0,
  longestStreakDays: 0,
  newArtists: 0,
  firstListen: null,
  firstListenTs: null,
  monthlyTop: const <RecapMonthTop>[],
  prevTotalMs: null,
  persona: Persona.eclectic,
  sources: const <RecapSourceCount>[],
  recent: const <ListenEntry>[],
);
