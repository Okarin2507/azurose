/// The stats side of the frb bridge (WP5.7): recap computation requests, the cached
/// summaries, the seen markers and the per-source history clear.
///
/// Kept out of `frb_bridge.dart` like the settings side (WP5.5); the generated DTOs are
/// mapped here, exactly like the rest of the bridge.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/src/rust/api/stats.dart' as rust_stats;

/// The stats methods of `FrbBridge`.
mixin FrbStatsBridge implements Bridge {
  @override
  Future<void> computeRecap({
    required int request,
    required RecapPeriod period,
  }) => rust_stats.computeRecap(request: request, period: _periodDto(period));

  @override
  Future<RecapSummary?> recapSummary(int request) async {
    final rust_stats.RecapSummaryDto? summary = await rust_stats.recap(
      request: request,
    );
    return summary == null ? null : _summaryFromDto(summary);
  }

  @override
  Future<void> markRecapSeen(RecapPeriod period) =>
      rust_stats.markRecapSeen(period: _periodDto(period));

  @override
  Future<void> clearListensSource(ListenSource source) =>
      rust_stats.clearListensFrom(source: _listenSourceToDto(source));
}

rust_stats.RecapPeriodDto _periodDto(RecapPeriod period) =>
    rust_stats.RecapPeriodDto(
      kind: switch (period.kind) {
        RecapPeriodKind.month => rust_stats.RecapPeriodKind.month,
        RecapPeriodKind.year => rust_stats.RecapPeriodKind.year,
        RecapPeriodKind.thisWeek => rust_stats.RecapPeriodKind.thisWeek,
        RecapPeriodKind.last4Weeks => rust_stats.RecapPeriodKind.last4Weeks,
        RecapPeriodKind.last6Months => rust_stats.RecapPeriodKind.last6Months,
        RecapPeriodKind.lifetime => rust_stats.RecapPeriodKind.lifetime,
      },
      year: period.year,
      month: period.month,
    );

/// Maps a generated period DTO; public because the event mapping in `frb_dto.dart`
/// (part of `frb_bridge.dart`) converts the same DTOs out of history events.
RecapPeriod recapPeriodFromDto(rust_stats.RecapPeriodDto dto) =>
    switch (dto.kind) {
      rust_stats.RecapPeriodKind.month => RecapPeriod.month(
        dto.year,
        dto.month,
      ),
      rust_stats.RecapPeriodKind.year => RecapPeriod.year(dto.year),
      rust_stats.RecapPeriodKind.thisWeek => const RecapPeriod.thisWeek(),
      rust_stats.RecapPeriodKind.last4Weeks => const RecapPeriod.last4Weeks(),
      rust_stats.RecapPeriodKind.last6Months => const RecapPeriod.last6Months(),
      rust_stats.RecapPeriodKind.lifetime => const RecapPeriod.lifetime(),
    };

/// Maps a generated listen-source DTO (see [recapPeriodFromDto]).
ListenSource _listenSourceFromDto(rust_stats.ListenSource source) =>
    switch (source) {
      rust_stats.ListenSource.local => ListenSource.local,
      rust_stats.ListenSource.spotify => ListenSource.spotify,
      rust_stats.ListenSource.appleMusic => ListenSource.appleMusic,
      rust_stats.ListenSource.lastFm => ListenSource.lastFm,
      rust_stats.ListenSource.listenBrainz => ListenSource.listenBrainz,
      rust_stats.ListenSource.youTubeMusic => ListenSource.youTubeMusic,
    };

rust_stats.ListenSource _listenSourceToDto(ListenSource source) =>
    switch (source) {
      ListenSource.local => rust_stats.ListenSource.local,
      ListenSource.spotify => rust_stats.ListenSource.spotify,
      ListenSource.appleMusic => rust_stats.ListenSource.appleMusic,
      ListenSource.lastFm => rust_stats.ListenSource.lastFm,
      ListenSource.listenBrainz => rust_stats.ListenSource.listenBrainz,
      ListenSource.youTubeMusic => rust_stats.ListenSource.youTubeMusic,
    };

