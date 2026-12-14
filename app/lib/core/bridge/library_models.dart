/// Library query models shared by the [Bridge] interface, its frb implementation and the fakes.
///
/// These are plain app types: no generated `src/rust` type crosses into a feature (§3.8 Dart
/// rule 1). They mirror the engine's paged query shapes (plan §8) and keep the filter vocabulary
/// of `docs/UX_SPEC.md` §4.2/§5.5 (GAP-Q1).
library;

/// The 12 library sort variants (Date added, Name, Artist, Year, Last played, Play count; each
/// ascending or descending). The persisted key and label live in Rust.
enum LibrarySort {
  addedDesc,
  addedAsc,
  nameAsc,
  nameDesc,
  artistAsc,
  artistDesc,
  yearDesc,
  yearAsc,
  playedDesc,
  playedAsc,
  playsDesc,
  playsAsc,
}

/// The Albums tab filter: the text field plus the five chips (UX-D10). Text and every selected
/// chip combine with AND.
final class AlbumFilter {
  const AlbumFilter({
    this.artistKey,
    this.text,
    this.favorites = false,
    this.hiRes = false,
    this.lossless = false,
    this.dsd = false,
    this.recentlyAdded = false,
  });

  /// Artist-detail scope: the folded key of an [ArtistSummary]; null for the whole grid.
  final String? artistKey;

  /// As-you-type text over the album name and album artist.
  final String? text;

  /// The album contains a favorite track.
  final bool favorites;

  /// The album contains a lossless track above 16 bit or 48 kHz.
  final bool hiRes;

  /// The album contains a lossless track (FLAC, ALAC, WAV/PCM, AIFF, WV, APE).
  final bool lossless;

  /// The album contains a DSD track.
  final bool dsd;

  /// The album was added within the last 30 days.
  final bool recentlyAdded;

  bool get hasChips => favorites || hiRes || lossless || dsd || recentlyAdded;

  /// Whether any part of the query narrows the grid (artist scope excluded:
  /// it scopes a detail page, it does not filter the tab).
  bool get hasActiveQuery =>
      (text != null && text!.trim().isNotEmpty) || hasChips;

  /// The same filter with no text and no chips (the artist scope is kept).
  AlbumFilter cleared() => copyWith(
    clearText: true,
    favorites: false,
    hiRes: false,
    lossless: false,
    dsd: false,
    recentlyAdded: false,
  );

  AlbumFilter copyWith({
    String? artistKey,
    bool clearArtistKey = false,
    String? text,
    bool clearText = false,
    bool? favorites,
    bool? hiRes,
    bool? lossless,
    bool? dsd,
    bool? recentlyAdded,
  }) => AlbumFilter(
    artistKey: clearArtistKey ? null : (artistKey ?? this.artistKey),
    text: clearText ? null : (text ?? this.text),
    favorites: favorites ?? this.favorites,
    hiRes: hiRes ?? this.hiRes,
    lossless: lossless ?? this.lossless,
    dsd: dsd ?? this.dsd,
    recentlyAdded: recentlyAdded ?? this.recentlyAdded,
  );

  @override
  bool operator ==(Object other) =>
      identical(this, other) ||
      other is AlbumFilter &&
          artistKey == other.artistKey &&
          text == other.text &&
          favorites == other.favorites &&
          hiRes == other.hiRes &&
          lossless == other.lossless &&
          dsd == other.dsd &&
          recentlyAdded == other.recentlyAdded;

  @override
  int get hashCode => Object.hash(
    artistKey,
    text,
    favorites,
    hiRes,
    lossless,
    dsd,
    recentlyAdded,
  );
}

/// The Artists tab filter: a text field, no chips.
final class ArtistFilter {
  const ArtistFilter({this.text});

  /// As-you-type text over the artist name.
  final String? text;

  /// Whether the text narrows the list.
  bool get hasActiveQuery => text != null && text!.trim().isNotEmpty;

