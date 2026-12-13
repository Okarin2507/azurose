/// The current track's lyrics as the engine announces them (`Lyrics::Updated`, WP5.4).
///
/// Plain app types only: no generated `src/rust` type crosses into a feature
/// (§3.8 Dart rule 1). The synced-lyrics view is the one custom widget
/// §3.6 allows where Material has no component.
library;

/// One lyrics line.
final class LyricLine {
  const LyricLine({required this.seconds, required this.text});

  /// Line start in seconds; `-1` for a plain (unsynced) line, which never seeks.
  final double seconds;
  final String text;

  /// Whether tapping this line can seek (synced lines only).
  bool get canSeek => seconds >= 0;
}

/// A parsed lyrics document for one track.
final class LyricsDoc {
  const LyricsDoc({
    required this.lines,
    required this.isSynced,
    required this.source,
  });

  final List<LyricLine> lines;
  final bool isSynced;

  /// `"LRC"` or `"TAG"` (the engine's source code, shown as data).
  final String source;
}

/// One `Lyrics::Updated` payload: [doc] is null when the track has no lyrics.
final class LyricsUpdated {
  const LyricsUpdated({required this.trackId, required this.doc});

  /// The track these lyrics belong to (its `Track.key`), or null when the
  /// engine did not name one.
  final String? trackId;

  /// The lyrics themselves, or null for "no lyrics for this track".
  final LyricsDoc? doc;
}