Persona _personaFromDto(rust_stats.Persona persona) => switch (persona) {
  rust_stats.Persona.nightOwl => Persona.nightOwl,
  rust_stats.Persona.earlyBird => Persona.earlyBird,
  rust_stats.Persona.loyalist => Persona.loyalist,
  rust_stats.Persona.explorer => Persona.explorer,
  rust_stats.Persona.marathoner => Persona.marathoner,
  rust_stats.Persona.eclectic => Persona.eclectic,
};

RankedTrack _rankedTrackFromDto(rust_stats.RankedTrack track) => RankedTrack(
  title: track.title,
  artist: track.artist,
  album: track.album,
  id: track.id,
  plays: track.plays,
  ms: track.ms,
);

RecapBucket _bucketFromDto(rust_stats.Bucket bucket) =>
    RecapBucket(startMs: bucket.startMs, ms: bucket.ms, plays: bucket.plays);

ListenEntry _listenFromDto(rust_stats.Listen listen) => ListenEntry(
  ts: listen.ts,
  ms: listen.ms,
  title: listen.title,
  artist: listen.artist,
  album: listen.album,
  dur: listen.dur,
  id: listen.id,
  vid: listen.vid,
  source: _listenSourceFromDto(listen.src),
);

RecapSummary _summaryFromDto(rust_stats.RecapSummaryDto dto) => RecapSummary(
  period: dto.period == null ? null : recapPeriodFromDto(dto.period!),
  fromMs: dto.fromMs,
  toMs: dto.toMs,
  listens: dto.listens,
  totalMs: dto.totalMs,
  distinctTracks: dto.distinctTracks,
  distinctArtists: dto.distinctArtists,
  distinctAlbums: dto.distinctAlbums,
  topTracks: dto.topTracks.map(_rankedTrackFromDto).toList(growable: false),
  topArtists: dto.topArtists
      .map(
        (rust_stats.RankedArtist artist) => RankedArtist(
          name: artist.name,
          plays: artist.plays,
          ms: artist.ms,
          sampleId: artist.sampleId,
          sampleTitle: artist.sampleTitle,
          sampleAlbum: artist.sampleAlbum,
        ),
      )
      .toList(growable: false),
  topAlbums: dto.topAlbums
      .map(
        (rust_stats.RankedAlbum album) => RankedAlbum(
          title: album.title,
          artist: album.artist,
          id: album.id,
          plays: album.plays,
          ms: album.ms,
        ),
      )
      .toList(growable: false),
  hours: dto.hours,
  weekdays: dto.weekdays,
  buckets: dto.buckets.map(_bucketFromDto).toList(growable: false),
  busiestDay: dto.busiestDay == null ? null : _bucketFromDto(dto.busiestDay!),
  activeDays: dto.activeDays,
  longestStreakDays: dto.longestStreakDays,
  newArtists: dto.newArtists,
  firstListen: dto.firstListen == null
      ? null
      : _rankedTrackFromDto(dto.firstListen!),
  firstListenTs: dto.firstListenTs,
  monthlyTop: dto.monthlyTop
      .map(
        (rust_stats.RecapMonthDto month) => RecapMonthTop(
          month: month.month,
          track: _rankedTrackFromDto(month.track),
        ),
      )
      .toList(growable: false),
  prevTotalMs: dto.prevTotalMs,
  persona: _personaFromDto(dto.persona),
  sources: dto.sources
      .map(
        (rust_stats.RecapSourceDto source) => RecapSourceCount(
          source: _listenSourceFromDto(source.source),
          listens: source.listens,
        ),
      )
      .toList(growable: false),
  recent: dto.recent.map(_listenFromDto).toList(growable: false),
);