  ArtistFilter copyWith({String? text, bool clearText = false}) =>
      ArtistFilter(text: clearText ? null : (text ?? this.text));

  @override
  bool operator ==(Object other) =>
      identical(this, other) || other is ArtistFilter && text == other.text;

  @override
  int get hashCode => text.hashCode;
}

/// The Tracks tab filter: text over title, artist and album, plus the five chips.
final class TrackFilter {
  const TrackFilter({
    this.text,
    this.favorites = false,
    this.hiRes = false,
    this.lossless = false,
    this.dsd = false,
    this.recentlyAdded = false,
  });

  /// As-you-type text over the track title, artist and album name.
  final String? text;

  /// The track is a favorite.
  final bool favorites;

  /// A lossless file above 16 bit or 48 kHz.
  final bool hiRes;

  /// A lossless file (FLAC, ALAC, WAV/PCM, AIFF, WV, APE).
  final bool lossless;

  /// A DSD file.
  final bool dsd;

  /// The album was added within the last 30 days.
  final bool recentlyAdded;

  bool get hasChips => favorites || hiRes || lossless || dsd || recentlyAdded;

  /// Whether any part of the query narrows the list.
  bool get hasActiveQuery =>
      (text != null && text!.trim().isNotEmpty) || hasChips;

  /// The same filter with no text and no chips.
  TrackFilter cleared() => const TrackFilter();

  TrackFilter copyWith({
    String? text,
    bool clearText = false,
    bool? favorites,
    bool? hiRes,
    bool? lossless,
    bool? dsd,
    bool? recentlyAdded,
  }) => TrackFilter(
    text: clearText ? null : (text ?? this.text),
    favorites: favorites ?? this.favorites,
    hiRes: hiRes ?? this.hiRes,
    lossless: lossless ?? this.lossless,
    dsd: dsd ?? this.dsd,
    recentlyAdded: recentlyAdded ?? this.recentlyAdded,
  );

  @override
  bool operator ==(Object other) =>
      identical(this, other) ||
      other is TrackFilter &&
          text == other.text &&
          favorites == other.favorites &&
          hiRes == other.hiRes &&
          lossless == other.lossless &&
          dsd == other.dsd &&
          recentlyAdded == other.recentlyAdded;

  @override
  int get hashCode =>
      Object.hash(text, favorites, hiRes, lossless, dsd, recentlyAdded);
}

/// One album row of the paged grid.
final class AlbumSummary {
  const AlbumSummary({
    required this.key,
    required this.name,
    required this.artist,
    required this.year,
    required this.trackCount,
    required this.durationS,
    this.addedAt = 0,
    this.quality,
    this.coverThumbPath,
    this.coverFullPath,
    this.artistKey,
  });

  /// Opaque: send it back unchanged; never rebuild it from the album name.
  final String key;
  final String name;
  final String artist;
  final int year;

  /// Unix milliseconds; the Recently added chip and the Added sort use it.
  final int addedAt;
  final int trackCount;
  final double durationS;

  /// The engine's quality line (`FLAC / 24BIT / 96KHZ`, `MIXED / …`), shown as a data label.
  final String? quality;

  /// A file path into the Rust cover cache; the UI loads it with `Image.file`.
  final String? coverThumbPath;
  final String? coverFullPath;

  /// The engine's single-artist page key for [artist] (`TrackScope.artist`),
  /// or null when the credit is a collaboration. Never rebuild it from the
  /// name in Dart (WP5.12 review round 1).
  final String? artistKey;
}

/// One artist row of the paged grid.
final class ArtistSummary {
  const ArtistSummary({
    required this.key,
    required this.name,
    required this.albumCount,
    required this.trackCount,
    required this.newestAddedAt,
  });

  /// The folded artist key used by [TrackScope.artist].
  final String key;
  final String name;
  final int albumCount;
  final int trackCount;
  final int newestAddedAt;
}

