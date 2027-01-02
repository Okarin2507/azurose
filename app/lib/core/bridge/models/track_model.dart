/// The track model of the bridge vocabulary (split out of
/// `bridge_models.dart` for the §3.8 file-size limit, WP5.3 round 2;
/// re-exported there so `bridge.dart` consumers see one vocabulary).
library;

/// One track, as much as the app needs to draw it.
final class Track {
  const Track({
    required this.key,
    required this.title,
    required this.artist,
    required this.album,
    required this.durationS,
    this.codec = '',
    this.sampleRate = 0,
    this.bitsPerSample = 0,
    this.bitrateKbps = 0,
    this.albumKey,
    this.artistKey,
    this.isLocal = true,
  });

  /// `Track.id`: the absolute file path for local files. Engine commands take it back.
  final String key;
  final String title;
  final String artist;
  final String album;
  final double durationS;

  /// Short codec label for local files (`FLAC`, `MP3`, …); empty for
  /// streams, whose spec chip reads `StreamInfo` instead (D-28).
  final String codec;

  /// Sample rate in Hz; 0 when unknown.
  final int sampleRate;

  /// Bits per sample; 0 when unknown or lossy.
  final int bitsPerSample;

  /// Average bitrate in kbps; 0 when unknown.
  final int bitrateKbps;

  /// The opaque album key for the library route (WP5.6 full-player "Go to album"), or null for
  /// streams and tracks without an album.
  final String? albumKey;

  /// The artist page key (WP5.6 full-player "Go to artist"), or null for streams.
  final String? artistKey;

  /// Whether this is a local file (tag editing and file dialogs apply only to local tracks).
  final bool isLocal;

  @override
  bool operator ==(Object other) =>
      identical(this, other) ||
      other is Track &&
          key == other.key &&
          title == other.title &&
          artist == other.artist &&
          album == other.album &&
          durationS == other.durationS &&
          codec == other.codec &&
          sampleRate == other.sampleRate &&
          bitsPerSample == other.bitsPerSample &&
          bitrateKbps == other.bitrateKbps &&
          albumKey == other.albumKey &&
          artistKey == other.artistKey &&
          isLocal == other.isLocal;

  @override
  int get hashCode => Object.hash(
    key,
    title,
    artist,
    album,
    durationS,
    codec,
    sampleRate,
    bitsPerSample,
    bitrateKbps,
    albumKey,
    artistKey,
    isLocal,
  );
}
