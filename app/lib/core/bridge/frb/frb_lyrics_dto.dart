part of 'frb_bridge.dart';

// ---------------------------------------------------------------------------------------------
// Lyrics and tag DTO -> app model mapping (WP5.6): the current doc, the O6 batch progress and
// the O5 saved report. Split out of `frb_dto.dart` for the §3.8 size limit.
// ---------------------------------------------------------------------------------------------

LyricsUpdated _lyricsFromDto(rust_lyrics_event.LyricsUpdatedDto? dto) =>
    LyricsUpdated(
      trackId: dto?.trackId,
      doc: dto?.lyrics == null
          ? null
          : LyricsDoc(
              lines: dto!.lyrics!.lines
                  .map(
                    (rust_lyrics_event.LyricLineDto line) =>
                        LyricLine(seconds: line.time, text: line.text),
                  )
                  .toList(growable: false),
              isSynced: dto.lyrics!.isSynced,
              source: dto.lyrics!.source,
            ),
    );

LyricsBatchProgress _lyricsBatchProgressFromDto(
  rust_lyrics_event.LyricsBatchProgressDto dto,
) => LyricsBatchProgress(
  jobId: dto.jobId,
  phase: dto.phase,
  discoveredTotal: dto.discoveredTotal,
  processed: dto.processed,
  currentTrack: dto.currentTrack,
  latest: dto.latest == null
      ? null
      : LyricsBatchLogEntry(
          trackLabel: dto.latest!.trackLabel,
          outcome: switch (dto.latest!.outcome.kind) {
            rust_lyrics_event.BatchOutcomeKind.synced =>
              LyricsBatchOutcome.synced,
            rust_lyrics_event.BatchOutcomeKind.plain =>
              LyricsBatchOutcome.plain,
            rust_lyrics_event.BatchOutcomeKind.skipped =>
              LyricsBatchOutcome.skipped,
            rust_lyrics_event.BatchOutcomeKind.notFound =>
              LyricsBatchOutcome.notFound,
            rust_lyrics_event.BatchOutcomeKind.failed =>
              LyricsBatchOutcome.failed,
          },
        ),
);

LyricsBatchSummary _lyricsBatchSummaryFromDto(
  rust_lyrics_event.LyricsBatchSummary dto,
) => LyricsBatchSummary(
  jobId: dto.jobId,
  total: dto.total,
  foundSynced: dto.foundSynced,
  foundPlain: dto.foundPlain,
  skipped: dto.skipped,
  notFound: dto.notFound,
  failed: dto.failed,
  cancelled: dto.cancelled,
);