/// One page of the album grid.
final class AlbumPage {
  const AlbumPage({
    required this.items,
    required this.offset,
    required this.total,
    required this.generation,
  });

  final List<AlbumSummary> items;
  final int offset;

  /// Rows in the whole list (or filter), before `offset`/`limit`.
  final int total;
  final int generation;
}

/// One page of the artist grid.
final class ArtistPage {
  const ArtistPage({
    required this.items,
    required this.offset,
    required this.total,
    required this.generation,
  });

  final List<ArtistSummary> items;
  final int offset;
  final int total;
  final int generation;
}

/// One row of a track list (album detail, the Tracks tab, playlists and search).
final class TrackRow {
  const TrackRow({
    required this.key,
    required this.title,
    required this.artist,
    required this.album,
    required this.durationS,
    required this.trackNumber,
    required this.discNumber,
    this.codec = '',
    this.quality = '',
    this.sampleRate = 0,
    this.bitsPerSample = 0,
    this.channels = 0,
    this.year = 0,
    this.addedAt = 0,
    this.coverThumbPath,
    this.artistKey,
  });

  /// `Track.id`: the absolute file path for local files. Engine commands take it back.
  final String key;
  final String title;
  final String artist;
  final String album;
  final double durationS;
  final int trackNumber;
  final int discNumber;

  /// Short codec label (`FLAC`, `MP3`, `DSD64`, …) for the Quality column.
  final String codec;

  /// The engine's quality line for this track.
  final String quality;
  final int sampleRate;
  final int bitsPerSample;
  final int channels;

  /// The album's year (`0` when unknown).
  final int year;

  /// The album's added time in Unix milliseconds.
  final int addedAt;

  /// A file path into the Rust cover cache; the UI loads it with `Image.file`.
  final String? coverThumbPath;

  /// The engine's single-artist page key for [artist], or null when the
  /// credit is a collaboration (WP5.12 review round 1).
  final String? artistKey;
}

/// One playlist a global search matched (small enough to return in full).
final class PlaylistHit {
  const PlaylistHit({
    required this.id,
    required this.name,
    required this.smart,
    this.trackCount,
    this.coverPath,
  });

  /// The custom or smart playlist id.
  final int id;
  final String name;

  /// A smart playlist (the entry is a saved rule set).
  final bool smart;

  /// Tracks in the playlist still in the library; null for a smart playlist
  /// (its count needs a full evaluation and is not part of a keystroke query).
  final int? trackCount;

  /// The playlist's own cover as a local path, when it has one.
  final String? coverPath;
}

/// Whether a search group held more hits than its engine cap returned.
final class SearchTruncation {
  const SearchTruncation({
    this.albums = false,
    this.artists = false,
    this.tracks = false,
  });

  final bool albums;
  final bool artists;
  final bool tracks;
}

/// One capped global-search answer (UX_SPEC §4.5): tracks, albums, artists
/// and playlists, each group in the engine's order and at its cap.
final class SearchResults {
  const SearchResults({
    required this.tracks,
    required this.albums,
    required this.artists,
    required this.playlists,
    this.truncated = const SearchTruncation(),
  });

  final List<TrackRow> tracks;
  final List<AlbumSummary> albums;
  final List<ArtistSummary> artists;

  /// Matching custom and smart playlists (uncapped: the list is small).
  final List<PlaylistHit> playlists;
  final SearchTruncation truncated;

  /// Whether every group is empty.
  bool get isEmpty =>
      tracks.isEmpty && albums.isEmpty && artists.isEmpty && playlists.isEmpty;
}

/// One page of a track list.
final class TrackPage {
  const TrackPage({
    required this.items,
    required this.offset,
    required this.total,
    required this.generation,
  });

  final List<TrackRow> items;
  final int offset;

  /// Rows in the whole list before `offset`/`limit`.
  final int total;
  final int generation;
}
