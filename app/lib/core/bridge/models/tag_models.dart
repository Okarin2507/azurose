/// The tag editor's write model (WP5.6, O5).
///
/// Only non-null fields are written, so the editor sends exactly what the user changed
/// (UX_SPEC §4.11). The app type keeps `coverImage` as a plain path; the bridge maps it to the
/// Rust `PathBuf`.
library;

/// The tag fields the O5 editor can change; null / false means "keep the file's value".
final class TagEditDraft {
  const TagEditDraft({
    this.title,
    this.artist,
    this.album,
    this.albumArtist,
    this.year,
    this.track,
    this.disc,
    this.coverImage,
    this.removeCover = false,
    this.lyrics,
  });

  final String? title;
  final String? artist;
  final String? album;
  final String? albumArtist;
  final int? year;
  final int? track;
  final int? disc;

  /// A local image path written into every target file.
  final String? coverImage;

  /// Strips the embedded art instead of writing [coverImage].
  final bool removeCover;

  /// Replaces the embedded lyrics text.
  final String? lyrics;

  /// Whether the draft writes anything at all.
  bool get isEmpty =>
      title == null &&
      artist == null &&
      album == null &&
      albumArtist == null &&
      year == null &&
      track == null &&
      disc == null &&
      coverImage == null &&
      !removeCover &&
      lyrics == null;

  TagEditDraft copyWith({
    String? title,
    String? artist,
    String? album,
    String? albumArtist,
    int? year,
    int? track,
    int? disc,
    String? coverImage,
    bool? removeCover,
    String? lyrics,
  }) => TagEditDraft(
    title: title ?? this.title,
    artist: artist ?? this.artist,
    album: album ?? this.album,
    albumArtist: albumArtist ?? this.albumArtist,
    year: year ?? this.year,
    track: track ?? this.track,
    disc: disc ?? this.disc,
    coverImage: coverImage ?? this.coverImage,
    removeCover: removeCover ?? this.removeCover,
    lyrics: lyrics ?? this.lyrics,
  );
}
