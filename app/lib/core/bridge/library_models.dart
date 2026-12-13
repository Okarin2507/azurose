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
}

/// The Artists tab filter: a text field, no chips.
final class ArtistFilter {
  const ArtistFilter({this.text});

  /// As-you-type text over the artist name.
  final String? text;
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
}

/// Which tracks a page or a key-based playback call covers.
enum TrackScopeKind { all, album, artist, playlist, liked, smartPlaylist }

/// A key-based track scope (GAP-B1): the kind plus the opaque key or id that kind needs.
///
/// Dart sends only this value; the engine builds the `PlayableTrack` list in Rust, so no track
/// list ever crosses the FFI.
final class TrackScope {
  const TrackScope._(this.kind, {this.key, this.id});

  /// The whole library, in the requested sort.
  const TrackScope.all() : this._(TrackScopeKind.all);

  /// One album, from an [AlbumSummary.key] (opaque: send it back unchanged).
  const TrackScope.album(String key) : this._(TrackScopeKind.album, key: key);

  /// One artist, from an [ArtistSummary.key].
  const TrackScope.artist(String key) : this._(TrackScopeKind.artist, key: key);

  /// One custom playlist id.
  const TrackScope.playlist(int id) : this._(TrackScopeKind.playlist, id: id);

  /// The liked/favorites list, in its stored order.
  const TrackScope.liked() : this._(TrackScopeKind.liked);

  /// One smart playlist id.
  const TrackScope.smartPlaylist(int id)
    : this._(TrackScopeKind.smartPlaylist, id: id);

  final TrackScopeKind kind;
  final String? key;
  final int? id;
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
