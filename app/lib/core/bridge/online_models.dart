/// Online lookup models shared by the [Bridge] interface, its frb implementation and the fakes:
/// lyrics/cover picker candidates, artist pictures and the playlist-link preview (GAP-B2/B3/B4).
///
/// These are plain app types: no generated `src/rust` type crosses into a feature (§3.8 Dart
/// rule 1). The engine's provider names (`LRCLIB`, `iTunes`, …) travel as data so the picker can
/// label them; nothing here decides presentation copy.
library;

/// Where one track's chosen online lyrics are saved: beside the file (desktop) or in the
/// app-private lyrics cache (mobile). The host picks from its platform; the engine never guesses.
enum LyricsSaveTarget {
  /// Write `<audio>.lrc` beside the file.
  sidecar,

  /// Write the app-private `lyrics_cache/` entry.
  cache,
}

/// One online lyrics candidate the lyric picker offers.
final class OnlineLyricCandidate {
  const OnlineLyricCandidate({
    required this.id,
    required this.title,
    required this.artist,
    required this.album,
    required this.source,
    this.durationS,
    this.text,
    this.synced = false,
    this.instrumental = false,
    this.best = false,
  });

  /// Provider-scoped candidate id; opaque outside this search.
  final String id;
  final String title;
  final String artist;
  final String album;
  final double? durationS;

  /// The candidate's best text: synced LRC lines when it has them, else plain lyrics.
  final String? text;

  /// Whether [text] carries timestamps.
  final bool synced;
  final bool instrumental;

  /// Provider label (`LRCLIB`, `NetEase`, `KuGou`, `Lyrics.ovh`).
  final String source;

  /// The top candidate of its provider (the picker pre-selects the first best).
  final bool best;

  /// Line count of [text] for the picker footer; 0 with no text.
  int get lineCount => text?.split('\n').length ?? 0;

  /// Whether applying this candidate would save anything.
  bool get canApply => text != null && text!.trim().isNotEmpty;
}

/// One online cover candidate the album cover picker offers.
final class OnlineCoverCandidate {
  const OnlineCoverCandidate({
    required this.title,
    required this.artist,
    required this.thumbUrl,
    required this.fullUrls,
    required this.source,
    this.year,
    this.best = false,
  });

  final String title;
  final String artist;

  /// Release year, when the service gives one.
  final String? year;

  /// The picker's identity for this candidate and its small picture URL.
  final String thumbUrl;

  /// The pictures to download when chosen, largest first (each tried in turn).
  final List<String> fullUrls;

  /// Provider label (`iTunes`, `Deezer`, `MusicBrainz`, `Discogs`).
  final String source;

  /// The match the single-cover resolver would pick on its own.
  final bool best;
}

/// The picture currently resolved for one artist: a local file path, custom before auto-fetched.
final class ArtistPicture {
  const ArtistPicture({
    required this.artistKey,
    required this.path,
    required this.custom,
  });

  /// The canonical 1.0 artist key (Unicode lowercase only — never a folded search key).
  final String artistKey;
  final String path;

  /// True for a user-customized picture, false for an auto-fetched one.
  final bool custom;
}

/// One `Library::ArtistPictureChanged` event: the picture resolved for the artist now
/// (`path` null when the artist has none).
final class ArtistPictureChanged {
  const ArtistPictureChanged({
    required this.artistKey,
    required this.path,
    required this.custom,
  });

  /// The canonical 1.0 artist key.
  final String artistKey;
  final String? path;

  /// True when [path] is a user-customized picture.
  final bool custom;
}

/// Where a playlist link import fetched its playlist from.
enum LinkImportSource {
  spotify,
  youTubeMusic;

  /// The service name the dialog header shows.
  String get label => switch (this) {
    LinkImportSource.spotify => 'Spotify',
    LinkImportSource.youTubeMusic => 'YouTube Music',
  };
}

/// One remote track matched to a local library track (the link-import preview).
final class MatchedRemoteTrack {
  const MatchedRemoteTrack({
    required this.remoteTitle,
    required this.remoteArtist,
    required this.localTrackId,
    required this.localTitle,
    required this.localArtist,
  });

  final String remoteTitle;
  final String remoteArtist;

  /// The local track's key: what creating the imported playlist stores, in preview order.
  final String localTrackId;
  final String localTitle;
  final String localArtist;
}

/// One remote track with no local match (the link-import preview).
final class UnmatchedRemoteTrack {
  const UnmatchedRemoteTrack({
    required this.title,
    required this.artist,
    required this.album,
    this.durationS,
  });

  final String title;
  final String artist;
  final String album;
  final double? durationS;
}

/// The structured result of fetching one playlist link: its name and the matched/unmatched
/// split a dialog shows before creating the playlist from the matched local ids.
final class RemotePlaylistPreview {
  const RemotePlaylistPreview({
    required this.source,
    required this.name,
    required this.matched,
    required this.unmatched,
  });

  final LinkImportSource source;

  /// The remote playlist's own name (the create dialog's default).
  final String name;
  final List<MatchedRemoteTrack> matched;
  final List<UnmatchedRemoteTrack> unmatched;

  int get matchedCount => matched.length;
  int get unmatchedCount => unmatched.length;

  /// The local track keys creating this playlist would store, in playlist order.
  List<String> get matchedTrackIds =>
      matched.map((MatchedRemoteTrack hit) => hit.localTrackId).toList();
}
